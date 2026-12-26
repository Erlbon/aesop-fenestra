use std::rc::Rc;

use crate::framework::prelude::*;
use crate::framework::state::{
    FragmentBackStackEntry, FragmentBackStackOpUndo, FragmentManagerState, FragmentOp,
    FragmentState, FragmentTransactionDraft, FragmentTransactionRecord, ManagedFragment,
    PendingFragmentAction,
};

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base Activity.java#getFragmentManager
    // cite: androidx FragmentActivity.java#getSupportFragmentManager
    pub(crate) fn activity_fragment_manager(&self, activity: &DexValue, support: bool) -> DexValue {
        let activity_key = map_identity_key(activity);
        {
            let app = self.framework().app.borrow();
            if let Some(existing) = app
                .activity_stack
                .iter()
                .rev()
                .find(|entry| map_identity_key(&entry.receiver) == activity_key)
                .and_then(|entry| {
                    if support {
                        entry.support_fragment_manager.clone()
                    } else {
                        entry.fragment_manager.clone()
                    }
                })
            {
                return existing;
            }
        }

        let descriptor = if support {
            "Landroidx/fragment/app/FragmentManager;"
        } else {
            "Landroid/app/FragmentManager;"
        };
        let manager = self.allocate_object(descriptor.to_owned());
        let manager_key = map_identity_key(&manager);
        let mut app = self.framework().app.borrow_mut();
        let initial_state = app
            .activity_stack
            .iter()
            .rev()
            .find(|entry| map_identity_key(&entry.receiver) == activity_key)
            .map(|entry| entry.fragment_state)
            .unwrap_or(FragmentState::Initializing);
        app.fragment_managers
            .entry(manager_key)
            .or_insert_with(|| FragmentManagerState {
                cur_state: initial_state,
                ..FragmentManagerState::default()
            });
        if let Some(entry) = app
            .activity_stack
            .iter_mut()
            .rev()
            .find(|entry| map_identity_key(&entry.receiver) == activity_key)
        {
            let key = map_identity_key(&manager);
            if !entry.attached_fragment_managers.contains(&key) {
                entry.attached_fragment_managers.push(key);
            }
            if support {
                entry.support_fragment_manager = Some(manager.clone());
            } else {
                entry.fragment_manager = Some(manager.clone());
            }
        }
        manager
    }

    // cite: frameworks-base FragmentManager.java#beginTransaction
    // cite: androidx FragmentManager.java#beginTransaction
    pub(crate) fn begin_fragment_transaction(
        &self,
        manager: Option<&DexValue>,
        tx_descriptor: &str,
    ) -> DexValue {
        let manager_key = self.ensure_fragment_manager(manager);
        let tx = self.allocate_object(tx_descriptor.to_owned());
        let tx_key = map_identity_key(&tx);
        let mut app = self.framework().app.borrow_mut();
        app.open_fragment_transactions.insert(
            tx_key,
            FragmentTransactionDraft {
                manager_key,
                ops: Vec::new(),
                back_stack_name: None,
                committed: false,
            },
        );
        tx
    }

    // cite: frameworks-base BackStackRecord.java#doAddOp, remove
    // cite: androidx FragmentTransaction.java#add, replace, remove
    pub(crate) fn record_fragment_transaction_op(&self, tx: &DexValue, op: FragmentOp) {
        let tx_key = map_identity_key(tx);
        let mut app = self.framework().app.borrow_mut();
        if let Some(draft) = app.open_fragment_transactions.get_mut(&tx_key) {
            draft.ops.push(op);
        }
    }

    // cite: frameworks-base BackStackRecord.java#addToBackStack
    pub(crate) fn set_fragment_transaction_back_stack(&self, tx: &DexValue, name: Option<String>) {
        let tx_key = map_identity_key(tx);
        let mut app = self.framework().app.borrow_mut();
        if let Some(draft) = app.open_fragment_transactions.get_mut(&tx_key) {
            draft.back_stack_name = Some(name);
        }
    }

    // cite: frameworks-base BackStackRecord.java#commitInternal, commitNow, commitNowAllowingStateLoss
    // cite: frameworks-base FragmentManager.java#enqueueAction, execSingleAction
    pub(crate) fn commit_fragment_transaction(
        &self,
        tx: Option<&DexValue>,
        immediate: bool,
        depth: usize,
    ) -> Result<std::result::Result<i32, &'static str>> {
        let Some(tx) = tx else {
            return Ok(Ok(-1));
        };
        let tx_key = map_identity_key(tx);
        let (manager_key, record) = {
            let mut app = self.framework().app.borrow_mut();
            let Some(draft) = app.open_fragment_transactions.get_mut(&tx_key) else {
                return Ok(Ok(-1));
            };
            if draft.committed {
                return Ok(Err("Ljava/lang/IllegalStateException;"));
            }
            if immediate && draft.back_stack_name.is_some() {
                return Ok(Err("Ljava/lang/IllegalStateException;"));
            }
            let manager_key = draft.manager_key.clone();
            if immediate {
                if app
                    .fragment_managers
                    .get(&manager_key)
                    .is_some_and(|fm| fm.executing_actions)
                {
                    return Ok(Err("Ljava/lang/IllegalStateException;"));
                }
            }
            let Some(draft) = app.open_fragment_transactions.get_mut(&tx_key) else {
                return Ok(Ok(-1));
            };
            draft.committed = true;
            let ops = std::mem::take(&mut draft.ops);
            let back_stack_name = draft.back_stack_name.take();
            let fm = app
                .fragment_managers
                .entry(manager_key.clone())
                .or_default();
            let back_stack_id = if back_stack_name.is_some() {
                let id = fm.next_back_stack_id;
                fm.next_back_stack_id += 1;
                id
            } else {
                -1
            };
            let record = FragmentTransactionRecord {
                ops,
                back_stack_name,
                back_stack_id,
            };
            if !immediate {
                fm.pending_actions
                    .push_back(PendingFragmentAction::Commit(record.clone()));
            } else {
                fm.executing_actions = true;
            }
            (manager_key, record)
        };
        let id = record.back_stack_id;
        if immediate {
            let outcome = self.execute_fragment_transaction(&manager_key, record, depth);
            if let Some(fm) = self
                .framework()
                .app
                .borrow_mut()
                .fragment_managers
                .get_mut(&manager_key)
            {
                fm.executing_actions = false;
            }
            outcome?;
        }
        Ok(Ok(id))
    }

    // cite: frameworks-base FragmentManager.java#executePendingTransactions, execPendingActions
    pub(crate) fn exec_pending_fragment_transactions(
        &self,
        manager: Option<&DexValue>,
        depth: usize,
    ) -> Result<bool> {
        let manager_key = self.resolve_fragment_manager_key(manager);
        self.exec_pending_actions_for_manager(&manager_key, depth)
    }

    // cite: frameworks-base FragmentManager.java#scheduleCommit, execPendingActions
    pub(crate) fn exec_all_pending_fragment_transactions(&self, depth: usize) -> Result<bool> {
        let pending_keys: Vec<String> = {
            let app = self.framework().app.borrow();
            app.fragment_managers
                .iter()
                .filter(|(_, fm)| !fm.pending_actions.is_empty() && !fm.executing_actions)
                .map(|(key, _)| key.clone())
                .collect()
        };
        let mut did_any = false;
        for key in pending_keys {
            if self.exec_pending_actions_for_manager(&key, depth)? {
                did_any = true;
            }
        }
        Ok(did_any)
    }

    // cite: frameworks-base FragmentManager.java#dispatchCreate, dispatchActivityCreated, dispatchStart, dispatchResume, dispatchDestroy
    pub(crate) fn dispatch_activity_fragments_state(
        &self,
        activity: &DexValue,
        new_state: FragmentState,
        depth: usize,
    ) -> Result<()> {
        let manager_keys = self.update_activity_fragment_state(activity, new_state);
        for key in manager_keys {
            self.dispatch_manager_state(&key, new_state, depth)?;
        }
        Ok(())
    }

    // cite: frameworks-base Activity.java#performStart, performResume
    pub(crate) fn exec_pending_activity_fragments(
        &self,
        activity: &DexValue,
        depth: usize,
    ) -> Result<bool> {
        let manager_keys = self.activity_fragment_manager_keys(activity);
        let mut did_any = false;
        for key in manager_keys {
            if self.exec_pending_actions_for_manager(&key, depth)? {
                did_any = true;
            }
        }
        Ok(did_any)
    }

    // cite: frameworks-base FragmentManager.java#dispatchDestroy
    pub(crate) fn destroy_activity_fragments(
        &self,
        activity: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let manager_keys =
            self.update_activity_fragment_state(activity, FragmentState::Initializing);
        for key in &manager_keys {
            self.dispatch_manager_state(key, FragmentState::Initializing, depth)?;
        }
        let mut app = self.framework().app.borrow_mut();
        for key in &manager_keys {
            app.fragment_managers.remove(key);
        }
        app.open_fragment_transactions
            .retain(|_, draft| !manager_keys.contains(&draft.manager_key));
        Ok(())
    }

    // cite: frameworks-base FragmentManager.java#findFragmentByTag
    pub(crate) fn find_managed_fragment_by_tag(
        &self,
        manager: Option<&DexValue>,
        tag: &str,
    ) -> DexValue {
        let manager_key = self.resolve_fragment_manager_key(manager);
        let app = self.framework().app.borrow();
        app.fragment_managers
            .get(&manager_key)
            .and_then(|fm| {
                fm.fragments
                    .iter()
                    .rev()
                    .find(|f| f.added && f.tag.as_deref() == Some(tag))
                    .or_else(|| {
                        fm.fragments
                            .iter()
                            .rev()
                            .find(|f| !f.added && f.tag.as_deref() == Some(tag))
                    })
                    .map(|f| f.value.clone())
            })
            .unwrap_or(DexValue::Null)
    }

    // cite: frameworks-base FragmentManager.java#findFragmentById
    pub(crate) fn find_managed_fragment_by_id(
        &self,
        manager: Option<&DexValue>,
        container_id: i32,
    ) -> DexValue {
        let manager_key = self.resolve_fragment_manager_key(manager);
        let app = self.framework().app.borrow();
        app.fragment_managers
            .get(&manager_key)
            .and_then(|fm| {
                fm.fragments
                    .iter()
                    .rev()
                    .find(|f| f.added && f.container_id == Some(container_id))
                    .or_else(|| {
                        fm.fragments
                            .iter()
                            .rev()
                            .find(|f| !f.added && f.container_id == Some(container_id))
                    })
                    .map(|f| f.value.clone())
            })
            .unwrap_or(DexValue::Null)
    }

    // cite: frameworks-base FragmentManager.java#getBackStackEntryCount
    pub(crate) fn fragment_back_stack_entry_count(&self, manager: Option<&DexValue>) -> i32 {
        let manager_key = self.resolve_fragment_manager_key(manager);
        self.framework()
            .app
            .borrow()
            .fragment_managers
            .get(&manager_key)
            .map(|fm| fm.back_stack.len() as i32)
            .unwrap_or(0)
    }

    // cite: frameworks-base FragmentManager.java#addOnBackStackChangedListener
    pub(crate) fn add_fragment_back_stack_listener(
        &self,
        manager: Option<&DexValue>,
        listener: DexValue,
    ) {
        let manager_key = self.resolve_fragment_manager_key(manager);
        let listener_key = map_identity_key(&listener);
        let mut app = self.framework().app.borrow_mut();
        let fm = app.fragment_managers.entry(manager_key).or_default();
        if !fm
            .back_stack_listeners
            .iter()
            .any(|existing| map_identity_key(existing) == listener_key)
        {
            fm.back_stack_listeners.push(listener);
        }
    }

    // cite: frameworks-base FragmentManager.java#removeOnBackStackChangedListener
    pub(crate) fn remove_fragment_back_stack_listener(
        &self,
        manager: Option<&DexValue>,
        listener: &DexValue,
    ) {
        let manager_key = self.resolve_fragment_manager_key(manager);
        let listener_key = map_identity_key(listener);
        let mut app = self.framework().app.borrow_mut();
        if let Some(fm) = app.fragment_managers.get_mut(&manager_key) {
            fm.back_stack_listeners
                .retain(|existing| map_identity_key(existing) != listener_key);
        }
    }

    // cite: frameworks-base FragmentManager.java#popBackStack
    pub(crate) fn enqueue_pop_fragment_back_stack(
        &self,
        manager: Option<&DexValue>,
        name: Option<String>,
        id: Option<i32>,
        flags: i32,
    ) {
        let manager_key = self.resolve_fragment_manager_key(manager);
        let mut app = self.framework().app.borrow_mut();
        let fm = app.fragment_managers.entry(manager_key).or_default();
        fm.pending_actions
            .push_back(PendingFragmentAction::PopBackStack { name, id, flags });
    }

    // cite: frameworks-base FragmentManager.java#popBackStackImmediate
    pub(crate) fn pop_fragment_back_stack_immediate(
        &self,
        manager: Option<&DexValue>,
        name: Option<&str>,
        id: Option<i32>,
        flags: i32,
        depth: usize,
    ) -> Result<bool> {
        let manager_key = self.resolve_fragment_manager_key(manager);
        self.exec_pending_actions_for_manager(&manager_key, depth)?;
        self.pop_back_stack_entries(&manager_key, name, id, flags, depth)
    }

    // cite: frameworks-base Activity.java#onBackPressed
    pub(crate) fn pop_active_activity_fragment_back_stack(&self, depth: usize) -> Result<bool> {
        let manager_keys = {
            let app = self.framework().app.borrow();
            let Some(active) = app.activity_stack.last() else {
                return Ok(false);
            };
            active
                .attached_fragment_managers
                .iter()
                .rev()
                .cloned()
                .collect::<Vec<_>>()
        };
        for key in manager_keys {
            self.exec_pending_actions_for_manager(&key, depth)?;
            if self.pop_back_stack_entries(&key, None, None, 0, depth)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn ensure_fragment_manager(&self, manager: Option<&DexValue>) -> String {
        let manager_key = self.resolve_fragment_manager_key(manager);
        let mut app = self.framework().app.borrow_mut();
        let active_state = app
            .activity_stack
            .last()
            .map(|activity| activity.fragment_state)
            .unwrap_or(FragmentState::Initializing);
        app.fragment_managers
            .entry(manager_key.clone())
            .or_insert_with(|| FragmentManagerState {
                cur_state: active_state,
                ..FragmentManagerState::default()
            });
        if let Some(active) = app.activity_stack.last_mut() {
            if !active.attached_fragment_managers.contains(&manager_key) {
                active.attached_fragment_managers.push(manager_key.clone());
            }
        }
        manager_key
    }

    fn resolve_fragment_manager_key(&self, manager: Option<&DexValue>) -> String {
        if let Some(fm) = manager {
            return map_identity_key(fm);
        }
        let app = self.framework().app.borrow();
        if let Some(fm) = app
            .activity_stack
            .last()
            .and_then(|activity| activity.fragment_manager.as_ref())
        {
            return map_identity_key(fm);
        }
        "ref:Landroid/app/FragmentManager;".to_owned()
    }

    pub(crate) fn activity_has_managed_fragments(&self, activity: &DexValue) -> bool {
        let manager_keys = self.activity_fragment_manager_keys(activity);
        let app = self.framework().app.borrow();
        manager_keys
            .iter()
            .filter_map(|key| app.fragment_managers.get(key))
            .any(|manager| !manager.fragments.is_empty())
    }

    fn activity_fragment_manager_keys(&self, activity: &DexValue) -> Vec<String> {
        let activity_key = map_identity_key(activity);
        let app = self.framework().app.borrow();
        app.activity_stack
            .iter()
            .rev()
            .find(|entry| map_identity_key(&entry.receiver) == activity_key)
            .map(|entry| entry.attached_fragment_managers.clone())
            .unwrap_or_default()
    }

    fn update_activity_fragment_state(
        &self,
        activity: &DexValue,
        new_state: FragmentState,
    ) -> Vec<String> {
        let activity_key = map_identity_key(activity);
        let mut app = self.framework().app.borrow_mut();
        let Some(entry) = app
            .activity_stack
            .iter_mut()
            .rev()
            .find(|entry| map_identity_key(&entry.receiver) == activity_key)
        else {
            return Vec::new();
        };
        entry.fragment_state = new_state;
        entry.attached_fragment_managers.clone()
    }

    // cite: frameworks-base FragmentManager.java#dispatchMoveToState
    fn dispatch_manager_state(
        &self,
        manager_key: &str,
        new_state: FragmentState,
        depth: usize,
    ) -> Result<()> {
        let fragment_targets: Vec<(String, FragmentState)> = {
            let mut app = self.framework().app.borrow_mut();
            let fm = app
                .fragment_managers
                .entry(manager_key.to_owned())
                .or_default();
            let moving_down = new_state < fm.cur_state;
            fm.cur_state = new_state;
            let mut items: Vec<(String, FragmentState)> = fm
                .fragments
                .iter()
                .map(|f| {
                    let target = if f.added {
                        new_state
                    } else {
                        new_state.min(FragmentState::Created)
                    };
                    (f.key.clone(), target)
                })
                .collect();
            if moving_down {
                items.reverse();
            }
            items
        };
        for (frag_key, target) in fragment_targets {
            self.move_fragment_to_state(manager_key, &frag_key, target, depth)?;
        }
        let _ = self.exec_pending_actions_for_manager(manager_key, depth)?;
        Ok(())
    }

    // cite: frameworks-base FragmentManager.java#execPendingActions
    fn exec_pending_actions_for_manager(&self, manager_key: &str, depth: usize) -> Result<bool> {
        {
            let mut app = self.framework().app.borrow_mut();
            let Some(fm) = app.fragment_managers.get_mut(manager_key) else {
                return Ok(false);
            };
            if fm.executing_actions || fm.pending_actions.is_empty() {
                return Ok(false);
            }
            fm.executing_actions = true;
        }

        let mut did_something = false;
        let outcome = (|| -> Result<()> {
            loop {
                let next_action = {
                    let mut app = self.framework().app.borrow_mut();
                    app.fragment_managers
                        .get_mut(manager_key)
                        .and_then(|fm| fm.pending_actions.pop_front())
                };
                let Some(action) = next_action else {
                    break;
                };
                match action {
                    PendingFragmentAction::Commit(record) => {
                        did_something = true;
                        self.execute_fragment_transaction(manager_key, record, depth)?;
                    }
                    PendingFragmentAction::PopBackStack { name, id, flags } => {
                        if self.pop_back_stack_entries(
                            manager_key,
                            name.as_deref(),
                            id,
                            flags,
                            depth,
                        )? {
                            did_something = true;
                        }
                    }
                }
            }
            Ok(())
        })();

        if let Some(fm) = self
            .framework()
            .app
            .borrow_mut()
            .fragment_managers
            .get_mut(manager_key)
        {
            fm.executing_actions = false;
        }
        outcome?;
        Ok(did_something)
    }

    // cite: frameworks-base BackStackRecord.java#executeOps
    // cite: frameworks-base FragmentManager.java#moveToState
    fn execute_fragment_transaction(
        &self,
        manager_key: &str,
        record: FragmentTransactionRecord,
        depth: usize,
    ) -> Result<()> {
        let mut undo_ops = Vec::new();
        let record_back_stack = record.back_stack_name.is_some();

        for op in record.ops {
            let cur_state = self.manager_cur_state(manager_key);
            match op {
                FragmentOp::Add {
                    container_id,
                    fragment,
                    tag,
                } => {
                    let frag_key = map_identity_key(&fragment);
                    {
                        let mut app = self.framework().app.borrow_mut();
                        let fm = app
                            .fragment_managers
                            .entry(manager_key.to_owned())
                            .or_default();
                        if let Some(existing) = fm.fragments.iter_mut().find(|f| f.key == frag_key)
                        {
                            existing.added = true;
                            existing.container_id = container_id;
                            existing.tag = tag;
                            existing.replace_container = false;
                        } else {
                            fm.fragments.push(ManagedFragment {
                                key: frag_key.clone(),
                                value: fragment,
                                state: FragmentState::Initializing,
                                added: true,
                                container_id,
                                tag,
                                view: None,
                                replace_container: false,
                            });
                        }
                    }
                    if record_back_stack {
                        undo_ops.push(FragmentBackStackOpUndo {
                            added_fragment_key: Some(frag_key.clone()),
                            container_id,
                            removed_fragment_keys: Vec::new(),
                            previous_children: Vec::new(),
                        });
                    }
                    self.move_fragment_to_state(manager_key, &frag_key, cur_state, depth)?;
                }
                FragmentOp::Replace {
                    container_id,
                    fragment,
                    tag,
                } => {
                    let frag_key = map_identity_key(&fragment);
                    let (existing_keys, already_added) = {
                        let app = self.framework().app.borrow();
                        app.fragment_managers
                            .get(manager_key)
                            .map(|fm| {
                                let mut already = false;
                                let mut others = Vec::new();
                                for f in &fm.fragments {
                                    if f.added
                                        && container_id.is_some()
                                        && f.container_id == container_id
                                    {
                                        if f.key == frag_key {
                                            already = true;
                                        } else {
                                            others.push(f.key.clone());
                                        }
                                    }
                                }
                                (others, already)
                            })
                            .unwrap_or_default()
                    };
                    let mut removed_fragment_keys = Vec::new();
                    for old_key in existing_keys {
                        if record_back_stack {
                            let target = self
                                .manager_cur_state(manager_key)
                                .min(FragmentState::Created);
                            self.move_fragment_to_state(manager_key, &old_key, target, depth)?;
                            let old_val = {
                                let mut app = self.framework().app.borrow_mut();
                                app.fragment_managers.get_mut(manager_key).and_then(|fm| {
                                    fm.fragments.iter_mut().find(|f| f.key == old_key).map(
                                        |existing| {
                                            existing.added = false;
                                            existing.value.clone()
                                        },
                                    )
                                })
                            };
                            if let Some(old_val) = old_val {
                                self.write_stored_instance_field(
                                    &old_val,
                                    &fragment_added_field(),
                                    DexValue::Int(0),
                                );
                            }
                            removed_fragment_keys.push(old_key);
                        } else {
                            self.move_fragment_to_state(
                                manager_key,
                                &old_key,
                                FragmentState::Initializing,
                                depth,
                            )?;
                            let mut app = self.framework().app.borrow_mut();
                            if let Some(fm) = app.fragment_managers.get_mut(manager_key) {
                                if let Some(pos) =
                                    fm.fragments.iter().position(|f| f.key == old_key)
                                {
                                    fm.fragments.remove(pos);
                                }
                            }
                        }
                    }

                    if already_added {
                        if record_back_stack && !removed_fragment_keys.is_empty() {
                            undo_ops.push(FragmentBackStackOpUndo {
                                added_fragment_key: None,
                                container_id,
                                removed_fragment_keys,
                                previous_children: Vec::new(),
                            });
                        }
                        continue;
                    }

                    {
                        let mut app = self.framework().app.borrow_mut();
                        let fm = app
                            .fragment_managers
                            .entry(manager_key.to_owned())
                            .or_default();
                        if let Some(existing) = fm.fragments.iter_mut().find(|f| f.key == frag_key)
                        {
                            existing.added = true;
                            existing.container_id = container_id;
                            existing.tag = tag;
                            existing.replace_container = false;
                        } else {
                            fm.fragments.push(ManagedFragment {
                                key: frag_key.clone(),
                                value: fragment,
                                state: FragmentState::Initializing,
                                added: true,
                                container_id,
                                tag,
                                view: None,
                                replace_container: false,
                            });
                        }
                    }
                    if record_back_stack {
                        undo_ops.push(FragmentBackStackOpUndo {
                            added_fragment_key: Some(frag_key.clone()),
                            container_id,
                            removed_fragment_keys,
                            previous_children: Vec::new(),
                        });
                    }
                    let target_state = self.manager_cur_state(manager_key);
                    self.move_fragment_to_state(manager_key, &frag_key, target_state, depth)?;
                }
                FragmentOp::Remove { fragment } => {
                    let frag_key = map_identity_key(&fragment);
                    let container_id = self
                        .framework()
                        .app
                        .borrow()
                        .fragment_managers
                        .get(manager_key)
                        .and_then(|fm| {
                            fm.fragments
                                .iter()
                                .find(|f| f.key == frag_key && f.added)
                                .map(|f| f.container_id)
                        });
                    if let Some(container_id) = container_id {
                        if record_back_stack {
                            let target = self
                                .manager_cur_state(manager_key)
                                .min(FragmentState::Created);
                            self.move_fragment_to_state(manager_key, &frag_key, target, depth)?;
                            let removed_val = {
                                let mut app = self.framework().app.borrow_mut();
                                app.fragment_managers.get_mut(manager_key).and_then(|fm| {
                                    fm.fragments.iter_mut().find(|f| f.key == frag_key).map(
                                        |existing| {
                                            existing.added = false;
                                            existing.value.clone()
                                        },
                                    )
                                })
                            };
                            if let Some(removed_val) = removed_val {
                                self.write_stored_instance_field(
                                    &removed_val,
                                    &fragment_added_field(),
                                    DexValue::Int(0),
                                );
                            }
                            undo_ops.push(FragmentBackStackOpUndo {
                                added_fragment_key: None,
                                container_id,
                                removed_fragment_keys: vec![frag_key],
                                previous_children: Vec::new(),
                            });
                        } else {
                            self.move_fragment_to_state(
                                manager_key,
                                &frag_key,
                                FragmentState::Initializing,
                                depth,
                            )?;
                            let mut app = self.framework().app.borrow_mut();
                            if let Some(fm) = app.fragment_managers.get_mut(manager_key) {
                                if let Some(pos) =
                                    fm.fragments.iter().position(|f| f.key == frag_key)
                                {
                                    fm.fragments.remove(pos);
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut notify_back_stack = false;
        if let Some(name) = record.back_stack_name {
            let mut app = self.framework().app.borrow_mut();
            let fm = app
                .fragment_managers
                .entry(manager_key.to_owned())
                .or_default();
            fm.back_stack.push(FragmentBackStackEntry {
                id: record.back_stack_id,
                name,
                ops: undo_ops,
            });
            notify_back_stack = true;
        }
        if notify_back_stack {
            self.notify_fragment_back_stack_changed(manager_key, depth)?;
        }
        self.framework().view.borrow_mut().request_draw_traversal();
        Ok(())
    }

    // cite: frameworks-base FragmentManager.java#moveToState
    // cite: androidx FragmentStateManager.java#createView
    fn move_fragment_to_state(
        &self,
        manager_key: &str,
        fragment_key: &str,
        target: FragmentState,
        depth: usize,
    ) -> Result<()> {
        loop {
            let snapshot = {
                let app = self.framework().app.borrow();
                app.fragment_managers
                    .get(manager_key)
                    .and_then(|fm| fm.fragments.iter().find(|f| f.key == fragment_key))
                    .cloned()
            };
            let Some(frag) = snapshot else {
                return Ok(());
            };
            if frag.state == target {
                return Ok(());
            }

            let Some(class_descriptor) = value_class_descriptor(&frag.value).map(str::to_owned)
            else {
                self.set_managed_fragment_state(manager_key, fragment_key, target);
                return Ok(());
            };

            if frag.state < target {
                match frag.state {
                    FragmentState::Initializing => {
                        self.attach_pending_fragment_to_active_host(&frag.value);
                        self.write_stored_instance_field(
                            &frag.value,
                            &fragment_added_field(),
                            DexValue::Int(1),
                        );
                        if let Some(activity) = self.active_activity_receiver() {
                            self.invoke_fragment_void_lifecycle(
                                &frag.value,
                                &class_descriptor,
                                "onAttach",
                                crate::dex::DexProto {
                                    shorty: "VL".to_owned(),
                                    return_type: "V".to_owned(),
                                    parameters: vec!["Landroid/content/Context;".to_owned()],
                                },
                                vec![frag.value.clone(), activity],
                                depth,
                            )?;
                        }
                        self.invoke_fragment_void_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onCreate",
                            crate::dex::DexProto {
                                shorty: "VL".to_owned(),
                                return_type: "V".to_owned(),
                                parameters: vec!["Landroid/os/Bundle;".to_owned()],
                            },
                            vec![frag.value.clone(), DexValue::Null],
                            depth,
                        )?;
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Created,
                        );
                    }
                    FragmentState::Created => {
                        let container_view = frag
                            .container_id
                            .and_then(|id| self.find_fragment_container_view(id));
                        let created_view = self.invoke_fragment_on_create_view(
                            &frag.value,
                            &class_descriptor,
                            container_view.as_ref(),
                            depth,
                        )?;
                        if let Some(fragment_view) = created_view.clone() {
                            self.write_stored_instance_field(
                                &frag.value,
                                &fragment_view_field(),
                                fragment_view.clone(),
                            );
                            self.set_managed_fragment_view(
                                manager_key,
                                fragment_key,
                                Some(fragment_view.clone()),
                            );
                            if let Some(container) = &container_view {
                                self.append_view_child(container, &fragment_view);
                            }
                            self.invoke_fragment_void_lifecycle(
                                &frag.value,
                                &class_descriptor,
                                "onViewCreated",
                                crate::dex::DexProto {
                                    shorty: "VLL".to_owned(),
                                    return_type: "V".to_owned(),
                                    parameters: vec![
                                        "Landroid/view/View;".to_owned(),
                                        "Landroid/os/Bundle;".to_owned(),
                                    ],
                                },
                                vec![frag.value.clone(), fragment_view, DexValue::Null],
                                depth,
                            )?;
                        }
                        self.invoke_fragment_void_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onActivityCreated",
                            crate::dex::DexProto {
                                shorty: "VL".to_owned(),
                                return_type: "V".to_owned(),
                                parameters: vec!["Landroid/os/Bundle;".to_owned()],
                            },
                            vec![frag.value.clone(), DexValue::Null],
                            depth,
                        )?;
                        if created_view.is_some() {
                            self.invoke_fragment_void_lifecycle(
                                &frag.value,
                                &class_descriptor,
                                "onViewStateRestored",
                                crate::dex::DexProto {
                                    shorty: "VL".to_owned(),
                                    return_type: "V".to_owned(),
                                    parameters: vec!["Landroid/os/Bundle;".to_owned()],
                                },
                                vec![frag.value.clone(), DexValue::Null],
                                depth,
                            )?;
                        }
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::ActivityCreated,
                        );
                    }
                    FragmentState::ActivityCreated => {
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Stopped,
                        );
                    }
                    FragmentState::Stopped => {
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onStart",
                            depth,
                        )?;
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Started,
                        );
                    }
                    FragmentState::Started => {
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onResume",
                            depth,
                        )?;
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Resumed,
                        );
                    }
                    FragmentState::Resumed => return Ok(()),
                }
            } else {
                match frag.state {
                    FragmentState::Resumed => {
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onPause",
                            depth,
                        )?;
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Started,
                        );
                    }
                    FragmentState::Started => {
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onStop",
                            depth,
                        )?;
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Stopped,
                        );
                    }
                    FragmentState::Stopped | FragmentState::ActivityCreated => {
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onDestroyView",
                            depth,
                        )?;
                        if let Some(view) = frag.view {
                            if let Some(container) = frag
                                .container_id
                                .and_then(|id| self.find_fragment_container_view(id))
                            {
                                self.remove_view_child(&container, &view);
                            }
                            self.write_stored_instance_field(
                                &frag.value,
                                &fragment_view_field(),
                                DexValue::Null,
                            );
                            self.set_managed_fragment_view(manager_key, fragment_key, None);
                        }
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Created,
                        );
                    }
                    FragmentState::Created => {
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onDestroy",
                            depth,
                        )?;
                        self.invoke_fragment_noarg_lifecycle(
                            &frag.value,
                            &class_descriptor,
                            "onDetach",
                            depth,
                        )?;
                        self.write_stored_instance_field(
                            &frag.value,
                            &fragment_added_field(),
                            DexValue::Int(0),
                        );
                        self.set_managed_fragment_state(
                            manager_key,
                            fragment_key,
                            FragmentState::Initializing,
                        );
                    }
                    FragmentState::Initializing => return Ok(()),
                }
            }
        }
    }

    // cite: frameworks-base FragmentManager.java#popBackStackImmediate
    fn pop_back_stack_entries(
        &self,
        manager_key: &str,
        name: Option<&str>,
        id: Option<i32>,
        flags: i32,
        depth: usize,
    ) -> Result<bool> {
        const POP_BACK_STACK_INCLUSIVE: i32 = 1;
        let to_pop = {
            let mut app = self.framework().app.borrow_mut();
            let Some(fm) = app.fragment_managers.get_mut(manager_key) else {
                return Ok(false);
            };
            if fm.back_stack.is_empty() {
                return Ok(false);
            }
            let target_len = if let Some(target_id) = id {
                let Some(pos) = fm.back_stack.iter().rposition(|e| e.id == target_id) else {
                    return Ok(false);
                };
                if (flags & POP_BACK_STACK_INCLUSIVE) != 0 {
                    pos
                } else {
                    pos + 1
                }
            } else if let Some(target_name) = name {
                let Some(pos) = fm
                    .back_stack
                    .iter()
                    .rposition(|e| e.name.as_deref() == Some(target_name))
                else {
                    return Ok(false);
                };
                if (flags & POP_BACK_STACK_INCLUSIVE) != 0 {
                    pos
                } else {
                    pos + 1
                }
            } else if (flags & POP_BACK_STACK_INCLUSIVE) != 0 {
                0
            } else {
                fm.back_stack.len().saturating_sub(1)
            };
            if target_len >= fm.back_stack.len() {
                return Ok(false);
            }
            let mut popped: Vec<_> = fm.back_stack.drain(target_len..).collect();
            popped.reverse();
            popped
        };

        if to_pop.is_empty() {
            return Ok(false);
        }
        for entry in to_pop {
            self.apply_popped_fragment_entry(manager_key, entry, depth)?;
        }
        self.notify_fragment_back_stack_changed(manager_key, depth)?;
        Ok(true)
    }

    // cite: frameworks-base BackStackRecord.java#executePopOps
    fn apply_popped_fragment_entry(
        &self,
        manager_key: &str,
        entry: FragmentBackStackEntry,
        depth: usize,
    ) -> Result<()> {
        for undo in entry.ops.into_iter().rev() {
            if let Some(added_key) = undo.added_fragment_key {
                self.move_fragment_to_state(
                    manager_key,
                    &added_key,
                    FragmentState::Initializing,
                    depth,
                )?;
                let mut app = self.framework().app.borrow_mut();
                if let Some(fm) = app.fragment_managers.get_mut(manager_key) {
                    if let Some(pos) = fm.fragments.iter().position(|f| f.key == added_key) {
                        fm.fragments.remove(pos);
                    }
                }
            }

            let cur_state = self.manager_cur_state(manager_key);
            for restored_key in undo.removed_fragment_keys {
                let restored_val = {
                    let mut app = self.framework().app.borrow_mut();
                    app.fragment_managers.get_mut(manager_key).and_then(|fm| {
                        fm.fragments
                            .iter_mut()
                            .find(|f| f.key == restored_key)
                            .map(|existing| {
                                existing.added = true;
                                existing.value.clone()
                            })
                    })
                };
                if let Some(restored_val) = restored_val {
                    self.write_stored_instance_field(
                        &restored_val,
                        &fragment_added_field(),
                        DexValue::Int(1),
                    );
                }
                self.move_fragment_to_state(manager_key, &restored_key, cur_state, depth)?;
            }
        }
        self.framework().view.borrow_mut().request_draw_traversal();
        Ok(())
    }

    fn notify_fragment_back_stack_changed(&self, manager_key: &str, depth: usize) -> Result<()> {
        let listeners = self
            .framework()
            .app
            .borrow()
            .fragment_managers
            .get(manager_key)
            .map(|fm| fm.back_stack_listeners.clone())
            .unwrap_or_default();
        for listener in listeners {
            if !dex_value_is_object_like(&listener) {
                continue;
            }
            let Some(desc) = value_class_descriptor(&listener) else {
                continue;
            };
            let method = DexMethodId {
                class_descriptor: desc.to_owned(),
                name: "onBackStackChanged".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "V".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: Vec::new(),
                },
            };
            if let Some(resolved) = self.resolve_exact_method_in_class_hierarchy(desc, &method)? {
                let _ = self.execute_method(None, &resolved, Some(&[listener]), depth + 1)?;
            }
        }
        Ok(())
    }

    fn manager_cur_state(&self, manager_key: &str) -> FragmentState {
        self.framework()
            .app
            .borrow()
            .fragment_managers
            .get(manager_key)
            .map(|fm| fm.cur_state)
            .unwrap_or(FragmentState::Initializing)
    }

    fn set_managed_fragment_state(
        &self,
        manager_key: &str,
        fragment_key: &str,
        new_state: FragmentState,
    ) {
        let mut app = self.framework().app.borrow_mut();
        if let Some(fm) = app.fragment_managers.get_mut(manager_key) {
            if let Some(frag) = fm.fragments.iter_mut().find(|f| f.key == fragment_key) {
                frag.state = new_state;
            }
        }
    }

    fn set_managed_fragment_view(
        &self,
        manager_key: &str,
        fragment_key: &str,
        view: Option<DexValue>,
    ) {
        let mut app = self.framework().app.borrow_mut();
        if let Some(fm) = app.fragment_managers.get_mut(manager_key) {
            if let Some(frag) = fm.fragments.iter_mut().find(|f| f.key == fragment_key) {
                frag.view = view;
            }
        }
    }

    fn find_fragment_container_view(&self, container_id: i32) -> Option<DexValue> {
        self.active_activity_receiver()
            .and_then(|activity| self.find_registered_view_by_id(&activity, container_id))
            .or_else(|| self.find_view_in_subtree(&decor_view_reference(), container_id, 0))
    }

    fn remove_view_child(&self, container: &DexValue, child: &DexValue) {
        let container_key = map_identity_key(container);
        let child_key = map_identity_key(child);
        let mut view = self.framework().view.borrow_mut();
        if let Some(children) = view.view_group_children.get_mut(&container_key) {
            children.retain(|existing| map_identity_key(existing) != child_key);
        }
        view.view_parents.remove(&child_key);
    }

    fn invoke_fragment_on_create_view(
        &self,
        fragment: &DexValue,
        class_descriptor: &str,
        container_view: Option<&DexValue>,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        let on_create_view = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "onCreateView".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LLLL".to_owned(),
                return_type: "Landroid/view/View;".to_owned(),
                parameters: vec![
                    "Landroid/view/LayoutInflater;".to_owned(),
                    "Landroid/view/ViewGroup;".to_owned(),
                    "Landroid/os/Bundle;".to_owned(),
                ],
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &on_create_view)?
        else {
            return Ok(None);
        };
        let inflater = DexValue::Reference(Rc::from("Landroid/view/LayoutInflater;.bootstrap"));
        let container_arg = container_view.cloned().unwrap_or(DexValue::Null);
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[fragment.clone(), inflater, container_arg, DexValue::Null]),
            depth + 1,
        )?;
        match result {
            DexExecutionResult::Value(value) if dex_value_is_object_like(&value) => Ok(Some(value)),
            DexExecutionResult::Value(DexValue::Null | DexValue::Int(0))
            | DexExecutionResult::Void => Ok(None),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "Fragment.onCreateView parked without a guest-thread scheduler\nclass: {class_descriptor}"
                )))
            }
            other => Err(FenestraError::new(format!(
                "Fragment.onCreateView did not complete normally\nclass: {class_descriptor}\nresult: {other}"
            ))),
        }
    }

    fn invoke_fragment_noarg_lifecycle(
        &self,
        fragment: &DexValue,
        class_descriptor: &str,
        name: &str,
        depth: usize,
    ) -> Result<()> {
        self.invoke_fragment_void_lifecycle(
            fragment,
            class_descriptor,
            name,
            crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
            vec![fragment.clone()],
            depth,
        )
    }

    fn invoke_fragment_void_lifecycle(
        &self,
        fragment: &DexValue,
        class_descriptor: &str,
        name: &str,
        proto: crate::dex::DexProto,
        arguments: Vec<DexValue>,
        depth: usize,
    ) -> Result<()> {
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto,
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            let _ = fragment;
            return Ok(());
        };
        let result = self.execute_method(None, &resolved, Some(&arguments), depth + 1)?;
        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "Fragment lifecycle method parked without a guest-thread scheduler\nclass: {class_descriptor}\nmethod: {name}"
                )))
            }
            result => Err(FenestraError::new(format!(
                "Fragment lifecycle method did not complete normally\nclass: {class_descriptor}\nmethod: {name}\nresult: {result}"
            ))),
        }
    }

    fn attach_pending_fragment_to_active_host(&self, fragment: &DexValue) {
        // cite: androidx FragmentStateManager.java#attach
        // cite: androidx Fragment.java#performAttach
        let Some(host) = self.active_activity_fragment_host() else {
            return;
        };

        if self
            .read_stored_instance_field(fragment, &fragment_host_field())
            .is_none()
        {
            self.write_stored_instance_field(fragment, &fragment_host_field(), host.clone());
        }

        if self
            .read_stored_instance_field(fragment, &fragment_manager_field())
            .is_none()
        {
            // cite: androidx FragmentHostCallback.kt#fragmentManager
            if let Some(manager) = self
                .read_stored_instance_field(&host, &host_callback_fragment_manager_field())
                .or_else(|| {
                    self.read_stored_instance_field(
                        &host,
                        &host_callback_kotlin_fragment_manager_field(),
                    )
                })
            {
                self.write_stored_instance_field(fragment, &fragment_manager_field(), manager);
            }
        }

        // cite: androidx FragmentManager.java#attachController
        if let Some(child_manager) =
            self.read_stored_instance_field(fragment, &fragment_child_manager_field())
        {
            if dex_value_is_object_like(&child_manager)
                && self
                    .read_stored_instance_field(&child_manager, &fragment_manager_host_field())
                    .is_none()
            {
                self.write_stored_instance_field(
                    &child_manager,
                    &fragment_manager_host_field(),
                    host,
                );
            }
        }
    }

    fn active_activity_fragment_host(&self) -> Option<DexValue> {
        let activity = self.active_activity_receiver()?;
        let controller =
            self.read_stored_instance_field(&activity, &activity_fragment_controller_field())?;
        let host = self.read_stored_instance_field(&controller, &controller_host_field())?;
        if !dex_value_is_object_like(&host) {
            return None;
        }

        Some(host)
    }
}

fn fragment_host_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/Fragment;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentHostCallback;".to_owned(),
        name: "mHost".to_owned(),
    }
}

fn fragment_manager_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/Fragment;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentManager;".to_owned(),
        name: "mFragmentManager".to_owned(),
    }
}

fn activity_fragment_controller_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/FragmentActivity;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentController;".to_owned(),
        name: "mFragments".to_owned(),
    }
}

fn controller_host_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/FragmentController;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentHostCallback;".to_owned(),
        name: "mHost".to_owned(),
    }
}

fn host_callback_fragment_manager_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/FragmentHostCallback;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentManager;".to_owned(),
        name: "mFragmentManager".to_owned(),
    }
}

// cite: androidx FragmentHostCallback.kt#fragmentManager
fn host_callback_kotlin_fragment_manager_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/FragmentHostCallback;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentManager;".to_owned(),
        name: "fragmentManager".to_owned(),
    }
}

fn fragment_child_manager_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/Fragment;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentManager;".to_owned(),
        name: "mChildFragmentManager".to_owned(),
    }
}

fn fragment_manager_host_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/FragmentManager;".to_owned(),
        type_descriptor: "Landroidx/fragment/app/FragmentHostCallback;".to_owned(),
        name: "mHost".to_owned(),
    }
}

fn fragment_view_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/Fragment;".to_owned(),
        type_descriptor: "Landroid/view/View;".to_owned(),
        name: "mView".to_owned(),
    }
}

fn fragment_added_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/fragment/app/Fragment;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "mAdded".to_owned(),
    }
}
