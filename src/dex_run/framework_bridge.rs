use crate::config::DisplaySize;
use crate::dex::{DexFieldId, DexMethodId};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::android::os::message_pool;
use crate::framework::android::view::choreographer::VsyncCallbackFrame;
use crate::framework::state::FragmentState;
use crate::framework::{FrameworkCall, FrameworkRegistry};
use std::rc::Rc;

use super::{map_identity_key, value_class_descriptor, DexProgram, HandlerPost};

impl DexProgram {
    pub(crate) fn into_shared(self) -> Rc<Self> {
        let program = Rc::new(self);
        *program.shared_self.borrow_mut() = Rc::downgrade(&program);
        program
    }

    // cite: frameworks-base Process.java#myUid, FIRST_APPLICATION_UID
    pub(crate) fn process_uid(&self) -> i32 {
        self.package_name
            .as_deref()
            .and_then(|name| {
                self.installed_packages
                    .iter()
                    .find(|artifact| artifact.package_name == name)
            })
            .and_then(|artifact| artifact.uid)
            .and_then(|uid| i32::try_from(uid).ok())
            .unwrap_or(crate::framework::constants::BOOTSTRAP_PROCESS_UID)
    }

    pub(super) fn invoke_registered_framework_method(
        &self,
        method: &DexMethodId,
        invocation: Option<&DexInvocation>,
        depth: usize,
        caller_class: Option<&str>,
    ) -> Result<Option<DexExecutionResult>> {
        if method.name == "getClass" && method.proto.descriptor_is("()Ljava/lang/Class;") {
            let Some(invocation) = invocation else {
                return Ok(None);
            };
            // cite: art common_throws.cc#ThrowNullPointerExceptionForMethodAccess
            if matches!(
                invocation.arguments.first(),
                Some(DexValue::Null | DexValue::Int(0))
            ) {
                return Ok(Some(DexExecutionResult::Throw(
                    self.allocate_object("Ljava/lang/NullPointerException;".to_owned()),
                )));
            }
            return Ok(
                crate::framework::java::lang::reflect_impl::object_get_class(invocation)
                    .map(DexExecutionResult::Value),
            );
        }

        if method.name == "clone"
            && method.proto.descriptor_is("()Ljava/lang/Object;")
            && method.class_descriptor.starts_with('[')
        {
            let Some(invocation) = invocation else {
                return Ok(None);
            };
            return Ok(self
                .fw()
                .clone_object(invocation)
                .map(DexExecutionResult::Value));
        }

        let proto = method.proto.descriptor();
        let registry = FrameworkRegistry::global();
        // cite: art interpreter_common.h#FindMethodToCall
        let receiver_class = invocation
            .filter(|invocation| {
                matches!(
                    invocation.kind,
                    DexInvokeKind::Virtual | DexInvokeKind::Interface
                )
            })
            .and_then(|invocation| invocation.arguments.first())
            .and_then(value_class_descriptor)
            .filter(|receiver| *receiver != method.class_descriptor);
        let owned_by = |class: &str| {
            registry
                .resolve_method_owner(class, method.name.as_str(), proto.as_str())
                .map(|(_, handler)| handler)
        };
        let exact = receiver_class.and_then(owned_by);
        let declared = registry.method(
            method.class_descriptor.as_str(),
            method.name.as_str(),
            proto.as_str(),
        );
        let mut call = FrameworkCall::new(self, method, invocation, depth, caller_class);
        for handler in exact.into_iter().chain(declared) {
            if let Some(result) = handler(&mut call)? {
                return Ok(Some(result));
            }
        }
        let platform_call = self.load_class(&method.class_descriptor).is_none()
            || self.is_library_class(&method.class_descriptor);
        // cite: art class.cc#FindClassMethod
        let inherited = receiver_class
            .filter(|_| platform_call)
            .and_then(|receiver| {
                let mut class = receiver.to_owned();
                for _ in 0..64 {
                    if registry.is_framework_class(&class) {
                        if let Some(handler) = owned_by(&class) {
                            return Some(handler);
                        }
                    }
                    class = self.superclass_descriptor(&class)?;
                }
                None
            });
        if let Some(handler) = inherited {
            if let Some(result) = handler(&mut call)? {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }
}

impl crate::framework::vm::FrameworkVm for DexProgram {
    fn framework(&self) -> &crate::framework::state::FrameworkState {
        &self.runtime.framework
    }

    fn next_object_id_peek(&self) -> u64 {
        self.runtime.heap.borrow().numbers.peek_object()
    }

    fn collect_garbage_if_due(&self) {
        DexProgram::collect_garbage_if_due(self);
    }

    fn alloc_object_id(&self) -> u64 {
        self.runtime.heap.borrow_mut().numbers.take_name()
    }

    fn allocate_object(&self, class_descriptor: String) -> DexValue {
        DexProgram::allocate_object(self, class_descriptor)
    }

    fn allocate_array(&self, class_descriptor: String, size: i32) -> Option<DexValue> {
        DexProgram::allocate_array(self, class_descriptor, size)
    }

    fn allocated_array_bytes(&self) -> usize {
        self.runtime.heap.borrow().array_entries.allocated_bytes()
    }

    fn allocate_filled_array(&self, class_descriptor: String, values: Vec<DexValue>) -> DexValue {
        DexProgram::allocate_filled_array(self, class_descriptor, values)
    }

    fn allocate_generated_exception(
        &self,
        exception: crate::dex_interpreter::DexGeneratedException,
    ) -> DexValue {
        DexProgram::allocate_generated_exception(self, exception)
    }

    fn read_stored_instance_field(
        &self,
        object: &DexValue,
        field: &DexFieldId,
    ) -> Option<DexValue> {
        DexProgram::read_stored_instance_field(self, object, field)
    }

    fn write_stored_instance_field(
        &self,
        object: &DexValue,
        field: &DexFieldId,
        value: DexValue,
    ) -> bool {
        DexProgram::write_stored_instance_field(self, object, field, value)
    }

    fn remove_stored_instance_field(&self, object: &DexValue, field: &DexFieldId) -> bool {
        DexProgram::remove_stored_instance_field(self, object, field)
    }

    fn clear_stored_reference_fields(&self, object: &DexValue) {
        DexProgram::clear_stored_reference_fields(self, object)
    }

    fn reset_stored_instance_fields(&self, object: &DexValue) {
        if let DexValue::Object(object) = object {
            self.runtime
                .heap
                .borrow_mut()
                .instance_fields
                .reset_object_fields(object.id);
        }
    }

    fn read_bootstrap_instance_field(
        &self,
        object: &DexValue,
        field: &DexFieldId,
    ) -> Option<DexValue> {
        DexProgram::read_bootstrap_instance_field(self, object, field)
    }

    fn field_signature(&self, field: &DexFieldId) -> std::rc::Rc<str> {
        DexProgram::field_signature(self, field)
    }

    fn raw_fields_of_owner(&self, owner_key: &str) -> Option<Vec<(String, DexValue)>> {
        let heap = self.runtime.heap.borrow();
        let fields = heap.fields_of(owner_key)?;
        Some(
            fields
                .iter()
                .map(|(sig, val)| (sig.to_owned(), val.clone()))
                .collect(),
        )
    }

    fn raw_fields_of_value(&self, value: &DexValue) -> Option<Vec<(String, DexValue)>> {
        let heap = self.runtime.heap.borrow();
        let fields = match value {
            DexValue::Object(obj) => heap.instance_fields.fields_of_object(obj.id),
            DexValue::Reference(r) => heap.reference_fields.fields_of_reference(r),
            _ => None,
        }?;
        Some(
            fields
                .iter()
                .map(|(sig, val)| (sig.to_owned(), val.clone()))
                .collect(),
        )
    }

    fn get_raw_field(&self, owner_key: &str, signature: &str) -> Option<DexValue> {
        self.runtime.heap.borrow().field(owner_key, signature)
    }

    fn set_raw_field(&self, owner_key: &str, signature: &str, value: DexValue) {
        self.runtime.set_field(owner_key, signature, value);
    }

    fn update_raw_field(
        &self,
        owner_key: &str,
        signature: &str,
        value: DexValue,
    ) -> Option<DexValue> {
        self.runtime
            .heap
            .borrow_mut()
            .insert_field((owner_key.to_owned(), signature.to_owned()), value)
    }

    fn snapshot_owners_with_any_field(
        &self,
        field_signatures: &[&str],
    ) -> Vec<(String, Vec<(String, DexValue)>)> {
        let heap = self.runtime.heap.borrow();
        heap.iter_owners_with_any_field(field_signatures)
            .map(|(owner, fields)| {
                let key = match owner {
                    super::vm_heap::OwnerRef::Object(id) => format!("object:{id}"),
                    super::vm_heap::OwnerRef::Reference(r) => format!("reference:{r}"),
                };
                (
                    key,
                    fields
                        .iter()
                        .map(|(sig, val)| (sig.to_owned(), val.clone()))
                        .collect(),
                )
            })
            .collect()
    }

    fn snapshot_reference_fields(&self) -> Vec<(String, Vec<(String, DexValue)>)> {
        let heap = self.runtime.heap.borrow();
        heap.iter_reference_fields()
            .map(|(reference, fields)| {
                (
                    format!("reference:{reference}"),
                    fields
                        .iter()
                        .map(|(sig, val)| (sig.to_owned(), val.clone()))
                        .collect(),
                )
            })
            .collect()
    }

    fn default_field_value(&self, field: &DexFieldId) -> Option<DexValue> {
        super::default_field_value(field)
    }

    fn bootstrap_static_field(&self, field: &DexFieldId) -> Option<DexValue> {
        if let Some(crate::framework::StaticFieldValue::StrArray(items)) =
            crate::framework::FrameworkRegistry::global().static_field(
                field.class_descriptor.as_str(),
                field.name.as_str(),
                field.type_descriptor.as_str(),
            )
        {
            let values = items
                .iter()
                .map(|item| DexValue::String(std::rc::Rc::from(*item)))
                .collect();
            return Some(DexProgram::allocate_filled_array(
                self,
                "[Ljava/lang/String;".to_owned(),
                values,
            ));
        }
        super::bootstrap_static_field(field)
    }

    fn read_stored_static_field(&self, field: &DexFieldId) -> Option<DexValue> {
        DexProgram::read_stored_static_field(self, field)
    }

    fn field_id(&self, dex_file_index: usize, field_index: u32) -> Result<std::rc::Rc<DexFieldId>> {
        DexProgram::field_id(self, dex_file_index, field_index)
    }

    fn array_len(&self, array: &DexValue) -> Option<usize> {
        let heap = self.runtime.heap.borrow();
        heap.array_entries.get_by_value(array).map(|a| a.len())
    }

    fn array_get(&self, array: &DexValue, index: usize) -> Option<DexValue> {
        let heap = self.runtime.heap.borrow();
        heap.array_entries.get_by_value(array)?.get_value(index)
    }

    fn array_set(&self, array: &DexValue, index: usize, value: DexValue) -> bool {
        let mut heap = self.runtime.heap.borrow_mut();
        heap.array_entries.set_value_for_array(array, index, value)
    }

    fn array_set_normalized(&self, array: &DexValue, index: usize, value: DexValue) -> bool {
        let class_descriptor = value_class_descriptor(array).unwrap_or("");
        let Some(value) = crate::framework::helpers::normalize_array_value_for_descriptor(
            class_descriptor,
            value,
        ) else {
            return false;
        };
        let mut heap = self.runtime.heap.borrow_mut();
        heap.array_entries.set_value_for_array(array, index, value)
    }

    fn array_to_vec(&self, array: &DexValue) -> Option<Vec<DexValue>> {
        let heap = self.runtime.heap.borrow();
        Some(heap.array_entries.get_by_value(array)?.to_dex_values())
    }

    fn array_replace_values(&self, array: &DexValue, values: Vec<DexValue>) -> bool {
        let mut heap = self.runtime.heap.borrow_mut();
        let Some(arr) = heap.array_entries.get_by_value_mut(array) else {
            return false;
        };
        if arr.len() != values.len() {
            return false;
        }
        for (idx, val) in values.into_iter().enumerate() {
            if arr.set_value(idx, val).is_none() {
                return false;
            }
        }
        true
    }

    fn array_fill_range(&self, array: &DexValue, from: usize, to: usize, value: DexValue) -> bool {
        let mut heap = self.runtime.heap.borrow_mut();
        let Some(arr) = heap.array_entries.get_by_value_mut(array) else {
            return false;
        };
        if from > to || to > arr.len() {
            return false;
        }
        match (&mut *arr, &value) {
            (
                super::vm_heap::RuntimeArray::Byte(_) | super::vm_heap::RuntimeArray::Int(_),
                DexValue::Int(v),
            ) => {
                arr.fill_int_range(from..to, *v);
                return true;
            }
            (super::vm_heap::RuntimeArray::Int(slice), DexValue::Float(v)) => {
                slice[from..to].fill(v.to_bits() as i32);
                return true;
            }
            (super::vm_heap::RuntimeArray::Long(slice), DexValue::Long(v)) => {
                slice[from..to].fill(*v);
                return true;
            }
            (super::vm_heap::RuntimeArray::Object { .. }, DexValue::Int(v)) => {
                arr.fill_int_range(from..to, *v);
                return true;
            }
            (super::vm_heap::RuntimeArray::Object { .. }, DexValue::Long(v)) => {
                arr.fill_long_range(from..to, *v);
                return true;
            }
            (super::vm_heap::RuntimeArray::Object { .. }, other) => {
                if arr.fill_object_range(from..to, other.clone()) {
                    return true;
                }
            }
            _ => {}
        }
        for index in from..to {
            if !heap
                .array_entries
                .set_value_for_array(array, index, value.clone())
            {
                return false;
            }
        }
        true
    }

    fn array_slice_values(
        &self,
        array: &DexValue,
        from: usize,
        to: usize,
    ) -> Option<Vec<DexValue>> {
        let heap = self.runtime.heap.borrow();
        let arr = heap.array_entries.get_by_value(array)?;
        arr.slice_to_dex_values(from..to)
    }

    fn array_equals(&self, left: &DexValue, right: &DexValue) -> Option<bool> {
        let heap = self.runtime.heap.borrow();
        let a = heap.array_entries.get_by_value(left)?;
        let b = heap.array_entries.get_by_value(right)?;
        Some(a.equals(b))
    }

    fn array_copy_range(
        &self,
        src: &DexValue,
        src_pos: usize,
        dst: &DexValue,
        dst_pos: usize,
        len: usize,
    ) -> bool {
        let Some(src_end) = src_pos.checked_add(len) else {
            return false;
        };
        let Some(dst_end) = dst_pos.checked_add(len) else {
            return false;
        };
        let dst_descriptor = value_class_descriptor(dst).unwrap_or("");
        let mut heap = self.runtime.heap.borrow_mut();
        if src == dst {
            let Some(arr) = heap.array_entries.get_by_value_mut(dst) else {
                return false;
            };
            if src_end > arr.len() || dst_end > arr.len() {
                return false;
            }
            match arr {
                super::vm_heap::RuntimeArray::Byte(_)
                | super::vm_heap::RuntimeArray::Int(_)
                | super::vm_heap::RuntimeArray::Long(_) => {
                    arr.copy_within(src_pos..src_end, dst_pos);
                    return true;
                }
                super::vm_heap::RuntimeArray::Object { .. } => {
                    if dst_descriptor.starts_with("[L") || dst_descriptor.starts_with("[[") {
                        arr.copy_within(src_pos..src_end, dst_pos);
                        return true;
                    }
                    let Some(copied) = arr.slice_to_dex_values(src_pos..src_end) else {
                        return false;
                    };
                    for (offset, val) in copied.into_iter().enumerate() {
                        let Some(val) =
                            crate::framework::helpers::normalize_array_value_for_descriptor(
                                dst_descriptor,
                                val,
                            )
                        else {
                            return false;
                        };
                        if arr.set_value(dst_pos + offset, val).is_none() {
                            return false;
                        }
                    }
                    return true;
                }
            }
        }
        enum CopiedSlice {
            Byte(Vec<i8>),
            Int(Vec<i32>),
            Long(Vec<i64>),
            Object(Vec<DexValue>),
        }
        let copied = {
            let Some(src_arr) = heap.array_entries.get_by_value(src) else {
                return false;
            };
            if src_end > src_arr.len() {
                return false;
            }
            match src_arr {
                super::vm_heap::RuntimeArray::Byte(v) => {
                    CopiedSlice::Byte(v[src_pos..src_end].to_vec())
                }
                super::vm_heap::RuntimeArray::Int(v) => {
                    CopiedSlice::Int(v[src_pos..src_end].to_vec())
                }
                super::vm_heap::RuntimeArray::Long(v) => {
                    CopiedSlice::Long(v[src_pos..src_end].to_vec())
                }
                super::vm_heap::RuntimeArray::Object { .. } => {
                    let Some(slice) = src_arr.slice_to_dex_values(src_pos..src_end) else {
                        return false;
                    };
                    CopiedSlice::Object(slice)
                }
            }
        };
        let Some(dst_arr) = heap.array_entries.get_by_value_mut(dst) else {
            return false;
        };
        if dst_end > dst_arr.len() {
            return false;
        }
        match (copied, dst_arr) {
            (CopiedSlice::Byte(src), super::vm_heap::RuntimeArray::Byte(dst)) => {
                dst[dst_pos..dst_end].copy_from_slice(&src);
                true
            }
            (CopiedSlice::Int(src), super::vm_heap::RuntimeArray::Int(dst)) => {
                dst[dst_pos..dst_end].copy_from_slice(&src);
                true
            }
            (CopiedSlice::Long(src), super::vm_heap::RuntimeArray::Long(dst)) => {
                dst[dst_pos..dst_end].copy_from_slice(&src);
                true
            }
            (copied, dst_arr) => {
                let values: Vec<DexValue> = match copied {
                    CopiedSlice::Byte(src) => src
                        .into_iter()
                        .map(|value| DexValue::Int(i32::from(value)))
                        .collect(),
                    CopiedSlice::Int(src) => src.into_iter().map(DexValue::Int).collect(),
                    CopiedSlice::Long(src) => src.into_iter().map(DexValue::Long).collect(),
                    CopiedSlice::Object(src) => src,
                };
                for (offset, val) in values.into_iter().enumerate() {
                    let Some(val) = crate::framework::helpers::normalize_array_value_for_descriptor(
                        dst_descriptor,
                        val,
                    ) else {
                        return false;
                    };
                    if dst_arr.set_value(dst_pos + offset, val).is_none() {
                        return false;
                    }
                }
                true
            }
        }
    }

    fn array_sort_primitive_range(&self, array: &DexValue, from: usize, to: usize) -> bool {
        let mut heap = self.runtime.heap.borrow_mut();
        let Some(arr) = heap.array_entries.get_by_value_mut(array) else {
            return false;
        };
        if from > to || to > arr.len() {
            return false;
        }
        match arr {
            super::vm_heap::RuntimeArray::Long(slice) => {
                slice[from..to].sort_unstable();
                true
            }
            super::vm_heap::RuntimeArray::Byte(_)
            | super::vm_heap::RuntimeArray::Int(_)
            | super::vm_heap::RuntimeArray::Object { .. } => arr.sort_int_range(from..to),
        }
    }

    fn array_copy_of_int(&self, array: &DexValue, new_len: usize) -> Option<DexValue> {
        let copied = {
            let heap = self.runtime.heap.borrow();
            let original = heap.array_entries.get_by_value(array)?;
            let mut copied = vec![0i32; new_len];
            let copy_len = new_len.min(original.len());
            match original {
                super::vm_heap::RuntimeArray::Int(src) => {
                    copied[..copy_len].copy_from_slice(&src[..copy_len]);
                }
                _ => {
                    for (index, slot) in copied.iter_mut().take(copy_len).enumerate() {
                        *slot = original.get_int(index).unwrap_or(0);
                    }
                }
            }
            copied
        };
        Some(
            self.allocate_runtime_array("[I".to_owned(), super::vm_heap::RuntimeArray::Int(copied)),
        )
    }

    fn array_copy_of_long(&self, array: &DexValue, new_len: usize) -> Option<DexValue> {
        let copied = {
            let heap = self.runtime.heap.borrow();
            let original = heap.array_entries.get_by_value(array)?;
            let mut copied = vec![0i64; new_len];
            let copy_len = new_len.min(original.len());
            match original {
                super::vm_heap::RuntimeArray::Long(src) => {
                    copied[..copy_len].copy_from_slice(&src[..copy_len]);
                }
                _ => {
                    for (index, slot) in copied.iter_mut().take(copy_len).enumerate() {
                        *slot = original.get_long(index).unwrap_or(0);
                    }
                }
            }
            copied
        };
        Some(
            self.allocate_runtime_array(
                "[J".to_owned(),
                super::vm_heap::RuntimeArray::Long(copied),
            ),
        )
    }

    fn array_insert_by_key(&self, key: String, values: Vec<DexValue>) {
        self.runtime
            .heap
            .borrow_mut()
            .array_entries
            .insert(key, values);
    }

    fn array_to_vec_by_key(&self, key: &str) -> Option<Vec<DexValue>> {
        self.runtime
            .heap
            .borrow()
            .array_entries
            .get(key)
            .map(super::vm_heap::RuntimeArray::to_dex_values)
    }

    fn array_find_matching_key_value(
        &self,
        predicate: &dyn Fn(&str) -> bool,
        index: usize,
    ) -> Option<DexValue> {
        let heap = self.runtime.heap.borrow();
        heap.array_entries
            .find_matching_key(&heap.instance_fields, predicate)?
            .get_value(index)
    }

    fn insert_annotation_element(&self, object_key: String, name: String, value: DexValue) {
        self.runtime
            .heap
            .borrow_mut()
            .annotation_elements
            .insert((object_key, name), value);
    }

    fn get_annotation_element(&self, object_key: &str, name: &str) -> Option<DexValue> {
        self.runtime
            .heap
            .borrow()
            .annotation_elements
            .get(&(object_key.to_owned(), name.to_owned()))
            .cloned()
    }

    // cite: libcore Field.java#getOffset
    fn unsafe_field_offset(&self, field: DexFieldId) -> i64 {
        let mut heap = self.runtime.heap.borrow_mut();
        let offsets = &mut heap.unsafe_field_offsets;
        if let Some((offset, _)) = offsets.iter().find(|(_, known)| **known == field) {
            return *offset;
        }
        let offset = 8 * (offsets.len() as i64 + 1);
        offsets.insert(offset, field);
        offset
    }

    fn get_unsafe_field_offset(&self, offset: i64) -> Option<DexFieldId> {
        self.runtime
            .heap
            .borrow()
            .unsafe_field_offsets
            .get(&offset)
            .cloned()
    }

    fn read_static_field(&self, field: &DexFieldId) -> Option<DexValue> {
        self.runtime.heap.borrow().static_fields.get(field).cloned()
    }

    fn write_static_field(&self, field: &DexFieldId, value: DexValue) {
        self.runtime
            .heap
            .borrow_mut()
            .static_fields
            .insert(field, value);
    }

    fn vm_current_guest_thread(&self) -> DexValue {
        self.runtime.vm.borrow().current_guest_thread.clone()
    }

    fn main_thread_uptime_millis(&self) -> i64 {
        self.runtime.vm.borrow().main_thread_uptime_millis
    }

    fn advance_main_thread_uptime(&self, at_least: i64) -> i64 {
        let mut vm = self.runtime.vm.borrow_mut();
        let next = vm.main_thread_uptime_millis.max(at_least);
        vm.main_thread_uptime_millis = next;
        next
    }

    fn boot_wall_clock_millis(&self) -> i64 {
        self.runtime.vm.borrow().boot_wall_clock_millis
    }

    fn current_monotonic_time_nanos(&self) -> i64 {
        self.runtime.current_monotonic_time_nanos()
    }

    fn current_wall_clock_millis(&self) -> i64 {
        self.runtime.current_wall_clock_millis()
    }

    fn frame_interval_millis_ceil(&self) -> i64 {
        self.runtime.frame_interval_millis_ceil()
    }

    fn vm_post_handler_runnable(
        &self,
        handler_key: String,
        runnable: DexValue,
        delay_millis: i64,
        at_front: bool,
    ) {
        self.runtime
            .post_handler_runnable(handler_key, runnable, delay_millis, at_front);
    }

    fn vm_post_choreographer_frame_callback(&self, callback: DexValue, delay_millis: i64) {
        self.runtime
            .post_choreographer_frame_callback(callback, delay_millis);
    }

    fn vm_remove_choreographer_frame_callback(&self, callback: &DexValue) {
        self.runtime.remove_choreographer_frame_callback(callback);
    }

    fn vm_post_choreographer_vsync_callback(&self, callback: DexValue) {
        self.runtime.post_choreographer_vsync_callback(callback);
    }

    fn vm_remove_choreographer_vsync_callback(&self, callback: &DexValue) {
        self.runtime.remove_choreographer_vsync_callback(callback);
    }

    fn vsync_callback_frame(&self) -> Option<VsyncCallbackFrame> {
        self.runtime.vm.borrow().vsync_callback_frame
    }

    fn post_choreographer_runnable_callback(
        &self,
        callback_type: i32,
        action: DexValue,
        token: DexValue,
        delay_millis: i64,
    ) {
        self.runtime.post_choreographer_runnable_callback(
            callback_type,
            action,
            token,
            delay_millis,
        );
    }

    fn remove_choreographer_runnable_callbacks(
        &self,
        callback_type: i32,
        action: &DexValue,
        token: &DexValue,
    ) {
        self.runtime
            .remove_choreographer_runnable_callbacks(callback_type, action, token);
    }

    fn unpark_thread(&self, thread: &DexValue) -> Option<bool> {
        self.runtime.unpark_thread(thread)
    }

    fn thread_park_is_timed(&self, thread: &DexValue) -> Option<bool> {
        self.runtime.thread_park_is_timed(thread)
    }

    fn wake_io_waiter(&self, thread: &DexValue) -> bool {
        self.runtime.wake_io_waiter(thread)
    }

    fn remove_handler_runnables(&self, handler_key: &str, runnable: Option<&DexValue>) {
        let runnable_key = runnable.map(map_identity_key);
        let removed: Vec<HandlerPost> = {
            let mut vm = self.runtime.vm.borrow_mut();
            let (removed, kept) =
                std::mem::take(&mut vm.handler_posts)
                    .into_iter()
                    .partition(|post| {
                        post.handler_key == handler_key
                            && runnable_key
                                .as_ref()
                                .is_none_or(|key| map_identity_key(&post.runnable) == *key)
                    });
            vm.handler_posts = kept;
            removed
        };
        // cite: frameworks-base MessageQueue.java#removeMessages, removeCallbacksAndMessages
        for post in &removed {
            message_pool::recycle_if_message(self, &post.runnable);
        }
    }

    fn queued_handler_runnables(&self, handler_key: &str) -> Vec<DexValue> {
        let vm = self.runtime.vm.borrow();
        vm.handler_posts
            .iter()
            .filter(|post| post.handler_key == handler_key)
            .map(|post| post.runnable.clone())
            .collect()
    }

    fn wait_on_looper_thread(&self, millis: Option<i64>, depth: usize) -> Result<()> {
        self.run_while_looper_waits(millis, depth)
    }

    fn set_handler_looper(&self, handler_key: String, looper: DexValue) {
        self.runtime
            .vm
            .borrow_mut()
            .handler_loopers
            .insert(handler_key, looper);
    }

    fn vm_handler_looper(&self, handler_key: &str) -> Option<DexValue> {
        self.runtime
            .vm
            .borrow()
            .handler_loopers
            .get(handler_key)
            .cloned()
    }

    fn post_main_thread_activity_launch(
        &self,
        class_descriptor: String,
        launch_intent: Option<DexValue>,
    ) {
        self.runtime
            .post_main_thread_task(super::runtime::MainThreadTask::LaunchActivity {
                class_descriptor,
                launch_intent,
            });
    }

    fn post_main_thread_activity_destroy(&self, activity: DexValue, reached: FragmentState) {
        self.runtime
            .post_main_thread_task(super::runtime::MainThreadTask::DestroyActivity {
                activity,
                reached,
            });
    }

    fn post_main_thread_invalidate_options_menu(&self, activity: DexValue) {
        let activity_key = map_identity_key(&activity);
        let mut vm = self.runtime.vm.borrow_mut();
        let already_posted = vm.main_thread_tasks.iter().any(|task| {
            matches!(
                task,
                super::runtime::MainThreadTask::InvalidateOptionsMenu { activity: existing }
                    if map_identity_key(existing) == activity_key
            )
        });
        if !already_posted {
            vm.main_thread_tasks
                .push(super::runtime::MainThreadTask::InvalidateOptionsMenu { activity });
        }
    }

    fn post_main_thread_start_thread(&self, thread: DexValue) {
        self.runtime
            .post_main_thread_task(super::runtime::MainThreadTask::StartThread { thread });
    }

    fn post_main_thread_broadcast(&self, intent: DexValue) {
        self.runtime
            .post_main_thread_task(super::runtime::MainThreadTask::Broadcast { intent });
    }

    fn pump_pending_threads(&self, depth: usize) -> Result<bool> {
        self.pump_pending_started_threads(depth)
    }

    fn dispatch_pending_main_loop(&self, width: u32, height: u32, depth: usize) -> Result<usize> {
        DexProgram::dispatch_pending_main_loop(self, width, height, depth)
    }

    fn activity_run_on_ui_thread(&self, invocation: &DexInvocation, depth: usize) -> Result<()> {
        DexProgram::activity_run_on_ui_thread(self, invocation, depth)
    }

    fn dispatch_object_value_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: crate::dex::DexProto,
        arguments: Vec<DexValue>,
        label: &str,
        depth: usize,
    ) -> Result<DexValue> {
        DexProgram::dispatch_object_value_method(
            self,
            receiver,
            method_name,
            proto,
            arguments,
            label,
            depth,
        )
    }

    fn dispatch_object_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: crate::dex::DexProto,
        arguments: Vec<DexValue>,
        label: &str,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        DexProgram::dispatch_object_method(
            self,
            receiver,
            method_name,
            proto,
            arguments,
            label,
            depth,
        )
    }

    fn record_guest_stream_read(&self, stream_key: &str, buffer: &DexValue, count: i32) {
        DexProgram::record_guest_stream_chunk(self, stream_key, buffer, count);
    }

    fn take_finished_guest_stream(&self, stream_key: &str) -> Option<Vec<u8>> {
        self.runtime.take_finished_guest_stream(stream_key)
    }

    fn discard_guest_stream(&self, stream_key: &str) {
        self.runtime.discard_guest_stream(stream_key);
    }

    fn append_parked_guest_stream_read(
        &self,
        execution: &mut crate::dex_interpreter::DexParkedExecution,
        method: DexMethodId,
        invocation: DexInvocation,
        stream_key: String,
        buffer: DexValue,
    ) {
        DexProgram::append_parked_runtime_action(
            self,
            execution,
            super::runtime::ParkedRuntimeAction::ResumeGuestStreamRead {
                method,
                invocation,
                stream_key,
                buffer,
            },
        );
    }

    fn invoke_virtual_to_string(
        &self,
        receiver: &DexValue,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        let Some(receiver_descriptor) = value_class_descriptor(receiver) else {
            return Ok(None);
        };
        let to_string = DexMethodId {
            class_descriptor: "Ljava/lang/Object;".to_owned(),
            name: "toString".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: "Ljava/lang/String;".to_owned(),
                parameters: Vec::new(),
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(receiver_descriptor, &to_string)?
        else {
            let found = self
                .nearest_framework_class(receiver_descriptor)
                .and_then(|class| {
                    FrameworkRegistry::global().resolve_method_owner(
                        &class,
                        "toString",
                        "()Ljava/lang/String;",
                    )
                });
            if let Some((owner, _)) = found {
                if owner != "Ljava/lang/Object;" {
                    let method = DexMethodId {
                        class_descriptor: owner.to_owned(),
                        name: "toString".to_owned(),
                        proto: to_string.proto,
                    };
                    let invocation = DexInvocation {
                        kind: crate::dex_interpreter::DexInvokeKind::Virtual,
                        range: false,
                        method_index: 0,
                        argument_registers: Default::default(),
                        arguments: smallvec::smallvec![receiver.clone()],
                    };
                    return self.invoke_registered_framework_method(
                        &method,
                        Some(&invocation),
                        depth + 1,
                        None,
                    );
                }
            }
            return Ok(None);
        };
        let args = [receiver.clone()];
        let result = self.execute_method(None, &resolved, Some(&args), depth + 1)?;
        Ok(Some(result))
    }

    fn is_activity_class(&self, class_descriptor: &str) -> bool {
        DexProgram::is_activity_class(self, class_descriptor)
    }

    fn execute_method(
        &self,
        apk_path: Option<&std::path::Path>,
        resolved: &crate::framework::vm::ResolvedMethod,
        initial_arguments: Option<&[DexValue]>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        DexProgram::execute_method(self, apk_path, resolved, initial_arguments, depth)
    }

    fn resolve_exact_method(
        &self,
        method: &DexMethodId,
    ) -> Result<Option<std::rc::Rc<crate::framework::vm::ResolvedMethod>>> {
        DexProgram::resolve_exact_method(self, method)
    }

    fn resolve_exact_method_in_class_hierarchy(
        &self,
        class_descriptor: &str,
        method: &DexMethodId,
    ) -> Result<Option<std::rc::Rc<crate::framework::vm::ResolvedMethod>>> {
        DexProgram::resolve_exact_method_in_class_hierarchy(self, class_descriptor, method)
    }

    fn resolve_interface_method_in_class_hierarchy(
        &self,
        class_descriptor: &str,
        method: &DexMethodId,
    ) -> Result<Option<std::rc::Rc<crate::framework::vm::ResolvedMethod>>> {
        DexProgram::resolve_interface_method_in_class_hierarchy(self, class_descriptor, method)
    }

    fn resolve_named_method(
        &self,
        class_descriptor: &str,
        method_name: &str,
    ) -> Result<crate::framework::vm::ResolvedMethod> {
        DexProgram::resolve_named_method(self, class_descriptor, method_name)
    }

    fn invoke_builtin_method(
        &self,
        method: &DexMethodId,
        invocation: Option<&DexInvocation>,
    ) -> Option<DexExecutionResult> {
        DexProgram::invoke_builtin_method(self, method, invocation)
    }

    fn invoke_builtin_method_in_hierarchy_at_depth(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
        depth: usize,
        caller_class: Option<&str>,
    ) -> Result<Option<DexExecutionResult>> {
        DexProgram::invoke_builtin_method_in_hierarchy_at_depth(
            self,
            method,
            invocation,
            depth,
            caller_class,
        )
    }

    fn invoke_registered_framework_method(
        &self,
        method: &DexMethodId,
        invocation: Option<&DexInvocation>,
        depth: usize,
        caller_class: Option<&str>,
    ) -> Result<Option<DexExecutionResult>> {
        DexProgram::invoke_registered_framework_method(
            self,
            method,
            invocation,
            depth,
            caller_class,
        )
    }

    fn superclass_descriptor(&self, class_descriptor: &str) -> Option<String> {
        DexProgram::superclass_descriptor(self, class_descriptor)
    }

    fn class_interface_descriptors(&self, class_descriptor: &str) -> Vec<String> {
        if let Some(cached) = self
            .caches
            .borrow()
            .interface_descriptors
            .get(class_descriptor)
            .cloned()
        {
            return cached;
        }
        let interfaces = if let Some(loaded_class) = self.load_class(class_descriptor) {
            loaded_class.class_def.interface_descriptors.clone()
        } else {
            crate::framework::bootstrap::bootstrap_direct_interface_descriptors(class_descriptor)
                .iter()
                .map(|interface_descriptor| (*interface_descriptor).to_owned())
                .collect()
        };
        self.caches
            .borrow_mut()
            .interface_descriptors
            .insert(class_descriptor.to_owned(), interfaces.clone());
        interfaces
    }

    fn load_class(
        &self,
        class_descriptor: &str,
    ) -> Option<std::rc::Rc<crate::framework::vm::LoadedClass>> {
        DexProgram::load_class(self, class_descriptor)
    }

    fn ensure_class_initialized(
        &self,
        class_descriptor: &str,
        depth: usize,
    ) -> Result<crate::framework::vm::ClassInitializationResult> {
        DexProgram::ensure_class_initialized(self, class_descriptor, depth)
    }

    fn discard_parked_execution(&self, execution: &crate::dex_interpreter::DexParkedExecution) {
        DexProgram::discard_parked_execution(self, execution)
    }

    fn complete_parked_current_thread(
        &self,
        execution: crate::dex_interpreter::DexParkedExecution,
        depth: usize,
    ) -> Result<()> {
        DexProgram::complete_parked_current_thread(self, execution, depth)
    }

    fn complete_parked_call(
        &self,
        execution: crate::dex_interpreter::DexParkedExecution,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        DexProgram::complete_parked_call(self, execution, depth)
    }

    fn append_parked_invoke_exact_void(
        &self,
        execution: &mut crate::dex_interpreter::DexParkedExecution,
        method: DexMethodId,
        arguments: Vec<DexValue>,
    ) {
        DexProgram::append_parked_runtime_action(
            self,
            execution,
            super::runtime::ParkedRuntimeAction::InvokeExactVoid { method, arguments },
        );
    }

    fn append_parked_invoke_builtin_void(
        &self,
        execution: &mut crate::dex_interpreter::DexParkedExecution,
        method: DexMethodId,
        invocation: DexInvocation,
    ) {
        DexProgram::append_parked_runtime_action(
            self,
            execution,
            super::runtime::ParkedRuntimeAction::InvokeBuiltinVoid { method, invocation },
        );
    }

    fn describe_uncaught_throw(&self, exception: &DexValue) -> String {
        DexProgram::describe_uncaught_throw(self, exception)
    }

    fn method_id(
        &self,
        dex_file_index: usize,
        method_index: u32,
    ) -> Result<std::rc::Rc<DexMethodId>> {
        DexProgram::method_id(self, dex_file_index, method_index)
    }

    fn enum_name_value(&self, value: &DexValue) -> Option<String> {
        DexProgram::enum_name_value(self, value)
    }

    fn enum_value_by_name(&self, descriptor: &str, name: &str) -> Option<DexValue> {
        DexProgram::enum_value_by_name(self, descriptor, name)
    }

    fn initialize_enum(&self, invocation: &DexInvocation) -> Option<()> {
        DexProgram::initialize_enum(self, invocation)
    }

    fn enum_compare_to(&self, arguments: &[DexValue]) -> Option<i32> {
        DexProgram::enum_compare_to(self, arguments)
    }

    fn enum_ordinal(&self, invocation: &DexInvocation) -> Option<i32> {
        DexProgram::enum_ordinal(self, invocation)
    }

    fn enum_name(&self, invocation: &DexInvocation) -> Option<String> {
        DexProgram::enum_name(self, invocation)
    }

    fn clone_object(&self, invocation: &DexInvocation) -> Option<DexValue> {
        DexProgram::clone_object(self, invocation)
    }

    fn display_size(&self) -> DisplaySize {
        DexProgram::display_size(self)
    }

    fn config(&self) -> &crate::config::FenestraConfig {
        &self.config
    }

    fn cached_apk(&self) -> Option<&std::sync::Arc<crate::apk::CachedApk>> {
        self.apk.as_ref()
    }

    fn package_name(&self) -> Option<&str> {
        self.package_name.as_deref()
    }

    fn target_sdk_version(&self) -> i32 {
        self.target_sdk_version
    }

    fn first_app_class(&self) -> Option<&str> {
        let class = self.dex_files.first()?.classes().first()?;
        Some(class.descriptor.as_str())
    }

    fn installed_package(
        &self,
        package_name: &str,
    ) -> Option<&crate::install::InstalledPackageArtifact> {
        self.installed_packages
            .iter()
            .find(|artifact| artifact.package_name == package_name)
    }

    fn installed_packages(&self) -> &[crate::install::InstalledPackageArtifact] {
        &self.installed_packages
    }

    fn process_uid(&self) -> i32 {
        DexProgram::process_uid(self)
    }

    fn start_package_vm(
        &self,
        package_name: &str,
    ) -> Result<Option<Rc<dyn crate::framework::vm::FrameworkVm>>> {
        let Some(artifact) = self.installed_package(package_name) else {
            return Ok(None);
        };
        let Some(app_dir) = artifact.source_apk.parent() else {
            return Ok(None);
        };
        let mut program = DexProgram::load_from_launch_spec(
            &artifact.source_apk,
            None,
            Some(&app_dir.join("runtime")),
            Some(&app_dir.join("data")),
            Some(&app_dir.join("data_de")),
            None,
            None,
            None,
            self.config.clone(),
        )?;
        program.installed_packages = self.installed_packages.clone();
        let program = program.into_shared();
        let hub = self.framework().parcel.borrow().hub.clone();
        program.framework().parcel.borrow_mut().hub = hub;
        Ok(Some(program))
    }

    fn shared(&self) -> Option<Rc<dyn crate::framework::vm::FrameworkVm>> {
        let program: Rc<DexProgram> = self.shared_self.borrow().upgrade()?;
        Some(program)
    }

    fn bootstrap_process_name(&self) -> String {
        DexProgram::bootstrap_process_name(self)
    }

    fn guest_filesystem(&self) -> Option<&crate::guest_filesystem::GuestFilesystem> {
        self.guest_filesystem.as_ref()
    }

    fn external_storage_policy(&self) -> &crate::external_storage::ExternalStoragePolicy {
        &self.external_storage_policy
    }

    fn default_private_storage(&self) -> crate::guest_filesystem::PrivateStorageKind {
        self.default_private_storage
    }

    fn resources(&self) -> Option<&[u8]> {
        self.resources
            .as_deref()
            .map(crate::resource_table::ResourceTable::bytes)
    }

    fn resource_table(&self) -> Option<&std::sync::Arc<crate::resource_table::ResourceTable>> {
        self.resources.as_ref()
    }

    fn dex_files(&self) -> &[std::sync::Arc<crate::dex::DexFile>] {
        &self.dex_files
    }

    fn manifest_providers(&self) -> &[crate::manifest::Provider] {
        &self.manifest_providers
    }

    fn manifest_services(&self) -> &[crate::manifest::Service] {
        &self.manifest_services
    }

    fn manifest_receivers(&self) -> &[crate::manifest::Service] {
        &self.manifest_receivers
    }

    fn activity_parent_name(&self, class_descriptor: &str) -> Option<&str> {
        self.activity_parents
            .get(class_descriptor)
            .map(String::as_str)
    }

    fn manifest_application_meta_data(&self) -> &[crate::manifest::MetaDataEntry] {
        &self.manifest_application_meta_data
    }

    fn application_theme(&self) -> Option<u32> {
        self.application_theme
    }

    fn network_security_config(&self) -> Option<u32> {
        self.network_security_config
    }

    fn application_label(&self) -> Option<u32> {
        self.application_label
    }

    fn activity_theme(&self, class_descriptor: &str) -> Option<u32> {
        self.activity_themes.get(class_descriptor).copied()
    }

    fn activity_label(&self, class_descriptor: &str) -> Option<u32> {
        self.activity_labels.get(class_descriptor).copied()
    }

    fn resource_identifier(&self, name: &str, def_type: &str, def_package: &str) -> i32 {
        DexProgram::resource_identifier(self, name, def_type, def_package)
    }

    fn resolve_resource_value(
        &self,
        resource_id: u32,
    ) -> Result<Option<crate::resource_table::ResourceValue>> {
        DexProgram::resolve_resource_value(self, resource_id)
    }

    fn resolve_resource_file(
        &self,
        resource_id: u32,
    ) -> Result<Option<crate::resource_table::ResourceFile>> {
        DexProgram::resolve_resource_file(self, resource_id)
    }

    fn resource_resolution_config(&self) -> crate::resource_table::ResourceResolutionConfig {
        DexProgram::resource_resolution_config(self)
    }

    fn prepare_entrypoint_initial_arguments(
        &self,
        resolved: &crate::framework::vm::ResolvedMethod,
    ) -> Result<Option<Vec<DexValue>>> {
        DexProgram::prepare_entrypoint_initial_arguments(self, resolved)
    }

    fn ensure_application_initialized(&self, depth: usize) -> Result<()> {
        DexProgram::ensure_application_initialized(self, depth)
    }

    fn active_context_value(&self) -> DexValue {
        DexProgram::active_context_value(self)
    }

    fn application_value(&self) -> DexValue {
        DexProgram::application_value(self)
    }

    #[cfg(test)]
    fn test_app_data_dir(&self) -> Option<&std::path::Path> {
        self._test_app_data_dir.as_deref()
    }

    #[cfg(test)]
    fn app_device_data_dir(&self) -> Option<&std::path::Path> {
        self.app_device_data_dir.as_deref()
    }
}
