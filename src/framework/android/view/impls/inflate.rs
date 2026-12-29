use crate::framework::prelude::*;
use crate::framework::state::IncludedLayout;

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base PhoneWindow.java#setContentView
    // cite: androidx AppCompatDelegateImpl.java#setContentView, mWindow, mHost
    pub(crate) fn record_content_layout_at_depth(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<()>> {
        if invocation.arguments.len() != 2 {
            return Ok(None);
        }

        let DexValue::Int(layout_id) = invocation.arguments[1] else {
            return Ok(None);
        };

        let receiver_is_activity = value_class_descriptor(&invocation.arguments[0])
            .is_some_and(|desc| self.descriptor_matches_type(desc, "Landroid/app/Activity;"));
        let dialog_key = if receiver_is_activity {
            None
        } else {
            self.raw_fields_of_value(&invocation.arguments[0])
                .and_then(|fields| {
                    fields
                        .iter()
                        .find_map(|(_, value)| dialog_window_key(value).map(str::to_owned))
                        .or_else(|| {
                            fields.iter().find_map(|(_, value)| {
                                value_class_descriptor(value)
                                    .is_some_and(|desc| {
                                        self.descriptor_matches_type(desc, "Landroid/app/Dialog;")
                                    })
                                    .then(|| map_identity_key(value))
                            })
                        })
                })
        };

        if let Some(dialog_key) = dialog_key {
            let root = self.claim_window_layout(layout_id);
            self.register_initialized_layout_tree(layout_id, &root, depth)?;
            self.dialog_window_set_content_view(&dialog_key, root, None);
            return Ok(Some(()));
        }

        self.framework()
            .app
            .borrow_mut()
            .content_layouts
            .push(layout_id);
        let root = self.claim_window_layout(layout_id);
        self.register_initialized_layout_tree(layout_id, &root, depth)?;

        // cite: frameworks-base PhoneWindow.java#generateLayout
        // cite: androidx AppCompatDelegateImpl.java#setContentView
        let content = view_reference(ANDROID_CONTENT_VIEW_ID);
        let content_key = map_identity_key(&content);
        let root_key = map_identity_key(&root);
        let mut runtime = self.framework().view.borrow_mut();
        runtime.view_parents.insert(root_key, content);
        let siblings = runtime.view_group_children.entry(content_key).or_default();
        if !siblings
            .iter()
            .any(|child| map_identity_key(child) == map_identity_key(&root))
        {
            siblings.push(root);
        }

        Ok(Some(()))
    }

    pub(crate) fn record_content_view_argument(
        &self,
        invocation: &DexInvocation,
        view_argument_index: usize,
    ) -> bool {
        self.record_content_view_argument_inner(invocation, view_argument_index, None)
            .unwrap_or(false)
    }

    // cite: frameworks-base Activity.java#setContentView
    // cite: frameworks-base PhoneWindow.java#setContentView
    pub(crate) fn record_content_view_argument_at_depth(
        &self,
        invocation: &DexInvocation,
        view_argument_index: usize,
        depth: usize,
    ) -> Result<bool> {
        self.record_content_view_argument_inner(invocation, view_argument_index, Some(depth))
    }

    fn record_content_view_argument_inner(
        &self,
        invocation: &DexInvocation,
        view_argument_index: usize,
        initialization_depth: Option<usize>,
    ) -> Result<bool> {
        let Some(argument) = invocation.arguments.get(view_argument_index) else {
            return Ok(false);
        };
        let (layout_id, is_layout_resource) = match argument {
            DexValue::Int(layout_id) => (*layout_id, true),
            _ => match layout_id_from_view_value(argument) {
                Some(layout_id) => (layout_id, false),
                None => return Ok(false),
            },
        };

        {
            let mut runtime = self.framework().app.borrow_mut();
            if runtime.content_layouts.last() != Some(&layout_id) {
                runtime.content_layouts.push(layout_id);
            }
        }

        // cite: frameworks-base PhoneWindow.java#setContentView
        if is_layout_resource {
            let root = self.claim_window_layout(layout_id);
            match initialization_depth {
                Some(depth) => self.register_initialized_layout_tree(layout_id, &root, depth)?,
                None => self.register_inflated_layout_tree(layout_id, &root)?,
            }

            // cite: frameworks-base PhoneWindow.java#generateLayout
            let content = view_reference(ANDROID_CONTENT_VIEW_ID);
            let content_key = map_identity_key(&content);
            let root_key = map_identity_key(&root);
            let mut runtime = self.framework().view.borrow_mut();
            runtime.view_parents.insert(root_key, content);
            let siblings = runtime.view_group_children.entry(content_key).or_default();
            if !siblings
                .iter()
                .any(|child| map_identity_key(child) == map_identity_key(&root))
            {
                siblings.push(root);
            }
        }

        Ok(true)
    }

    pub(crate) fn activity_set_content_view(&self, invocation: &DexInvocation) -> Option<()> {
        if !matches!(invocation.arguments.len(), 2 | 3) {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        let content = view_reference(ANDROID_CONTENT_VIEW_ID);
        let content_key = map_identity_key(&content);
        let view = invocation.arguments[1].clone();
        let view_key = map_identity_key(&view);

        if let Some(layout_params) = invocation.arguments.get(2) {
            if dex_value_is_object_like(layout_params) {
                self.write_stored_instance_field(
                    &view,
                    &view_layout_params_field(),
                    layout_params.clone(),
                );
            }
        }

        // cite: frameworks-base Activity.java#setContentView
        // cite: frameworks-base PhoneWindow.java#setContentView
        // cite: frameworks-base ViewGroup.java#removeAllViews, addView
        let (removed_children, previous_parent) = {
            let root_start = self
                .framework()
                .app
                .borrow()
                .activity_stack
                .last()
                .map(|activity| activity.runtime_view_root_start)
                .unwrap_or(0);
            let mut view_state = self.framework().view.borrow_mut();
            let removed_children = view_state
                .view_group_children
                .remove(&content_key)
                .unwrap_or_default();
            for child in &removed_children {
                view_state.view_parents.remove(&map_identity_key(&child));
            }
            let previous_parent = view_state.view_parents.get(&view_key).cloned();
            if let Some(previous_parent) = &previous_parent {
                let previous_parent_key = map_identity_key(previous_parent);
                if let Some(previous_siblings) =
                    view_state.view_group_children.get_mut(&previous_parent_key)
                {
                    previous_siblings.retain(|child| map_identity_key(child) != view_key);
                }
            }
            view_state
                .view_parents
                .insert(view_key.clone(), content.clone());
            view_state
                .view_group_children
                .entry(content_key.clone())
                .or_default()
                .push(view.clone());

            view_state.runtime_view_roots.truncate(root_start);

            if layout_id_from_view_value(&view).is_none() {
                if let Some(class_descriptor) = value_class_descriptor(&view) {
                    view_state.runtime_view_roots.push(DexRuntimeViewRoot {
                        view_key,
                        class_descriptor: class_descriptor.to_owned(),
                    });
                }
            }
            drop(view_state);
            self.framework()
                .view
                .borrow_mut()
                .request_layout_traversal();
            (removed_children, previous_parent)
        };

        for child in &removed_children {
            self.discard_view_render_node_subtree(child);
        }
        self.mark_view_render_node_dirty(&content);
        if let Some(previous_parent) = previous_parent {
            self.mark_view_render_node_dirty(&previous_parent);
        }

        Some(())
    }

    pub(crate) fn appcompat_delegate_find_view_by_id(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(view_id) = invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .view
            .borrow_mut()
            .view_lookup_ids
            .push(view_id);
        if let Some(value) = self.find_registered_view_by_id(&invocation.arguments[0], view_id) {
            return Some(value);
        }

        // cite: androidx AppCompatDelegateImpl.java#findViewById
        // cite: frameworks-base View.java#findViewById, findViewTraversal
        Some(DexValue::Null)
    }

    // cite: frameworks-base LayoutInflater.java#inflate
    fn layout_inflater_inflate_value_with_initialization(
        &self,
        invocation: &DexInvocation,
        expected_argument_count: usize,
        initialization_depth: Option<usize>,
    ) -> Result<DexValue> {
        if invocation.arguments.len() != expected_argument_count {
            return Err(FenestraError::new(format!(
                "LayoutInflater.inflate expected {expected_argument_count} arguments, got {}",
                invocation.arguments.len()
            )));
        }
        let DexValue::Int(layout_id) = invocation.arguments[1] else {
            return Err(FenestraError::new(format!(
                "LayoutInflater.inflate requires an integer layout ID\nargument: {}",
                invocation.arguments[1]
            )));
        };

        self.framework()
            .app
            .borrow_mut()
            .inflated_layouts
            .push(layout_id);

        let attach_parent = match expected_argument_count {
            3 => invocation
                .arguments
                .get(2)
                .filter(|parent| dex_value_is_object_like(parent)),
            4 => match invocation.arguments.get(3) {
                Some(DexValue::Int(attach_to_root)) if *attach_to_root != 0 => invocation
                    .arguments
                    .get(2)
                    .filter(|parent| dex_value_is_object_like(parent)),
                _ => None,
            },
            _ => None,
        };

        if let Some(parent) = attach_parent {
            if self.view_id_from_value(parent) == Some(ANDROID_CONTENT_VIEW_ID) {
                let root = self.claim_window_layout(layout_id);
                let root_key = map_identity_key(&root);
                self.register_layout_file_views(
                    layout_id,
                    Some(&root),
                    &root_key,
                    Some(parent),
                    None,
                    0,
                    initialization_depth,
                    self.layout_instance_of(&root),
                )?;
                let mut runtime = self.framework().app.borrow_mut();
                if runtime.content_layouts.last() != Some(&layout_id) {
                    runtime.content_layouts.push(layout_id);
                }
                return Ok(parent.clone());
            }

            let instance_id = self.claim_inflated_layout(layout_id);
            let parent_key = map_identity_key(parent);
            let siblings = self.view_group_child_snapshot(parent).len();
            self.register_layout_file_views(
                layout_id,
                None,
                &parent_key,
                Some(parent),
                None,
                0,
                initialization_depth,
                instance_id,
            )?;
            if let [root] = &self.view_group_child_snapshot(parent)[siblings..] {
                self.write_stored_instance_field(
                    root,
                    &view_attached_layout_root_field(),
                    DexValue::Int(1),
                );
            }
            return Ok(parent.clone());
        }

        // cite: frameworks-base LayoutInflater.java#inflate
        let instance_id = self.claim_inflated_layout(layout_id);
        let root = self.layout_instance_reference(layout_id, instance_id);
        let root_key = map_identity_key(&root);
        self.register_layout_file_views(
            layout_id,
            Some(&root),
            &root_key,
            None,
            None,
            0,
            initialization_depth,
            instance_id,
        )?;
        // cite: frameworks-base LayoutInflater.java#inflate
        if let Some(parent) = invocation
            .arguments
            .get(2)
            .filter(|parent| dex_value_is_object_like(parent))
        {
            let element = self.layout_xml_events(layout_id)?.and_then(|events| {
                events.into_iter().find_map(|event| match event {
                    XmlEvent::Start(element) => Some(element),
                    XmlEvent::End(_) => None,
                })
            });
            if let Some(element) = element {
                self.generate_inflated_layout_params(parent, &root, &element)?;
            }
        }
        if expected_argument_count == 4
            && invocation
                .arguments
                .get(2)
                .is_some_and(dex_value_is_object_like)
            && self
                .read_stored_instance_field(&root, &view_layout_params_field())
                .is_none()
        {
            let params =
                self.allocate_object("Landroid/view/ViewGroup$MarginLayoutParams;".to_owned());
            let _ = self.write_stored_instance_field(
                &params,
                &DexFieldId {
                    class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
                    type_descriptor: "I".to_owned(),
                    name: "width".to_owned(),
                },
                DexValue::Int(-1),
            );
            let _ = self.write_stored_instance_field(
                &params,
                &DexFieldId {
                    class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
                    type_descriptor: "I".to_owned(),
                    name: "height".to_owned(),
                },
                DexValue::Int(-2),
            );
            let _ = self.write_stored_instance_field(&root, &view_layout_params_field(), params);
        }
        Ok(root)
    }

    pub(crate) fn layout_inflater_inflate_and_finish(
        &self,
        invocation: &DexInvocation,
        expected_argument_count: usize,
        depth: usize,
    ) -> Result<DexValue> {
        self.layout_inflater_inflate_value_with_initialization(
            invocation,
            expected_argument_count,
            Some(depth),
        )
    }

    pub(crate) fn row_view_layout_id(&self, view: &DexValue) -> Option<i32> {
        layout_id_from_view_value(view)
    }

    pub(crate) fn layout_reference_for_id(&self, layout_id: i32) -> DexValue {
        let instance_id = self.active_layout_instances().get(&layout_id).copied();
        self.layout_instance_reference(layout_id, instance_id)
    }

    // cite: frameworks-base LayoutInflater.java#inflate
    fn layout_instance_reference(&self, layout_id: i32, instance_id: Option<u64>) -> DexValue {
        let descriptor = self.layout_root_class_descriptor(layout_id).ok().flatten();
        match (descriptor, instance_id) {
            (None, None) => layout_reference(layout_id),
            (Some(descriptor), None) => DexValue::Reference(std::rc::Rc::from(format!(
                "{descriptor}:layout/{layout_id}"
            ))),
            (descriptor, Some(instance_id)) => {
                let descriptor = descriptor.unwrap_or_else(|| "Landroid/view/View;".to_owned());
                DexValue::Reference(std::rc::Rc::from(format!(
                    "{descriptor}:layout/{layout_id}/inst/{instance_id}"
                )))
            }
        }
    }

    fn layout_instance_of(&self, root: &DexValue) -> Option<u64> {
        match root {
            DexValue::Reference(reference) => layout_instance_from_reference_str(reference),
            _ => None,
        }
    }

    fn active_activity_key(&self) -> Option<String> {
        let app = self.framework().app.borrow();
        app.activity_stack
            .last()
            .map(|activity| map_identity_key(&activity.receiver))
    }

    pub(crate) fn active_layout_instances(&self) -> HashMap<i32, u64> {
        let Some(active) = self.active_activity_key() else {
            return HashMap::new();
        };
        let view = self.framework().view.borrow();
        let mut instances: HashMap<i32, u64> = view
            .activity_layout_instances
            .iter()
            .filter(|((activity, _), _)| *activity == active)
            .map(|((_, layout_id), instance_id)| (*layout_id, *instance_id))
            .collect();
        for (layout_id, included) in &view.included_layouts {
            let shown = included.iter().rev().find(|known| {
                known.activity.as_ref() == Some(&active)
                    && self.tree_is_window_content(&known.tree_root)
            });
            match shown {
                Some(IncludedLayout {
                    instance_id: Some(instance_id),
                    ..
                }) => {
                    instances.insert(*layout_id, *instance_id);
                }
                Some(_) => {
                    instances.remove(layout_id);
                }
                None => {}
            }
        }
        instances
    }

    // cite: frameworks-base PhoneWindow.java#setContentView
    pub(crate) fn claim_window_layout(&self, layout_id: i32) -> DexValue {
        let active = self.active_activity_key();
        let claimed_here = {
            let view = self.framework().view.borrow();
            let instances = &view.activity_layout_instances;
            view.inflated_layout_roots.get(&layout_id) == Some(&active)
                || active.is_some_and(|active| instances.contains_key(&(active, layout_id)))
        };
        if !claimed_here {
            self.claim_inflated_layout(layout_id);
        }
        self.layout_reference_for_id(layout_id)
    }

    // cite: frameworks-base LayoutInflater.java#inflate
    fn claim_inflated_layout(&self, layout_id: i32) -> Option<u64> {
        let active = self.active_activity_key();
        let mut view = self.framework().view.borrow_mut();
        let Some(owner) = view.inflated_layout_roots.get(&layout_id).cloned() else {
            view.inflated_layout_roots.insert(layout_id, active);
            return None;
        };
        let instance_id = view.allocate_layout_instance_id();
        if let Some(active) = active.filter(|active| owner.as_ref() != Some(active)) {
            view.activity_layout_instances
                .entry((active, layout_id))
                .or_insert(instance_id);
        }
        Some(instance_id)
    }

    // cite: frameworks-base LayoutInflater.java#parseInclude
    pub(crate) fn claim_included_layout(
        &self,
        layout_id: i32,
        tree_root: &str,
        instance_id: Option<u64>,
    ) -> Option<u64> {
        let active = self.active_activity_key();
        if let Some(instance_id) = instance_id {
            let instances = self.active_layout_instances();
            if let (Some(active), true) = (
                active,
                instances.values().any(|claimed| *claimed == instance_id),
            ) {
                let mut view = self.framework().view.borrow_mut();
                view.activity_layout_instances
                    .entry((active, layout_id))
                    .or_insert(instance_id);
            }
            return Some(instance_id);
        }
        let mut view = self.framework().view.borrow_mut();
        let included = view.included_layouts.entry(layout_id).or_default();
        if let Some(known) = included.iter().find(|known| known.tree_root == tree_root) {
            return known.instance_id;
        }
        let instance_id = (!included.is_empty()).then(|| view.allocate_layout_instance_id());
        view.included_layouts
            .entry(layout_id)
            .or_default()
            .push(IncludedLayout {
                activity: active,
                tree_root: tree_root.to_owned(),
                instance_id,
            });
        instance_id
    }

    // cite: frameworks-base ViewGroup.java#findViewTraversal
    fn tree_is_window_content(&self, tree_root: &str) -> bool {
        let view = self.framework().view.borrow();
        let mut visited = HashSet::new();
        let mut key = tree_root.to_owned();
        while visited.insert(key.clone()) {
            let Some(parent) = view.view_parents.get(&key) else {
                return false;
            };
            match self.view_id_from_value(parent) {
                Some(ANDROID_CONTENT_VIEW_ID) => return true,
                Some(id) if view.adapter_rows.contains_key(&id) => return false,
                _ => key = map_identity_key(parent),
            }
        }
        false
    }

    pub(crate) fn release_activity_layouts(&self, activity: &DexValue) {
        let released = map_identity_key(activity);
        let mut view = self.framework().view.borrow_mut();
        view.inflated_layout_roots
            .retain(|_, owner| owner.as_ref() != Some(&released));
        view.activity_layout_instances
            .retain(|(activity, _), _| *activity != released);
        for included in view.included_layouts.values_mut() {
            included.retain(|known| known.activity.as_ref() != Some(&released));
        }
    }

    pub(crate) fn layout_root_class_descriptor(&self, layout_id: i32) -> Result<Option<String>> {
        if let Some(descriptor) = self
            .framework()
            .view
            .borrow()
            .layout_root_descriptors
            .get(&layout_id)
        {
            return Ok(descriptor.clone());
        }

        let descriptor = match self.layout_xml_events(layout_id)? {
            Some(events) => events.into_iter().find_map(|event| match event {
                XmlEvent::Start(element) => layout_start_element_class_descriptor(&element),
                XmlEvent::End(_) => None,
            }),
            None => None,
        };
        self.framework()
            .view
            .borrow_mut()
            .layout_root_descriptors
            .insert(layout_id, descriptor.clone());

        Ok(descriptor)
    }

    // cite: frameworks-base ResourcesImpl.java#loadXmlResourceParser
    pub(crate) fn layout_xml_events(&self, layout_id: i32) -> Result<Option<Vec<XmlEvent>>> {
        if layout_id <= 0 {
            return Ok(None);
        }

        let Some(apk) = self.cached_apk() else {
            return Ok(None);
        };

        let resource_id = layout_id as u32;
        let Some(resource) = self.resolve_resource_file(resource_id)? else {
            return Ok(None);
        };
        let events = apk.read_xml_events(&resource.path)?.to_vec();
        Ok(Some(events))
    }

    // cite: frameworks-base LayoutInflater.java#rInflate, rInflateChildren
    pub(crate) fn register_inflated_layout_tree(
        &self,
        layout_id: i32,
        root: &DexValue,
    ) -> Result<()> {
        let root_key = map_identity_key(root);
        let instance_id = self.layout_instance_of(root);
        self.register_layout_file_views(
            layout_id,
            Some(root),
            &root_key,
            None,
            None,
            0,
            None,
            instance_id,
        )
    }

    pub(crate) fn register_initialized_layout_tree(
        &self,
        layout_id: i32,
        root: &DexValue,
        initialization_depth: usize,
    ) -> Result<()> {
        let root_key = map_identity_key(root);
        self.register_layout_file_views(
            layout_id,
            Some(root),
            &root_key,
            None,
            None,
            0,
            Some(initialization_depth),
            self.layout_instance_of(root),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn register_layout_file_views(
        &self,
        layout_id: i32,
        file_root: Option<&DexValue>,
        flat_root_key: &str,
        attach_parent: Option<&DexValue>,
        root_id_override: Option<i32>,
        depth: usize,
        initialization_depth: Option<usize>,
        instance_id: Option<u64>,
    ) -> Result<()> {
        if depth > 16 {
            return Err(FenestraError::new(format!(
                "layout include depth exceeded for layout 0x{layout_id:08x}"
            )));
        }
        let Some(events) = self.layout_xml_events(layout_id)? else {
            return Ok(());
        };

        self.register_layout_events_for_instance(
            layout_id,
            events,
            file_root,
            flat_root_key,
            attach_parent,
            root_id_override,
            depth,
            initialization_depth,
            instance_id,
        )
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn register_layout_events(
        &self,
        layout_id: i32,
        events: Vec<XmlEvent>,
        file_root: Option<&DexValue>,
        flat_root_key: &str,
        attach_parent: Option<&DexValue>,
        root_id_override: Option<i32>,
        depth: usize,
        initialization_depth: Option<usize>,
    ) -> Result<()> {
        self.register_layout_events_for_instance(
            layout_id,
            events,
            file_root,
            flat_root_key,
            attach_parent,
            root_id_override,
            depth,
            initialization_depth,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn register_layout_events_for_instance(
        &self,
        layout_id: i32,
        events: Vec<XmlEvent>,
        file_root: Option<&DexValue>,
        flat_root_key: &str,
        attach_parent: Option<&DexValue>,
        root_id_override: Option<i32>,
        depth: usize,
        initialization_depth: Option<usize>,
        instance_id: Option<u64>,
    ) -> Result<()> {
        let attrs = self.fresh_xml_resource_parser_reference(layout_id);
        let attrs_key = map_identity_key(&attrs);
        // cite: frameworks-base LayoutInflater.java#inflate, createViewFromTag, rInflate
        self.framework().resources.borrow_mut().xml_parsers.insert(
            attrs_key.clone(),
            XmlParserState {
                resource_id: layout_id,
                events: events.clone(),
                position: XmlParserPosition::StartDocument,
                closed: false,
            },
        );
        let result = self.register_layout_events_with_attribute_set(
            layout_id,
            events,
            file_root,
            flat_root_key,
            attach_parent,
            root_id_override,
            depth,
            initialization_depth,
            instance_id,
            &attrs,
        );
        self.framework()
            .resources
            .borrow_mut()
            .xml_parsers
            .remove(&attrs_key);

        result
    }

    #[allow(clippy::too_many_arguments)]
    fn register_layout_events_with_attribute_set(
        &self,
        layout_id: i32,
        events: Vec<XmlEvent>,
        file_root: Option<&DexValue>,
        flat_root_key: &str,
        attach_parent: Option<&DexValue>,
        root_id_override: Option<i32>,
        depth: usize,
        initialization_depth: Option<usize>,
        instance_id: Option<u64>,
        attrs: &DexValue,
    ) -> Result<()> {
        let mut stack: Vec<(DexValue, bool)> = Vec::new();
        let mut ordinal = 0usize;
        let mut seen_first = false;
        let attrs_key = map_identity_key(attrs);

        for (event_index, event) in events.into_iter().enumerate() {
            let positioned = self
                .framework()
                .resources
                .borrow_mut()
                .xml_parsers
                .get_mut(&attrs_key)
                .map(|parser| parser.position = XmlParserPosition::Event(event_index))
                .is_some();
            if !positioned {
                return Err(FenestraError::new(format!(
                    "inflated layout lost its active XML parser\nlayout: 0x{layout_id:08x}"
                )));
            }

            match event {
                XmlEvent::Start(element) => {
                    let is_first = !seen_first;
                    seen_first = true;

                    if element.name == "include" && !is_first {
                        // cite: frameworks-base LayoutInflater.java#parseInclude
                        let parent = stack.last().map(|(view, _)| view.clone());
                        if let Some(included_layout_id) = xml_element_layout_reference(&element) {
                            let included_instance = self.claim_included_layout(
                                included_layout_id,
                                flat_root_key,
                                instance_id,
                            );
                            self.register_layout_file_views(
                                included_layout_id,
                                None,
                                flat_root_key,
                                parent.as_ref(),
                                xml_element_view_id(&element),
                                depth + 1,
                                initialization_depth,
                                included_instance,
                            )?;
                        }
                        stack.push((parent.unwrap_or(DexValue::Null), false));
                        ordinal += 1;
                        continue;
                    }

                    if element.name == "merge" && is_first {
                        // cite: frameworks-base LayoutInflater.java#parseInclude, rInflate
                        let merge_owner = attach_parent
                            .cloned()
                            .or_else(|| file_root.cloned())
                            .unwrap_or(DexValue::Null);
                        stack.push((merge_owner, false));
                        ordinal += 1;
                        continue;
                    }

                    // cite: frameworks-base LayoutInflater.java#parseInclude
                    let view_id = if is_first {
                        root_id_override.or_else(|| xml_element_view_id(&element))
                    } else {
                        xml_element_view_id(&element)
                    };
                    let descriptor = layout_start_element_class_descriptor(&element)
                        .unwrap_or_else(|| "Landroid/view/View;".to_owned());
                    let view = if let (true, Some(file_root)) = (is_first, file_root) {
                        file_root.clone()
                    } else if let Some(view_id) = view_id {
                        layout_child_reference_for_instance(
                            layout_id,
                            instance_id,
                            view_id,
                            &descriptor,
                        )
                    } else {
                        layout_node_reference_for_instance(
                            layout_id,
                            instance_id,
                            ordinal,
                            &descriptor,
                        )
                    };
                    ordinal += 1;

                    if initialization_depth.is_some() && instance_id.is_none() {
                        // cite: frameworks-base LayoutInflater.java#inflate, createViewFromTag
                        self.clear_view_group_children(&view);
                        self.clear_stored_reference_fields(&view);
                        self.framework()
                            .view
                            .borrow_mut()
                            .view_click_listeners
                            .remove(&map_identity_key(&view));
                    }

                    if let Some(view_id) = view_id {
                        self.write_stored_instance_field(
                            &view,
                            &view_id_field(),
                            DexValue::Int(view_id),
                        );
                        self.framework()
                            .view
                            .borrow_mut()
                            .inflated_view_children
                            .insert((flat_root_key.to_owned(), view_id), view.clone());
                        // cite: frameworks-base View.java#View_onClick, DeclaredOnClickListener
                        if let Some(method_name) = element.attributes.iter().find_map(|attribute| {
                            if attribute.name != "onClick" {
                                return None;
                            }
                            match &attribute.value {
                                crate::binary_xml::XmlValue::String(name) if !name.is_empty() => {
                                    Some(name.as_str())
                                }
                                _ => None,
                            }
                        }) {
                            self.write_declared_on_click_handler(view_id, method_name)?;
                        }
                    }
                    // cite: frameworks-base View.java#View_tag
                    if let Some(tag) = self.xml_tag_attribute(&element)? {
                        self.framework()
                            .view
                            .borrow_mut()
                            .view_tags
                            .insert((map_identity_key(&view), DEFAULT_VIEW_TAG_ID), tag);
                    }
                    // cite: frameworks-base attrs.xml#saveEnabled
                    if let Some(save_enabled) = self.xml_boolean_attribute(&element, "saveEnabled")
                    {
                        self.write_stored_instance_field(
                            &view,
                            &view_save_enabled_field(),
                            DexValue::Int(i32::from(save_enabled)),
                        );
                    }
                    // cite: frameworks-base TextView.java#TextView
                    // cite: frameworks-base attrs.xml#TextView
                    if self.descriptor_matches_type(&descriptor, "Landroid/widget/TextView;") {
                        if let Some(enabled) = self.xml_boolean_attribute(&element, "enabled") {
                            self.write_stored_instance_field(
                                &view,
                                &view_enabled_field(),
                                DexValue::Int(i32::from(enabled)),
                            );
                        }
                        if let Some(freezes) = self.xml_boolean_attribute(&element, "freezesText") {
                            self.write_stored_instance_field(
                                &view,
                                &text_view_freezes_text_field(),
                                DexValue::Int(i32::from(freezes)),
                            );
                        }
                        if let Some(colors) =
                            self.xml_text_view_text_colors(&element, &descriptor)?
                        {
                            self.write_stored_instance_field(
                                &view,
                                &crate::framework::android::widget::text_view::text_view_text_color_list_field(),
                                colors,
                            );
                        }
                    }
                    if let Some(initialization_depth) = initialization_depth {
                        // cite: frameworks-base LayoutInflater.java#createViewFromTag, createView, mConstructorSignature
                        self.initialize_inflated_layout_root(&view, attrs, initialization_depth)?;
                        self.register_custom_inflated_canvas_view(&view, &descriptor)?;
                    }
                    let parent = stack
                        .last()
                        .map(|(view, _)| view.clone())
                        .or_else(|| attach_parent.cloned())
                        .filter(|parent| !matches!(parent, DexValue::Null));
                    if let Some(parent) = parent {
                        if map_identity_key(&parent) != map_identity_key(&view) {
                            self.append_view_child(&parent, &view);
                            if let Some(initialization_depth) = initialization_depth {
                                self.let_app_generate_layout_params(
                                    &parent,
                                    &view,
                                    attrs,
                                    initialization_depth,
                                )?;
                            }
                            self.generate_inflated_layout_params(&parent, &view, &element)?;
                        }
                    }
                    stack.push((view, true));
                }
                XmlEvent::End(_) => {
                    let Some((view, finish_inflate)) = stack.pop() else {
                        continue;
                    };
                    if let (true, Some(initialization_depth)) =
                        (finish_inflate, initialization_depth)
                    {
                        // cite: frameworks-base LayoutInflater.java#rInflate, rInflateChildren
                        self.finish_inflated_layout_root(&view, initialization_depth)?;
                    }
                }
            }
        }

        Ok(())
    }

    // cite: frameworks-base TypedArray.java#getText
    fn xml_tag_attribute(
        &self,
        element: &crate::binary_xml::XmlStartElement,
    ) -> Result<Option<DexValue>> {
        use crate::binary_xml::XmlValue;
        use crate::resource_table::ResourcePrimitive;
        let Some(attribute) = element.attributes.iter().find(|item| {
            item.name == "tag"
                && item.namespace.as_deref() == Some("http://schemas.android.com/apk/res/android")
        }) else {
            return Ok(None);
        };
        let primitive = match &attribute.value {
            XmlValue::String(text) => Some(ResourcePrimitive::String(text.clone())),
            XmlValue::Reference(id) if *id != 0 => {
                self.resolve_resource_primitive_references(*id, None)?
            }
            XmlValue::AttributeReference(attr_id) if *attr_id != 0 => self
                .active_activity_receiver()
                .and_then(|activity| self.resolve_theme_attribute(&activity, *attr_id)),
            _ => None,
        };
        Ok(match primitive {
            Some(ResourcePrimitive::String(text)) => Some(DexValue::String(text.into())),
            _ => None,
        })
    }

    // cite: frameworks-base TypedArray.java#getBoolean
    fn xml_boolean_attribute(
        &self,
        element: &crate::binary_xml::XmlStartElement,
        name: &str,
    ) -> Option<bool> {
        use crate::binary_xml::XmlValue;
        use crate::resource_table::ResourcePrimitive;
        let attribute = element.attributes.iter().find(|item| item.name == name)?;
        let primitive = match attribute.value {
            XmlValue::Boolean(value) => return Some(value),
            XmlValue::Integer(value) => return Some(value != 0),
            XmlValue::Reference(id) if id != 0 => self
                .resolve_resource_primitive_references(id, None)
                .ok()??,
            XmlValue::AttributeReference(attr_id) if attr_id != 0 => {
                self.resolve_theme_attribute(&self.active_activity_receiver()?, attr_id)?
            }
            _ => return None,
        };
        match primitive {
            ResourcePrimitive::Boolean(value) => Some(value),
            ResourcePrimitive::Integer(value) => Some(value != 0),
            _ => None,
        }
    }

    // cite: frameworks-base LayoutInflater.java#rInflate
    // cite: frameworks-base ViewGroup.java#generateLayoutParams, setBaseAttributes
    fn generate_inflated_layout_params(
        &self,
        parent: &DexValue,
        view: &DexValue,
        element: &crate::binary_xml::XmlStartElement,
    ) -> Result<()> {
        if self
            .read_stored_instance_field(view, &view_layout_params_field())
            .is_some()
        {
            return Ok(());
        }
        let parent_class = value_class_descriptor(parent).unwrap_or_default();
        let class = [
            "Landroid/widget/FrameLayout;",
            "Landroid/widget/LinearLayout;",
            "Landroid/widget/RelativeLayout;",
        ]
        .into_iter()
        .find(|group| self.descriptor_matches_type(parent_class, group))
        .map_or_else(
            || "Landroid/view/ViewGroup$MarginLayoutParams;".to_owned(),
            |group| format!("{}$LayoutParams;", group.trim_end_matches(';')),
        );
        let params = self.allocate_object(class);
        if !self.write_xml_margin_layout_params(&params, element)? {
            return Ok(());
        }
        // cite: frameworks-base FrameLayout.java#LayoutParams, gravity
        if self.value_matches_type(&params, "Landroid/widget/FrameLayout$LayoutParams;") {
            let gravity = element
                .attributes
                .iter()
                .find(|attribute| attribute.name == "layout_gravity")
                .and_then(|attribute| match attribute.value {
                    crate::binary_xml::XmlValue::Hex(gravity) => Some(gravity as i32),
                    crate::binary_xml::XmlValue::Integer(gravity) => Some(gravity),
                    _ => None,
                });
            if let Some(gravity) = gravity {
                let _ = self.write_stored_instance_field(
                    &params,
                    &frame_layout_params_gravity_field(),
                    DexValue::Int(gravity),
                );
            }
        }
        let _ = self.write_stored_instance_field(view, &view_layout_params_field(), params);
        Ok(())
    }

    // cite: frameworks-base ViewGroup.java#MarginLayoutParams, setBaseAttributes
    fn write_xml_margin_layout_params(
        &self,
        params: &DexValue,
        element: &crate::binary_xml::XmlStartElement,
    ) -> Result<bool> {
        for (attribute_name, field_name) in [("layout_width", "width"), ("layout_height", "height")]
        {
            let Some(size) = self.xml_element_layout_size(element, attribute_name)? else {
                return Ok(false);
            };
            let _ = self.write_stored_instance_field(
                params,
                &view_group_layout_params_int_field(field_name),
                DexValue::Int(size),
            );
        }
        let all_sides = self.xml_element_layout_size(element, "layout_margin")?;
        for (attribute_name, field_name) in [
            ("layout_marginLeft", "leftMargin"),
            ("layout_marginTop", "topMargin"),
            ("layout_marginRight", "rightMargin"),
            ("layout_marginBottom", "bottomMargin"),
            ("layout_marginStart", "leftMargin"),
            ("layout_marginEnd", "rightMargin"),
        ] {
            let margin = match all_sides {
                Some(margin) => Some(margin),
                None => self.xml_element_layout_size(element, attribute_name)?,
            };
            if let Some(margin) = margin {
                let _ = self.write_stored_instance_field(
                    params,
                    &view_group_margin_layout_params_int_field(field_name),
                    DexValue::Int(margin),
                );
            }
        }
        Ok(true)
    }

    pub(crate) fn init_margin_layout_params_from_attributes(
        &self,
        params: &DexValue,
        attrs: &DexValue,
    ) -> Result<bool> {
        let element = {
            let resources = self.framework().resources.borrow();
            let Some(parser) = resources.xml_parsers.get(&map_identity_key(attrs)) else {
                return Ok(false);
            };
            let XmlParserPosition::Event(index) = parser.position else {
                return Ok(false);
            };
            let Some(XmlEvent::Start(element)) = parser.events.get(index) else {
                return Ok(false);
            };
            element.clone()
        };
        self.write_xml_margin_layout_params(params, &element)
    }

    fn xml_element_layout_size(
        &self,
        element: &crate::binary_xml::XmlStartElement,
        name: &str,
    ) -> Result<Option<i32>> {
        use crate::binary_xml::XmlValue;
        use crate::resource_table::ResourcePrimitive;
        let Some(value) = element
            .attributes
            .iter()
            .find(|attribute| attribute.name == name)
            .map(|attribute| attribute.value.clone())
        else {
            return Ok(None);
        };
        Ok(match value {
            XmlValue::Integer(size) => Some(size),
            XmlValue::Dimension(size) => Some(android_complex_dimension_to_pixel_size(size)),
            XmlValue::Reference(id) => {
                match self.resolve_resource_primitive_references(id, None)? {
                    Some(ResourcePrimitive::Dimension(size)) => {
                        Some(android_complex_dimension_to_pixel_size(size))
                    }
                    Some(ResourcePrimitive::Integer(size)) => Some(size),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    pub(crate) fn finish_inflated_layout_root(&self, root: &DexValue, depth: usize) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(root).map(str::to_owned) else {
            return Ok(());
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "onFinishInflate".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &method)?
        else {
            return Ok(());
        };
        let result = self.execute_method(None, &resolved, Some(&[root.clone()]), depth + 1)?;

        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => Err(FenestraError::new(format!(
                "View.onFinishInflate did not complete normally\nclass: {class_descriptor}"
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "View.onFinishInflate did not complete normally\nclass: {class_descriptor}"
                )))
            }
        }
    }

    pub(crate) fn initialize_inflated_layout_root(
        &self,
        root: &DexValue,
        attrs: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(root).map(str::to_owned) else {
            return Ok(());
        };
        let context = self.active_context_value();
        let constructors =
            inflated_view_constructor_candidates(&class_descriptor, root, &context, attrs);

        for (method, arguments) in constructors {
            let Some(resolved) = self.resolve_exact_method(&method)? else {
                continue;
            };
            let result = self.execute_method(None, &resolved, Some(&arguments), depth + 1)?;

            return match result {
                DexExecutionResult::Void => Ok(()),
                DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                    "inflated view constructor threw {}\nclass: {class_descriptor}\nmethod: {}",
                    self.describe_uncaught_throw(&exception),
                    resolved.method.display_signature()
                ))),
                DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => {
                    Err(FenestraError::new(format!(
                        "inflated view constructor did not complete normally\nclass: {class_descriptor}\nmethod: {}",
                        resolved.method.display_signature()
                    )))
                }
                DexExecutionResult::Parked(execution) => {
                    self.discard_parked_execution(&execution);
                    Err(FenestraError::new(format!(
                        "inflated view constructor did not complete normally\nclass: {class_descriptor}\nmethod: {}",
                        resolved.method.display_signature()
                    )))
                }
            };
        }

        // cite: frameworks-base LayoutInflater.java#createView, mConstructorSignature
        if self.load_class(&class_descriptor).is_some() {
            return Err(FenestraError::new(format!(
                "inflated DEX view lacks required constructor\nclass: {class_descriptor}\nconstructor: (Landroid/content/Context;Landroid/util/AttributeSet;)V"
            )));
        }

        Ok(())
    }

    // cite: frameworks-base View.java#onDraw
    fn register_custom_inflated_canvas_view(
        &self,
        view: &DexValue,
        class_descriptor: &str,
    ) -> Result<()> {
        // cite: cts GLSurfaceViewCtsActivity.java#GLSurfaceView
        let is_gl_surface = class_descriptor == "Landroid/opengl/GLSurfaceView;"
            || self
                .framework()
                .gles
                .borrow()
                .gl_surface_views
                .contains_key(&map_identity_key(view));
        if !is_gl_surface {
            if self.is_laid_out_by_app(class_descriptor) {
                self.register_layout_managed_view(view, class_descriptor);
            }
            let is_recycler_view = self.descriptor_matches_type(
                class_descriptor,
                "Landroid/support/v7/widget/RecyclerView;",
            ) || self.descriptor_matches_type(
                class_descriptor,
                "Landroidx/recyclerview/widget/RecyclerView;",
            );
            if is_recycler_view {
                let on_layout = DexMethodId {
                    class_descriptor: class_descriptor.to_owned(),
                    name: "onLayout".to_owned(),
                    proto: crate::dex::DexProto {
                        shorty: "VZIIII".to_owned(),
                        return_type: "V".to_owned(),
                        parameters: vec![
                            "Z".to_owned(),
                            "I".to_owned(),
                            "I".to_owned(),
                            "I".to_owned(),
                            "I".to_owned(),
                        ],
                    },
                };
                if self
                    .resolve_exact_method_in_class_hierarchy(class_descriptor, &on_layout)?
                    .is_some()
                {
                    self.register_layout_managed_view(view, class_descriptor);
                }
                return Ok(());
            }
            if class_descriptor.starts_with("Landroid/")
                || class_descriptor.starts_with("Landroidx/")
                || class_descriptor.starts_with("Lcom/google/android/material/")
            {
                return Ok(());
            }
            let on_draw = DexMethodId {
                class_descriptor: class_descriptor.to_owned(),
                name: "onDraw".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "VL".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec!["Landroid/graphics/Canvas;".to_owned()],
                },
            };
            if self
                .resolve_exact_method_in_class_hierarchy(class_descriptor, &on_draw)?
                .is_none()
            {
                return Ok(());
            }
        }
        let view_key = map_identity_key(view);
        let mut view_state = self.framework().view.borrow_mut();
        if !view_state
            .runtime_view_roots
            .iter()
            .any(|root| root.view_key == view_key)
        {
            view_state.runtime_view_roots.push(DexRuntimeViewRoot {
                view_key,
                class_descriptor: class_descriptor.to_owned(),
            });
            view_state.request_layout_traversal();
        }
        Ok(())
    }

    fn register_layout_managed_view(&self, view: &DexValue, class_descriptor: &str) {
        let view_key = map_identity_key(view);
        let mut view_state = self.framework().view.borrow_mut();
        if !view_state
            .layout_managed_views
            .iter()
            .any(|root| root.view_key == view_key)
        {
            view_state.layout_managed_views.push(DexRuntimeViewRoot {
                view_key,
                class_descriptor: class_descriptor.to_owned(),
            });
            view_state.request_layout_traversal();
        }
    }

    pub(crate) fn view_find_view_by_id(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(view_id) = invocation.arguments[1] else {
            return None;
        };

        let receiver = &invocation.arguments[0];
        self.framework()
            .view
            .borrow_mut()
            .view_lookup_ids
            .push(view_id);
        if let Some(value) = self.registered_view_for_receiver(receiver, view_id) {
            return Some(value);
        }
        if let Some(dialog_key) = dialog_window_key(receiver) {
            let (decor, _) = self.ensure_dialog_decor_tree(dialog_key);
            if let Some(value) = self.find_view_in_subtree(&decor, view_id, 0) {
                return Some(value);
            }
            return Some(DexValue::Null);
        }
        if value_class_descriptor(receiver)
            .is_some_and(|desc| self.descriptor_matches_type(desc, "Landroid/app/Dialog;"))
        {
            if let Some(content_view) = self.dialog_stored_content_view(receiver) {
                if let Some(value) = self.registered_view_for_receiver(&content_view, view_id) {
                    return Some(value);
                }
                if let Some(value) = self.find_view_in_subtree(&content_view, view_id, 0) {
                    return Some(value);
                }
            }
            let dialog_key = map_identity_key(receiver);
            let (decor, _) = self.ensure_dialog_decor_tree(&dialog_key);
            if let Some(value) = self.find_view_in_subtree(&decor, view_id, 0) {
                return Some(value);
            }
            return Some(DexValue::Null);
        }
        if let Some(value) = self.find_view_in_subtree(receiver, view_id, 0) {
            return Some(value);
        }
        if let Some(content_view) = self.dialog_stored_content_view(receiver) {
            if let Some(value) = self.registered_view_for_receiver(&content_view, view_id) {
                return Some(value);
            }
            if let Some(value) = self.find_view_in_subtree(&content_view, view_id, 0) {
                return Some(value);
            }
        }
        let is_non_root_view = self.view_id_from_value(receiver) != Some(ANDROID_CONTENT_VIEW_ID)
            && receiver != &decor_view_reference()
            && value_class_descriptor(receiver)
                .is_some_and(|desc| self.descriptor_matches_type(desc, "Landroid/view/View;"));
        if !is_non_root_view {
            if let Some(value) = self.active_registered_view_by_id(view_id) {
                return Some(value);
            }
            self.ensure_window_decor_tree();
            if let Some(value) = self.find_view_in_subtree(&decor_view_reference(), view_id, 0) {
                return Some(value);
            }
        }

        // cite: frameworks-base View.java#findViewById, findViewTraversal
        Some(DexValue::Null)
    }

    // cite: frameworks-base View.java#findViewTraversal
    // cite: frameworks-base ViewGroup.java#findViewTraversal
    pub(crate) fn find_view_in_subtree(
        &self,
        view: &DexValue,
        view_id: i32,
        depth: usize,
    ) -> Option<DexValue> {
        if depth > 256 {
            return None;
        }
        if self.view_id_from_value(view) == Some(view_id) {
            return Some(view.clone());
        }
        if let Some(found) = self.registered_view_for_receiver(view, view_id) {
            return Some(found);
        }
        let children = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .get(&map_identity_key(view))
            .cloned()
            .unwrap_or_default();
        for child in children {
            if let Some(found) = self.find_view_in_subtree(&child, view_id, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    // cite: frameworks-base PhoneWindow.java#generateLayout
    pub(crate) fn ensure_dialog_decor_tree(&self, dialog_key: &str) -> (DexValue, DexValue) {
        let decor = dialog_decor_view_reference(dialog_key);
        let content = dialog_content_view_reference(dialog_key);
        let decor_key = map_identity_key(&decor);
        let already_initialized = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .get(&decor_key)
            .is_some_and(|children| !children.is_empty());
        if !already_initialized {
            self.write_stored_instance_field(
                &content,
                &view_id_field(),
                DexValue::Int(ANDROID_CONTENT_VIEW_ID),
            );
            self.append_view_child(&decor, &content);
        }
        (decor, content)
    }

    // cite: frameworks-base PhoneWindow.java#setContentView
    pub(crate) fn dialog_window_set_content_view(
        &self,
        dialog_key: &str,
        view: DexValue,
        layout_params: Option<&DexValue>,
    ) -> Option<()> {
        if !dex_value_is_object_like(&view) {
            return None;
        }
        let (_decor, content) = self.ensure_dialog_decor_tree(dialog_key);
        if let Some(lp) = layout_params {
            if dex_value_is_object_like(lp) {
                self.write_stored_instance_field(&view, &view_layout_params_field(), lp.clone());
            }
        }
        self.clear_view_group_children(&content);
        self.append_view_child(&content, &view);
        Some(())
    }

    // cite: frameworks-base PhoneWindow.java#generateLayout
    pub(crate) fn reset_window_decor_tree(&self) {
        let decor = decor_view_reference();
        let content = view_reference(ANDROID_CONTENT_VIEW_ID);
        self.clear_view_group_children(&decor);
        self.clear_view_group_children(&content);
        self.write_stored_instance_field(
            &content,
            &view_id_field(),
            DexValue::Int(ANDROID_CONTENT_VIEW_ID),
        );
        self.framework().app.borrow_mut().decor_action_bar = None;
        self.ensure_window_decor_tree();
    }

    // cite: frameworks-base PhoneWindow.java#generateLayout
    // cite: frameworks-base themes_material.xml#windowActionBarFullscreenDecorLayout
    // cite: frameworks-base screen_toolbar.xml#action_bar
    pub(crate) fn ensure_window_decor_tree(&self) {
        let decor = decor_view_reference();
        self.ensure_decor_child(&decor, &view_reference(ANDROID_CONTENT_VIEW_ID));
        if self.window_has_decor_action_bar() {
            let toolbar = decor_action_bar_reference();
            self.write_stored_instance_field(
                &toolbar,
                &view_id_field(),
                DexValue::Int(ANDROID_ACTION_BAR_VIEW_ID),
            );
            self.ensure_decor_child(&decor, &toolbar);
        }
    }

    fn ensure_decor_child(&self, decor: &DexValue, child: &DexValue) {
        let decor_key = map_identity_key(decor);
        let child_key = map_identity_key(child);
        let already_attached = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .get(&decor_key)
            .is_some_and(|children| {
                children
                    .iter()
                    .any(|existing| map_identity_key(existing) == child_key)
            });
        if already_attached {
            return;
        }
        self.append_view_child(decor, child);
    }

    fn window_has_decor_action_bar(&self) -> bool {
        if let Some(cached) = self.framework().app.borrow().decor_action_bar {
            return cached;
        }
        let Some(resources) = self.resources() else {
            return false;
        };
        let snapshot = self.view_snapshot();
        let theme = crate::theme::LayoutTheme {
            styles: snapshot
                .theme_styles
                .iter()
                .map(|style| crate::theme::LayoutThemeStyle {
                    resource_id: style.resource_id,
                    force: style.force,
                })
                .collect(),
            config: self.resource_resolution_config(),
        };
        let value = crate::theme::theme_has_decor_action_bar(resources, &theme);
        self.framework().app.borrow_mut().decor_action_bar = Some(value);
        value
    }
}
