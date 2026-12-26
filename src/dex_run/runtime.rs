use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dex::{DexFieldId, DexMethodId};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexParkedExecution, DexValue};

pub(in crate::dex_run) use super::vm_heap::*;
use crate::framework::android::view::choreographer::VsyncCallbackFrame;
use crate::framework::helpers::map_identity_key;
use crate::framework::reachability::{holds, Holds, Marks, Pass};
pub(crate) use crate::framework::state::*;

pub(crate) struct ObjectNumbers {
    generation: u32,
    next_slot: u32,
    vacant_slots: Vec<u32>,
    next_name: u64,
    names_since_collection: usize,
    checked_names: Vec<u64>,
}

impl ObjectNumbers {
    fn new() -> Self {
        let generation = crate::collection_check::first_generation();
        Self {
            generation,
            next_slot: 1,
            vacant_slots: Vec::new(),
            next_name: crate::vm_abi::FIRST_NAME_NUMBER + object_number(generation, 0),
            names_since_collection: 0,
            checked_names: Vec::new(),
        }
    }

    pub(in crate::dex_run) fn peek_object(&self) -> u64 {
        let slot = self.vacant_slots.last().copied().unwrap_or(self.next_slot);
        object_number(self.generation, slot)
    }

    pub(in crate::dex_run) fn take_object(&mut self) -> u64 {
        let number = self.peek_object();
        if self.vacant_slots.pop().is_none() {
            self.next_slot = self.next_slot.checked_add(1).expect("object table is full");
        }
        number
    }

    pub(in crate::dex_run) fn take_name(&mut self) -> u64 {
        let number = self.next_name;
        self.next_name += 1;
        self.names_since_collection += 1;
        if crate::collection_check::enabled() {
            self.checked_names.push(number);
        }
        number
    }

    fn record_unmarked_names(&mut self, marks: &Marks) {
        self.checked_names.retain(|number| {
            let marked = marks.contains(*number);
            if !marked {
                crate::collection_check::record_collected(*number, None);
            }
            marked
        });
    }

    fn reuse_slots(&mut self, vacated: Vec<u32>) {
        self.names_since_collection = 0;
        if vacated.is_empty() || crate::collection_check::enabled() {
            return;
        }
        self.vacant_slots.extend(vacated);
        self.vacant_slots
            .sort_unstable_by(|left, right| right.cmp(left));
        self.generation += 1;
    }
}

pub(crate) struct VmHeap {
    pub(in crate::dex_run) numbers: ObjectNumbers,
    pub(in crate::dex_run) collect_at_bytes: usize,
    pub(crate) instance_fields: InstanceFieldStore,
    pub(crate) reference_fields: ReferenceFieldStore,
    pub(crate) static_fields: StaticFieldStore,
    pub(crate) array_entries: ArrayStore,
    pub(crate) enum_values: HashMap<String, EnumRuntimeValue>,
    pub(crate) enum_ordinals: Vec<i32>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    jit_heap_view: *mut JitHeapView,
    pub(crate) bootstrap_field_owners: HashMap<String, BootstrapFieldOwner>,
    pub(crate) unsafe_field_offsets: HashMap<i64, DexFieldId>,
    pub(crate) annotation_elements: HashMap<(String, String), DexValue>,
}

impl VmHeap {
    pub(in crate::dex_run) fn new() -> Self {
        Self {
            numbers: ObjectNumbers::new(),
            collect_at_bytes: super::collector::next_collection_bytes(0),
            instance_fields: InstanceFieldStore::default(),
            reference_fields: ReferenceFieldStore::default(),
            static_fields: StaticFieldStore::default(),
            array_entries: ArrayStore::default(),
            enum_values: HashMap::new(),
            enum_ordinals: Vec::new(),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_heap_view: std::ptr::null_mut(),
            bootstrap_field_owners: HashMap::new(),
            unsafe_field_offsets: HashMap::new(),
            annotation_elements: HashMap::new(),
        }
    }

    pub(in crate::dex_run) fn used_bytes(&self) -> usize {
        self.instance_fields.allocated_bytes()
            + self.array_entries.allocated_bytes()
            + self.numbers.names_since_collection * OBJECT_BYTES
    }

    pub(in crate::dex_run) fn is_current(&self, number: u64) -> bool {
        number >= crate::vm_abi::FIRST_NAME_NUMBER || self.instance_fields.is_occupied(number)
    }

    pub(in crate::dex_run) fn held_by(&self, number: u64, numbers: &mut Vec<u64>) {
        if number < crate::vm_abi::FIRST_NAME_NUMBER {
            self.instance_fields.held_by(number, numbers);
            self.array_entries.held_by(number, numbers);
        }
    }

    pub(in crate::dex_run) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            numbers: _,
            collect_at_bytes: _,
            instance_fields: _,
            reference_fields,
            static_fields,
            array_entries,
            enum_values,
            enum_ordinals: _,
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
                jit_heap_view: _,
            bootstrap_field_owners,
            unsafe_field_offsets: _,
            annotation_elements,
        } = self;
        reference_fields.visit(pass);
        static_fields.visit(pass);
        array_entries.visit(pass);
        pass.owned_plain(enum_values);
        pass.owned(bootstrap_field_owners);
        pass.owned(annotation_elements);
    }

    // cite: art mark_sweep.cc#Sweep, SweepLargeObjects
    pub(in crate::dex_run) fn release_unmarked(&mut self, marks: &Marks) -> usize {
        let vacated = self.instance_fields.release_unmarked(marks);
        self.array_entries.release_slots(&vacated);
        for slot in &vacated {
            if let Some(ordinal) = self.enum_ordinals.get_mut(*slot as usize) {
                *ordinal = -1;
            }
        }
        let freed = vacated.len();
        self.numbers.record_unmarked_names(marks);
        self.numbers.reuse_slots(vacated);
        freed
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(in crate::dex_run) fn attach_jit_heap_view(&mut self, view: *mut JitHeapView) {
        self.jit_heap_view = view;
        self.sync_enum_ordinals_view();
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn sync_enum_ordinals_view(&self) {
        if !self.jit_heap_view.is_null() {
            unsafe {
                (*self.jit_heap_view).enum_ordinals_ptr = self.enum_ordinals.as_ptr();
                (*self.jit_heap_view).enum_ordinals_len = self.enum_ordinals.len();
            }
        }
    }

    // cite: libcore Enum.java#ordinal
    pub(in crate::dex_run) fn set_enum_ordinal(&mut self, object_id: u64, ordinal: i32) {
        let idx = object_slot(object_id);
        if idx >= self.enum_ordinals.len() {
            self.enum_ordinals.resize(idx + 1, -1);
        }
        self.enum_ordinals[idx] = ordinal;
        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        self.sync_enum_ordinals_view();
    }

    #[inline]
    pub(in crate::dex_run) fn enum_ordinal_by_id(&self, object_id: u64) -> Option<i32> {
        self.enum_ordinals
            .get(object_slot(object_id))
            .copied()
            .filter(|&ordinal| ordinal >= 0)
    }

    pub(super) fn field(&self, owner_key: &str, field_signature: &str) -> Option<DexValue> {
        match parse_owner(owner_key)? {
            Ok(id) => self.instance_fields.object_field(id, field_signature),
            Err(reference) => self
                .reference_fields
                .reference_field(reference, field_signature)
                .cloned(),
        }
    }

    pub(super) fn set_field(&mut self, owner_key: &str, field_signature: &str, value: DexValue) {
        match parse_owner(owner_key) {
            Some(Ok(id)) => {
                let mut ic = None;
                self.instance_fields
                    .set_object_field_cached(id, field_signature, value, &mut ic);
            }
            Some(Err(reference)) => {
                let reference = reference.to_owned();
                self.reference_fields
                    .set_reference_field(&reference, field_signature, value);
            }
            None => {}
        }
    }

    pub(in crate::dex_run) fn remove_field(
        &mut self,
        owner_key: &str,
        field_signature: &str,
    ) -> Option<DexValue> {
        match parse_owner(owner_key)? {
            Ok(id) => self
                .instance_fields
                .remove_object_field(id, field_signature),
            Err(reference) => self
                .reference_fields
                .remove_reference_field(reference, field_signature),
        }
    }

    pub(in crate::dex_run) fn clear_reference_fields(&mut self, owner_key: &str) {
        if let Some(Err(reference)) = parse_owner(owner_key) {
            self.reference_fields.clear_reference_fields(reference);
        }
    }

    pub(super) fn insert_field(
        &mut self,
        key: (String, String),
        value: DexValue,
    ) -> Option<DexValue> {
        let previous = self.field(&key.0, &key.1);
        self.set_field(&key.0, &key.1, value);
        previous
    }

    pub(super) fn fields_of(&self, owner_key: &str) -> Option<FieldsView<'_>> {
        match parse_owner(owner_key)? {
            Ok(id) => self.instance_fields.fields_of_object(id),
            Err(reference) => self.reference_fields.fields_of_reference(reference),
        }
    }

    pub(super) fn iter_owners_with_any_field<'a>(
        &'a self,
        field_signatures: &'a [&'a str],
    ) -> impl Iterator<Item = (OwnerRef<'a>, FieldsView<'a>)> + 'a {
        self.instance_fields
            .iter_objects_with_any_field(field_signatures)
            .chain(
                self.reference_fields
                    .iter_references_with_any_field(field_signatures)
                    .map(|(reference, fields)| (OwnerRef::Reference(reference), fields)),
            )
    }

    pub(super) fn iter_reference_fields(&self) -> impl Iterator<Item = (&str, FieldsView<'_>)> {
        self.reference_fields.iter_references()
    }
}

pub(crate) struct VmState {
    pub(crate) initialized_classes: HashSet<String>,
    pub(crate) initializing_classes: HashMap<String, String>,
    pub(crate) class_initialization_waiters: HashMap<String, Vec<ClassInitializationWaiter>>,
    pub(crate) current_guest_thread: DexValue,
    pub(crate) boot_wall_clock_millis: i64,
    pub(crate) main_thread_uptime_millis: i64,
    pub(crate) next_frame_time_nanos: i64,
    pub(crate) frame_time_taken_since_drive: bool,
    pub(crate) traversal_dispatched_since_drive: bool,
    pub(crate) frame_interval_nanos: i64,
    pub(crate) next_main_thread_sequence: u64,
    pub(crate) main_thread_tasks: Vec<MainThreadTask>,
    pub(crate) handler_loopers: HashMap<String, DexValue>,
    pub(crate) handler_posts: Vec<HandlerPost>,
    pub(crate) choreographer_frame_callbacks: Vec<DexValue>,
    pub(crate) choreographer_vsync_callbacks: Vec<DexValue>,
    frame_waited_behind_messages: bool,
    pub(crate) vsync_callback_frame: Option<VsyncCallbackFrame>,
    pub(crate) choreographer_delayed_frame_callbacks: Vec<ChoreographerFrameCallback>,
    pub(crate) choreographer_runnable_callbacks: Vec<ChoreographerRunnableCallback>,
    pub(crate) parked_threads: HashMap<String, DexParkedExecution>,
    pub(crate) next_parked_runtime_action_id: u64,
    pub(crate) parked_runtime_actions: HashMap<u64, ParkedRuntimeAction>,
    pub(crate) guest_stream_drains: HashMap<String, GuestStreamDrain>,
    pub(crate) thread_park_permits: HashSet<String>,
    pub(crate) parked_thread_values: HashMap<String, DexValue>,
    pub(crate) parked_thread_deadlines: HashMap<String, i64>,
    pub(crate) thread_resumes: Vec<ThreadResume>,
    pub(crate) threads_waiting_inside_a_call: Vec<DexValue>,
}

holds!(ClassInitializationWaiter { thread, execution; });
holds!(ThreadResume { thread, execution; });
holds!(HandlerPost {
    handler_key, runnable;
    delay_millis, due_time_millis, sequence, at_front,
});
holds!(ChoreographerFrameCallback { callback; due_time_millis, sequence });
holds!(ChoreographerRunnableCallback {
    action, token;
    callback_type, due_time_millis, sequence,
});
holds!(BootstrapFieldOwner { value; class_descriptor });

impl Holds for MainThreadTask {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::LaunchActivity {
                class_descriptor: _,
                launch_intent,
            } => launch_intent.held(numbers),
            Self::InvalidateOptionsMenu { activity } | Self::DestroyActivity { activity, .. } => {
                activity.held(numbers)
            }
            Self::StartThread { thread } => thread.held(numbers),
            Self::Broadcast { intent } => intent.held(numbers),
        }
    }
}

impl Holds for ParkedRuntimeAction {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::ContinueClassInitialization(_) | Self::FinishClassInitialization(_) => {}
            Self::InvokeExactVoid {
                method: _,
                arguments,
            } => arguments.held(numbers),
            Self::InvokeBuiltinVoid {
                method: _,
                invocation,
            } => invocation.arguments.as_slice().held(numbers),
            Self::KeepResult(kept) => kept.borrow().held(numbers),
            Self::ResumeGuestStreamRead {
                method: _,
                invocation,
                stream_key,
                buffer,
            } => {
                invocation.arguments.as_slice().held(numbers);
                stream_key.held(numbers);
                buffer.held(numbers);
            }
        }
    }
}

impl VmState {
    // cite: art thread.cc#VisitRoots
    // cite: frameworks-base MessageQueue.java#mMessages
    // cite: frameworks-base Choreographer.java#mCallbackQueues
    pub(in crate::dex_run) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            initialized_classes: _,
            initializing_classes,
            class_initialization_waiters,
            current_guest_thread,
            boot_wall_clock_millis: _,
            main_thread_uptime_millis: _,
            next_frame_time_nanos: _,
            frame_time_taken_since_drive: _,
            traversal_dispatched_since_drive: _,
            frame_interval_nanos: _,
            next_main_thread_sequence: _,
            main_thread_tasks,
            handler_loopers,
            handler_posts,
            choreographer_frame_callbacks,
            choreographer_vsync_callbacks,
            frame_waited_behind_messages: _,
            vsync_callback_frame: _,
            choreographer_delayed_frame_callbacks,
            choreographer_runnable_callbacks,
            parked_threads,
            next_parked_runtime_action_id: _,
            parked_runtime_actions,
            guest_stream_drains,
            thread_park_permits,
            parked_thread_values,
            parked_thread_deadlines,
            thread_resumes,
            threads_waiting_inside_a_call,
        } = self;
        pass.roots(initializing_classes);
        pass.roots(class_initialization_waiters);
        pass.roots(current_guest_thread);
        pass.roots(main_thread_tasks);
        pass.owned(handler_loopers);
        pass.roots(handler_posts);
        pass.roots(choreographer_frame_callbacks);
        pass.roots(choreographer_vsync_callbacks);
        pass.roots(choreographer_delayed_frame_callbacks);
        pass.roots(choreographer_runnable_callbacks);
        pass.roots(parked_threads);
        for action in parked_runtime_actions.values() {
            pass.roots(action);
        }
        pass.owned_plain(guest_stream_drains);
        pass.owned_keys(thread_park_permits);
        pass.roots(parked_thread_values);
        pass.owned_plain(parked_thread_deadlines);
        pass.roots(thread_resumes);
        pass.roots(threads_waiting_inside_a_call);
    }

    pub(in crate::dex_run) fn new() -> Self {
        Self {
            initialized_classes: HashSet::new(),
            initializing_classes: HashMap::new(),
            class_initialization_waiters: HashMap::new(),
            current_guest_thread: DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:main")),
            boot_wall_clock_millis: current_wall_clock_millis(),
            main_thread_uptime_millis: 0,
            next_frame_time_nanos: super::FRAME_INTERVAL_NANOS,
            frame_time_taken_since_drive: true,
            traversal_dispatched_since_drive: false,
            frame_interval_nanos: super::FRAME_INTERVAL_NANOS,
            next_main_thread_sequence: 1,
            main_thread_tasks: Vec::new(),
            handler_loopers: HashMap::new(),
            handler_posts: Vec::new(),
            choreographer_frame_callbacks: Vec::new(),
            choreographer_vsync_callbacks: Vec::new(),
            frame_waited_behind_messages: false,
            vsync_callback_frame: None,
            choreographer_delayed_frame_callbacks: Vec::new(),
            choreographer_runnable_callbacks: Vec::new(),
            parked_threads: HashMap::new(),
            next_parked_runtime_action_id: 1,
            parked_runtime_actions: HashMap::new(),
            guest_stream_drains: HashMap::new(),
            thread_park_permits: HashSet::new(),
            parked_thread_values: HashMap::new(),
            parked_thread_deadlines: HashMap::new(),
            thread_resumes: Vec::new(),
            threads_waiting_inside_a_call: Vec::new(),
        }
    }
}

pub(crate) struct DexRuntimeState {
    pub(crate) heap: RefCell<VmHeap>,
    pub(crate) vm: RefCell<VmState>,
    pub(crate) framework: FrameworkState,
}

impl DexRuntimeState {
    pub(super) fn set_field(&self, owner_key: &str, field_signature: &str, value: DexValue) {
        self.heap
            .borrow_mut()
            .set_field(owner_key, field_signature, value);
    }

    pub(in crate::dex_run) fn remove_field(
        &self,
        owner_key: &str,
        field_signature: &str,
    ) -> Option<DexValue> {
        self.heap
            .borrow_mut()
            .remove_field(owner_key, field_signature)
    }

    pub(in crate::dex_run) fn clear_reference_fields(&self, owner_key: &str) {
        self.heap.borrow_mut().clear_reference_fields(owner_key);
    }

    pub(super) fn new() -> Self {
        Self {
            heap: RefCell::new(VmHeap::new()),
            vm: RefCell::new(VmState::new()),
            framework: FrameworkState::new(),
        }
    }

    pub(super) fn take_main_thread_work_with_limit(
        &self,
        include_frame_callbacks: bool,
        max_work_items: Option<usize>,
    ) -> MainThreadWork {
        let mut vm = self.vm.borrow_mut();
        vm.resume_expired_parked_threads();
        let mut remaining = max_work_items.unwrap_or(usize::MAX);
        let mut immediate_handler_posts = Vec::new();
        let mut delayed_handler_posts = Vec::new();

        let uptime = vm.main_thread_uptime_millis;
        for post in vm.handler_posts.drain(..) {
            if post.due_time_millis <= uptime {
                immediate_handler_posts.push(post);
            } else {
                delayed_handler_posts.push(post);
            }
        }

        vm.handler_posts = delayed_handler_posts;
        immediate_handler_posts.sort_by(handler_post_dispatch_order);

        let tasks = take_limited(&mut vm.main_thread_tasks, remaining);
        remaining = remaining.saturating_sub(tasks.len());
        let handler_posts = take_limited(&mut immediate_handler_posts, remaining);
        remaining = remaining.saturating_sub(handler_posts.len());
        immediate_handler_posts.extend(std::mem::take(&mut vm.handler_posts));
        vm.handler_posts = immediate_handler_posts;
        let thread_resumes = take_limited(&mut vm.thread_resumes, remaining);
        remaining = remaining.saturating_sub(thread_resumes.len());
        // cite: frameworks-base Choreographer.java#FrameDisplayEventReceiver, onVsync, scheduleVsyncLocked
        let queue_is_empty =
            tasks.is_empty() && handler_posts.is_empty() && thread_resumes.is_empty();
        let limited = max_work_items.is_some();
        let frame_waited = limited && vm.frame_waited_behind_messages;
        let run_frame = include_frame_callbacks && (queue_is_empty || frame_waited);
        if include_frame_callbacks {
            vm.frame_waited_behind_messages = limited && !run_frame;
        }
        if run_frame && !queue_is_empty {
            remaining = usize::MAX;
        }
        let include_frame_callbacks = run_frame;
        let choreographer_callbacks = if include_frame_callbacks {
            vm.take_due_choreographer_runnable_callbacks(remaining)
        } else {
            Vec::new()
        };
        remaining = remaining.saturating_sub(choreographer_callbacks.len());
        let delayed_frame_callbacks = if include_frame_callbacks {
            vm.take_due_choreographer_frame_callbacks(remaining)
        } else {
            Vec::new()
        };
        remaining = remaining.saturating_sub(delayed_frame_callbacks.len());
        let frame_callbacks = if include_frame_callbacks {
            let mut callbacks = delayed_frame_callbacks;
            callbacks.extend(take_limited(
                &mut vm.choreographer_frame_callbacks,
                remaining,
            ));
            callbacks
        } else {
            Vec::new()
        };
        remaining = remaining.saturating_sub(frame_callbacks.len());
        let vsync_callbacks = if include_frame_callbacks {
            take_limited(&mut vm.choreographer_vsync_callbacks, remaining)
        } else {
            Vec::new()
        };

        MainThreadWork {
            tasks,
            handler_posts,
            choreographer_callbacks,
            frame_callbacks,
            vsync_callbacks,
            thread_resumes,
        }
    }

    pub(super) fn take_frame_time_nanos(&self) -> i64 {
        self.vm.borrow_mut().take_frame_time_nanos()
    }

    pub(super) fn begin_driven_frame(&self, skipped_intervals: i64) {
        self.vm.borrow_mut().begin_driven_frame(skipped_intervals);
    }

    // cite: frameworks-base SystemClock.java#uptimeMillis
    pub(super) fn finish_driven_frame(&self) {
        self.vm.borrow_mut().finish_driven_frame();
    }

    pub(super) fn has_delayed_handler_posts(&self) -> bool {
        let vm = self.vm.borrow();
        !vm.handler_posts.is_empty()
            || !vm.parked_thread_deadlines.is_empty()
            || !vm.choreographer_delayed_frame_callbacks.is_empty()
            || !vm.choreographer_runnable_callbacks.is_empty()
    }

    #[cfg(test)]
    pub(super) fn frame_interval_nanos(&self) -> i64 {
        self.vm.borrow().frame_interval_nanos
    }

    pub(super) fn frame_interval_millis_ceil(&self) -> i64 {
        self.vm.borrow().frame_interval_millis_ceil()
    }

    pub(super) fn set_frame_interval_nanos(&self, frame_interval_nanos: i64) {
        assert!(
            frame_interval_nanos > 0,
            "frame interval must be positive, got {frame_interval_nanos}"
        );
        let mut vm = self.vm.borrow_mut();
        if vm.next_frame_time_nanos == vm.frame_interval_nanos {
            vm.next_frame_time_nanos = frame_interval_nanos;
        }
        vm.frame_interval_nanos = frame_interval_nanos;
    }

    #[cfg(test)]
    pub(super) fn advance_frame_clock_by_skipped_intervals(&self, skipped_intervals: i64) {
        self.vm
            .borrow_mut()
            .advance_frame_clock_by_skipped_intervals(skipped_intervals);
    }

    pub(in crate::dex_run) fn current_wall_clock_millis(&self) -> i64 {
        let vm = self.vm.borrow();
        vm.boot_wall_clock_millis
            .saturating_add(vm.main_thread_uptime_millis)
    }

    pub(in crate::dex_run) fn current_monotonic_time_nanos(&self) -> i64 {
        let vm = self.vm.borrow();
        let uptime_nanos = vm.main_thread_uptime_millis.saturating_mul(1_000_000);
        let last_frame_time_nanos = vm
            .next_frame_time_nanos
            .saturating_sub(vm.frame_interval_nanos);

        uptime_nanos.max(last_frame_time_nanos)
    }

    pub(super) fn advance_main_thread_uptime_to_frame(&self, frame_time_nanos: i64) {
        self.vm
            .borrow_mut()
            .advance_main_thread_uptime_to_frame(frame_time_nanos);
    }

    pub(super) fn advance_main_thread_uptime_to_next_timed_event(
        &self,
        max_wait_millis: i64,
    ) -> bool {
        let mut vm = self.vm.borrow_mut();
        let next_post_due_millis = vm
            .handler_posts
            .iter()
            .map(|post| post.due_time_millis)
            .min();
        let next_park_deadline_millis = vm.parked_thread_deadlines.values().copied().min();
        let next_choreographer_frame_millis = vm
            .choreographer_delayed_frame_callbacks
            .iter()
            .map(|callback| callback.due_time_millis)
            .min();
        let next_choreographer_runnable_millis = vm
            .choreographer_runnable_callbacks
            .iter()
            .map(|callback| callback.due_time_millis)
            .min();
        let next_due_time_millis = [
            next_post_due_millis,
            next_park_deadline_millis,
            next_choreographer_frame_millis,
            next_choreographer_runnable_millis,
        ]
        .into_iter()
        .flatten()
        .min();
        let Some(next_due_time_millis) = next_due_time_millis else {
            return false;
        };

        if next_due_time_millis <= vm.main_thread_uptime_millis {
            return false;
        }

        if next_due_time_millis - vm.main_thread_uptime_millis > max_wait_millis {
            return false;
        }

        vm.main_thread_uptime_millis = next_due_time_millis;
        true
    }

    pub(super) fn main_thread_is_idle(&self) -> bool {
        !self.has_pending_main_work()
    }

    pub(super) fn register_parked_runtime_action(&self, action: ParkedRuntimeAction) -> u64 {
        let mut vm = self.vm.borrow_mut();
        let action_id = vm.next_parked_runtime_action_id;
        vm.next_parked_runtime_action_id = vm.next_parked_runtime_action_id.wrapping_add(1);
        vm.parked_runtime_actions.insert(action_id, action);
        action_id
    }

    pub(super) fn record_guest_stream_read(&self, stream_key: &str, chunk: Option<Vec<u8>>) {
        let mut vm = self.vm.borrow_mut();
        let drain = vm
            .guest_stream_drains
            .entry(stream_key.to_owned())
            .or_default();
        match chunk {
            Some(bytes) => drain.bytes.extend(bytes),
            None => drain.finished = true,
        }
    }

    pub(super) fn take_finished_guest_stream(&self, stream_key: &str) -> Option<Vec<u8>> {
        let mut vm = self.vm.borrow_mut();
        if !vm.guest_stream_drains.get(stream_key)?.finished {
            return None;
        }
        vm.guest_stream_drains
            .remove(stream_key)
            .map(|drain| drain.bytes)
    }

    pub(super) fn discard_guest_stream(&self, stream_key: &str) {
        self.vm.borrow_mut().guest_stream_drains.remove(stream_key);
    }

    pub(super) fn take_parked_runtime_action(&self, action_id: u64) -> Option<ParkedRuntimeAction> {
        self.vm
            .borrow_mut()
            .parked_runtime_actions
            .remove(&action_id)
    }

    pub(super) fn complete_class_initialization(&self, class_descriptor: &str) {
        self.vm
            .borrow_mut()
            .complete_class_initialization(class_descriptor);
    }

    pub(super) fn abort_class_initialization(&self, class_descriptor: &str) {
        self.vm
            .borrow_mut()
            .abort_class_initialization(class_descriptor);
    }

    pub(super) fn discard_parked_runtime_actions(&self, execution: &DexParkedExecution) {
        self.vm
            .borrow_mut()
            .discard_parked_runtime_actions(execution);
    }

    // cite: libcore LockSupport.java#park, unpark
    pub(super) fn store_parked_thread(
        &self,
        thread: &DexValue,
        execution: DexParkedExecution,
    ) -> Option<()> {
        let mut vm = self.vm.borrow_mut();
        if let Some(class_descriptor) = execution.waiting_class_descriptor().map(str::to_owned) {
            vm.class_initialization_waiters
                .entry(class_descriptor)
                .or_default()
                .push(ClassInitializationWaiter {
                    thread: thread.clone(),
                    execution,
                });
            return Some(());
        }
        let key = thread_storage_key(thread)?;
        if execution.consumes_park_permit() && vm.thread_park_permits.remove(&key) {
            vm.thread_resumes.push(ThreadResume {
                thread: thread.clone(),
                execution,
            });
            return Some(());
        }
        // cite: libcore LockSupport.java#parkNanos
        if let Some(nanos) = execution.park_timeout_nanos() {
            let delay_ms = if nanos > 0 {
                nanos.saturating_add(999_999) / 1_000_000
            } else {
                0
            };
            let deadline = vm.main_thread_uptime_millis.saturating_add(delay_ms);
            vm.parked_thread_deadlines.insert(key.clone(), deadline);
        }
        vm.parked_thread_values.insert(key.clone(), thread.clone());
        vm.parked_threads.insert(key, execution);
        Some(())
    }

    pub(super) fn resume_expired_parked_threads(&self) {
        self.vm.borrow_mut().resume_expired_parked_threads();
    }

    // cite: libcore LockSupport.java#unpark
    pub(super) fn unpark_thread(&self, thread: &DexValue) -> Option<bool> {
        let key = thread_storage_key(thread)?;
        let mut vm = self.vm.borrow_mut();
        let Some(execution) = vm.parked_threads.remove(&key) else {
            vm.thread_park_permits.insert(key);
            return Some(false);
        };
        vm.parked_thread_deadlines.remove(&key);
        vm.parked_thread_values.remove(&key);

        vm.thread_resumes.push(ThreadResume {
            thread: thread.clone(),
            execution,
        });
        Some(true)
    }

    pub(super) fn wake_io_waiter(&self, thread: &DexValue) -> bool {
        let Some(key) = thread_storage_key(thread) else {
            return false;
        };
        let mut vm = self.vm.borrow_mut();
        let Some(execution) = vm.parked_threads.remove(&key) else {
            return false;
        };
        vm.parked_thread_deadlines.remove(&key);
        vm.parked_thread_values.remove(&key);
        vm.thread_resumes.push(ThreadResume {
            thread: thread.clone(),
            execution,
        });
        true
    }

    pub(super) fn post_main_thread_task(&self, task: MainThreadTask) {
        self.vm.borrow_mut().main_thread_tasks.push(task);
    }

    pub(in crate::dex_run) fn post_handler_runnable(
        &self,
        handler_key: String,
        runnable: DexValue,
        delay_millis: i64,
        at_front: bool,
    ) {
        let mut vm = self.vm.borrow_mut();
        let sequence = vm.next_main_thread_sequence;
        vm.next_main_thread_sequence += 1;
        let due_time_millis = vm.main_thread_uptime_millis + delay_millis.max(0);
        let post = HandlerPost {
            handler_key,
            runnable,
            delay_millis,
            due_time_millis,
            sequence,
            at_front,
        };
        if at_front {
            vm.handler_posts.insert(0, post);
        } else {
            vm.handler_posts.push(post);
        }
    }

    pub(in crate::dex_run) fn post_choreographer_frame_callback(
        &self,
        callback: DexValue,
        delay_millis: i64,
    ) {
        let mut vm = self.vm.borrow_mut();
        if delay_millis <= 0 {
            vm.choreographer_frame_callbacks.push(callback);
            return;
        }

        let sequence = vm.next_main_thread_sequence;
        vm.next_main_thread_sequence += 1;
        let due_time_millis = vm.main_thread_uptime_millis + delay_millis;
        vm.choreographer_delayed_frame_callbacks
            .push(ChoreographerFrameCallback {
                callback,
                due_time_millis,
                sequence,
            });
    }

    pub(in crate::dex_run) fn remove_choreographer_frame_callback(&self, callback: &DexValue) {
        let callback_key = map_identity_key(callback);
        let mut vm = self.vm.borrow_mut();
        vm.choreographer_frame_callbacks
            .retain(|registered| map_identity_key(registered) != callback_key);
        vm.choreographer_delayed_frame_callbacks
            .retain(|registered| map_identity_key(&registered.callback) != callback_key);
    }

    pub(in crate::dex_run) fn post_choreographer_vsync_callback(&self, callback: DexValue) {
        self.vm
            .borrow_mut()
            .choreographer_vsync_callbacks
            .push(callback);
    }

    pub(in crate::dex_run) fn remove_choreographer_vsync_callback(&self, callback: &DexValue) {
        let callback_key = map_identity_key(callback);
        self.vm
            .borrow_mut()
            .choreographer_vsync_callbacks
            .retain(|registered| map_identity_key(registered) != callback_key);
    }

    pub(super) fn set_vsync_callback_frame(&self, frame_time_nanos: Option<i64>) {
        let mut vm = self.vm.borrow_mut();
        let frame_interval_nanos = vm.frame_interval_nanos;
        vm.vsync_callback_frame = frame_time_nanos.map(|frame_time_nanos| VsyncCallbackFrame {
            frame_time_nanos,
            frame_interval_nanos,
        });
    }

    pub(super) fn post_choreographer_runnable_callback(
        &self,
        callback_type: i32,
        action: DexValue,
        token: DexValue,
        delay_millis: i64,
    ) {
        let mut vm = self.vm.borrow_mut();
        let sequence = vm.next_main_thread_sequence;
        vm.next_main_thread_sequence += 1;
        let due_time_millis = vm.main_thread_uptime_millis + delay_millis.max(0);
        vm.choreographer_runnable_callbacks
            .push(ChoreographerRunnableCallback {
                callback_type,
                action,
                token,
                due_time_millis,
                sequence,
            });
    }

    pub(super) fn remove_choreographer_runnable_callbacks(
        &self,
        callback_type: i32,
        action: &DexValue,
        token: &DexValue,
    ) {
        let action_key = runtime_value_is_object_like(action).then(|| map_identity_key(action));
        let token_key = runtime_value_is_object_like(token).then(|| map_identity_key(token));
        self.vm
            .borrow_mut()
            .choreographer_runnable_callbacks
            .retain(|callback| {
                if callback.callback_type != callback_type {
                    return true;
                }
                let action_matches = match action_key.as_ref() {
                    Some(key) => map_identity_key(&callback.action) == *key,
                    None => true,
                };
                let token_matches = match token_key.as_ref() {
                    Some(key) => map_identity_key(&callback.token) == *key,
                    None => true,
                };
                !(action_matches && token_matches)
            });
    }

    #[cfg(test)]
    pub(super) fn request_draw_traversal(&self) {
        self.framework
            .view
            .borrow_mut()
            .traversal_request
            .draw_requested = true;
    }

    pub(super) fn has_traversal_request(&self) -> bool {
        let view = self.framework.view.borrow();
        view.traversal_request.layout_requested || view.traversal_request.draw_requested
    }

    pub(super) fn has_dispatchable_traversal_request(&self) -> bool {
        self.has_traversal_request() && !self.vm.borrow().traversal_dispatched_since_drive
    }

    pub(super) fn has_active_gl_surface_work(&self) -> bool {
        self.framework.gles.borrow().has_active_continuous_surface()
    }

    pub(super) fn awaits_video_decoder(&self) -> bool {
        self.framework
            .audio
            .borrow()
            .media_codecs
            .values()
            .any(|codec| codec.awaits_video_worker())
    }

    pub(super) fn has_video_work(&self) -> bool {
        let frames_wait = self
            .framework
            .gles
            .borrow()
            .video_layers
            .values()
            .any(|layer| layer.has_waiting_frames());
        frames_wait || self.awaits_video_decoder()
    }

    // cite: libcore LockSupport.java#park, unpark
    pub(super) fn take_thread_resumes(&self) -> Vec<ThreadResume> {
        std::mem::take(&mut self.vm.borrow_mut().thread_resumes)
    }

    // cite: libcore LockSupport.java#park, unpark
    pub(super) fn thread_is_waiting(&self, thread: &DexValue) -> bool {
        let Some(key) = thread_storage_key(thread) else {
            return false;
        };
        let vm = self.vm.borrow();
        let same_thread = |other: &DexValue| thread_storage_key(other).as_deref() == Some(&key);
        vm.parked_threads.contains_key(&key)
            || vm
                .thread_resumes
                .iter()
                .any(|resume| same_thread(&resume.thread))
            || vm
                .class_initialization_waiters
                .values()
                .flatten()
                .any(|waiter| same_thread(&waiter.thread))
    }

    // cite: libcore Thread.java#getState
    pub(super) fn thread_park_is_timed(&self, thread: &DexValue) -> Option<bool> {
        let key = thread_storage_key(thread)?;
        let vm = self.vm.borrow();
        vm.parked_threads
            .contains_key(&key)
            .then(|| vm.parked_thread_deadlines.contains_key(&key))
    }

    // cite: libcore LockSupport.java#parkNanos
    pub(super) fn advance_main_thread_uptime_to_next_park_deadline(&self) -> bool {
        let mut vm = self.vm.borrow_mut();
        let Some(deadline) = vm.parked_thread_deadlines.values().copied().min() else {
            return false;
        };
        vm.main_thread_uptime_millis = vm.main_thread_uptime_millis.max(deadline);
        true
    }

    pub(super) fn has_host_polling_thread(&self) -> bool {
        self.vm.borrow().parked_threads.values().any(|execution| {
            !execution.consumes_park_permit() && execution.park_timeout_nanos() > Some(0)
        })
    }

    pub(super) fn is_thread_parked(&self, thread: &DexValue) -> bool {
        let Some(key) = thread_storage_key(thread) else {
            return false;
        };
        self.vm.borrow().parked_threads.contains_key(&key)
    }

    // cite: frameworks-base ViewRootImpl.java#scheduleTraversals
    // cite: androidx AndroidUiDispatcher.android.kt#postFrameCallback
    pub(super) fn next_wake_delay_millis(&self) -> Option<i64> {
        let has_traversal = self.has_traversal_request();
        let (has_gl_surface, has_urgent_gl) = {
            let gles = self.framework.gles.borrow();
            (
                gles.has_active_continuous_surface(),
                gles.has_urgent_surface_work(),
            )
        };
        let vm = self.vm.borrow();
        if has_traversal
            || has_urgent_gl
            || !vm.main_thread_tasks.is_empty()
            || !vm.thread_resumes.is_empty()
            || !vm.choreographer_frame_callbacks.is_empty()
            || !vm.choreographer_vsync_callbacks.is_empty()
            || vm.has_due_choreographer_frame_work()
        {
            return Some(0);
        }

        let frame_interval = vm.frame_interval_millis_ceil();
        let now = vm.main_thread_uptime_millis;
        let mut earliest: Option<i64> =
            (has_gl_surface || self.has_video_work()).then_some(frame_interval);
        for post in &vm.handler_posts {
            let delay = post.due_time_millis.saturating_sub(now).max(0);
            earliest = Some(earliest.map_or(delay, |current| current.min(delay)));
        }
        for deadline in vm.parked_thread_deadlines.values() {
            let delay = deadline.saturating_sub(now).max(0);
            earliest = Some(earliest.map_or(delay, |current| current.min(delay)));
        }
        for callback in &vm.choreographer_delayed_frame_callbacks {
            let delay = callback.due_time_millis.saturating_sub(now).max(0);
            earliest = Some(earliest.map_or(delay, |current| current.min(delay)));
        }
        for callback in &vm.choreographer_runnable_callbacks {
            let delay = callback.due_time_millis.saturating_sub(now).max(0);
            earliest = Some(earliest.map_or(delay, |current| current.min(delay)));
        }

        match earliest {
            Some(delay) if delay <= frame_interval => Some(0),
            Some(delay) => Some(delay),
            None => None,
        }
    }

    pub(super) fn has_pending_non_frame_main_work(&self) -> bool {
        if self.has_traversal_request() {
            return true;
        }
        if self
            .framework
            .app
            .borrow()
            .fragment_managers
            .values()
            .any(|fm| !fm.pending_actions.is_empty())
        {
            return true;
        }
        let vm = self.vm.borrow();
        let horizon = vm
            .main_thread_uptime_millis
            .saturating_add(vm.frame_interval_millis_ceil());
        !vm.main_thread_tasks.is_empty()
            || !vm.thread_resumes.is_empty()
            || vm
                .handler_posts
                .iter()
                .any(|post| post.due_time_millis <= horizon)
            || vm
                .parked_thread_deadlines
                .values()
                .any(|deadline| *deadline <= horizon)
    }

    pub(super) fn has_pending_main_work(&self) -> bool {
        if self.has_pending_non_frame_main_work() {
            return true;
        }
        let vm = self.vm.borrow();
        !vm.choreographer_frame_callbacks.is_empty()
            || !vm.choreographer_vsync_callbacks.is_empty()
            || vm.has_due_choreographer_frame_work()
    }

    #[cfg(test)]
    pub(super) fn take_traversal_request(&self) -> Option<TraversalRequest> {
        if self.vm.borrow().traversal_dispatched_since_drive {
            return None;
        }

        let request = std::mem::take(&mut self.framework.view.borrow_mut().traversal_request);
        if !request.layout_requested && !request.draw_requested {
            return None;
        }

        self.vm.borrow_mut().traversal_dispatched_since_drive = true;
        Some(request)
    }
}

impl VmState {
    fn take_due_choreographer_runnable_callbacks(
        &mut self,
        max_items: usize,
    ) -> Vec<ChoreographerRunnableCallback> {
        if max_items == 0 {
            return Vec::new();
        }

        let mut due = Vec::new();
        let mut pending = Vec::new();
        for callback in self.choreographer_runnable_callbacks.drain(..) {
            if callback.due_time_millis <= self.main_thread_uptime_millis {
                due.push(callback);
            } else {
                pending.push(callback);
            }
        }
        due.sort_by(choreographer_runnable_callback_dispatch_order);
        let mut selected = take_limited(&mut due, max_items);
        due.extend(pending);
        self.choreographer_runnable_callbacks = due;
        selected.shrink_to_fit();
        selected
    }

    fn take_due_choreographer_frame_callbacks(&mut self, max_items: usize) -> Vec<DexValue> {
        if max_items == 0 {
            return Vec::new();
        }

        let mut due = Vec::new();
        let mut pending = Vec::new();
        for callback in self.choreographer_delayed_frame_callbacks.drain(..) {
            if callback.due_time_millis <= self.main_thread_uptime_millis {
                due.push(callback);
            } else {
                pending.push(callback);
            }
        }
        due.sort_by(choreographer_frame_callback_dispatch_order);
        let selected = take_limited(&mut due, max_items)
            .into_iter()
            .map(|callback| callback.callback)
            .collect();
        due.extend(pending);
        self.choreographer_delayed_frame_callbacks = due;
        selected
    }

    fn take_frame_time_nanos(&mut self) -> i64 {
        let frame_time_nanos = self.next_frame_time_nanos;
        self.next_frame_time_nanos = self
            .next_frame_time_nanos
            .saturating_add(self.frame_interval_nanos);
        self.frame_time_taken_since_drive = true;
        frame_time_nanos
    }

    fn begin_driven_frame(&mut self, skipped_intervals: i64) {
        self.advance_frame_clock_by_skipped_intervals(skipped_intervals);
        self.frame_time_taken_since_drive = false;
        self.traversal_dispatched_since_drive = false;
    }

    // cite: frameworks-base SystemClock.java#uptimeMillis
    fn finish_driven_frame(&mut self) {
        if self.frame_time_taken_since_drive {
            return;
        }
        let frame_time_nanos = self.take_frame_time_nanos();
        self.advance_main_thread_uptime_to_frame(frame_time_nanos);
    }

    fn frame_interval_millis_ceil(&self) -> i64 {
        (self.frame_interval_nanos + 999_999) / 1_000_000
    }

    fn advance_frame_clock_by_skipped_intervals(&mut self, skipped_intervals: i64) {
        if skipped_intervals <= 0 {
            return;
        }
        let advance = skipped_intervals.saturating_mul(self.frame_interval_nanos);
        self.next_frame_time_nanos = self.next_frame_time_nanos.saturating_add(advance);
    }

    fn advance_main_thread_uptime_to_frame(&mut self, frame_time_nanos: i64) {
        let frame_time_millis = frame_time_nanos.div_euclid(1_000_000);
        if frame_time_millis > self.main_thread_uptime_millis {
            self.main_thread_uptime_millis = frame_time_millis;
        }
    }

    fn complete_class_initialization(&mut self, class_descriptor: &str) {
        self.initializing_classes.remove(class_descriptor);
        self.initialized_classes.insert(class_descriptor.to_owned());
        self.resume_class_initialization_waiters(class_descriptor);
    }

    fn abort_class_initialization(&mut self, class_descriptor: &str) {
        self.initializing_classes.remove(class_descriptor);
        self.resume_class_initialization_waiters(class_descriptor);
    }

    fn resume_class_initialization_waiters(&mut self, class_descriptor: &str) {
        let Some(waiters) = self.class_initialization_waiters.remove(class_descriptor) else {
            return;
        };
        self.thread_resumes
            .extend(waiters.into_iter().map(|waiter| ThreadResume {
                thread: waiter.thread,
                execution: waiter.execution,
            }));
    }

    fn discard_parked_runtime_actions(&mut self, execution: &DexParkedExecution) {
        for action_id in execution.runtime_action_ids() {
            let Some(action) = self.parked_runtime_actions.remove(&action_id) else {
                continue;
            };
            match action {
                ParkedRuntimeAction::ContinueClassInitialization(continuation) => {
                    self.abort_class_initialization(&continuation.class_descriptor);
                }
                ParkedRuntimeAction::FinishClassInitialization(class_descriptor) => {
                    self.abort_class_initialization(&class_descriptor);
                }
                ParkedRuntimeAction::InvokeExactVoid { .. }
                | ParkedRuntimeAction::InvokeBuiltinVoid { .. }
                | ParkedRuntimeAction::KeepResult(_) => {}
                ParkedRuntimeAction::ResumeGuestStreamRead { stream_key, .. } => {
                    self.guest_stream_drains.remove(&stream_key);
                }
            }
        }
    }

    fn resume_expired_parked_threads(&mut self) {
        let expired: Vec<String> = self
            .parked_thread_deadlines
            .iter()
            .filter(|(_, deadline)| **deadline <= self.main_thread_uptime_millis)
            .map(|(key, _)| key.clone())
            .collect();
        for key in expired {
            self.parked_thread_deadlines.remove(&key);
            let Some(execution) = self.parked_threads.remove(&key) else {
                continue;
            };
            let Some(thread) = self.parked_thread_values.remove(&key) else {
                continue;
            };
            self.thread_resumes.push(ThreadResume { thread, execution });
        }
    }

    fn has_due_choreographer_frame_work(&self) -> bool {
        self.choreographer_delayed_frame_callbacks
            .iter()
            .any(|callback| callback.due_time_millis <= self.main_thread_uptime_millis)
            || self
                .choreographer_runnable_callbacks
                .iter()
                .any(|callback| callback.due_time_millis <= self.main_thread_uptime_millis)
    }
}

fn take_limited<T>(items: &mut Vec<T>, max_items: usize) -> Vec<T> {
    if max_items == 0 {
        return Vec::new();
    }
    if items.len() <= max_items {
        return std::mem::take(items);
    }

    let remaining = items.split_off(max_items);
    std::mem::replace(items, remaining)
}

pub(crate) fn current_wall_clock_millis() -> i64 {
    let Ok(duration) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };

    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MainThreadTask {
    LaunchActivity {
        class_descriptor: String,
        launch_intent: Option<DexValue>,
    },
    DestroyActivity {
        activity: DexValue,
        reached: FragmentState,
    },
    InvalidateOptionsMenu {
        activity: DexValue,
    },
    StartThread {
        thread: DexValue,
    },
    Broadcast {
        intent: DexValue,
    },
}

// cite: frameworks-base Handler.java#sendMessageAtTime, sendMessageAtFrontOfQueue
pub(super) fn handler_post_dispatch_order(
    left: &HandlerPost,
    right: &HandlerPost,
) -> std::cmp::Ordering {
    match (left.at_front, right.at_front) {
        (true, true) => right.sequence.cmp(&left.sequence),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (false, false) => {
            (left.due_time_millis, left.sequence).cmp(&(right.due_time_millis, right.sequence))
        }
    }
}

fn choreographer_frame_callback_dispatch_order(
    left: &ChoreographerFrameCallback,
    right: &ChoreographerFrameCallback,
) -> std::cmp::Ordering {
    left.due_time_millis
        .cmp(&right.due_time_millis)
        .then_with(|| left.sequence.cmp(&right.sequence))
}

fn choreographer_runnable_callback_dispatch_order(
    left: &ChoreographerRunnableCallback,
    right: &ChoreographerRunnableCallback,
) -> std::cmp::Ordering {
    left.callback_type
        .cmp(&right.callback_type)
        .then_with(|| left.due_time_millis.cmp(&right.due_time_millis))
        .then_with(|| left.sequence.cmp(&right.sequence))
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HandlerPost {
    pub(super) handler_key: String,
    pub(super) runnable: DexValue,
    pub(super) delay_millis: i64,
    pub(super) due_time_millis: i64,
    pub(super) sequence: u64,
    pub(super) at_front: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChoreographerFrameCallback {
    pub(super) callback: DexValue,
    pub(super) due_time_millis: i64,
    pub(super) sequence: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChoreographerRunnableCallback {
    pub(super) callback_type: i32,
    pub(super) action: DexValue,
    pub(super) token: DexValue,
    pub(super) due_time_millis: i64,
    pub(super) sequence: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MainThreadWork {
    pub(super) tasks: Vec<MainThreadTask>,
    pub(super) handler_posts: Vec<HandlerPost>,
    pub(super) choreographer_callbacks: Vec<ChoreographerRunnableCallback>,
    pub(super) frame_callbacks: Vec<DexValue>,
    pub(super) vsync_callbacks: Vec<DexValue>,
    pub(super) thread_resumes: Vec<ThreadResume>,
}

fn runtime_value_is_object_like(value: &DexValue) -> bool {
    matches!(value, DexValue::Object(_) | DexValue::Reference(_))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassInitializationContinuation {
    pub(super) class_descriptor: String,
    pub(super) default_interfaces: Vec<String>,
    pub(super) next_interface_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParkedRuntimeAction {
    ContinueClassInitialization(ClassInitializationContinuation),
    FinishClassInitialization(String),
    InvokeExactVoid {
        method: DexMethodId,
        arguments: Vec<DexValue>,
    },
    InvokeBuiltinVoid {
        method: DexMethodId,
        invocation: DexInvocation,
    },
    KeepResult(Rc<RefCell<Option<DexExecutionResult>>>),
    ResumeGuestStreamRead {
        method: DexMethodId,
        invocation: DexInvocation,
        stream_key: String,
        buffer: DexValue,
    },
}

#[derive(Debug, Default)]
pub(crate) struct GuestStreamDrain {
    bytes: Vec<u8>,
    finished: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ThreadResume {
    pub(super) thread: DexValue,
    pub(super) execution: DexParkedExecution,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClassInitializationWaiter {
    pub(super) thread: DexValue,
    pub(super) execution: DexParkedExecution,
}

fn thread_storage_key(thread: &DexValue) -> Option<String> {
    match thread {
        DexValue::Object(object) => {
            Some(format!("object:{}:{}", object.id, object.class_descriptor))
        }
        DexValue::Reference(reference) => Some(format!("reference:{reference}")),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BootstrapFieldOwner {
    pub(super) value: DexValue,
    pub(super) class_descriptor: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EnumRuntimeValue {
    pub(super) class_descriptor: String,
    pub(super) name: String,
    pub(super) ordinal: i32,
}
