use std::path::Path;
use std::rc::Rc;

use crate::config::{DisplaySize, FenestraConfig};
use crate::dex::{DexClassDef, DexEncodedMethod, DexFieldId, DexFile, DexMethodId};
use crate::dex_interpreter::{
    DexExecutionResult, DexGeneratedException, DexInvocation, DexInvokeKind, DexParkedExecution,
    DexValue,
};
use crate::error::Result;
use crate::external_storage::ExternalStoragePolicy;
use crate::guest_filesystem::{GuestFilesystem, PrivateStorageKind};
use crate::resource_table::{ResourceFile, ResourceResolutionConfig, ResourceValue};

use super::android::view::choreographer::VsyncCallbackFrame;
use super::state::FrameworkState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedMethod {
    pub(crate) dex_file_index: usize,
    pub(crate) dex_file_name: String,
    pub(crate) class_descriptor: String,
    pub(crate) encoded_method: DexEncodedMethod,
    pub(crate) method: DexMethodId,
    pub(crate) has_host_observer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LoadedClass {
    pub(crate) dex_file_index: usize,
    pub(crate) class_def: DexClassDef,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ClassInitializationResult {
    Complete,
    Throw(DexValue),
    Parked(DexParkedExecution),
}

pub(crate) struct MainLoopDispatchResult {
    pub(crate) dispatched: usize,
    pub(crate) work_budget_exhausted: bool,
}

pub(crate) trait MethodIntrinsicArguments {
    fn invocation_kind(&self) -> DexInvokeKind;
    fn argument_count(&self) -> usize;
    fn argument_value(&self, index: usize) -> Result<Option<DexValue>>;
}

impl MethodIntrinsicArguments for DexInvocation {
    fn invocation_kind(&self) -> DexInvokeKind {
        self.kind
    }

    fn argument_count(&self) -> usize {
        self.arguments.len()
    }

    fn argument_value(&self, index: usize) -> Result<Option<DexValue>> {
        Ok(self.arguments.get(index).cloned())
    }
}

#[allow(dead_code)]
pub(crate) trait FrameworkVm {
    fn framework(&self) -> &FrameworkState;

    fn next_object_id_peek(&self) -> u64;
    fn alloc_object_id(&self) -> u64;
    fn collect_garbage_if_due(&self);
    fn allocate_object(&self, class_descriptor: String) -> DexValue;
    fn allocate_array(&self, class_descriptor: String, size: i32) -> Option<DexValue>;
    fn allocated_array_bytes(&self) -> usize;
    fn allocate_filled_array(&self, class_descriptor: String, values: Vec<DexValue>) -> DexValue;
    fn allocate_generated_exception(&self, exception: DexGeneratedException) -> DexValue;

    fn read_stored_instance_field(&self, object: &DexValue, field: &DexFieldId)
        -> Option<DexValue>;
    fn write_stored_instance_field(
        &self,
        object: &DexValue,
        field: &DexFieldId,
        value: DexValue,
    ) -> bool;
    fn remove_stored_instance_field(&self, object: &DexValue, field: &DexFieldId) -> bool;
    fn clear_stored_reference_fields(&self, object: &DexValue);
    fn reset_stored_instance_fields(&self, object: &DexValue);
    fn read_bootstrap_instance_field(
        &self,
        object: &DexValue,
        field: &DexFieldId,
    ) -> Option<DexValue>;
    fn field_signature(&self, field: &DexFieldId) -> Rc<str>;
    fn raw_fields_of_owner(&self, owner_key: &str) -> Option<Vec<(String, DexValue)>>;
    fn raw_fields_of_value(&self, value: &DexValue) -> Option<Vec<(String, DexValue)>>;
    fn get_raw_field(&self, owner_key: &str, signature: &str) -> Option<DexValue>;
    fn set_raw_field(&self, owner_key: &str, signature: &str, value: DexValue);
    fn update_raw_field(
        &self,
        owner_key: &str,
        signature: &str,
        value: DexValue,
    ) -> Option<DexValue>;
    fn snapshot_owners_with_any_field(
        &self,
        field_signatures: &[&str],
    ) -> Vec<(String, Vec<(String, DexValue)>)>;
    fn snapshot_reference_fields(&self) -> Vec<(String, Vec<(String, DexValue)>)>;
    fn default_field_value(&self, field: &DexFieldId) -> Option<DexValue>;
    fn bootstrap_static_field(&self, field: &DexFieldId) -> Option<DexValue>;
    fn read_stored_static_field(&self, field: &DexFieldId) -> Option<DexValue>;
    fn field_id(&self, dex_file_index: usize, field_index: u32) -> Result<Rc<DexFieldId>>;

    fn array_len(&self, array: &DexValue) -> Option<usize>;
    fn array_get(&self, array: &DexValue, index: usize) -> Option<DexValue>;
    fn array_set(&self, array: &DexValue, index: usize, value: DexValue) -> bool;
    fn array_set_normalized(&self, array: &DexValue, index: usize, value: DexValue) -> bool;
    fn array_to_vec(&self, array: &DexValue) -> Option<Vec<DexValue>>;
    fn array_replace_values(&self, array: &DexValue, values: Vec<DexValue>) -> bool;
    fn array_fill_range(&self, array: &DexValue, from: usize, to: usize, value: DexValue) -> bool;
    fn array_slice_values(&self, array: &DexValue, from: usize, to: usize)
        -> Option<Vec<DexValue>>;
    fn array_equals(&self, left: &DexValue, right: &DexValue) -> Option<bool>;
    fn array_copy_range(
        &self,
        src: &DexValue,
        src_pos: usize,
        dst: &DexValue,
        dst_pos: usize,
        len: usize,
    ) -> bool;
    fn array_sort_primitive_range(&self, array: &DexValue, from: usize, to: usize) -> bool;
    fn array_copy_of_int(&self, array: &DexValue, new_len: usize) -> Option<DexValue>;
    fn array_copy_of_long(&self, array: &DexValue, new_len: usize) -> Option<DexValue>;
    fn array_insert_by_key(&self, key: String, values: Vec<DexValue>);
    fn array_to_vec_by_key(&self, key: &str) -> Option<Vec<DexValue>>;
    fn array_find_matching_key_value(
        &self,
        predicate: &dyn Fn(&str) -> bool,
        index: usize,
    ) -> Option<DexValue>;

    fn insert_annotation_element(&self, object_key: String, name: String, value: DexValue);
    fn get_annotation_element(&self, object_key: &str, name: &str) -> Option<DexValue>;
    fn unsafe_field_offset(&self, field: DexFieldId) -> i64;
    fn get_unsafe_field_offset(&self, offset: i64) -> Option<DexFieldId>;

    fn read_static_field(&self, field: &DexFieldId) -> Option<DexValue>;
    fn write_static_field(&self, field: &DexFieldId, value: DexValue);

    fn vm_current_guest_thread(&self) -> DexValue;
    fn main_thread_uptime_millis(&self) -> i64;
    fn advance_main_thread_uptime(&self, at_least: i64) -> i64;
    fn boot_wall_clock_millis(&self) -> i64;
    fn current_monotonic_time_nanos(&self) -> i64;
    fn current_wall_clock_millis(&self) -> i64;
    fn frame_interval_millis_ceil(&self) -> i64;
    fn vm_post_handler_runnable(
        &self,
        handler_key: String,
        runnable: DexValue,
        delay_millis: i64,
        at_front: bool,
    );
    fn vm_post_choreographer_frame_callback(&self, callback: DexValue, delay_millis: i64);
    fn vm_remove_choreographer_frame_callback(&self, callback: &DexValue);
    fn vm_post_choreographer_vsync_callback(&self, callback: DexValue);
    fn vm_remove_choreographer_vsync_callback(&self, callback: &DexValue);
    fn vsync_callback_frame(&self) -> Option<VsyncCallbackFrame>;
    fn post_choreographer_runnable_callback(
        &self,
        callback_type: i32,
        action: DexValue,
        token: DexValue,
        delay_millis: i64,
    );
    fn remove_choreographer_runnable_callbacks(
        &self,
        callback_type: i32,
        action: &DexValue,
        token: &DexValue,
    );
    fn unpark_thread(&self, thread: &DexValue) -> Option<bool>;
    fn wake_io_waiter(&self, thread: &DexValue) -> bool;
    fn remove_handler_runnables(&self, handler_key: &str, runnable: Option<&DexValue>);
    fn set_handler_looper(&self, handler_key: String, looper: DexValue);
    fn vm_handler_looper(&self, handler_key: &str) -> Option<DexValue>;
    fn queued_handler_runnables(&self, handler_key: &str) -> Vec<DexValue>;
    fn wait_on_looper_thread(&self, millis: Option<i64>, depth: usize) -> Result<()>;
    fn post_main_thread_activity_launch(
        &self,
        class_descriptor: String,
        launch_intent: Option<DexValue>,
    );
    fn post_main_thread_invalidate_options_menu(&self, activity: DexValue);
    fn post_main_thread_start_thread(&self, thread: DexValue);
    fn post_main_thread_broadcast(&self, intent: DexValue);
    fn pump_pending_threads(&self, depth: usize) -> Result<bool>;
    fn dispatch_pending_main_loop(&self, width: u32, height: u32, depth: usize) -> Result<usize>;
    fn activity_run_on_ui_thread(&self, invocation: &DexInvocation, depth: usize) -> Result<()>;
    fn dispatch_object_value_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: crate::dex::DexProto,
        arguments: Vec<DexValue>,
        label: &str,
        depth: usize,
    ) -> Result<DexValue>;
    fn dispatch_object_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: crate::dex::DexProto,
        arguments: Vec<DexValue>,
        label: &str,
        depth: usize,
    ) -> Result<DexExecutionResult>;
    fn record_guest_stream_read(&self, stream_key: &str, buffer: &DexValue, count: i32);
    fn take_finished_guest_stream(&self, stream_key: &str) -> Option<Vec<u8>>;
    fn discard_guest_stream(&self, stream_key: &str);
    fn append_parked_guest_stream_read(
        &self,
        execution: &mut DexParkedExecution,
        method: DexMethodId,
        invocation: DexInvocation,
        stream_key: String,
        buffer: DexValue,
    );
    fn append_parked_digest_update(
        &self,
        execution: &mut DexParkedExecution,
        digest: DexValue,
        range: Option<(DexValue, DexValue)>,
    );
    fn invoke_virtual_to_string(
        &self,
        receiver: &DexValue,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>>;
    fn is_activity_class(&self, class_descriptor: &str) -> bool;

    fn execute_method(
        &self,
        apk_path: Option<&Path>,
        resolved: &ResolvedMethod,
        initial_arguments: Option<&[DexValue]>,
        depth: usize,
    ) -> Result<DexExecutionResult>;
    fn resolve_exact_method(&self, method: &DexMethodId) -> Result<Option<Rc<ResolvedMethod>>>;
    fn resolve_exact_method_in_class_hierarchy(
        &self,
        class_descriptor: &str,
        method: &DexMethodId,
    ) -> Result<Option<Rc<ResolvedMethod>>>;
    fn resolve_interface_method_in_class_hierarchy(
        &self,
        class_descriptor: &str,
        method: &DexMethodId,
    ) -> Result<Option<Rc<ResolvedMethod>>>;
    fn resolve_named_method(
        &self,
        class_descriptor: &str,
        method_name: &str,
    ) -> Result<ResolvedMethod>;
    fn invoke_builtin_method(
        &self,
        method: &DexMethodId,
        invocation: Option<&DexInvocation>,
    ) -> Option<DexExecutionResult>;
    fn invoke_builtin_method_in_hierarchy_at_depth(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
        depth: usize,
        caller_class: Option<&str>,
    ) -> Result<Option<DexExecutionResult>>;
    fn invoke_registered_framework_method(
        &self,
        method: &DexMethodId,
        invocation: Option<&DexInvocation>,
        depth: usize,
        caller_class: Option<&str>,
    ) -> Result<Option<DexExecutionResult>>;

    fn superclass_descriptor(&self, class_descriptor: &str) -> Option<String>;
    fn class_interface_descriptors(&self, class_descriptor: &str) -> Vec<String>;
    fn load_class(&self, class_descriptor: &str) -> Option<Rc<LoadedClass>>;
    fn ensure_class_initialized(
        &self,
        class_descriptor: &str,
        depth: usize,
    ) -> Result<ClassInitializationResult>;
    fn discard_parked_execution(&self, execution: &DexParkedExecution);
    fn complete_parked_current_thread(
        &self,
        execution: DexParkedExecution,
        depth: usize,
    ) -> Result<()>;
    fn append_parked_invoke_exact_void(
        &self,
        execution: &mut DexParkedExecution,
        method: DexMethodId,
        arguments: Vec<DexValue>,
    );
    fn append_parked_invoke_builtin_void(
        &self,
        execution: &mut DexParkedExecution,
        method: DexMethodId,
        invocation: DexInvocation,
    );
    fn describe_uncaught_throw(&self, exception: &DexValue) -> String;
    fn method_id(&self, dex_file_index: usize, method_index: u32) -> Result<Rc<DexMethodId>>;
    fn enum_name_value(&self, value: &DexValue) -> Option<String>;
    fn enum_value_by_name(&self, descriptor: &str, name: &str) -> Option<DexValue>;
    fn initialize_enum(&self, invocation: &DexInvocation) -> Option<()>;
    fn enum_compare_to(&self, arguments: &[DexValue]) -> Option<i32>;
    fn enum_ordinal(&self, invocation: &DexInvocation) -> Option<i32>;
    fn enum_name(&self, invocation: &DexInvocation) -> Option<String>;
    fn clone_array_object(&self, invocation: &DexInvocation) -> Option<DexValue>;
    fn future_task_get(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult>;
    fn future_task_run(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult>;
    fn value_uses_direct_map_key_only(&self, value: &DexValue) -> bool;

    fn display_size(&self) -> DisplaySize;
    fn config(&self) -> &FenestraConfig;
    fn cached_apk(&self) -> Option<&std::sync::Arc<crate::apk::CachedApk>>;
    fn package_name(&self) -> Option<&str>;
    fn installed_package(
        &self,
        package_name: &str,
    ) -> Option<&crate::install::InstalledPackageArtifact>;
    fn installed_packages(&self) -> &[crate::install::InstalledPackageArtifact];
    fn process_uid(&self) -> i32;
    fn start_package_vm(&self, package_name: &str) -> Result<Option<Rc<dyn FrameworkVm>>>;
    fn shared(&self) -> Option<Rc<dyn FrameworkVm>>;
    fn bootstrap_process_name(&self) -> String;
    fn guest_filesystem(&self) -> Option<&GuestFilesystem>;
    fn external_storage_policy(&self) -> &ExternalStoragePolicy;
    fn default_private_storage(&self) -> PrivateStorageKind;
    fn resources(&self) -> Option<&[u8]>;
    fn resource_table(&self) -> Option<&std::sync::Arc<crate::resource_table::ResourceTable>>;
    fn dex_files(&self) -> &[DexFile];
    fn manifest_providers(&self) -> &[crate::manifest::Provider];
    fn manifest_services(&self) -> &[crate::manifest::Service];
    fn manifest_receivers(&self) -> &[crate::manifest::Service];
    fn activity_parent_name(&self, class_descriptor: &str) -> Option<&str>;
    fn manifest_application_meta_data(&self) -> &[crate::manifest::MetaDataEntry];
    fn application_theme(&self) -> Option<u32>;
    fn network_security_config(&self) -> Option<u32>;
    fn application_label(&self) -> Option<u32>;
    fn activity_theme(&self, class_descriptor: &str) -> Option<u32>;
    fn activity_label(&self, class_descriptor: &str) -> Option<u32>;
    fn resource_identifier(&self, name: &str, def_type: &str, def_package: &str) -> i32;
    fn resolve_resource_value(&self, resource_id: u32) -> Result<Option<ResourceValue>>;
    fn resolve_resource_file(&self, resource_id: u32) -> Result<Option<ResourceFile>>;
    fn resource_resolution_config(&self) -> ResourceResolutionConfig;
    fn prepare_entrypoint_initial_arguments(
        &self,
        resolved: &ResolvedMethod,
    ) -> Result<Option<Vec<DexValue>>>;
    fn ensure_application_initialized(&self, depth: usize) -> Result<()>;
    fn active_context_value(&self) -> DexValue;
    fn application_value(&self) -> DexValue;
    #[cfg(test)]
    fn test_app_data_dir(&self) -> Option<&Path>;
    #[cfg(test)]
    fn app_device_data_dir(&self) -> Option<&Path>;
}
