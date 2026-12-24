use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::apk::{ApkArchive, CachedApk};
#[cfg(test)]
use crate::binary_xml::{self, XmlEvent};
use crate::config::{DisplaySize, FenestraConfig};
use crate::dex::{
    self, DexClassDef, DexCodeItem, DexEncodedMethod, DexFieldId, DexFile, DexMethodId,
};
use crate::dex_interpreter::{
    self, DexArrayLength, DexArrayRead, DexArrayWrite, DexCheckCastResult, DexClassAccess,
    DexExecutionResult, DexFieldAccess, DexFieldWrite, DexFilledNewArray, DexFrame,
    DexGeneratedException, DexInstanceOf, DexInvocation, DexInvocationFrame, DexInvocationHandler,
    DexInvocationRegisters, DexInvocationResult, DexInvokeKind, DexNewArray, DexNewInstance,
    DexObjectRef, DexParkedExecution, DexParkedStep, DexPendingResult, DexStaticFieldAccess,
    DexStaticFieldReadResult, DexStaticFieldWrite, DexStaticFieldWriteResult, DexStringAccess,
    DexTypeCheck, DexValue, RegTag,
};
use crate::error::{FenestraError, Result};
use crate::external_storage::ExternalStoragePolicy;
use crate::framework::android::app::service::ServiceBindOutcome;
use crate::framework::android::os::handler::{handler_callback_field, looper_thread_field};
use crate::input::InputKey;
use crate::manifest;
use crate::resource_table::{self, ResourceFile, ResourceTable, ResourceValue};
use crate::trace;

mod bootstrap_fields;
mod builtins;
mod collector;
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
mod dex3oat_bridge;
mod fast_builtins;
mod framework_bridge;
mod heap;
mod host_actions;
mod invocation;
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
mod jit_trampolines;
mod legacy_r8_fields;
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
use vm_heap::{
    JitFieldCacheSlot, JitHeapView, JitInvokeCacheSlot, JitInvokeCacheTarget,
    DIRECT_INVOKE_MAX_ARGS, INVOKE_CACHE_DIRECT, INVOKE_CACHE_EMPTY, INVOKE_CACHE_FAST_BUILTIN,
    INVOKE_CACHE_NOOP_VOID, INVOKE_CACHE_NULL_ASSERT,
};
mod method_filters;
mod missing_support;
mod model;
mod runtime;
mod vm;
mod vm_heap;

#[cfg(test)]
use crate::framework::android::content::res::impls::*;
use crate::framework::android::os::impls::*;
#[cfg(test)]
use crate::framework::android::view::impls::helpers::*;
use crate::framework::bootstrap::*;
use crate::framework::constants::*;
use crate::framework::helpers::*;
use crate::framework::java::lang::primitives_impl::*;
#[cfg(test)]
use crate::framework::java::lang::reflect_impl::*;
#[cfg(test)]
use crate::framework::java::text::impls::*;
use crate::framework::java::util::impls::*;
use crate::framework::vm::{FrameworkVm, MainLoopDispatchResult};
use bootstrap_fields::*;
use heap::*;
use invocation::*;
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
use jit_trampolines::*;
use method_filters::*;
pub use model::*;
use runtime::*;
use vm::*;

type MethodCacheKey = u64;

const MAX_PARKED_THREAD_WAIT_PASSES: usize = 100_000;

fn method_cache_key(dex_file_index: usize, method_index: u32) -> MethodCacheKey {
    ((dex_file_index as u64) << 32) | u64::from(method_index)
}

// cite: art class_linker.cc#FieldTypeOrderFromFirstDescriptorCharacter
fn runtime_field_type_order(type_descriptor: &str) -> u8 {
    match type_descriptor.as_bytes().first() {
        Some(b'L') | Some(b'[') => 0,
        Some(b'J') => 1,
        Some(b'D') => 2,
        Some(b'I') => 3,
        Some(b'F') => 4,
        Some(b'C') => 5,
        Some(b'S') => 6,
        Some(b'Z') => 7,
        Some(b'B') => 8,
        _ => 0,
    }
}

pub fn run_dex_method(apk_path: &Path, class_name: &str, method_name: &str) -> Result<()> {
    let program = DexProgram::load(apk_path)?;
    let class_descriptor = normalize_class_name(class_name);
    let resolved = program.resolve_named_method(&class_descriptor, method_name)?;
    let initial_arguments = program.prepare_entrypoint_initial_arguments(&resolved)?;

    let result =
        program.execute_method(Some(apk_path), &resolved, initial_arguments.as_deref(), 0)?;
    if let DexExecutionResult::Parked(execution) = &result {
        program.discard_parked_execution(execution);
        return Err(FenestraError::new(format!(
            "DEX entrypoint parked without a guest-thread scheduler\nclass: {class_descriptor}\nmethod: {method_name}"
        )));
    }
    println!("DEX result");
    println!("  {result}");

    Ok(())
}

pub(crate) struct ActivityRuntimeLaunchSpec {
    pub(crate) apk_path: PathBuf,
    pub(crate) apk: Option<std::sync::Arc<CachedApk>>,
    pub(crate) activity_name: String,
    pub(crate) runtime_dir: Option<PathBuf>,
    pub(crate) app_data_dir: Option<PathBuf>,
    pub(crate) app_device_data_dir: Option<PathBuf>,
    pub(crate) shared_storage_dir: Option<PathBuf>,
    pub(crate) manifest: Option<manifest::AndroidManifest>,
    pub(crate) resources: Option<std::sync::Arc<ResourceTable>>,
    pub(crate) config: FenestraConfig,
    pub(crate) installed_packages: Vec<crate::install::InstalledPackageArtifact>,
}

pub(crate) fn start_activity_on_create_runtime(
    spec: ActivityRuntimeLaunchSpec,
) -> Result<DexActivityRuntime> {
    let program = {
        let _span = trace::span("runtime", "load DEX program");
        let mut program = DexProgram::load_from_launch_spec(
            &spec.apk_path,
            spec.apk,
            spec.runtime_dir.as_deref(),
            spec.app_data_dir.as_deref(),
            spec.app_device_data_dir.as_deref(),
            spec.shared_storage_dir.as_deref(),
            spec.manifest,
            spec.resources,
            spec.config,
        )?;
        program.installed_packages = spec.installed_packages;
        program.into_shared()
    };
    let class_descriptor = normalize_class_name(&spec.activity_name);
    let started = {
        let _span = trace::span("runtime", "run Activity.onCreate lifecycle");
        program
            .fw()
            .start_activity_on_create(&class_descriptor, None, 0)?
    };

    Ok(DexActivityRuntime {
        program,
        class_descriptor: started.class_descriptor,
        method_signature: started.method_signature,
        result: started.result,
        last_view_snapshot: std::cell::RefCell::new(None),
    })
}

pub(crate) struct ServiceBindReport {
    pub(crate) package: String,
    pub(crate) service: String,
    pub(crate) outcome: ServiceBindOutcome,
    pub(crate) transact: Option<crate::framework::android::os::binder_proxy::HostTransactReply>,
    pub(crate) then: Option<crate::framework::android::os::binder_proxy::HostTransactReply>,
    pub(crate) callbacks: Vec<(i32, crate::framework::state::ParcelData)>,
}

pub(crate) struct HostTransact<'a> {
    pub(crate) then: Option<(i32, &'a str)>,
    pub(crate) code: i32,
    pub(crate) parcel_script: Option<&'a str>,
    pub(crate) client_package: Option<&'a str>,
}

// cite: frameworks-base ComputerEngine.java#queryIntentServicesInternal
pub(crate) fn bind_service_by_action(
    prefix: &crate::prefix::FenestraPrefix,
    action: &str,
    transact: Option<&HostTransact<'_>>,
) -> Result<Option<ServiceBindReport>> {
    let installed = crate::install::list_installed(prefix)?;
    let mut matched = None;
    for artifact in &installed {
        let Some(app_dir) = artifact.source_apk.parent() else {
            continue;
        };
        let context =
            load_apk_manifest_context(&artifact.source_apk, Some(&app_dir.join("runtime")))?;
        if let Some(service) = context.services.iter().find(|service| {
            service.enabled != Some(false) && service.actions.iter().any(|name| name == action)
        }) {
            matched = Some((artifact, service.name.clone()));
            break;
        }
    }
    let Some((artifact, service_name)) = matched else {
        return Ok(None);
    };

    let mut client = DexProgram::with_resource_table_and_config(
        Vec::new(),
        transact
            .and_then(|request| request.client_package)
            .map(str::to_owned),
        None,
        None,
        None,
        None,
        None,
        FenestraConfig::load_or_create(prefix)?,
    );
    client.installed_packages = installed.clone();
    let client = client.into_shared();
    let Some(service_vm) = client.start_package_vm(&artifact.package_name)? else {
        return Ok(None);
    };
    let outcome = crate::framework::android::app::service::bind_service_by_name(
        &*service_vm,
        &artifact.package_name,
        &service_name,
        action,
    )?;
    pump_service_vm(&*service_vm)?;
    let reply = match (&outcome, transact) {
        (
            ServiceBindOutcome::Bound {
                binder,
                interface_descriptor,
                ..
            },
            Some(request),
        ) => {
            let data = crate::parcel_script::build_parcel(
                &*client,
                interface_descriptor.as_deref(),
                request.parcel_script.unwrap_or("token"),
            )?;
            crate::framework::android::os::binder_proxy::transact_from_host(
                &*client,
                &*service_vm,
                binder,
                request.code,
                &data,
            )?
        }
        _ => None,
    };
    pump_service_vm(&*service_vm)?;
    let then = match (transact.and_then(|request| request.then), &reply) {
        (Some((code, script)), Some(_)) => {
            let handle = client
                .framework()
                .parcel
                .borrow()
                .host_inbox
                .iter()
                .find_map(|(inbox_code, parcel)| {
                    (*inbox_code == POST_INIT_COMPLETE_CODE)
                        .then(|| post_init_complete_binder_handle(parcel))
                        .flatten()
                });
            match handle {
                Some(handle) => {
                    let data = crate::parcel_script::build_parcel(&*client, None, script)?;
                    crate::framework::android::os::binder_proxy::transact_handle_from_host(
                        &*client, handle, code, &data,
                    )?
                }
                None => None,
            }
        }
        _ => None,
    };
    pump_service_vm(&*service_vm)?;
    let callbacks = std::mem::take(&mut client.framework().parcel.borrow_mut().host_inbox);
    Ok(Some(ServiceBindReport {
        package: artifact.package_name.clone(),
        service: service_name,
        outcome,
        transact: reply,
        then,
        callbacks,
    }))
}

const HOST_PUMP_ROUNDS: usize = 16;

// cite: frameworks-base ActivityThread.java#handleBindService
// cite: frameworks-base Looper.java#loop
fn pump_service_vm(service_vm: &dyn crate::framework::vm::FrameworkVm) -> Result<()> {
    for _ in 0..HOST_PUMP_ROUNDS {
        let threads = service_vm.pump_pending_threads(0)?;
        let tasks = service_vm.dispatch_pending_main_loop(0, 0, 0)?;
        if !threads && tasks == 0 {
            break;
        }
    }
    Ok(())
}

// cite: GmsCore IGmsCallbacks.aidl#onPostInitComplete
const POST_INIT_COMPLETE_CODE: i32 = 1;

// cite: GmsCore IGmsCallbacks.aidl#onPostInitComplete
// cite: frameworks-native Parcel.cpp#readInterfaceToken
fn post_init_complete_binder_handle(callback: &crate::framework::state::ParcelData) -> Option<i32> {
    let mut parcel = callback.clone();
    parcel.set_position(0);
    for _ in 0..3 {
        parcel.read_i32();
    }
    parcel.read_string()?;
    parcel.read_i32();
    match parcel.read_strong_binder()? {
        crate::framework::state::StrongBinder::Handle(handle) => Some(handle),
        _ => None,
    }
}

impl DexActivityRuntime {
    pub fn activity_start(&self) -> DexActivityStart {
        let active = self.program.fw().active_activity_start();

        DexActivityStart {
            class_descriptor: active
                .as_ref()
                .map(|activity| activity.class_descriptor.clone())
                .unwrap_or_else(|| self.class_descriptor.clone()),
            method_signature: active
                .as_ref()
                .map(|activity| activity.method_signature.clone())
                .unwrap_or_else(|| self.method_signature.clone()),
            result: active
                .map(|activity| activity.result)
                .unwrap_or_else(|| self.result.clone()),
            view_snapshot: self.program.fw().view_snapshot(),
            resources: self.program.resources.clone(),
        }
    }

    #[cfg(test)]
    pub fn view_snapshot(&self) -> DexViewSnapshot {
        self.program.fw().view_snapshot()
    }

    pub fn click_view_id(&self, view_id: i32) -> Result<i32> {
        self.program.fw().perform_view_click_by_id(view_id, 0)
    }

    pub fn long_click_view_id(&self, view_id: i32) -> Result<i32> {
        self.program.fw().perform_view_long_click_by_id(view_id, 0)
    }

    pub fn click_preference(&self, preference_key: &str) -> Result<i32> {
        self.program
            .fw()
            .perform_preference_click(preference_key, 0)
    }

    pub fn click_touch(&self, x: u32, y: u32) -> Result<i32> {
        self.program
            .fw()
            .perform_runtime_view_touch(x as f32, y as f32, 0)
    }

    pub fn touch_hold(&self, x: u32, y: u32, hold_ms: u64) -> Result<i32> {
        self.program
            .fw()
            .perform_runtime_view_touch_hold(x as f32, y as f32, hold_ms, 0)
    }

    pub fn touch_swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<i32> {
        self.program.fw().perform_runtime_view_swipe(
            start.0 as f32,
            start.1 as f32,
            end.0 as f32,
            end.1 as f32,
            duration_ms,
            steps,
            0,
        )
    }

    pub fn dispatch_host_input(
        &self,
        event: crate::input::HostInputEvent,
    ) -> Result<crate::input::InputDispatchOutcome> {
        crate::input_dispatcher::dispatch_host_input(self.program.fw(), &event, 0)
    }

    pub fn focus_view(&self, view_id: i32) -> Result<i32> {
        self.program.fw().focus_view_by_id(view_id)
    }

    pub fn key_input(&self, characters: &str, key: InputKey) -> Result<i32> {
        self.program.fw().handle_key_input(characters, key, 0)
    }

    pub fn click_dialog_button(&self, dialog_index: usize, button_index: usize) -> Result<i32> {
        self.program
            .fw()
            .click_dialog_button(dialog_index, button_index)
    }

    pub fn click_dialog_item(&self, dialog_index: usize, item_index: usize) -> Result<i32> {
        self.program
            .fw()
            .click_dialog_item(dialog_index, item_index, 0)
    }

    pub fn close_window(&self) -> Result<()> {
        self.program.fw().stop_active_activity(0)
    }

    pub fn take_host_actions(&self) -> Vec<DexHostAction> {
        self.program.take_host_actions()
    }

    pub fn register_view_text(&self, view_id: i32, text: &str) -> Result<()> {
        // cite: frameworks-base TextView.java#TextView_text
        if self.program.fw().view_text(view_id)?.is_some() {
            return Ok(());
        }

        self.program.fw().write_view_text(view_id, text)
    }

    pub fn register_view_visibility(&self, view_id: i32, visibility: i32) -> Result<()> {
        self.program
            .fw()
            .write_view_visibility_value(view_id, visibility)
    }

    pub fn view_text(&self, view_id: i32) -> Result<Option<String>> {
        self.program.fw().view_text(view_id)
    }

    #[cfg_attr(not(target_os = "emscripten"), allow(dead_code))]
    pub fn activity_overlays(&self) -> Vec<DexActivityOverlay> {
        self.program.fw().activity_overlays()
    }

    #[cfg_attr(not(target_os = "emscripten"), allow(dead_code))]
    pub fn dialog_overlays(&self) -> Vec<DexDialogOverlay> {
        self.program.fw().dialog_overlays()
    }

    pub fn dialog_content_layouts(&self) -> Vec<i32> {
        self.program.fw().dialog_content_layouts()
    }

    pub fn preference_snapshot(&self) -> Vec<DexPreferenceSnapshot> {
        self.program.fw().preference_snapshot()
    }

    pub fn dispatch_view_tree_draw_listeners(&self) -> Result<usize> {
        self.program.fw().dispatch_view_tree_draw_listeners(0)
    }

    pub fn pump_ui_thread(&self, width: u32, height: u32) -> Result<DexUiPumpResult> {
        self.pump_ui_thread_with_budget(width, height, MAX_UI_THREAD_PUMP_PASSES, None)
    }

    pub fn pump_ui_thread_with_budget(
        &self,
        width: u32,
        height: u32,
        max_passes: usize,
        max_work_items_per_pass: Option<usize>,
    ) -> Result<DexUiPumpResult> {
        // cite: frameworks-base View.java#updateDisplayListIfDirty
        let before = self.last_view_snapshot.borrow_mut().take();
        let dispatch = self.program.dispatch_pending_main_loop_with_budget(
            width,
            height,
            0,
            max_passes,
            max_work_items_per_pass,
        )?;
        let view_snapshot_changed = if dispatch.dispatched == 0 && before.is_some() {
            *self.last_view_snapshot.borrow_mut() = before;
            false
        } else {
            let after = self.program.fw().view_snapshot();
            let changed = before.as_ref().map_or(true, |before| before != &after);
            *self.last_view_snapshot.borrow_mut() = Some(after);
            changed
        };
        let runtime = &self.program.runtime;
        let pending_non_frame_work = runtime.has_pending_non_frame_main_work();
        let pending_main_work = runtime.has_pending_main_work();

        Ok(DexUiPumpResult {
            dispatched: dispatch.dispatched,
            view_snapshot_changed,
            pending_non_frame_work,
            pending_main_work,
            work_budget_exhausted: dispatch.work_budget_exhausted,
        })
    }

    pub fn register_declared_on_click_handler(
        &self,
        view_id: i32,
        method_name: &str,
    ) -> Result<()> {
        self.program
            .fw()
            .write_declared_on_click_handler(view_id, method_name)
    }

    pub fn set_frame_interval_nanos(&self, frame_interval_nanos: i64) {
        self.program
            .runtime
            .set_frame_interval_nanos(frame_interval_nanos);
    }

    pub fn advance_frame_clock(&self, skipped_intervals: i64) {
        self.program.runtime.begin_driven_frame(skipped_intervals);
    }

    pub fn finish_driven_frame(&self) {
        self.program.runtime.finish_driven_frame();
        self.program.collect_garbage_if_due();
    }

    pub fn wants_frames(&self) -> bool {
        let runtime = &self.program.runtime;
        runtime.has_pending_main_work()
            || runtime.has_delayed_handler_posts()
            || runtime.has_active_gl_surface_work()
            || runtime.has_video_work()
    }

    pub fn main_thread_idle(&self) -> bool {
        self.program.runtime.main_thread_is_idle()
    }

    pub fn next_wake_delay_millis(&self) -> Option<i64> {
        self.program.runtime.next_wake_delay_millis()
    }
}

struct DexProgram {
    strict_missing: bool,
    dex_files: Vec<DexFile>,
    package_name: Option<String>,
    installed_packages: Vec<crate::install::InstalledPackageArtifact>,
    shared_self: RefCell<std::rc::Weak<DexProgram>>,
    target_sdk_version: i32,
    external_storage_policy: ExternalStoragePolicy,
    application_class_descriptor: Option<String>,
    activity_themes: HashMap<String, u32>,
    application_theme: Option<u32>,
    network_security_config: Option<u32>,
    activity_labels: HashMap<String, u32>,
    activity_parents: HashMap<String, String>,
    application_label: Option<u32>,
    manifest_providers: Vec<crate::manifest::Provider>,
    manifest_services: Vec<crate::manifest::Service>,
    manifest_receivers: Vec<crate::manifest::Service>,
    manifest_application_meta_data: Vec<crate::manifest::MetaDataEntry>,
    apk: Option<std::sync::Arc<CachedApk>>,
    #[cfg(test)]
    _test_app_data_dir: Option<PathBuf>,
    #[cfg(test)]
    app_device_data_dir: Option<PathBuf>,
    default_private_storage: crate::guest_filesystem::PrivateStorageKind,
    guest_filesystem: Option<crate::guest_filesystem::GuestFilesystem>,
    resources: Option<std::sync::Arc<ResourceTable>>,
    config: FenestraConfig,
    caches: RefCell<DexRuntimeCaches>,
    runtime: DexRuntimeState,
    object_class_view: Box<std::cell::UnsafeCell<crate::dex_interpreter::ObjectClassView>>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    jit_cache: RefCell<crate::jit::JitCache>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    jit_heap_view: Box<std::cell::UnsafeCell<JitHeapView>>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    aot_cache_path: Option<PathBuf>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    aot_dex_checksum: u64,
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
impl Drop for DexProgram {
    fn drop(&mut self) {
        if let Some(path) = self.aot_cache_path.as_deref() {
            self.jit_cache.borrow_mut().save_aot_cache(
                path,
                self.aot_dex_checksum,
                Self::object_method_abi(),
            );
        }
    }
}

impl DexProgram {
    #[allow(dead_code)]
    pub(in crate::dex_run) fn fw(&self) -> &dyn crate::framework::vm::FrameworkVm {
        self
    }

    pub(in crate::dex_run) fn descriptor_matches_type(
        &self,
        value_descriptor: &str,
        target_descriptor: &str,
    ) -> bool {
        self.fw()
            .descriptor_matches_type(value_descriptor, target_descriptor)
    }

    pub(in crate::dex_run) fn value_matches_type(
        &self,
        value: &DexValue,
        target_descriptor: &str,
    ) -> bool {
        self.fw().value_matches_type(value, target_descriptor)
    }

    pub(in crate::dex_run) fn display_size(&self) -> DisplaySize {
        self.config.display_size()
    }

    fn resource_resolution_config(&self) -> resource_table::ResourceResolutionConfig {
        let display_size = self.display_size();
        let ui_mode = self
            .runtime
            .framework
            .resources
            .borrow()
            .current_ui_mode
            .unwrap_or_else(|| self.config.android_configuration_ui_mode());
        resource_table::ResourceResolutionConfig::android_with_display(
            BOOTSTRAP_ANDROID_SDK_INT as u16,
            ui_mode,
            display_size.width() as u16,
            display_size.height() as u16,
        )
    }

    #[cfg(test)]
    fn new(dex_files: Vec<DexFile>) -> Self {
        Self::with_package_name(dex_files, None)
    }

    #[cfg(test)]
    fn with_package_name(dex_files: Vec<DexFile>, package_name: Option<String>) -> Self {
        Self::with_resource_context(dex_files, package_name, None, None, None, None)
    }

    #[cfg(test)]
    fn with_config(dex_files: Vec<DexFile>, config: FenestraConfig) -> Self {
        Self::with_resource_context_and_config(dex_files, None, None, None, None, None, config)
    }

    #[cfg(test)]
    fn with_application_class_descriptor(
        dex_files: Vec<DexFile>,
        application_class_descriptor: Option<String>,
    ) -> Self {
        Self::with_resource_context(
            dex_files,
            None,
            application_class_descriptor,
            None,
            None,
            None,
        )
    }

    #[cfg(test)]
    fn with_app_data_dir(dex_files: Vec<DexFile>, app_data_dir: PathBuf) -> Result<Self> {
        let program =
            Self::with_resource_context(dex_files, None, None, None, Some(app_data_dir), None);
        program.fw().load_persisted_shared_preferences()?;

        Ok(program)
    }

    #[cfg(test)]
    fn with_guest_filesystem(
        dex_files: Vec<DexFile>,
        package_name: &str,
        app_data_dir: PathBuf,
        shared_storage_dir: PathBuf,
    ) -> Result<Self> {
        let app_device_data_dir = app_data_dir
            .parent()
            .ok_or_else(|| FenestraError::new("app data directory has no app parent"))?
            .join("data_de");
        fs::create_dir_all(&app_device_data_dir).map_err(|error| {
            FenestraError::with_source(
                format!(
                    "failed to create device-protected app data directory `{}`",
                    app_device_data_dir.display()
                ),
                error,
            )
        })?;
        let mut program = Self::with_resource_context(
            dex_files,
            Some(package_name.to_owned()),
            None,
            None,
            Some(app_data_dir.clone()),
            None,
        );
        program.app_device_data_dir = Some(app_device_data_dir.clone());
        program.guest_filesystem = Some(crate::guest_filesystem::GuestFilesystem::new(
            package_name,
            app_data_dir,
            app_device_data_dir,
            shared_storage_dir,
        )?);
        program.fw().load_persisted_shared_preferences()?;

        Ok(program)
    }

    #[cfg(test)]
    fn with_guest_filesystem_and_external_storage_policy(
        dex_files: Vec<DexFile>,
        package_name: &str,
        app_data_dir: PathBuf,
        shared_storage_dir: PathBuf,
        external_storage_policy: ExternalStoragePolicy,
    ) -> Result<Self> {
        let mut program =
            Self::with_guest_filesystem(dex_files, package_name, app_data_dir, shared_storage_dir)?;
        program.external_storage_policy = external_storage_policy;

        Ok(program)
    }

    #[cfg(test)]
    fn with_resource_context(
        dex_files: Vec<DexFile>,
        package_name: Option<String>,
        application_class_descriptor: Option<String>,
        apk_path: Option<PathBuf>,
        _app_data_dir: Option<PathBuf>,
        resources: Option<Vec<u8>>,
    ) -> Self {
        Self::with_resource_context_and_config(
            dex_files,
            package_name,
            application_class_descriptor,
            apk_path,
            _app_data_dir,
            resources,
            FenestraConfig::default(),
        )
    }

    #[cfg(test)]
    fn with_resource_context_and_config(
        dex_files: Vec<DexFile>,
        package_name: Option<String>,
        application_class_descriptor: Option<String>,
        apk_path: Option<PathBuf>,
        app_data_dir: Option<PathBuf>,
        resources: Option<Vec<u8>>,
        config: FenestraConfig,
    ) -> Self {
        let resources = resources.map(|bytes| {
            std::sync::Arc::new(
                ResourceTable::parse(bytes).expect("test resources.arsc should parse"),
            )
        });
        let apk = apk_path
            .as_deref()
            .and_then(|path| CachedApk::open_with_resources(path, resources.clone()).ok());
        Self::with_resource_table_and_config(
            dex_files,
            package_name,
            application_class_descriptor,
            apk,
            None,
            app_data_dir,
            resources,
            config,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn with_resource_table_and_config(
        dex_files: Vec<DexFile>,
        package_name: Option<String>,
        application_class_descriptor: Option<String>,
        apk: Option<std::sync::Arc<CachedApk>>,
        runtime_dir: Option<&Path>,
        app_data_dir: Option<PathBuf>,
        resources: Option<std::sync::Arc<ResourceTable>>,
        config: FenestraConfig,
    ) -> Self {
        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        let (aot_cache_path, aot_dex_checksum) = if jit_dispatch_enabled()
            && !jit_cgdiff_enabled()
            && std::env::var_os("WD_NO_AOT_CACHE").is_none()
        {
            let checksum = compute_dex_aot_checksum(&dex_files);
            let path = aot_cache_dir(runtime_dir, app_data_dir.as_deref())
                .map(|dir| dir.join(format!("dex3oat_native_{checksum:016x}.wart")));
            (path, checksum)
        } else {
            (None, 0)
        };
        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        let mut initial_jit_cache = crate::jit::JitCache::new();
        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        if let Some(path) = aot_cache_path.as_deref() {
            initial_jit_cache.enable_aot_recording();
            let _span = trace::stat_span("perf", "jit load native aot cache");
            initial_jit_cache.load_aot_cache(path, aot_dex_checksum, Self::object_method_abi());
        }
        let program = Self {
            strict_missing: crate::missing::strict_enabled(),
            dex_files,
            package_name,
            installed_packages: Vec::new(),
            shared_self: RefCell::new(std::rc::Weak::new()),
            target_sdk_version: BOOTSTRAP_ANDROID_SDK_INT,
            external_storage_policy: ExternalStoragePolicy::restricted(BOOTSTRAP_ANDROID_SDK_INT),
            application_class_descriptor,
            activity_themes: HashMap::new(),
            application_theme: None,
            network_security_config: None,
            activity_labels: HashMap::new(),
            activity_parents: HashMap::new(),
            application_label: None,
            manifest_providers: Vec::new(),
            manifest_services: Vec::new(),
            manifest_receivers: Vec::new(),
            manifest_application_meta_data: Vec::new(),
            apk,
            #[cfg(test)]
            _test_app_data_dir: app_data_dir,
            #[cfg(test)]
            app_device_data_dir: None,
            default_private_storage:
                crate::guest_filesystem::PrivateStorageKind::CredentialProtected,
            guest_filesystem: None,
            resources,
            config,
            caches: RefCell::new(DexRuntimeCaches::default()),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_cache: RefCell::new(initial_jit_cache),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_heap_view: Box::new(std::cell::UnsafeCell::new(JitHeapView::default())),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            aot_cache_path,
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            aot_dex_checksum,
            runtime: DexRuntimeState::new(),
            object_class_view: Box::new(std::cell::UnsafeCell::new(
                crate::dex_interpreter::ObjectClassView::default(),
            )),
        };

        {
            let mut heap = program.runtime.heap.borrow_mut();
            let class_view = program.object_class_view.get();
            heap.instance_fields.attach_object_class_view(class_view);
            heap.array_entries.attach_object_class_view(class_view);
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            {
                let view = program.jit_heap_view.get();
                heap.attach_jit_heap_view(view);
                heap.instance_fields.attach_jit_heap_view(view);
                heap.array_entries.attach_jit_heap_view(view);
            }
        }
        program.apply_configured_frame_interval();
        program.fw().write_bootstrap_configuration_fields();

        program
    }

    fn apply_configured_frame_interval(&self) {
        if let crate::config::FenestraFrameRate::Fixed { frames_per_second } =
            self.config.frame_rate()
        {
            let interval_nanos =
                crate::frame_clock::frame_interval_nanos_for_fps(frames_per_second);
            self.runtime.set_frame_interval_nanos(interval_nanos);
        }
    }

    fn load_class(&self, class_descriptor: &str) -> Option<Rc<LoadedClass>> {
        if let Some(cached) = self
            .caches
            .borrow()
            .class_defs
            .get(class_descriptor)
            .cloned()
        {
            return cached;
        }

        // cite: libcore ClassLoader.java#loadClass
        // cite: art class_linker.cc#ClassLinker::FindClassInBaseDexClassLoader
        let class_def = if is_bootstrap_class_descriptor(class_descriptor) {
            None
        } else {
            self.dex_files
                .iter()
                .enumerate()
                .find_map(|(dex_file_index, dex_file)| {
                    dex_file
                        .find_class(class_descriptor)
                        .cloned()
                        .map(|class_def| LoadedClass {
                            dex_file_index,
                            class_def,
                        })
                })
                .map(Rc::new)
        };

        self.caches
            .borrow_mut()
            .class_defs
            .insert(class_descriptor.to_owned(), class_def.clone());

        class_def
    }

    fn code_item(&self, resolved: &ResolvedMethod) -> Result<Rc<CachedCodeItem>> {
        let key = CodeItemKey {
            dex_file_index: resolved.dex_file_index,
            code_offset: resolved.encoded_method.code_offset,
        };

        if let Some(code) = self.caches.borrow().code_items.get(&key).cloned() {
            return Ok(code);
        }

        let code = {
            let _span = trace::stat_span("perf", "dex parse code item");
            Rc::new(CachedCodeItem::new(
                self.dex_files[resolved.dex_file_index]
                    .parse_code_item(resolved.encoded_method.code_offset)
                    .map_err(|error| method_execution_error(resolved, error))?,
            ))
        };

        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        if let Some((compiled, meta)) = self
            .jit_cache
            .borrow()
            .preloaded_object(key.dex_file_index, key.code_offset)
        {
            *code.jit_obj.borrow_mut() = Some((compiled, meta));
            code.jit_state.set(JIT_STATE_COMPILED_OBJ);
        }

        self.caches
            .borrow_mut()
            .code_items
            .insert(key, Rc::clone(&code));

        Ok(code)
    }

    fn type_descriptor(&self, dex_file_index: usize, type_index: u32) -> Result<String> {
        Ok(self
            .dex_files
            .get(dex_file_index)
            .ok_or_else(|| FenestraError::new("dex file index out of range"))?
            .type_descriptor(type_index)?
            .to_owned())
    }

    fn field_id(&self, dex_file_index: usize, field_index: u32) -> Result<Rc<DexFieldId>> {
        if let Some(Some(field)) = self
            .caches
            .borrow()
            .field_ids
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(field_index as usize))
        {
            return Ok(Rc::clone(field));
        }

        let field = Rc::new(self.dex_files[dex_file_index].field(field_index)?.clone());
        let mut caches = self.caches.borrow_mut();
        if caches.field_ids.len() <= dex_file_index {
            caches.field_ids.resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.field_ids[dex_file_index];
        if per_dex.len() <= field_index as usize {
            per_dex.resize(field_index as usize + 1, None);
        }
        per_dex[field_index as usize] = Some(Rc::clone(&field));

        Ok(field)
    }

    fn method_id(&self, dex_file_index: usize, method_index: u32) -> Result<Rc<DexMethodId>> {
        if let Some(Some(method)) = self
            .caches
            .borrow()
            .method_ids
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(method_index as usize))
        {
            return Ok(Rc::clone(method));
        }

        let method = Rc::new(self.dex_files[dex_file_index].method(method_index)?.clone());
        let mut caches = self.caches.borrow_mut();
        if caches.method_ids.len() <= dex_file_index {
            caches.method_ids.resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.method_ids[dex_file_index];
        if per_dex.len() <= method_index as usize {
            per_dex.resize(method_index as usize + 1, None);
        }
        per_dex[method_index as usize] = Some(Rc::clone(&method));

        Ok(method)
    }

    fn method_proto_descriptor(&self, dex_file_index: usize, method_index: u32) -> Result<Rc<str>> {
        if let Some(Some(descriptor)) = self
            .caches
            .borrow()
            .method_proto_descriptors
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(method_index as usize))
        {
            return Ok(Rc::clone(descriptor));
        }
        let method = self.method_id(dex_file_index, method_index)?;
        let descriptor: Rc<str> = Rc::from(method.proto.descriptor());
        let mut caches = self.caches.borrow_mut();
        if caches.method_proto_descriptors.len() <= dex_file_index {
            caches
                .method_proto_descriptors
                .resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.method_proto_descriptors[dex_file_index];
        if per_dex.len() <= method_index as usize {
            per_dex.resize(method_index as usize + 1, None);
        }
        per_dex[method_index as usize] = Some(Rc::clone(&descriptor));
        Ok(descriptor)
    }

    fn field_inline_cache(&self, dex_file_index: usize, field_index: u32) -> Option<(u32, u16)> {
        self.caches
            .borrow()
            .field_inline_caches
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(field_index as usize).copied().flatten())
    }

    fn store_field_inline_cache(
        &self,
        dex_file_index: usize,
        field_index: u32,
        cache: Option<(u32, u16)>,
    ) {
        let mut caches = self.caches.borrow_mut();
        if caches.field_inline_caches.len() <= dex_file_index {
            caches
                .field_inline_caches
                .resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.field_inline_caches[dex_file_index];
        if per_dex.len() <= field_index as usize {
            per_dex.resize(field_index as usize + 1, None);
        }
        per_dex[field_index as usize] = cache;
    }

    fn read_stored_instance_field_ic(
        &self,
        dex_file_index: usize,
        field_index: u32,
        object: &DexValue,
        signature: &str,
    ) -> Option<DexValue> {
        let DexValue::Object(object_ref) = object else {
            return self.read_stored_instance_field_by_signature(object, signature);
        };
        let mut cache = self.field_inline_cache(dex_file_index, field_index);
        let before = cache;
        let value = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_field_cached(object_ref.id, signature, &mut cache);
        if cache != before {
            self.store_field_inline_cache(dex_file_index, field_index, cache);
        }
        value
    }

    fn read_stored_instance_field_resolved(
        &self,
        resolved: &ResolvedInstanceField,
        object: &DexValue,
    ) -> Result<Option<DexValue>> {
        let DexValue::Object(object_ref) = object else {
            return Ok(self.read_stored_instance_field_by_signature(object, &resolved.signature));
        };
        let Some(class_descriptor) = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_class_rc(object_ref.id)
        else {
            return Ok(None);
        };
        self.ensure_instance_class_layout(&class_descriptor)?;
        let Some(slot) = self.resolved_slot_for_class(resolved, &class_descriptor) else {
            return Ok(self
                .runtime
                .heap
                .borrow()
                .instance_fields
                .object_field(object_ref.id, &resolved.signature));
        };
        Ok(self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_field_slot(object_ref.id, slot))
    }

    fn write_stored_instance_field_ic(
        &self,
        dex_file_index: usize,
        field_index: u32,
        object: &DexValue,
        signature: &str,
        value: DexValue,
    ) -> bool {
        let DexValue::Object(object_ref) = object else {
            return self.write_stored_instance_field_by_signature(object, signature, value);
        };
        let mut cache = self.field_inline_cache(dex_file_index, field_index);
        let before = cache;
        self.runtime
            .heap
            .borrow_mut()
            .instance_fields
            .set_object_field_cached(object_ref.id, signature, value, &mut cache);
        if cache != before {
            self.store_field_inline_cache(dex_file_index, field_index, cache);
        }
        true
    }

    fn write_stored_instance_field_resolved(
        &self,
        resolved: &ResolvedInstanceField,
        object: &DexValue,
        value: DexValue,
    ) -> Result<bool> {
        let DexValue::Object(object_ref) = object else {
            return Ok(self.write_stored_instance_field_by_signature(
                object,
                &resolved.signature,
                value,
            ));
        };
        let Some(class_descriptor) = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_class_rc(object_ref.id)
        else {
            return Ok(false);
        };
        self.ensure_instance_class_layout(&class_descriptor)?;
        let Some(slot) = self.resolved_slot_for_class(resolved, &class_descriptor) else {
            let mut cache = None;
            self.runtime
                .heap
                .borrow_mut()
                .instance_fields
                .set_object_field_cached(object_ref.id, &resolved.signature, value, &mut cache);
            return Ok(true);
        };
        Ok(self
            .runtime
            .heap
            .borrow_mut()
            .instance_fields
            .set_object_field_slot(object_ref.id, slot, value))
    }

    fn resolved_slot_for_class(
        &self,
        resolved: &ResolvedInstanceField,
        class_descriptor: &str,
    ) -> Option<u16> {
        if class_descriptor == resolved.declaring_class {
            return Some(resolved.slot);
        }
        self.runtime
            .heap
            .borrow()
            .instance_fields
            .class_field_slot(class_descriptor, &resolved.signature)
            .map(|(_layout, slot)| slot)
    }

    fn field_id_and_signature(
        &self,
        dex_file_index: usize,
        field_index: u32,
    ) -> Result<(Rc<DexFieldId>, Rc<str>)> {
        if let Some(Some(signature)) = self
            .caches
            .borrow()
            .field_signatures_by_index
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(field_index as usize))
        {
            let field = self.field_id(dex_file_index, field_index)?;
            return Ok((field, Rc::clone(signature)));
        }

        let field = self.field_id(dex_file_index, field_index)?;
        let signature = self.field_signature(&field);
        let mut caches = self.caches.borrow_mut();
        if caches.field_signatures_by_index.len() <= dex_file_index {
            caches
                .field_signatures_by_index
                .resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.field_signatures_by_index[dex_file_index];
        if per_dex.len() <= field_index as usize {
            per_dex.resize(field_index as usize + 1, None);
        }
        per_dex[field_index as usize] = Some(Rc::clone(&signature));

        Ok((field, signature))
    }

    fn field_signature_by_index(&self, dex_file_index: usize, field_index: u32) -> Result<Rc<str>> {
        if let Some(Some(signature)) = self
            .caches
            .borrow()
            .field_signatures_by_index
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(field_index as usize))
        {
            return Ok(Rc::clone(signature));
        }

        let field = self.field_id(dex_file_index, field_index)?;
        let signature = self.field_signature(&field);
        let mut caches = self.caches.borrow_mut();
        if caches.field_signatures_by_index.len() <= dex_file_index {
            caches
                .field_signatures_by_index
                .resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.field_signatures_by_index[dex_file_index];
        if per_dex.len() <= field_index as usize {
            per_dex.resize(field_index as usize + 1, None);
        }
        per_dex[field_index as usize] = Some(Rc::clone(&signature));

        Ok(signature)
    }

    fn field_signature(&self, field: &DexFieldId) -> Rc<str> {
        if let Some(signature) = self.caches.borrow().field_signatures.get(field) {
            return Rc::clone(signature);
        }

        let signature: Rc<str> = match framework_field_declaring_class(field) {
            Some(declaring_class) => Rc::from(format!(
                "{}.{}:{}",
                declaring_class, field.name, field.type_descriptor
            )),
            None => Rc::from(field.display_signature()),
        };
        self.caches
            .borrow_mut()
            .field_signatures
            .insert(field.clone(), Rc::clone(&signature));

        signature
    }

    fn resolved_instance_field(
        &self,
        dex_file_index: usize,
        field_index: u32,
    ) -> Result<Option<Rc<ResolvedInstanceField>>> {
        if let Some(Some(resolved)) = self
            .caches
            .borrow()
            .resolved_instance_fields
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(field_index as usize))
        {
            return Ok(Some(Rc::clone(resolved)));
        }

        let (field, signature) = self.field_id_and_signature(dex_file_index, field_index)?;
        self.ensure_instance_class_layout(&field.class_descriptor)?;
        // cite: art class.cc#FindInstanceField
        let (declaring_class, resolved_signature, slot) = {
            let heap = self.runtime.heap.borrow();
            if let Some((_layout, slot)) = heap
                .instance_fields
                .class_field_slot(&field.class_descriptor, &signature)
            {
                (field.class_descriptor.clone(), signature, slot)
            } else {
                let mut found = None;
                let mut current = self.superclass_descriptor(&field.class_descriptor);
                let mut visited = Vec::new();
                while let Some(ancestor) = current {
                    if visited.contains(&ancestor) {
                        break;
                    }
                    visited.push(ancestor.clone());
                    let candidate_sig =
                        format!("{ancestor}.{}:{}", field.name, field.type_descriptor);
                    if let Some((_layout, slot)) = heap
                        .instance_fields
                        .class_field_slot(&field.class_descriptor, &candidate_sig)
                    {
                        found = Some((ancestor, Rc::from(candidate_sig), slot));
                        break;
                    }
                    current = self.superclass_descriptor(&ancestor);
                }
                let Some(found) = found else {
                    return Ok(None);
                };
                found
            }
        };
        let declaring_field = if declaring_class == field.class_descriptor {
            field.clone()
        } else {
            Rc::new(DexFieldId {
                class_descriptor: declaring_class.clone(),
                name: field.name.clone(),
                type_descriptor: field.type_descriptor.clone(),
            })
        };
        let access_flags = self
            .instance_field_access_flags(&declaring_field)
            .unwrap_or(0);
        let resolved = Rc::new(ResolvedInstanceField {
            declaring_class,
            type_descriptor: field.type_descriptor.clone(),
            access_flags,
            is_volatile: access_flags & DEX_ACC_VOLATILE != 0,
            slot,
            default_value: default_field_value(&field),
            field: declaring_field,
            signature: resolved_signature,
        });
        self.store_resolved_instance_field(dex_file_index, field_index, &resolved);
        Ok(Some(resolved))
    }

    fn store_resolved_instance_field(
        &self,
        dex_file_index: usize,
        field_index: u32,
        resolved: &Rc<ResolvedInstanceField>,
    ) {
        let mut caches = self.caches.borrow_mut();
        if caches.resolved_instance_fields.len() <= dex_file_index {
            caches
                .resolved_instance_fields
                .resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.resolved_instance_fields[dex_file_index];
        if per_dex.len() <= field_index as usize {
            per_dex.resize(field_index as usize + 1, None);
        }
        per_dex[field_index as usize] = Some(Rc::clone(resolved));
    }

    fn resolved_static_field(
        &self,
        dex_file_index: usize,
        field_index: u32,
    ) -> Result<Option<Rc<ResolvedStaticField>>> {
        if let Some(Some(resolved)) = self
            .caches
            .borrow()
            .resolved_static_fields
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(field_index as usize))
        {
            return Ok(Some(Rc::clone(resolved)));
        }

        let (field, _signature) = self.field_id_and_signature(dex_file_index, field_index)?;
        let mut visited = HashSet::new();
        let Some((resolved_field, resolved_signature, slot)) = self
            .resolve_static_field_in_hierarchy(
                &field.class_descriptor,
                &field.name,
                &field.type_descriptor,
                &mut visited,
            )?
        else {
            return Ok(None);
        };
        let access_flags = self.static_field_access_flags(&resolved_field).unwrap_or(0);
        let resolved_field_rc = Rc::new(resolved_field);
        let resolved = Rc::new(ResolvedStaticField {
            declaring_class: resolved_field_rc.class_descriptor.clone(),
            type_descriptor: resolved_field_rc.type_descriptor.clone(),
            access_flags,
            is_volatile: access_flags & DEX_ACC_VOLATILE != 0,
            slot,
            default_value: default_field_value(&resolved_field_rc),
            field: resolved_field_rc,
            signature: resolved_signature,
        });
        self.store_resolved_static_field(dex_file_index, field_index, &resolved);
        Ok(Some(resolved))
    }

    // cite: art class_linker.cc#ResolveField
    fn resolve_static_field_in_hierarchy(
        &self,
        class_descriptor: &str,
        name: &str,
        type_descriptor: &str,
        visited: &mut HashSet<String>,
    ) -> Result<Option<(DexFieldId, Rc<str>, u16)>> {
        if !visited.insert(class_descriptor.to_owned()) {
            return Ok(None);
        }
        self.ensure_static_class_layout(class_descriptor)?;
        let candidate = DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
        };
        let signature = self.field_signature(&candidate);
        if let Some(slot) = self
            .runtime
            .heap
            .borrow()
            .static_fields
            .class_field_slot(class_descriptor, &signature)
        {
            return Ok(Some((candidate, signature, slot)));
        }
        let Some(loaded_class) = self.load_class(class_descriptor) else {
            return Ok(None);
        };
        for interface in &loaded_class.class_def.interface_descriptors {
            if let Some(found) =
                self.resolve_static_field_in_hierarchy(interface, name, type_descriptor, visited)?
            {
                return Ok(Some(found));
            }
        }
        if let Some(superclass) = loaded_class.class_def.superclass_descriptor.as_deref() {
            return self.resolve_static_field_in_hierarchy(
                superclass,
                name,
                type_descriptor,
                visited,
            );
        }
        Ok(None)
    }

    fn store_resolved_static_field(
        &self,
        dex_file_index: usize,
        field_index: u32,
        resolved: &Rc<ResolvedStaticField>,
    ) {
        let mut caches = self.caches.borrow_mut();
        if caches.resolved_static_fields.len() <= dex_file_index {
            caches
                .resolved_static_fields
                .resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.resolved_static_fields[dex_file_index];
        if per_dex.len() <= field_index as usize {
            per_dex.resize(field_index as usize + 1, None);
        }
        per_dex[field_index as usize] = Some(Rc::clone(resolved));
    }

    fn ensure_instance_class_layout(&self, class_descriptor: &str) -> Result<()> {
        if self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .class_layout_defined(class_descriptor)
        {
            return Ok(());
        }

        let mut signatures = Vec::new();
        let mut visited = HashSet::new();
        self.collect_instance_layout_signatures(class_descriptor, &mut visited, &mut signatures)?;
        let mut runtime = self.runtime.heap.borrow_mut();
        if !runtime
            .instance_fields
            .class_layout_defined(class_descriptor)
        {
            runtime
                .instance_fields
                .define_class_layout(class_descriptor, &signatures);
        }
        Ok(())
    }

    fn collect_instance_layout_signatures(
        &self,
        class_descriptor: &str,
        visited: &mut HashSet<String>,
        signatures: &mut Vec<Rc<str>>,
    ) -> Result<()> {
        if !visited.insert(class_descriptor.to_owned()) {
            return Ok(());
        }
        let Some(loaded_class) = self.load_class(class_descriptor) else {
            return Ok(());
        };
        if let Some(superclass) = loaded_class.class_def.superclass_descriptor.as_deref() {
            self.collect_instance_layout_signatures(superclass, visited, signatures)?;
        }
        for encoded_field in &loaded_class.class_def.instance_fields {
            let field = self.field_id(loaded_class.dex_file_index, encoded_field.field_index)?;
            signatures.push(self.field_signature(&field));
        }
        Ok(())
    }

    fn instance_field_access_flags(&self, field: &DexFieldId) -> Option<u32> {
        let loaded_class = self.load_class(&field.class_descriptor)?;
        for encoded_field in &loaded_class.class_def.instance_fields {
            let Ok(candidate) =
                self.field_id(loaded_class.dex_file_index, encoded_field.field_index)
            else {
                continue;
            };
            if candidate.as_ref() == field {
                return Some(encoded_field.access_flags);
            }
        }
        None
    }

    fn read_stored_static_field_resolved(
        &self,
        resolved: &ResolvedStaticField,
    ) -> Option<DexValue> {
        self.runtime
            .heap
            .borrow()
            .static_fields
            .get_slot(&resolved.declaring_class, resolved.slot)
            .cloned()
    }

    fn write_stored_static_field_resolved(
        &self,
        resolved: &ResolvedStaticField,
        value: DexValue,
    ) -> bool {
        self.runtime.heap.borrow_mut().static_fields.set_slot(
            &resolved.declaring_class,
            resolved.slot,
            value,
        )
    }

    fn ensure_static_class_layout(&self, class_descriptor: &str) -> Result<()> {
        if self
            .runtime
            .heap
            .borrow()
            .static_fields
            .class_layout_defined(class_descriptor)
        {
            return Ok(());
        }

        let Some(loaded_class) = self.load_class(class_descriptor) else {
            return Ok(());
        };
        let mut ordered = Vec::new();
        for (index, encoded_field) in loaded_class.class_def.static_fields.iter().enumerate() {
            let field = self.field_id(loaded_class.dex_file_index, encoded_field.field_index)?;
            let signature = self.field_signature(&field);
            ordered.push((
                runtime_field_type_order(&field.type_descriptor),
                index,
                signature,
            ));
        }
        ordered.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
        let signatures = ordered
            .into_iter()
            .map(|(_order, _index, signature)| signature)
            .collect::<Vec<_>>();
        let mut runtime = self.runtime.heap.borrow_mut();
        if !runtime.static_fields.class_layout_defined(class_descriptor) {
            runtime
                .static_fields
                .define_class_layout(class_descriptor, &signatures);
        }
        Ok(())
    }

    fn static_field_access_flags(&self, field: &DexFieldId) -> Option<u32> {
        let loaded_class = self.load_class(&field.class_descriptor)?;
        for encoded_field in &loaded_class.class_def.static_fields {
            let Ok(candidate) =
                self.field_id(loaded_class.dex_file_index, encoded_field.field_index)
            else {
                continue;
            };
            if candidate.as_ref() == field {
                return Some(encoded_field.access_flags);
            }
        }
        None
    }

    fn string_value(&self, dex_file_index: usize, string_index: u32) -> Result<Rc<str>> {
        let index = string_index as usize;
        if let Some(value) = self
            .caches
            .borrow()
            .strings
            .get(dex_file_index)
            .and_then(|dex_strings| dex_strings.get(index))
            .and_then(|entry| entry.as_ref())
            .cloned()
        {
            return Ok(value);
        }

        let value: Rc<str> = Rc::from(self.dex_files[dex_file_index].string(string_index)?);
        let mut caches = self.caches.borrow_mut();
        if caches.strings.len() <= dex_file_index {
            caches.strings.resize_with(dex_file_index + 1, Vec::new);
        }
        let dex_strings = &mut caches.strings[dex_file_index];
        if dex_strings.len() <= index {
            dex_strings.resize(index + 1, None);
        }
        dex_strings[index] = Some(Rc::clone(&value));

        Ok(value)
    }

    fn type_descriptor_value(&self, dex_file_index: usize, type_index: u32) -> Result<Rc<str>> {
        let index = type_index as usize;
        if let Some(value) = self
            .caches
            .borrow()
            .type_descriptors
            .get(dex_file_index)
            .and_then(|dex_types| dex_types.get(index))
            .and_then(|entry| entry.as_ref())
            .cloned()
        {
            return Ok(value);
        }

        let value: Rc<str> = Rc::from(self.dex_files[dex_file_index].type_descriptor(type_index)?);
        let mut caches = self.caches.borrow_mut();
        if caches.type_descriptors.len() <= dex_file_index {
            caches
                .type_descriptors
                .resize_with(dex_file_index + 1, Vec::new);
        }
        let dex_types = &mut caches.type_descriptors[dex_file_index];
        if dex_types.len() <= index {
            dex_types.resize(index + 1, None);
        }
        dex_types[index] = Some(Rc::clone(&value));

        Ok(value)
    }

    fn class_reference_value(&self, dex_file_index: usize, type_index: u32) -> Result<Rc<str>> {
        let index = type_index as usize;
        if let Some(value) = self
            .caches
            .borrow()
            .class_references
            .get(dex_file_index)
            .and_then(|dex_classes| dex_classes.get(index))
            .and_then(|entry| entry.as_ref())
            .cloned()
        {
            return Ok(value);
        }

        let descriptor = self.type_descriptor_value(dex_file_index, type_index)?;
        let value: Rc<str> = Rc::from(format!("Ljava/lang/Class;:{descriptor}"));
        let mut caches = self.caches.borrow_mut();
        if caches.class_references.len() <= dex_file_index {
            caches
                .class_references
                .resize_with(dex_file_index + 1, Vec::new);
        }
        let dex_classes = &mut caches.class_references[dex_file_index];
        if dex_classes.len() <= index {
            dex_classes.resize(index + 1, None);
        }
        dex_classes[index] = Some(Rc::clone(&value));

        Ok(value)
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn type_layout_index(&self, dex_file_index: usize, type_index: u32) -> Result<u32> {
        let index = type_index as usize;
        if let Some(layout) = self
            .caches
            .borrow()
            .type_layouts
            .get(dex_file_index)
            .and_then(|dex_layouts| dex_layouts.get(index))
            .and_then(|entry| *entry)
        {
            return Ok(layout);
        }

        let descriptor = self.type_descriptor_value(dex_file_index, type_index)?;
        let layout = self
            .runtime
            .heap
            .borrow_mut()
            .instance_fields
            .layout_index_for_class(&descriptor);
        let mut caches = self.caches.borrow_mut();
        if caches.type_layouts.len() <= dex_file_index {
            caches
                .type_layouts
                .resize_with(dex_file_index + 1, Vec::new);
        }
        let dex_layouts = &mut caches.type_layouts[dex_file_index];
        if dex_layouts.len() <= index {
            dex_layouts.resize(index + 1, None);
        }
        dex_layouts[index] = Some(layout);

        Ok(layout)
    }

    // cite: frameworks-base Resources.java#getIdentifier
    pub(in crate::dex_run) fn resource_identifier(
        &self,
        name: &str,
        def_type: &str,
        def_package: &str,
    ) -> i32 {
        let (package, rest) = name
            .split_once(':')
            .map_or((def_package, name), |(package, rest)| (package, rest));
        let (type_name, entry_name) = rest.split_once('/').unwrap_or((def_type, rest));
        if type_name.is_empty() || entry_name.is_empty() {
            return 0;
        }

        if package == "android" {
            // cite: frameworks-base public-final.xml#content, title, home
            return match (type_name, entry_name) {
                ("id", "content") => ANDROID_CONTENT_VIEW_ID,
                ("id", "title") => 0x0102_0016,
                ("id", "home") => 0x0102_002c,
                ("id", "action_bar") => ANDROID_ACTION_BAR_VIEW_ID,
                _ => 0,
            };
        }

        let Some(resources) = self.resources.as_ref() else {
            return 0;
        };
        resources
            .find_resource_id(type_name, entry_name)
            .ok()
            .flatten()
            .and_then(|id| i32::try_from(id).ok())
            .unwrap_or(0)
    }

    fn resolve_resource_value(&self, resource_id: u32) -> Result<Option<ResourceValue>> {
        if let Some(cached) = self
            .caches
            .borrow()
            .resource_values
            .get(&resource_id)
            .cloned()
        {
            return Ok(cached);
        }

        let Some(resources) = self.resources.as_ref() else {
            return Ok(None);
        };
        let config = self.resource_resolution_config();
        let value = resources.resolve_value_for_config(resource_id, config)?;
        self.caches
            .borrow_mut()
            .resource_values
            .insert(resource_id, value.clone());

        Ok(value)
    }

    fn resolve_resource_file(&self, resource_id: u32) -> Result<Option<ResourceFile>> {
        if let Some(cached) = self
            .caches
            .borrow()
            .resource_files
            .get(&resource_id)
            .cloned()
        {
            return Ok(cached);
        }

        let Some(resources) = self.resources.as_ref() else {
            return Ok(None);
        };
        let file =
            resources.resolve_file_for_config(resource_id, self.resource_resolution_config())?;
        self.caches
            .borrow_mut()
            .resource_files
            .insert(resource_id, file.clone());

        Ok(file)
    }

    fn load(apk_path: &Path) -> Result<Self> {
        Self::load_with_app_data_dir(apk_path, None)
    }

    fn load_with_app_data_dir(apk_path: &Path, app_data_dir: Option<&Path>) -> Result<Self> {
        Self::load_from_launch_spec(
            apk_path,
            None,
            None,
            app_data_dir,
            None,
            None,
            None,
            None,
            FenestraConfig::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn load_from_launch_spec(
        apk_path: &Path,
        preopened_apk: Option<std::sync::Arc<CachedApk>>,
        runtime_dir: Option<&Path>,
        app_data_dir: Option<&Path>,
        app_device_data_dir: Option<&Path>,
        shared_storage_dir: Option<&Path>,
        preparsed_manifest: Option<manifest::AndroidManifest>,
        preparsed_resources: Option<std::sync::Arc<ResourceTable>>,
        config: FenestraConfig,
    ) -> Result<Self> {
        #[cfg(not(all(feature = "jit", not(target_family = "wasm"))))]
        if let Some(flag) = requested_compiled_runtime_flag() {
            return Err(FenestraError::new(format!(
                "compiled DEX execution requested by `{flag}`, but this build is interpreter-only\nunset `{flag}` or use a native build with the `jit` feature"
            )));
        }
        let manifest_context = match preparsed_manifest {
            Some(manifest) => ApkManifestContext::from_manifest(manifest)?,
            None => {
                let _span = trace::span("runtime", "load manifest context");
                load_apk_manifest_context(apk_path, runtime_dir)?
            }
        };
        let dex_files = {
            let _span = trace::span("runtime", "load full DEX files");
            load_dex_files(apk_path, runtime_dir)?
        };
        trace::event("runtime", format!("loaded {} DEX files", dex_files.len()));
        let resources = match preparsed_resources {
            Some(resources) => Some(resources),
            None => {
                let _span = trace::span("runtime", "load resources.arsc");
                if let Some(apk) = preopened_apk.as_ref() {
                    apk.resources()?
                } else {
                    load_apk_resources(apk_path, runtime_dir)?
                        .map(ResourceTable::parse)
                        .transpose()?
                        .map(std::sync::Arc::new)
                }
            }
        };
        let apk = match preopened_apk {
            Some(apk) => Some(apk),
            None => Some(CachedApk::open_with_resources(apk_path, resources.clone())?),
        };
        let mut program = Self::with_resource_table_and_config(
            dex_files,
            manifest_context.package_name.clone(),
            manifest_context.application_class_descriptor.clone(),
            apk,
            runtime_dir,
            app_data_dir.map(Path::to_path_buf),
            resources,
            config,
        );
        #[cfg(test)]
        {
            program.app_device_data_dir = app_device_data_dir.map(Path::to_path_buf);
        }
        program.apply_apk_manifest_context(manifest_context);
        crate::permissions::grant_declared_permissions(&mut program.external_storage_policy);
        program.guest_filesystem = match (
            program.package_name.as_deref(),
            app_data_dir,
            app_device_data_dir,
            shared_storage_dir,
        ) {
            (
                Some(package_name),
                Some(app_data_dir),
                Some(app_device_data_dir),
                Some(shared_storage_dir),
            ) => Some(crate::guest_filesystem::GuestFilesystem::new(
                package_name,
                app_data_dir,
                app_device_data_dir,
                shared_storage_dir,
            )?),
            _ => None,
        };
        {
            let _span = trace::span("runtime", "load persisted shared preferences");
            program.fw().load_persisted_shared_preferences()?;
        }

        Ok(program)
    }

    fn apply_apk_manifest_context(&mut self, context: ApkManifestContext) {
        self.package_name = context.package_name;
        self.application_class_descriptor = context.application_class_descriptor;
        self.activity_themes = context.activity_themes;
        self.application_theme = context.application_theme;
        self.network_security_config = context.network_security_config;
        self.activity_labels = context.activity_labels;
        self.activity_parents = context.activity_parents;
        self.application_label = context.application_label;
        self.manifest_providers = context.providers;
        self.manifest_services = context.services;
        self.manifest_receivers = context.receivers;
        self.manifest_application_meta_data = context.application_meta_data;
        self.target_sdk_version = context.target_sdk_version;
        self.default_private_storage = context.default_private_storage;
        self.external_storage_policy = ExternalStoragePolicy::for_fresh_install(
            context.min_sdk_version,
            context.target_sdk_version,
            context.request_legacy_external_storage,
            context.requested_permissions,
        );
    }

    // cite: art interpreter.cc#Execute
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[inline]
    fn try_jit_execute(
        &self,
        resolved: &ResolvedMethod,
        code: &CachedCodeItem,
        initial_arguments: Option<&[DexValue]>,
        depth: usize,
    ) -> Option<Result<DexExecutionResult>> {
        if !jit_dispatch_enabled() {
            return None;
        }
        match code.jit_state.get() {
            JIT_STATE_UNSUPPORTED => None,
            JIT_STATE_WARMING => {
                let count = code.jit_count.get() + 1;
                code.jit_count.set(count);
                if count < crate::jit::hot_method_threshold() {
                    return None;
                }
                self.compile_and_execute_values(resolved, code, initial_arguments, depth)
            }
            JIT_STATE_COMPILING => {
                if self.jit_cache.borrow().has_ready() {
                    self.drain_background_jit_completions();
                    if code.jit_state.get() == JIT_STATE_COMPILED_OBJ {
                        return self.execute_compiled_object_values(
                            resolved,
                            code,
                            initial_arguments,
                            depth,
                        );
                    }
                }
                None
            }
            JIT_STATE_COMPILED_OBJ => {
                self.execute_compiled_object_values(resolved, code, initial_arguments, depth)
            }
            JIT_STATE_COMPILED_INT => self
                .execute_compiled_integer_values(code, initial_arguments)
                .map(Ok),
            _ => None,
        }
    }

    // cite: art quick_exception_handler.cc#DeoptimizeStackVisitor
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn code_for_inlined_method(
        &self,
        dex_file_index: usize,
        method_index: u32,
        declaring_class_descriptor: &str,
    ) -> Result<(usize, Rc<CachedCodeItem>)> {
        let mut id = self
            .method_id(dex_file_index, method_index)?
            .as_ref()
            .clone();
        id.class_descriptor = declaring_class_descriptor.to_owned();
        let resolved = self
            .resolve_exact_method(&id)?
            .ok_or_else(|| FenestraError::new("inlined callee unresolved on deopt"))?;
        Ok((resolved.dex_file_index, self.code_item(&resolved)?))
    }

    // cite: art interpreter.cc#Execute
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn exec_to_invocation(result: DexExecutionResult) -> DexInvocationResult {
        match result {
            DexExecutionResult::Void => DexInvocationResult::Void,
            DexExecutionResult::Int(value) => {
                DexInvocationResult::RawValue(DexPendingResult::from_value(DexValue::Int(value)))
            }
            DexExecutionResult::Value(value) => {
                DexInvocationResult::RawValue(DexPendingResult::from_value(value))
            }
            DexExecutionResult::Throw(value) => DexInvocationResult::Throw(value),
            DexExecutionResult::Parked(execution) => DexInvocationResult::Parked(execution),
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn frame_window(
        flat: &DexFrame,
        frame: &crate::dex3oat::deopt::ResumePoint,
    ) -> Result<Vec<DexValue>> {
        let base = frame.reg_base as usize;
        flat.read_values_window(base, frame.reg_count as usize)
    }

    // cite: art quick_exception_handler.cc#DeoptimizeStackVisitor
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn resume_deopt_stack(
        &self,
        stack: &[crate::dex3oat::deopt::ResumePoint],
        dex_file_index: usize,
        top_code: &DexCodeItem,
        flat: &DexFrame,
        innermost_result: Option<DexInvocationResult>,
        handler: &mut DexRunInvocationHandler,
    ) -> Result<DexExecutionResult> {
        let saved_class_descriptor = handler.current_class_descriptor.clone();
        let saved_dex_file_index = handler.current_dex_file_index;
        let result = (|| {
            let inner_idx = stack
                .len()
                .checked_sub(1)
                .ok_or_else(|| FenestraError::new("empty deopt stack"))?;
            let mut codes: Vec<Option<Rc<CachedCodeItem>>> = Vec::with_capacity(stack.len());
            let mut frame_dex: Vec<usize> = Vec::with_capacity(stack.len());
            let mut class_descriptors: Vec<Rc<str>> = Vec::with_capacity(stack.len());
            for (idx, frame) in stack.iter().enumerate() {
                let class_descriptor = match frame.declaring_class_descriptor.as_ref() {
                    Some(descriptor) => Rc::clone(descriptor),
                    None if idx == 0 => saved_class_descriptor.clone().ok_or_else(|| {
                        FenestraError::new("outer deopt frame has no declaring class metadata")
                    })?,
                    None => {
                        return Err(FenestraError::new(
                            "inlined deopt frame has no declaring class metadata",
                        ))
                    }
                };
                if idx == 0 {
                    codes.push(None);
                    frame_dex.push(dex_file_index);
                } else {
                    let caller_dex = frame_dex[idx - 1];
                    let (callee_dex, callee_code) = self.code_for_inlined_method(
                        caller_dex,
                        frame.method_index,
                        &class_descriptor,
                    )?;
                    codes.push(Some(callee_code));
                    frame_dex.push(callee_dex);
                }
                class_descriptors.push(class_descriptor);
            }
            let code_at = |idx: usize| -> &DexCodeItem {
                codes[idx]
                    .as_deref()
                    .map_or(top_code, |cached| &cached.code)
            };

            let inner = &stack[inner_idx];
            handler.current_class_descriptor = Some(Rc::clone(&class_descriptors[inner_idx]));
            handler.current_dex_file_index = frame_dex[inner_idx];
            let mut result = match innermost_result {
                Some(invocation_result) => dex_interpreter::complete_invocation_from_pc(
                    code_at(inner_idx),
                    frame_dex[inner_idx],
                    Self::frame_window(flat, inner)?,
                    inner.dex_pc,
                    invocation_result,
                    handler,
                )?,
                None => dex_interpreter::interpret_code_from_pc(
                    code_at(inner_idx),
                    frame_dex[inner_idx],
                    Self::frame_window(flat, inner)?,
                    inner.dex_pc,
                    handler,
                )?,
            };
            for idx in (0..inner_idx).rev() {
                handler.current_class_descriptor = Some(Rc::clone(&class_descriptors[idx]));
                handler.current_dex_file_index = frame_dex[idx];
                result = dex_interpreter::complete_invocation_from_pc(
                    code_at(idx),
                    frame_dex[idx],
                    Self::frame_window(flat, &stack[idx])?,
                    stack[idx].dex_pc,
                    Self::exec_to_invocation(result),
                    handler,
                )?;
            }
            Ok(result)
        })();
        handler.current_class_descriptor = saved_class_descriptor;
        handler.current_dex_file_index = saved_dex_file_index;
        result
    }

    // cite: art interpreter.cc#Execute
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[inline(always)]
    fn try_jit_execute_from_frame(
        &self,
        resolved: &ResolvedMethod,
        code: &CachedCodeItem,
        invocation: &DexInvocationFrame<'_>,
        depth: usize,
    ) -> Option<Result<DexExecutionResult>> {
        match code.jit_state.get() {
            JIT_STATE_UNSUPPORTED => None,
            JIT_STATE_WARMING => {
                let count = code.jit_count.get() + 1;
                code.jit_count.set(count);
                if count < crate::jit::hot_method_threshold() {
                    return None;
                }
                self.compile_and_execute_from_frame(resolved, code, invocation, depth)
            }
            JIT_STATE_COMPILING => {
                if self.jit_cache.borrow().has_ready() {
                    self.drain_background_jit_completions();
                    if code.jit_state.get() == JIT_STATE_COMPILED_OBJ {
                        return self
                            .execute_compiled_object_from_frame(resolved, code, invocation, depth);
                    }
                }
                None
            }
            JIT_STATE_COMPILED_OBJ => {
                self.execute_compiled_object_from_frame(resolved, code, invocation, depth)
            }
            JIT_STATE_COMPILED_INT => self
                .execute_compiled_integer_from_frame(code, invocation)
                .map(Ok),
            _ => None,
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[cold]
    #[inline(never)]
    fn drain_background_jit_completions(&self) {
        let ready = self
            .jit_cache
            .borrow_mut()
            .drain_ready(Self::object_method_abi());
        if ready.is_empty() {
            return;
        }
        let ready_items: Vec<(
            usize,
            Rc<CachedCodeItem>,
            Option<(crate::jit::CompiledObjectFn, Rc<crate::jit::CompiledMeta>)>,
        )> = {
            let caches = self.caches.borrow();
            ready
                .into_iter()
                .filter_map(|((dex_file_index, code_offset), result)| {
                    let key = CodeItemKey {
                        dex_file_index,
                        code_offset,
                    };
                    caches
                        .code_items
                        .get(&key)
                        .cloned()
                        .map(|code| (dex_file_index, code, result))
                })
                .collect()
        };
        for (dex_file_index, code, result) in ready_items {
            match result {
                Some((compiled, meta)) => {
                    pre_seed_invoke_caches_from_profile(self, dex_file_index, &meta);
                    *code.jit_obj.borrow_mut() = Some((compiled, meta));
                    code.jit_state.set(JIT_STATE_COMPILED_OBJ);
                }
                None => {
                    code.jit_state.set(JIT_STATE_UNSUPPORTED);
                }
            }
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn build_object_ops_for_code(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<(Vec<crate::jit::ObjectOp>, crate::jit::CompiledMeta)> {
        let dex3oat = if jit_dex3oat_graph_enabled() {
            dex3oat_bridge::Dex3oatBridge::new(self, resolved.dex_file_index)
                .object_ops_graph(resolved, code)
        } else if jit_dex3oat_jit_enabled() {
            dex3oat_bridge::Dex3oatBridge::new(self, resolved.dex_file_index)
                .object_ops(resolved, code)
        } else {
            None
        };
        dex3oat.or_else(|| crate::jit::decode_object_subset_with_meta(&code.instructions))
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn submit_object_for_code(&self, resolved: &ResolvedMethod, code: &DexCodeItem) -> bool {
        let first_param_reg = code.registers_size.saturating_sub(code.ins_size);
        let Some((ops, meta)) = self.build_object_ops_for_code(resolved, code) else {
            return false;
        };
        self.jit_cache.borrow_mut().submit_object_ops_async(
            resolved.dex_file_index,
            resolved.encoded_method.code_offset,
            first_param_reg,
            ops,
            meta,
        )
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[cold]
    #[inline(never)]
    fn compile_and_execute_from_frame(
        &self,
        resolved: &ResolvedMethod,
        code: &CachedCodeItem,
        invocation: &DexInvocationFrame<'_>,
        depth: usize,
    ) -> Option<Result<DexExecutionResult>> {
        if self.jit_cache.borrow().has_ready() {
            self.drain_background_jit_completions();
        }
        if jit_sync_enabled() || jit_cgdiff_enabled() {
            if let Some((compiled, meta)) = self.compile_object_for_code(resolved, code) {
                *code.jit_obj.borrow_mut() = Some((compiled, meta));
                code.jit_state.set(JIT_STATE_COMPILED_OBJ);
                return self.execute_compiled_object_from_frame(resolved, code, invocation, depth);
            }
        } else if self.submit_object_for_code(resolved, code) {
            code.jit_state.set(JIT_STATE_COMPILING);
            return None;
        }
        let all_int_args = invocation.argument_count() == code.ins_size as usize
            && (0..usize::from(code.ins_size))
                .all(|index| invocation.read_int_argument(index).is_some());
        if all_int_args {
            if let Some(compiled) = self.jit_cache.borrow_mut().compile_integer_now(
                resolved.dex_file_index,
                resolved.encoded_method.code_offset,
                &code.instructions,
                code.registers_size,
            ) {
                code.jit_int.set(Some(compiled));
                code.jit_state.set(JIT_STATE_COMPILED_INT);
                return self
                    .execute_compiled_integer_from_frame(code, invocation)
                    .map(Ok);
            }
        }
        code.jit_state.set(JIT_STATE_UNSUPPORTED);
        None
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[cold]
    #[inline(never)]
    fn compile_and_execute_values(
        &self,
        resolved: &ResolvedMethod,
        code: &CachedCodeItem,
        initial_arguments: Option<&[DexValue]>,
        depth: usize,
    ) -> Option<Result<DexExecutionResult>> {
        if self.jit_cache.borrow().has_ready() {
            self.drain_background_jit_completions();
        }
        if crate::trace::enabled("dex3oat") {
            dex3oat_bridge::probe_coverage(self, resolved, code, initial_arguments);
        }
        if jit_sync_enabled() || jit_cgdiff_enabled() {
            if let Some((compiled, meta)) = self.compile_object_for_code(resolved, code) {
                *code.jit_obj.borrow_mut() = Some((compiled, meta));
                code.jit_state.set(JIT_STATE_COMPILED_OBJ);
                return self.execute_compiled_object_values(
                    resolved,
                    code,
                    initial_arguments,
                    depth,
                );
            }
        } else if self.submit_object_for_code(resolved, code) {
            code.jit_state.set(JIT_STATE_COMPILING);
            return None;
        }
        let all_int_args = match initial_arguments {
            Some(arguments) => {
                arguments.len() == code.ins_size as usize
                    && arguments
                        .iter()
                        .all(|value| matches!(value, DexValue::Int(_)))
            }
            None => code.ins_size == 0,
        };
        if all_int_args {
            if let Some(compiled) = self.jit_cache.borrow_mut().compile_integer_now(
                resolved.dex_file_index,
                resolved.encoded_method.code_offset,
                &code.instructions,
                code.registers_size,
            ) {
                code.jit_int.set(Some(compiled));
                code.jit_state.set(JIT_STATE_COMPILED_INT);
                return self
                    .execute_compiled_integer_values(code, initial_arguments)
                    .map(Ok);
            }
        }
        code.jit_state.set(JIT_STATE_UNSUPPORTED);
        None
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn execute_compiled_integer_from_frame(
        &self,
        code: &CachedCodeItem,
        invocation: &DexInvocationFrame<'_>,
    ) -> Option<DexExecutionResult> {
        let compiled = code.jit_int.get()?;
        if invocation.argument_count() != code.ins_size as usize {
            return None;
        }
        let register_count = code.registers_size;
        let first_parameter = register_count.checked_sub(code.ins_size)?;
        let mut stack_regs = [0i32; 32];
        let mut heap_regs = Vec::new();
        let registers: &mut [i32] = if usize::from(register_count) <= stack_regs.len() {
            &mut stack_regs[..usize::from(register_count)]
        } else {
            heap_regs.resize(usize::from(register_count), 0);
            &mut heap_regs
        };
        for index in 0..usize::from(code.ins_size) {
            registers[usize::from(first_parameter) + index] =
                invocation.read_int_argument(index)?;
        }
        Some(DexExecutionResult::Int(compiled.call(registers)))
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn execute_compiled_integer_values(
        &self,
        code: &CachedCodeItem,
        initial_arguments: Option<&[DexValue]>,
    ) -> Option<DexExecutionResult> {
        let compiled = code.jit_int.get()?;
        let register_count = code.registers_size;
        let mut registers = vec![0i32; register_count as usize];
        if let Some(arguments) = initial_arguments {
            if arguments.len() != code.ins_size as usize {
                return None;
            }
            let first_parameter = register_count.checked_sub(code.ins_size)?;
            for (index, value) in arguments.iter().enumerate() {
                let DexValue::Int(int_value) = value else {
                    return None;
                };
                registers[first_parameter as usize + index] = *int_value;
            }
        } else if code.ins_size != 0 {
            return None;
        }
        Some(DexExecutionResult::Int(compiled.call(&registers)))
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn object_method_abi() -> crate::jit::ObjectMethodAbi {
        crate::jit::ObjectMethodAbi {
            get_int: jit_rt_get_int,
            set_int: jit_rt_set_int,
            get_long: jit_rt_get_long,
            set_long: jit_rt_set_long,
            get_float_bits: jit_rt_get_float_bits,
            set_float_bits: jit_rt_set_float_bits,
            iget_int: jit_rt_iget_int,
            aget: jit_rt_aget,
            aget_wide: jit_rt_aget_wide,
            move_reg: jit_rt_move,
            iget_object: jit_rt_iget_object,
            iget_long: jit_rt_iget_long,
            array_length: jit_rt_array_length,
            aput: jit_rt_aput,
            check_cast: jit_rt_check_cast,
            iput_field: jit_rt_iput_field,
            sget_int: jit_rt_sget_int,
            sget_object: jit_rt_sget_object,
            sget_long: jit_rt_sget_long,
            sput_field: jit_rt_sput_field,
            frem: jit_rt_frem,
            drem: jit_rt_drem,
            filled_new_array: jit_rt_filled_new_array,
            fill_array_data: jit_rt_fill_array_data,
            values_eq: jit_rt_values_eq,
            enum_ordinal: jit_rt_enum_ordinal,
            enum_compare_to: jit_rt_enum_compare_to,
            invoke: jit_rt_invoke,
            move_result: jit_rt_move_result,
            return_int: jit_rt_return_int,
            return_void: jit_rt_return_void,
            return_object: jit_rt_return_object,
            new_instance: jit_rt_new_instance,
            new_array: jit_rt_new_array,
            const_string: jit_rt_const_string,
            const_class: jit_rt_const_class,
            instance_of: jit_rt_instance_of,
            bail: jit_rt_bail,
            direct_finish: jit_rt_direct_finish,
            take_direct_return: jit_rt_take_direct_return,
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn compile_object_for_code(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<(crate::jit::CompiledObjectFn, Rc<crate::jit::CompiledMeta>)> {
        let abi = Self::object_method_abi();
        let first_param_reg = code.registers_size.saturating_sub(code.ins_size);
        let (ops, meta) = self.build_object_ops_for_code(resolved, code)?;
        self.jit_cache.borrow_mut().compile_object_ops_now(
            resolved.dex_file_index,
            resolved.encoded_method.code_offset,
            first_param_reg,
            abi,
            ops,
            meta,
        )
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn execute_compiled_object_from_frame(
        &self,
        resolved: &ResolvedMethod,
        code: &CachedCodeItem,
        invocation: &DexInvocationFrame<'_>,
        depth: usize,
    ) -> Option<Result<DexExecutionResult>> {
        if invocation.argument_count() != code.ins_size as usize {
            return None;
        }
        let (compiled, meta) = code
            .jit_obj
            .borrow()
            .as_ref()
            .map(|(c, m)| (*c, Rc::clone(m)))?;
        let register_count = meta.register_count.max(code.registers_size);
        let frame = match DexFrame::new_zeroed_from_invocation(code, invocation, register_count) {
            Ok(frame) => frame,
            Err(error) => return Some(Err(error)),
        };
        self.run_compiled_object_frame(resolved, code, frame, compiled, meta, depth, None)
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn execute_compiled_object_values(
        &self,
        resolved: &ResolvedMethod,
        code: &CachedCodeItem,
        initial_arguments: Option<&[DexValue]>,
        depth: usize,
    ) -> Option<Result<DexExecutionResult>> {
        match initial_arguments {
            Some(arguments) => {
                if arguments.len() != code.ins_size as usize {
                    return None;
                }
            }
            None => {
                if code.ins_size != 0 {
                    return None;
                }
            }
        }

        let (compiled, meta) = code
            .jit_obj
            .borrow()
            .as_ref()
            .map(|(c, m)| (*c, Rc::clone(m)))?;

        let cgdiff_expected = if jit_cgdiff_enabled() {
            let bridge = dex3oat_bridge::Dex3oatBridge::new(self, resolved.dex_file_index);
            match bridge.object_ops(resolved, code) {
                Some((ops, _))
                    if ops.iter().all(|op| {
                        !matches!(
                            op,
                            crate::jit::ObjectOp::Invoke { .. }
                                | crate::jit::ObjectOp::IputField { .. }
                                | crate::jit::ObjectOp::IputInt { .. }
                                | crate::jit::ObjectOp::ArraySet { .. }
                                | crate::jit::ObjectOp::ArraySetInt { .. }
                                | crate::jit::ObjectOp::ArraySetLong { .. }
                                | crate::jit::ObjectOp::ArraySetObject { .. }
                        )
                    }) =>
                {
                    let mut cg_handler = DexRunInvocationHandler {
                        program: self,
                        current_dex_file_index: resolved.dex_file_index,
                        current_class_descriptor: Some(Rc::from(
                            resolved.class_descriptor.as_str(),
                        )),
                        depth,
                    };
                    dex_interpreter::interpret_code_with_initial_arguments_in_context(
                        code,
                        initial_arguments,
                        &mut cg_handler,
                        depth,
                    )
                    .ok()
                }
                _ => None,
            }
        } else {
            None
        };

        let register_count = meta.register_count.max(code.registers_size);
        let mut frame = DexFrame::new_zeroed(register_count);
        if let Some(arguments) = initial_arguments {
            let Some(first_parameter) = code.registers_size.checked_sub(code.ins_size) else {
                return Some(Err(FenestraError::new(format!(
                    "DEX code item has {} input register(s) but only {} total register(s)",
                    code.ins_size, code.registers_size
                ))));
            };
            for (index, value) in arguments.iter().enumerate() {
                let register = first_parameter + index as u16;
                if let Err(error) = frame.set_register_from_value(register, value) {
                    return Some(Err(error));
                }
            }
        }

        self.run_compiled_object_frame(
            resolved,
            code,
            frame,
            compiled,
            meta,
            depth,
            cgdiff_expected,
        )
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[allow(clippy::too_many_arguments)]
    fn run_compiled_object_frame(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
        mut frame: DexFrame,
        compiled: crate::jit::CompiledObjectFn,
        meta: Rc<crate::jit::CompiledMeta>,
        depth: usize,
        cgdiff_expected: Option<DexExecutionResult>,
    ) -> Option<Result<DexExecutionResult>> {
        let mut handler = DexRunInvocationHandler {
            program: self,
            current_dex_file_index: resolved.dex_file_index,
            current_class_descriptor: Some(Rc::from(resolved.class_descriptor.as_str())),
            depth,
        };
        let heap_ptr = self.jit_heap_view_ptr();
        let field_caches_ptr = meta.field_caches_ptr();
        let invoke_caches_ptr = meta.invoke_caches_ptr();
        let (tags_ptr, words_ptr) = frame.raw_parts_mut();
        let mut env = JitObjectEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
            frame: &mut frame,
            handler: &mut handler,
            invokes: &meta.invokes,
            invoke_caches: &meta.invoke_caches,
            invoke_targets: &meta.invoke_targets,
            field_caches: &meta.field_caches,
            outcome: None,
            last_result: None,
            resume_pc: None,
            stop_result: None,
            stop_pc: 0,
            hard_error: None,
            direct_boxed_return: None,
            direct_stop_result: None,
            code,
        };
        let status = unsafe {
            compiled.call_direct(
                &mut env as *mut JitObjectEnv as *mut std::ffi::c_void,
                tags_ptr,
                words_ptr,
                heap_ptr,
                field_caches_ptr,
                invoke_caches_ptr,
            )
        };
        let JitObjectEnv {
            outcome,
            resume_pc,
            stop_result,
            stop_pc,
            hard_error,
            invoked,
            ..
        } = env;
        self.finish_compiled_object_frame(
            resolved,
            code,
            &frame,
            &meta,
            &mut handler,
            status,
            outcome,
            resume_pc,
            stop_result,
            stop_pc,
            hard_error,
            invoked != 0,
            cgdiff_expected,
        )
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[inline]
    fn jit_heap_view_ptr(&self) -> *const JitHeapView {
        self.jit_heap_view.get() as *const JitHeapView
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[allow(clippy::too_many_arguments)]
    fn finish_compiled_object_frame(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
        frame: &DexFrame,
        meta: &crate::jit::CompiledMeta,
        handler: &mut DexRunInvocationHandler<'_>,
        status: i32,
        outcome: Option<DexExecutionResult>,
        resume_pc: Option<u32>,
        stop_result: Option<DexInvocationResult>,
        stop_pc: u32,
        hard_error: Option<FenestraError>,
        invoked: bool,
        cgdiff_expected: Option<DexExecutionResult>,
    ) -> Option<Result<DexExecutionResult>> {
        if let Some(error) = hard_error {
            return Some(Err(error));
        }
        let fast_outcome = if status == crate::jit::JIT_STATUS_RETURN_VOID {
            Some(DexExecutionResult::Void)
        } else if (status >> 16) == crate::jit::JIT_STATUS_RETURN_PRIM_TAG {
            frame.read_return_primitive((status & 0xffff) as u16)
        } else if (status >> 16) == crate::jit::JIT_STATUS_RETURN_OBJ_TAG {
            let value = frame
                .read_value((status & 0xffff) as u16)
                .unwrap_or(DexValue::Null);
            Some(DexExecutionResult::Value(value))
        } else {
            None
        };
        if let Some(actual) = fast_outcome {
            if let Some(expected) = &cgdiff_expected {
                if expected != &actual {
                    trace::event(
                        "cgdiff",
                        format!(
                            "MISMATCH {} expected={expected:?} got={actual:?}",
                            resolved.method.display_signature()
                        ),
                    );
                }
            }
            return Some(Ok(actual));
        }
        match status {
            0 => {
                if let (Some(expected), Some(actual)) = (&cgdiff_expected, &outcome) {
                    if expected != actual {
                        trace::event(
                            "cgdiff",
                            format!(
                                "MISMATCH {} expected={expected:?} got={actual:?}",
                                resolved.method.display_signature()
                            ),
                        );
                    }
                }
                outcome.map(Ok)
            }
            1 => {
                let resume_pc = resume_pc?;
                if resume_pc == 0 && !invoked {
                    return None;
                }
                trace::count("jit", "object method interpreter resumes", 1);
                match meta.deopt.get(&resume_pc).filter(|s| s.len() > 1) {
                    Some(stack) => Some(self.resume_deopt_stack(
                        stack,
                        resolved.dex_file_index,
                        code,
                        frame,
                        None,
                        handler,
                    )),
                    None => {
                        let pc = meta
                            .deopt
                            .get(&resume_pc)
                            .and_then(|s| s.first())
                            .map(|r| r.dex_pc)
                            .unwrap_or(resume_pc as usize);
                        let registers =
                            match frame.read_values_window(0, code.registers_size as usize) {
                                Ok(registers) => registers,
                                Err(error) => return Some(Err(error)),
                            };
                        Some(dex_interpreter::interpret_code_from_pc(
                            code,
                            resolved.dex_file_index,
                            registers,
                            pc,
                            handler,
                        ))
                    }
                }
            }
            3 => match stop_result {
                Some(DexInvocationResult::Parked(mut execution)) => {
                    match meta.deopt.get(&stop_pc).filter(|s| s.len() > 1) {
                        Some(stack) => {
                            let mut frame_dex_and_codes: Vec<(
                                usize,
                                String,
                                Option<Rc<CachedCodeItem>>,
                            )> = Vec::with_capacity(stack.len());
                            for (idx, frame_info) in stack.iter().enumerate() {
                                let frame_class_descriptor =
                                    match frame_info.declaring_class_descriptor.as_deref() {
                                        Some(descriptor) => descriptor.to_owned(),
                                        None if idx == 0 => resolved.class_descriptor.clone(),
                                        None => return Some(Err(FenestraError::new(
                                            "parked deopt frame has no declaring class metadata",
                                        ))),
                                    };
                                if idx == 0 {
                                    frame_dex_and_codes.push((
                                        resolved.dex_file_index,
                                        frame_class_descriptor,
                                        None,
                                    ));
                                } else {
                                    let caller_dex = frame_dex_and_codes[idx - 1].0;
                                    match self.code_for_inlined_method(
                                        caller_dex,
                                        frame_info.method_index,
                                        &frame_class_descriptor,
                                    ) {
                                        Ok((callee_dex, callee_code)) => frame_dex_and_codes.push(
                                            (callee_dex, frame_class_descriptor, Some(callee_code)),
                                        ),
                                        Err(error) => return Some(Err(error)),
                                    }
                                }
                            }
                            for idx in (0..stack.len()).rev() {
                                let (frame_dex, ref frame_class_descriptor, ref resolved_code) =
                                    frame_dex_and_codes[idx];
                                let frame_code: &DexCodeItem =
                                    resolved_code.as_deref().map_or(code, |cached| &cached.code);
                                dex_interpreter::park_caller_from_registers(
                                    &mut execution,
                                    frame_dex,
                                    Some(frame_class_descriptor),
                                    frame_code,
                                    match Self::frame_window(frame, &stack[idx]) {
                                        Ok(registers) => registers,
                                        Err(error) => return Some(Err(error)),
                                    },
                                    stack[idx].dex_pc,
                                );
                            }
                        }
                        None => {
                            let pc = meta
                                .deopt
                                .get(&stop_pc)
                                .and_then(|s| s.first())
                                .map(|r| r.dex_pc)
                                .unwrap_or(stop_pc as usize);
                            let registers =
                                match frame.read_values_window(0, code.registers_size as usize) {
                                    Ok(registers) => registers,
                                    Err(error) => return Some(Err(error)),
                                };
                            dex_interpreter::park_caller_from_registers(
                                &mut execution,
                                resolved.dex_file_index,
                                Some(&resolved.class_descriptor),
                                code,
                                registers,
                                pc,
                            );
                        }
                    }
                    Some(Ok(DexExecutionResult::Parked(execution)))
                }
                Some(other) => {
                    trace::count("jit", "object method invoke stops", 1);
                    match meta.deopt.get(&stop_pc).filter(|s| s.len() > 1) {
                        Some(stack) => Some(self.resume_deopt_stack(
                            stack,
                            resolved.dex_file_index,
                            code,
                            frame,
                            Some(other),
                            handler,
                        )),
                        None => {
                            let pc = meta
                                .deopt
                                .get(&stop_pc)
                                .and_then(|s| s.first())
                                .map(|r| r.dex_pc)
                                .unwrap_or(stop_pc as usize);
                            let registers =
                                match frame.read_values_window(0, code.registers_size as usize) {
                                    Ok(registers) => registers,
                                    Err(error) => return Some(Err(error)),
                                };
                            Some(dex_interpreter::complete_invocation_from_pc(
                                code,
                                resolved.dex_file_index,
                                registers,
                                pc,
                                other,
                                handler,
                            ))
                        }
                    }
                }
                None => Some(Err(FenestraError::new(
                    "JIT invoke stop without a stop result",
                ))),
            },
            _ => {
                if invoked {
                    return Some(Err(FenestraError::new(format!(
                        "JIT compiled method returned unknown status {status} after an invoke"
                    ))));
                }
                None
            }
        }
    }

    #[inline]
    fn enter_object_class_scope(&self) -> crate::dex_interpreter::ObjectClassScope {
        crate::dex_interpreter::ObjectClassScope::enter(self.object_class_view.get())
    }

    fn execute_method(
        &self,
        apk_path: Option<&Path>,
        resolved: &ResolvedMethod,
        initial_arguments: Option<&[DexValue]>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let _object_class_scope = self.enter_object_class_scope();
        let method_started_at = trace::enabled("perf").then(Instant::now);
        let _method_stat = trace::stat_span("perf", "dex execute_method wall");
        trace::count("perf", "dex execute_method calls", 1);
        record_method_count_histogram(resolved);
        if depth > MAX_INVOCATION_DEPTH {
            return Err(FenestraError::new(format!(
                "DEX invocation depth exceeded {MAX_INVOCATION_DEPTH}"
            )));
        }

        if resolved.encoded_method.code_offset == 0 {
            if let Some(result) = self.invoke_builtin_method(&resolved.method, None) {
                trace_method_result(depth, resolved, &result);
                return Ok(result);
            }

            return self.missing_code_method(&resolved.method);
        }

        let code = self.code_item(resolved)?;

        if let Some(apk_path) = apk_path {
            print_dex_run_summary(apk_path, resolved, &code);
        }

        let mut invocation_handler = DexRunInvocationHandler {
            program: self,
            current_dex_file_index: resolved.dex_file_index,
            current_class_descriptor: Some(Rc::from(resolved.class_descriptor.as_str())),
            depth,
        };

        let entrypoint_arguments = if initial_arguments.is_none() && depth == 0 {
            self.entrypoint_initial_arguments(resolved, &code)
        } else {
            None
        };
        let effective_initial_arguments = initial_arguments.or(entrypoint_arguments.as_deref());

        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        if let Some(result) =
            self.try_jit_execute(resolved, &code, effective_initial_arguments, depth)
        {
            let result = result.map_err(|error| method_execution_error(resolved, error));
            if let Ok(result) = &result {
                trace_method_result(depth, resolved, result);
            }
            return result;
        }

        let _method_time_scope =
            method_wall_histogram_enabled().then(|| MethodTimeScope::enter(resolved));
        let result = {
            let _span = trace::stat_span("perf", "dex interpret code");
            dex_interpreter::interpret_code_with_initial_arguments_in_context(
                &code,
                effective_initial_arguments,
                &mut invocation_handler,
                resolved.dex_file_index,
            )
            .map_err(|error| method_execution_error(resolved, error))
        };
        let elapsed = method_started_at.map(|started| started.elapsed());
        if let Some(elapsed) = elapsed {
            if elapsed >= Duration::from_millis(100) {
                trace::event(
                    "perf",
                    format!(
                        "slow interpreted method class={} method={} depth={} took {:.2}ms",
                        resolved.class_descriptor,
                        resolved.method.display_signature(),
                        depth,
                        elapsed.as_secs_f64() * 1000.0
                    ),
                );
            }
        }

        if let Ok(result) = &result {
            trace_method_result(depth, resolved, result);
        }

        result
    }

    fn execute_method_from_invocation_frame(
        &self,
        resolved: &ResolvedMethod,
        invocation: &DexInvocationFrame<'_>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if !method_execution_observers_enabled() {
            return self.execute_method_from_invocation_frame_plain(resolved, invocation, depth);
        }

        let method_started_at = trace::enabled("perf").then(Instant::now);
        let _method_stat = trace::stat_span("perf", "dex execute_method wall");
        trace::count("perf", "dex execute_method calls", 1);
        record_method_count_histogram(resolved);
        let _method_time_scope =
            method_wall_histogram_enabled().then(|| MethodTimeScope::enter(resolved));
        let result = self.execute_method_from_invocation_frame_plain(resolved, invocation, depth);
        let elapsed = method_started_at.map(|started| started.elapsed());
        if let Some(elapsed) = elapsed {
            if elapsed >= Duration::from_millis(100) {
                trace::event(
                    "perf",
                    format!(
                        "slow interpreted method class={} method={} depth={} took {:.2}ms",
                        resolved.class_descriptor,
                        resolved.method.display_signature(),
                        depth,
                        elapsed.as_secs_f64() * 1000.0
                    ),
                );
            }
        }

        if let Ok(result) = &result {
            trace_method_result(depth, resolved, result);
        }

        result
    }

    fn execute_method_from_invocation_frame_plain(
        &self,
        resolved: &ResolvedMethod,
        invocation: &DexInvocationFrame<'_>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if depth > MAX_INVOCATION_DEPTH {
            return Err(FenestraError::new(format!(
                "DEX invocation depth exceeded {MAX_INVOCATION_DEPTH}"
            )));
        }
        if resolved.encoded_method.code_offset == 0 {
            return self.missing_code_method(&resolved.method);
        }

        let code = self.code_item(resolved)?;
        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        if jit_dispatch_enabled() {
            if let Some(result) =
                self.try_jit_execute_from_frame(resolved, &code, invocation, depth)
            {
                return result.map_err(|error| method_execution_error(resolved, error));
            }
        }
        let frame = dex_interpreter::frame_from_invocation_arguments(&code, invocation)?;
        let mut invocation_handler = DexRunInvocationHandler {
            program: self,
            current_dex_file_index: resolved.dex_file_index,
            current_class_descriptor: Some(Rc::from(resolved.class_descriptor.as_str())),
            depth,
        };
        dex_interpreter::interpret_code_with_frame_in_context(
            &code,
            frame,
            &mut invocation_handler,
            resolved.dex_file_index,
        )
        .map_err(|error| method_execution_error(resolved, error))
    }

    pub(in crate::dex_run) fn bootstrap_process_name(&self) -> String {
        self.package_name
            .clone()
            .unwrap_or_else(|| BOOTSTRAP_PROCESS_NAME.to_owned())
    }

    pub(in crate::dex_run) fn application_value(&self) -> DexValue {
        if let Some(application) = self
            .runtime
            .framework
            .app
            .borrow()
            .application_instance
            .clone()
        {
            return application;
        }

        let descriptor = self
            .application_class_descriptor
            .as_deref()
            .unwrap_or("Landroid/app/Application;");

        DexValue::Reference(std::rc::Rc::from(format!("{descriptor}.bootstrap")))
    }

    pub(in crate::dex_run) fn active_context_value(&self) -> DexValue {
        if let Some(activity) = self.fw().active_activity_receiver() {
            return activity;
        }

        if let Some(application) = self
            .runtime
            .framework
            .app
            .borrow()
            .application_instance
            .clone()
        {
            return application;
        }

        DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap"))
    }

    fn ensure_application_initialized(&self, depth: usize) -> Result<()> {
        if self
            .runtime
            .framework
            .app
            .borrow()
            .application_instance
            .is_some()
        {
            return Ok(());
        }

        let has_custom_application = self.application_class_descriptor.is_some();
        let has_enabled_providers = self
            .manifest_providers
            .iter()
            .any(crate::manifest::Provider::is_enabled);
        if !has_custom_application && !has_enabled_providers {
            return Ok(());
        }

        let class_descriptor = self
            .application_class_descriptor
            .clone()
            .unwrap_or_else(|| "Landroid/app/Application;".to_owned());

        let application = self.allocate_object(class_descriptor.clone());
        self.runtime.framework.app.borrow_mut().application_instance = Some(application.clone());

        if has_custom_application {
            self.execute_optional_void_method(
                &class_descriptor,
                "<init>",
                &[application.clone()],
                depth + 1,
            )?;
        }

        // cite: frameworks-base ActivityThread.java#handleBindApplication, installContentProviders
        self.install_content_providers(&application, depth + 1)?;

        if has_custom_application {
            self.execute_optional_void_method(
                &class_descriptor,
                "onCreate",
                &[application],
                depth + 1,
            )?;
        }

        Ok(())
    }

    // cite: frameworks-base ActivityThread.java#installContentProviders, installProvider
    fn install_content_providers(&self, context: &DexValue, depth: usize) -> Result<()> {
        let providers = self.manifest_providers.clone();
        for provider in &providers {
            if !provider.is_enabled() {
                continue;
            }
            let class_descriptor = normalize_class_name(&provider.name);
            let init_method = DexMethodId {
                class_descriptor: class_descriptor.clone(),
                name: "<init>".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "V".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: Vec::new(),
                },
            };
            if self.resolve_exact_method(&init_method)?.is_none() {
                continue;
            }
            let instance = self.allocate_object(class_descriptor.clone());
            self.execute_optional_void_method(
                &class_descriptor,
                "<init>",
                &[instance.clone()],
                depth + 1,
            )?;

            let info =
                crate::framework::android::content::pm::build_provider_info(self.fw(), provider);
            let attach_info = DexMethodId {
                class_descriptor: class_descriptor.clone(),
                name: "attachInfo".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "VLL".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec![
                        "Landroid/content/Context;".to_owned(),
                        "Landroid/content/pm/ProviderInfo;".to_owned(),
                    ],
                },
            };
            if let Some(resolved) =
                self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &attach_info)?
            {
                let args = [instance, context.clone(), info];
                match self.execute_method(None, &resolved, Some(&args), depth + 1)? {
                    DexExecutionResult::Parked(execution) => {
                        self.discard_parked_execution(&execution);
                    }
                    DexExecutionResult::Void
                    | DexExecutionResult::Int(_)
                    | DexExecutionResult::Value(_)
                    | DexExecutionResult::Throw(_) => {}
                }
            } else {
                let context_field = DexFieldId {
                    class_descriptor: "Landroid/content/ContentProvider;".to_owned(),
                    name: "mContext".to_owned(),
                    type_descriptor: "Landroid/content/Context;".to_owned(),
                };
                self.write_stored_instance_field(&instance, &context_field, context.clone());
                let on_create = DexMethodId {
                    class_descriptor: class_descriptor.clone(),
                    name: "onCreate".to_owned(),
                    proto: crate::dex::DexProto {
                        shorty: "Z".to_owned(),
                        return_type: "Z".to_owned(),
                        parameters: Vec::new(),
                    },
                };
                if let Some(resolved) =
                    self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &on_create)?
                {
                    match self.execute_method(None, &resolved, Some(&[instance]), depth + 1)? {
                        DexExecutionResult::Parked(execution) => {
                            self.discard_parked_execution(&execution);
                        }
                        DexExecutionResult::Void
                        | DexExecutionResult::Int(_)
                        | DexExecutionResult::Value(_)
                        | DexExecutionResult::Throw(_) => {}
                    }
                }
            }
        }
        Ok(())
    }

    fn execute_optional_void_method(
        &self,
        class_descriptor: &str,
        method_name: &str,
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<()> {
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        // cite: frameworks-base Instrumentation.java#callApplicationOnCreate
        let resolved = if method_name == "<init>" {
            self.resolve_exact_method(&method)?
        } else {
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        };
        let Some(resolved) = resolved else {
            return Ok(());
        };
        let result = self.execute_method(None, &resolved, Some(arguments), depth)?;

        match &result {
            DexExecutionResult::Void => return Ok(()),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(execution);
            }
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => {}
        }

        Err(FenestraError::new(format!(
            "Application method returned a value\nclass: {class_descriptor}\nmethod: {}\nresult: {result}",
            resolved.method.display_signature()
        )))
    }

    fn dispatch_pending_main_loop(&self, width: u32, height: u32, depth: usize) -> Result<usize> {
        Ok(self
            .dispatch_pending_main_loop_with_budget(
                width,
                height,
                depth,
                MAX_UI_THREAD_PUMP_PASSES,
                None,
            )?
            .dispatched)
    }

    fn dispatch_pending_main_loop_with_budget(
        &self,
        width: u32,
        height: u32,
        depth: usize,
        max_passes: usize,
        max_work_items_per_pass: Option<usize>,
    ) -> Result<MainLoopDispatchResult> {
        // cite: frameworks-base ActivityThread.java#main
        self.with_current_guest_thread(main_guest_thread_reference(), || {
            self.dispatch_pending_main_loop_as_main_thread(
                width,
                height,
                depth,
                max_passes,
                max_work_items_per_pass,
            )
        })
    }

    fn dispatch_pending_main_loop_as_main_thread(
        &self,
        width: u32,
        height: u32,
        depth: usize,
        max_passes: usize,
        max_work_items_per_pass: Option<usize>,
    ) -> Result<MainLoopDispatchResult> {
        let mut dispatched = 0usize;
        let mut dispatched_frame_batch = false;
        let mut pumped_gl_surfaces = false;
        let mut advanced_virtual_time = false;
        let mut work_budget_exhausted = false;

        for pass in 0..max_passes {
            dispatched +=
                crate::framework::android::media::media_player::pump_media_player_completions(
                    self, 0,
                )?;
            dispatched +=
                crate::framework::android::net::network_callback::pump_network_callbacks(self, 0)?;
            dispatched += crate::framework::android::media::codec_events::pump_media_codecs(self);
            dispatched += crate::framework::android::app::job::job_runner::pump_jobs(self, 0)?;
            if self
                .fw()
                .exec_all_pending_fragment_transactions(depth + 1)?
            {
                dispatched += 1;
            }
            let work = self
                .runtime
                .take_main_thread_work_with_limit(!dispatched_frame_batch, max_work_items_per_pass);
            let work_items = work.tasks.len()
                + work.handler_posts.len()
                + work.choreographer_callbacks.len()
                + work.frame_callbacks.len()
                + work.thread_resumes.len();
            let has_frame_callbacks = !work.choreographer_callbacks.is_empty()
                || !work.frame_callbacks.is_empty()
                || !work.vsync_callbacks.is_empty();
            let traversal_pending = self.runtime.has_dispatchable_traversal_request();
            let gl_pending = !pumped_gl_surfaces && self.runtime.has_active_gl_surface_work();

            if work.tasks.is_empty()
                && work.handler_posts.is_empty()
                && !has_frame_callbacks
                && work.thread_resumes.is_empty()
                && !traversal_pending
                && !gl_pending
            {
                if !advanced_virtual_time {
                    let frame_interval_millis_ceil = self.runtime.frame_interval_millis_ceil();
                    let advanced_to_timed_event = self
                        .runtime
                        .advance_main_thread_uptime_to_next_timed_event(frame_interval_millis_ceil);
                    if advanced_to_timed_event {
                        advanced_virtual_time = true;
                        self.runtime.resume_expired_parked_threads();
                        trace::event(
                            "runtime",
                            format!(
                                "main loop pass {pass} advanced uptime to the next timed event"
                            ),
                        );
                        continue;
                    }
                }

                trace::event(
                    "runtime",
                    format!("main loop pass {pass} stopped with no pending main-thread work"),
                );
                break;
            }

            trace::event(
                "runtime",
                format!(
                    "main loop pass {pass} tasks={} handler_posts={} frame_callbacks={} thread_resumes={} traversal_pending={}",
                    work.tasks.len(),
                    work.handler_posts.len(),
                    work.choreographer_callbacks.len() + work.frame_callbacks.len(),
                    work.thread_resumes.len(),
                    traversal_pending
                ),
            );

            for task in work.tasks {
                trace::event(
                    "runtime",
                    format!("main loop pass {pass} dispatch task {task:?}"),
                );
                {
                    let _span = trace::span("runtime", "dispatch main-thread task");
                    self.dispatch_main_thread_task(task, depth + 1)?;
                }
                dispatched += 1;
            }

            for post in work.handler_posts {
                trace::event(
                    "runtime",
                    format!(
                        "main loop pass {pass} dispatch Handler.post handler={} runnable={} delay_ms={} due_time_ms={}",
                        post.handler_key, post.runnable, post.delay_millis, post.due_time_millis
                    ),
                );
                {
                    let _span = trace::span("runtime", "dispatch Handler.post callback");
                    self.dispatch_handler_post(&post, depth + 1)?;
                }
                dispatched += 1;
            }

            if has_frame_callbacks {
                let frame_time_nanos = {
                    let runtime = &self.runtime;
                    let frame_time_nanos = runtime.take_frame_time_nanos();
                    runtime.advance_main_thread_uptime_to_frame(frame_time_nanos);
                    frame_time_nanos
                };
                for callback in work.choreographer_callbacks {
                    trace::event(
                        "runtime",
                        format!(
                            "main loop pass {pass} dispatch Choreographer callback type={} action={} frame_time_nanos={frame_time_nanos}",
                            callback.callback_type, callback.action
                        ),
                    );
                    {
                        let method_metric_start = crate::method_metrics::start_timing();
                        let _span =
                            trace::span("runtime", "dispatch Choreographer runnable callback");
                        let result = self.dispatch_runnable(
                            &callback.action,
                            "Choreographer callback",
                            depth + 1,
                        );
                        crate::method_metrics::record_render_callback_elapsed(method_metric_start);
                        result?;
                    }
                    dispatched += 1;
                }
                for callback in work.frame_callbacks {
                    trace::event(
                        "runtime",
                        format!(
                            "main loop pass {pass} dispatch frame callback {callback} frame_time_nanos={frame_time_nanos}"
                        ),
                    );
                    {
                        let method_metric_start = crate::method_metrics::start_timing();
                        let _span = trace::span("runtime", "dispatch Choreographer frame callback");
                        let result =
                            self.dispatch_frame_callback(&callback, frame_time_nanos, depth + 1);
                        crate::method_metrics::record_render_callback_elapsed(method_metric_start);
                        result?;
                    }
                    dispatched += 1;
                }
                for callback in work.vsync_callbacks {
                    let method_metric_start = crate::method_metrics::start_timing();
                    let _span = trace::span("runtime", "dispatch Choreographer vsync callback");
                    self.runtime
                        .set_vsync_callback_frame(Some(frame_time_nanos));
                    let result = self.dispatch_vsync_callback(&callback, depth + 1);
                    self.runtime.set_vsync_callback_frame(None);
                    crate::method_metrics::record_render_callback_elapsed(method_metric_start);
                    result?;
                    dispatched += 1;
                }
            }
            if has_frame_callbacks {
                dispatched_frame_batch = true;
            }

            for resume in work.thread_resumes {
                trace::event(
                    "runtime",
                    format!(
                        "main loop pass {pass} resume parked thread {}",
                        resume.thread
                    ),
                );
                {
                    let _span = trace::span("runtime", "resume parked Java thread");
                    self.resume_parked_thread(resume.thread, resume.execution, depth + 1)?;
                }
                dispatched += 1;
            }

            if self.runtime.has_dispatchable_traversal_request() {
                trace::event(
                    "runtime",
                    format!("main loop pass {pass} dispatch ViewRoot traversal"),
                );
                // cite: frameworks-base ViewRootImpl.java#performTraversals
                let cancel_draw = {
                    let _span = trace::span("runtime", "dispatch ViewTreeObserver pre-draw");
                    self.fw().dispatch_view_tree_pre_draw_listeners(depth + 1)?
                };
                if cancel_draw {
                    trace::event(
                        "runtime",
                        format!("main loop pass {pass} traversal canceled by pre-draw listener"),
                    );
                } else {
                    let render_metric_start = crate::render_metrics::start_timing();
                    let frames = {
                        let _span = trace::span("runtime", "dispatch ViewRoot traversal");
                        self.fw()
                            .dispatch_runtime_view_frames(width, height, depth + 1)?
                    };
                    crate::render_metrics::record_traversal_elapsed(render_metric_start);
                    dispatched += frames;
                    if frames > 0 {
                        let listeners = {
                            let _span =
                                trace::span("runtime", "dispatch ViewTreeObserver global layout");
                            self.fw()
                                .dispatch_view_tree_global_layout_listeners(depth + 1)?
                        };
                        dispatched += listeners;
                    }
                }
            }

            dispatched += self.pump_surface_holders(depth + 1)?;
            dispatched += crate::framework::android::view::video_layer::show_due_video_frames(self);

            if !pumped_gl_surfaces && self.runtime.has_active_gl_surface_work() {
                pumped_gl_surfaces = true;
                let gl_frames = self.pump_gl_surface_views(width, height, depth + 1)?;
                dispatched += gl_frames;
            }

            trace::event(
                "runtime",
                format!("main loop pass {pass} callbacks complete for {width}x{height} surface"),
            );

            if let Some(max_work_items) = max_work_items_per_pass {
                if work_items >= max_work_items && self.runtime.has_pending_main_work() {
                    work_budget_exhausted = true;
                }
            }
        }

        Ok(MainLoopDispatchResult {
            dispatched,
            work_budget_exhausted,
        })
    }

    fn dispatch_main_thread_task(&self, task: MainThreadTask, depth: usize) -> Result<()> {
        match task {
            MainThreadTask::LaunchActivity {
                class_descriptor,
                launch_intent,
            } => {
                self.fw()
                    .dispatch_activity_launch(&class_descriptor, launch_intent, depth)?;
            }
            MainThreadTask::InvalidateOptionsMenu { activity } => {
                let Some(class_descriptor) = value_class_descriptor(&activity).map(str::to_owned)
                else {
                    return Err(FenestraError::new(format!(
                        "invalidateOptionsMenu requires an object-backed activity\nactivity: {activity}"
                    )));
                };
                self.fw()
                    .capture_options_menu(&class_descriptor, &activity, depth)?;
            }
            MainThreadTask::StartThread { thread } => {
                self.run_started_thread(&thread, depth)?;
            }
            MainThreadTask::Broadcast { intent } => {
                self.fw().dispatch_broadcast(&intent, depth)?;
            }
        }

        Ok(())
    }

    // cite: libcore Thread.java#start, run
    pub(super) fn pump_pending_started_threads(&self, depth: usize) -> Result<bool> {
        let mut threads = Vec::new();
        {
            let mut vm = self.runtime.vm.borrow_mut();
            let mut remaining = Vec::with_capacity(vm.main_thread_tasks.len());
            for task in vm.main_thread_tasks.drain(..) {
                match task {
                    MainThreadTask::StartThread { thread } => threads.push(thread),
                    other => remaining.push(other),
                }
            }
            vm.main_thread_tasks = remaining;
        }
        let ran = !threads.is_empty();
        for thread in threads {
            self.run_started_thread(&thread, depth + 1)?;
        }
        Ok(ran)
    }

    // cite: libcore Thread.java#start, run
    fn run_started_thread(&self, thread: &DexValue, depth: usize) -> Result<()> {
        self.with_current_guest_thread(thread.clone(), || {
            self.run_started_thread_as_current(thread, depth)
        })
    }

    fn run_started_thread_as_current(&self, thread: &DexValue, depth: usize) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(thread).map(str::to_owned) else {
            return Err(FenestraError::new(format!(
                "Thread.start requires an object-backed Thread receiver\nreceiver: {thread}"
            )));
        };
        let run_method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "run".to_owned(),
            proto: dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };

        if let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &run_method)?
        {
            let result =
                self.execute_method(None, &resolved, Some(&[thread.clone()]), depth + 1)?;
            return self.finish_started_thread(thread, result, &class_descriptor);
        }

        if let Some(target) = self.fw().thread_target(thread) {
            if target != DexValue::Null {
                let Some(target_descriptor) = value_class_descriptor(&target).map(str::to_owned)
                else {
                    return Err(FenestraError::new(format!(
                        "Thread.start target requires an object-backed Runnable\ntarget: {target}"
                    )));
                };
                let target_run_method = DexMethodId {
                    class_descriptor: target_descriptor.clone(),
                    name: "run".to_owned(),
                    proto: dex::DexProto {
                        shorty: "V".to_owned(),
                        return_type: "V".to_owned(),
                        parameters: Vec::new(),
                    },
                };
                let Some(resolved) = self.resolve_exact_method_in_class_hierarchy(
                    &target_descriptor,
                    &target_run_method,
                )?
                else {
                    // cite: libcore Thread.java#run
                    // cite: libcore FutureTask.java#run
                    if self.descriptor_matches_type(
                        &target_descriptor,
                        "Ljava/util/concurrent/FutureTask;",
                    ) {
                        let result = self.future_task_run_as_current(&target, depth + 1)?;
                        return self.finish_started_thread(thread, result, &target_descriptor);
                    }
                    return Err(FenestraError::new(format!(
                        "Thread.start target Runnable.run() was not found\nrunnable class: {target_descriptor}"
                    )));
                };
                let result = self.execute_method(None, &resolved, Some(&[target]), depth + 1)?;
                return self.finish_started_thread(thread, result, &target_descriptor);
            }
        }

        self.fw().thread_terminated(thread);
        Ok(())
    }

    fn finish_started_thread(
        &self,
        thread: &DexValue,
        result: DexExecutionResult,
        class_descriptor: &str,
    ) -> Result<()> {
        if !matches!(result, DexExecutionResult::Parked(_)) {
            self.fw().thread_terminated(thread);
        }
        match result {
            DexExecutionResult::Void => {
                self.runtime
                    .framework
                    .app
                    .borrow_mut()
                    .busy_executor_workers
                    .remove(&map_identity_key(thread));
                Ok(())
            }
            DexExecutionResult::Parked(execution) => {
                let cleanup_execution = execution.clone();
                if self
                    .runtime
                    .store_parked_thread(thread, execution)
                    .is_some()
                {
                    return Ok(());
                }
                self.runtime
                    .framework
                    .app
                    .borrow_mut()
                    .busy_executor_workers
                    .remove(&map_identity_key(thread));
                self.discard_parked_execution(&cleanup_execution);
                Err(FenestraError::new(format!(
                    "Thread.start could not store parked thread\nthread: {thread}"
                )))
            }
            DexExecutionResult::Throw(exception) => {
                self.runtime
                    .framework
                    .app
                    .borrow_mut()
                    .busy_executor_workers
                    .remove(&map_identity_key(thread));
                Err(FenestraError::new(format!(
                    "Thread run() threw uncaught {}\nclass: {class_descriptor}",
                    self.describe_uncaught_throw(&exception)
                )))
            }
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => {
                self.runtime
                    .framework
                    .app
                    .borrow_mut()
                    .busy_executor_workers
                    .remove(&map_identity_key(thread));
                Err(FenestraError::new(format!(
                    "Thread run() did not complete normally\nclass: {class_descriptor}"
                )))
            }
        }
    }

    fn dispatch_runnable(&self, runnable: &DexValue, context: &str, depth: usize) -> Result<()> {
        // cite: libcore FutureTask.java#run
        if value_class_descriptor(runnable) == Some("Ljava/util/concurrent/FutureTask;") {
            return self.future_task_run(runnable, depth);
        }

        if value_class_descriptor(runnable) == Some("Landroid/os/Message;") {
            return self.dispatch_handler_message(runnable, depth);
        }

        self.dispatch_object_void_method(
            runnable,
            "run",
            dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
            Vec::new(),
            context,
            depth,
        )
    }

    fn handler_thread_of(&self, handler_key: &str) -> Option<DexValue> {
        let looper = self
            .runtime
            .vm
            .borrow()
            .handler_loopers
            .get(handler_key)
            .cloned()?;
        self.read_stored_instance_field(&looper, &looper_thread_field())
    }

    fn dispatch_handler_post(&self, post: &HandlerPost, depth: usize) -> Result<()> {
        let dispatch = || self.dispatch_runnable(&post.runnable, "Handler.post", depth);
        match self.handler_thread_of(&post.handler_key) {
            Some(thread) => self.with_current_guest_thread(thread, dispatch),
            None => dispatch(),
        }?;
        // cite: frameworks-base Looper.java#loopOnce
        crate::framework::android::os::message_pool::recycle_if_message(self, &post.runnable);
        Ok(())
    }

    // cite: libcore Object.java#wait
    // cite: frameworks-base Looper.java#loop
    pub(super) fn run_while_looper_waits(&self, millis: Option<i64>, depth: usize) -> Result<()> {
        self.pump_pending_started_threads(depth)?;
        crate::framework::android::media::codec_events::pump_media_codecs(self);
        let current = self.runtime.vm.borrow().current_guest_thread.clone();
        let now = self.runtime.vm.borrow().main_thread_uptime_millis;
        let queued: Vec<HandlerPost> = self.runtime.vm.borrow().handler_posts.clone();
        let mut others: Vec<HandlerPost> = queued
            .into_iter()
            .filter(|post| {
                self.handler_thread_of(&post.handler_key)
                    .is_some_and(|thread| thread != current)
            })
            .collect();
        others.sort_by(handler_post_dispatch_order);
        let next_due = others.iter().map(|post| post.due_time_millis).min();
        others.retain(|post| post.due_time_millis <= now);
        for post in &others {
            let removed = {
                let mut vm = self.runtime.vm.borrow_mut();
                let before = vm.handler_posts.len();
                vm.handler_posts
                    .retain(|queued| queued.sequence != post.sequence);
                vm.handler_posts.len() != before
            };
            if removed {
                self.dispatch_handler_post(post, depth + 1)?;
            }
        }
        if others.is_empty() {
            let timeout = millis.filter(|&millis| millis > 0);
            let until_due = next_due.map(|due| due.saturating_sub(now));
            let until_decoded = self.runtime.awaits_video_decoder().then_some(1);
            if let Some(step) = timeout
                .into_iter()
                .chain(until_due)
                .chain(until_decoded)
                .min()
            {
                let step = step.max(1);
                std::thread::sleep(std::time::Duration::from_millis(step as u64));
                let mut vm = self.runtime.vm.borrow_mut();
                vm.main_thread_uptime_millis = vm.main_thread_uptime_millis.max(now + step);
            }
        }
        Ok(())
    }

    // cite: frameworks-base Handler.java#dispatchMessage, handleCallback, handleMessage
    fn dispatch_handler_message(&self, message: &DexValue, depth: usize) -> Result<()> {
        if let Some(callback) =
            self.read_stored_instance_field(message, &message_object_field("callback"))
        {
            if !matches!(callback, DexValue::Null | DexValue::Int(0)) {
                return self.dispatch_runnable(&callback, "Message callback", depth + 1);
            }
        }
        let Some(target) =
            self.read_stored_instance_field(message, &message_handler_field("target"))
        else {
            return Ok(());
        };
        if let Some(callback) = self.read_stored_instance_field(&target, &handler_callback_field())
        {
            if self.handle_message(&callback, "Z", message, depth)? == Some(DexValue::Int(1)) {
                return Ok(());
            }
        }
        self.handle_message(&target, "V", message, depth)?;
        Ok(())
    }

    fn handle_message(
        &self,
        receiver: &DexValue,
        return_type: &str,
        message: &DexValue,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        let Some(class_descriptor) = value_class_descriptor(receiver) else {
            return Ok(None);
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "handleMessage".to_owned(),
            proto: dex::DexProto {
                shorty: format!("{return_type}L"),
                return_type: return_type.to_owned(),
                parameters: vec!["Landroid/os/Message;".to_owned()],
            },
        };
        let arguments = [receiver.clone(), message.clone()];
        let result = match self
            .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        {
            Some(resolved) => self.execute_method(None, &resolved, Some(&arguments), depth + 1)?,
            None => {
                let invocation = DexInvocation {
                    kind: dex_interpreter::DexInvokeKind::Virtual,
                    method_index: 0,
                    range: false,
                    argument_registers: smallvec::SmallVec::new(),
                    arguments: arguments.into_iter().collect(),
                };
                let builtin = self.invoke_builtin_method_in_hierarchy_at_depth(
                    &method,
                    &invocation,
                    depth + 1,
                    None,
                )?;
                let Some(result) = builtin else {
                    return Ok(None);
                };
                result
            }
        };
        match result {
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "Handler.handleMessage threw uncaught {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Int(value) => Ok(Some(DexValue::Int(value))),
            _ => Ok(None),
        }
    }

    pub(in crate::dex_run) fn future_task_run_invocation(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(receiver) = invocation.arguments.first() else {
            return Err(FenestraError::new("FutureTask.run requires a receiver"));
        };
        self.future_task_run_as_current(receiver, depth)
    }

    // cite: libcore FutureTask.java#run
    fn future_task_run(&self, receiver: &DexValue, depth: usize) -> Result<()> {
        let result = self.with_current_guest_thread(background_pool_thread_reference(), || {
            self.future_task_run_as_current(receiver, depth)
        })?;
        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "FutureTask.run() threw uncaught {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "FutureTask.run() did not complete normally",
                ))
            }
            _ => Ok(()),
        }
    }

    fn future_task_run_as_current(
        &self,
        receiver: &DexValue,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if self.read_stored_instance_field(receiver, &future_task_done_field())
            == Some(DexValue::Int(1))
        {
            return Ok(DexExecutionResult::Void);
        }

        if let Some(callable) =
            self.read_stored_instance_field(receiver, &future_task_callable_field())
        {
            if callable != DexValue::Null {
                return self.future_task_run_callable(receiver, &callable, depth);
            }
        }
        if let Some(runnable) =
            self.read_stored_instance_field(receiver, &future_task_runnable_field())
        {
            if runnable != DexValue::Null {
                return self.future_task_run_runnable(receiver, &runnable, depth);
            }
        }

        Err(FenestraError::new(
            "FutureTask.run has neither a callable nor a runnable",
        ))
    }

    // cite: libcore FutureTask.java#run
    fn future_task_run_callable(
        &self,
        receiver: &DexValue,
        callable: &DexValue,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(class_descriptor) = value_class_descriptor(callable).map(str::to_owned) else {
            return Err(FenestraError::new(
                "FutureTask.run requires an object-backed Callable",
            ));
        };
        let call_method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "call".to_owned(),
            proto: dex::DexProto {
                shorty: "L".to_owned(),
                return_type: "Ljava/lang/Object;".to_owned(),
                parameters: Vec::new(),
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &call_method)?
        else {
            return Err(FenestraError::new(format!(
                "FutureTask.run Callable.call() was not found\ncallable class: {class_descriptor}"
            )));
        };

        let result = self.execute_method(None, &resolved, Some(&[callable.clone()]), depth + 1)?;
        self.future_task_store_result(receiver, None, result, depth)
    }

    // cite: libcore Executors.java#callable, RunnableAdapter
    // cite: libcore FutureTask.java#run, setException, finishCompletion
    fn future_task_run_runnable(
        &self,
        receiver: &DexValue,
        runnable: &DexValue,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(class_descriptor) = value_class_descriptor(runnable).map(str::to_owned) else {
            return Err(FenestraError::new(
                "FutureTask.run requires an object-backed Runnable",
            ));
        };
        let run_method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "run".to_owned(),
            proto: dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        let exec_result = if let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &run_method)?
        {
            self.execute_method(None, &resolved, Some(&[runnable.clone()]), depth + 1)?
        } else if self
            .descriptor_matches_type(&class_descriptor, "Ljava/util/concurrent/FutureTask;")
        {
            self.future_task_run_as_current(runnable, depth + 1)?
        } else {
            return Err(FenestraError::new(format!(
                "FutureTask.run Runnable.run() was not found\nrunnable class: {class_descriptor}"
            )));
        };

        let fixed_result = self
            .read_stored_instance_field(receiver, &future_task_runnable_result_field())
            .unwrap_or(DexValue::Null);
        self.future_task_store_result(receiver, Some(&fixed_result), exec_result, depth)
    }

    // cite: libcore FutureTask.java#set, setException, finishCompletion
    fn future_task_store_result(
        &self,
        receiver: &DexValue,
        fixed_result: Option<&DexValue>,
        result: DexExecutionResult,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let outcome = match result {
            DexExecutionResult::Throw(exception) => {
                self.write_stored_instance_field(
                    receiver,
                    &future_task_exception_field(),
                    exception,
                );
                None
            }
            DexExecutionResult::Parked(mut execution) => {
                self.append_parked_runtime_action(
                    &mut execution,
                    ParkedRuntimeAction::CompleteFutureTask {
                        receiver: receiver.clone(),
                        fixed_result: fixed_result.cloned(),
                    },
                );
                return Ok(DexExecutionResult::Parked(execution));
            }
            DexExecutionResult::Value(value) => Some(value),
            DexExecutionResult::Int(value) => Some(DexValue::Int(value)),
            DexExecutionResult::Void => Some(DexValue::Null),
        };
        if let Some(outcome) = outcome {
            self.write_stored_instance_field(
                receiver,
                &future_task_outcome_field(),
                fixed_result.cloned().unwrap_or(outcome),
            );
        }
        self.write_stored_instance_field(receiver, &future_task_done_field(), DexValue::Int(1));
        self.future_task_finish_completion(receiver, depth)
    }

    // cite: libcore FutureTask.java#finishCompletion, done
    fn future_task_finish_completion(
        &self,
        receiver: &DexValue,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(class_descriptor) = value_class_descriptor(receiver).map(str::to_owned) else {
            return Ok(DexExecutionResult::Void);
        };
        let done_method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "done".to_owned(),
            proto: dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        if let Some(done_resolved) =
            self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &done_method)?
        {
            return match self.execute_method(
                None,
                &done_resolved,
                Some(&[receiver.clone()]),
                depth + 1,
            )? {
                DexExecutionResult::Void => Ok(DexExecutionResult::Void),
                DexExecutionResult::Throw(ex) => Ok(DexExecutionResult::Throw(ex)),
                DexExecutionResult::Parked(execution) => {
                    self.discard_parked_execution(&execution);
                    Ok(DexExecutionResult::Void)
                }
                _ => Ok(DexExecutionResult::Void),
            };
        }
        Ok(DexExecutionResult::Void)
    }

    // cite: libcore FutureTask.java#get, report
    pub(in crate::dex_run) fn future_task_get(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(receiver) = invocation.arguments.first().cloned() else {
            return Err(FenestraError::new("FutureTask.get requires a receiver"));
        };

        let already_done = self.read_stored_instance_field(&receiver, &future_task_done_field())
            == Some(DexValue::Int(1));
        if !already_done {
            let result = self
                .with_current_guest_thread(background_pool_thread_reference(), || {
                    self.future_task_run_as_current(&receiver, depth)
                })?;
            match result {
                DexExecutionResult::Parked(mut execution) => {
                    self.append_parked_runtime_action(
                        &mut execution,
                        ParkedRuntimeAction::ReportFutureTask { receiver },
                    );
                    return Ok(DexExecutionResult::Parked(execution));
                }
                DexExecutionResult::Throw(exception) => {
                    return Ok(DexExecutionResult::Throw(exception))
                }
                _ => {}
            }
        }

        Ok(self.future_task_report(&receiver))
    }

    // cite: libcore FutureTask.java#report
    fn future_task_report(&self, receiver: &DexValue) -> DexExecutionResult {
        let cancelled = self.read_stored_instance_field(receiver, &future_task_cancelled_field())
            == Some(DexValue::Int(1));
        if cancelled {
            let exception =
                self.allocate_object("Ljava/util/concurrent/CancellationException;".to_owned());
            return DexExecutionResult::Throw(exception);
        }

        if let Some(cause) =
            self.read_stored_instance_field(receiver, &future_task_exception_field())
        {
            if cause != DexValue::Null {
                let exception =
                    self.allocate_object("Ljava/util/concurrent/ExecutionException;".to_owned());
                self.write_stored_instance_field(&exception, &future_task_get_cause_field(), cause);
                return DexExecutionResult::Throw(exception);
            }
        }

        let outcome = self
            .read_stored_instance_field(receiver, &future_task_outcome_field())
            .unwrap_or(DexValue::Null);
        DexExecutionResult::Value(outcome)
    }

    // cite: frameworks-base Choreographer.java#VsyncCallback, onVsync
    fn dispatch_vsync_callback(&self, callback: &DexValue, depth: usize) -> Result<()> {
        self.dispatch_object_void_method(
            callback,
            "onVsync",
            dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/view/Choreographer$FrameData;".to_owned()],
            },
            vec![DexValue::Reference(
                "Landroid/view/Choreographer$FrameData;:main".into(),
            )],
            "Choreographer.VsyncCallback",
            depth,
        )
    }

    fn dispatch_frame_callback(
        &self,
        callback: &DexValue,
        frame_time_nanos: i64,
        depth: usize,
    ) -> Result<()> {
        self.dispatch_object_void_method(
            callback,
            "doFrame",
            dex::DexProto {
                shorty: "VJ".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["J".to_owned()],
            },
            vec![
                DexValue::Long(frame_time_nanos),
                DexValue::Long(frame_time_nanos),
            ],
            "Choreographer.FrameCallback",
            depth,
        )
    }

    // cite: libcore LockSupport.java#park, unpark
    // cite: libcore Thread.java#start
    pub(super) fn complete_parked_current_thread(
        &self,
        execution: DexParkedExecution,
        depth: usize,
    ) -> Result<()> {
        let waiting_thread = self.runtime.vm.borrow().current_guest_thread.clone();
        let cleanup_execution = execution.clone();
        if self
            .runtime
            .store_parked_thread(&waiting_thread, execution)
            .is_none()
        {
            self.discard_parked_execution(&cleanup_execution);
            return Err(FenestraError::new(format!(
                "parked Java thread could not be stored\nthread: {waiting_thread}"
            )));
        }
        for _ in 0..MAX_PARKED_THREAD_WAIT_PASSES {
            let started = self.pump_pending_started_threads(depth + 1)?;
            let resumes = self.runtime.take_thread_resumes();
            let resumed = !resumes.is_empty();
            for resume in resumes {
                self.resume_parked_thread(resume.thread, resume.execution, depth + 1)?;
            }
            if !self.runtime.thread_is_waiting(&waiting_thread) {
                return Ok(());
            }
            if started || resumed {
                continue;
            }
            let advanced = self
                .runtime
                .advance_main_thread_uptime_to_next_timed_event(i64::MAX);
            if !advanced {
                break;
            }
            self.runtime.resume_expired_parked_threads();
        }
        Err(FenestraError::new(format!(
            "parked Java thread was never unparked\nthread: {waiting_thread}"
        )))
    }

    fn resume_parked_thread(
        &self,
        thread: DexValue,
        execution: DexParkedExecution,
        depth: usize,
    ) -> Result<()> {
        let gl_surface_key = self
            .runtime
            .framework
            .gles
            .borrow()
            .surface_key_for_gl_thread(&thread);
        if let Some(surface_key) = gl_surface_key {
            self.runtime.framework.gles.borrow_mut().active_surface_key = Some(surface_key.clone());
            let result = self.with_current_guest_thread(thread.clone(), || {
                self.resume_parked_thread_as_current(thread.clone(), execution, depth)
            });
            self.runtime.framework.gles.borrow_mut().active_surface_key = None;
            result?;
            if !self.runtime.is_thread_parked(&thread) {
                self.snapshot_gl_surface_framebuffer(&surface_key);
            }
            return Ok(());
        }
        self.with_current_guest_thread(thread.clone(), || {
            self.resume_parked_thread_as_current(thread, execution, depth)
        })
    }

    // cite: cts GLSurfaceViewCtsActivity.java#GLSurfaceView, onResume, onPause
    // cite: frameworks-base SurfaceView.java#updateSurface, mRequestedFormat
    // cite: frameworks-base SurfaceHolder.java#surfaceCreated, surfaceChanged, surfaceRedrawNeeded, surfaceDestroyed
    fn pump_surface_holders(&self, depth: usize) -> Result<usize> {
        const RGB_565: i32 = 4;
        let holders: Vec<(String, DexValue, bool)> = self
            .runtime
            .framework
            .gles
            .borrow()
            .surface_holders
            .iter()
            .filter(|(_, holder)| !holder.callbacks.is_empty())
            .map(|(key, holder)| (key.clone(), holder.view.clone(), holder.follows_attachment))
            .collect();
        let mut dispatched = 0;
        for (key, view, follows_attachment) in holders {
            let fw = self.fw();
            let width = fw.read_view_bound(&view, "right") - fw.read_view_bound(&view, "left");
            let height = fw.read_view_bound(&view, "bottom") - fw.read_view_bound(&view, "top");
            let ready = (width > 0
                && height > 0
                && fw.view_value_is_attached_to_window(&view)
                && (follows_attachment || fw.view_value_is_shown(&view)))
            .then_some((width as u32, height as u32));
            let mut pending = Vec::new();
            if let Some(holder) = self
                .runtime
                .framework
                .gles
                .borrow_mut()
                .surface_holders
                .get_mut(&key)
            {
                for (callback, told) in &mut holder.callbacks {
                    for event in surface_events(*told, ready) {
                        pending.push((callback.clone(), event));
                    }
                    *told = ready;
                }
            }
            let holder = DexValue::Reference(format!("Landroid/view/SurfaceHolder;:{key}").into());
            if ready.is_none() {
                self.runtime
                    .framework
                    .gles
                    .borrow_mut()
                    .video_layers
                    .remove(&key);
            }
            for (callback, event) in pending {
                dispatched += 1;
                match event {
                    SurfaceEvent::Created => self.call_surface_callback(
                        &callback,
                        "surfaceCreated",
                        &holder,
                        &[],
                        depth,
                    )?,
                    SurfaceEvent::Destroyed => self.call_surface_callback(
                        &callback,
                        "surfaceDestroyed",
                        &holder,
                        &[],
                        depth,
                    )?,
                    SurfaceEvent::Changed(w, h) => {
                        self.call_surface_callback(
                            &callback,
                            "surfaceChanged",
                            &holder,
                            &[RGB_565, w as i32, h as i32],
                            depth,
                        )?;
                        let redraw = value_class_descriptor(&callback).is_some_and(|class| {
                            self.descriptor_matches_type(
                                class,
                                "Landroid/view/SurfaceHolder$Callback2;",
                            )
                        });
                        if redraw {
                            self.call_surface_callback(
                                &callback,
                                "surfaceRedrawNeeded",
                                &holder,
                                &[],
                                depth,
                            )?;
                        }
                    }
                }
            }
        }
        Ok(dispatched)
    }

    fn call_surface_callback(
        &self,
        callback: &DexValue,
        name: &str,
        holder: &DexValue,
        ints: &[i32],
        depth: usize,
    ) -> Result<()> {
        let mut parameters = vec!["Landroid/view/SurfaceHolder;".to_owned()];
        parameters.extend(ints.iter().map(|_| "I".to_owned()));
        let proto = dex::DexProto {
            shorty: format!("VL{}", "I".repeat(ints.len())),
            return_type: "V".to_owned(),
            parameters,
        };
        let mut arguments = vec![holder.clone()];
        arguments.extend(ints.iter().map(|value| DexValue::Int(*value)));
        match self.dispatch_object_method(callback, name, proto, arguments, name, depth)? {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "SurfaceHolder.Callback.{name} threw {}",
                self.describe_uncaught_throw(&exception)
            ))),
            _ => Err(FenestraError::new(format!(
                "SurfaceHolder.Callback.{name} did not complete normally"
            ))),
        }
    }

    fn pump_gl_surface_views(&self, width: u32, height: u32, depth: usize) -> Result<usize> {
        let keys: Vec<String> = {
            let gles = self.runtime.framework.gles.borrow();
            let mut active: Vec<String> = gles
                .gl_surface_views
                .iter()
                .filter(|(_, surface)| surface.wants_frame())
                .map(|(key, _)| key.clone())
                .collect();
            active.sort();
            active
        };
        if keys.is_empty() {
            return Ok(0);
        }

        let mut rendered = 0usize;
        for key in keys {
            rendered += self.pump_single_gl_surface_view(&key, width, height, depth)?;
        }
        Ok(rendered)
    }

    // cite: cts GLSurfaceViewCtsActivity.java#GLSurfaceView, onResume, onPause
    fn pump_single_gl_surface_view(
        &self,
        key: &str,
        fallback_width: u32,
        fallback_height: u32,
        depth: usize,
    ) -> Result<usize> {
        let (view, renderer, config_chooser, existing_thread, existing_gl10) = {
            let gles = self.runtime.framework.gles.borrow();
            let Some(surface) = gles.gl_surface_views.get(key) else {
                return Ok(0);
            };
            if !surface.wants_frame() {
                return Ok(0);
            }
            let Some(renderer) = surface.renderer.clone() else {
                return Ok(0);
            };
            (
                surface.view.clone(),
                renderer,
                surface.config_chooser.clone(),
                surface.gl_thread.clone(),
                surface.gl10.clone(),
            )
        };

        let gl_thread = match existing_thread {
            Some(thread) => thread,
            None => {
                let thread = self.allocate_object("Ljava/lang/Thread;".to_owned());
                if let Some(surface) = self
                    .runtime
                    .framework
                    .gles
                    .borrow_mut()
                    .gl_surface_views
                    .get_mut(key)
                {
                    surface.gl_thread = Some(thread.clone());
                }
                thread
            }
        };
        let gl10 = match existing_gl10 {
            Some(gl) => gl,
            None => {
                let gl = self.allocate_object("Lcom/google/android/gles_jni/GLImpl;".to_owned());
                if let Some(surface) = self
                    .runtime
                    .framework
                    .gles
                    .borrow_mut()
                    .gl_surface_views
                    .get_mut(key)
                {
                    surface.gl10 = Some(gl.clone());
                }
                gl
            }
        };

        let (surf_w, surf_h) = self.gl_surface_dimensions(&view, fallback_width, fallback_height);
        {
            let mut gles = self.runtime.framework.gles.borrow_mut();
            gles.active_surface_key = Some(key.to_owned());
            if let Some(surface) = gles.gl_surface_views.get_mut(key) {
                surface.context.resize_framebuffer(surf_w, surf_h);
            }
        }

        let result = self.with_current_guest_thread(gl_thread.clone(), || {
            self.run_gl_surface_step(
                key,
                &gl_thread,
                &gl10,
                &renderer,
                config_chooser.as_ref(),
                surf_w,
                surf_h,
                depth,
            )
        });
        self.runtime.framework.gles.borrow_mut().active_surface_key = None;
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn run_gl_surface_step(
        &self,
        key: &str,
        gl_thread: &DexValue,
        gl10: &DexValue,
        renderer: &DexValue,
        config_chooser: Option<&DexValue>,
        surf_w: u32,
        surf_h: u32,
        depth: usize,
    ) -> Result<usize> {
        let queued_events = {
            let mut gles = self.runtime.framework.gles.borrow_mut();
            gles.gl_surface_views
                .get_mut(key)
                .map(|surface| std::mem::take(&mut surface.queued_events))
                .unwrap_or_default()
        };
        for runnable in queued_events {
            self.dispatch_runnable(&runnable, "GLSurfaceView.queueEvent", depth + 1)?;
        }

        let (surface_created, last_w, last_h, in_flight_draw) = {
            let gles = self.runtime.framework.gles.borrow();
            let Some(surface) = gles.gl_surface_views.get(key) else {
                return Ok(0);
            };
            (
                surface.surface_created,
                surface.last_width,
                surface.last_height,
                surface.in_flight_draw,
            )
        };

        if !surface_created {
            let egl_config = if let Some(chooser) = config_chooser {
                let egl10 =
                    self.allocate_object("Ljavax/microedition/khronos/egl/EGL10;".to_owned());
                let egl_display =
                    self.allocate_object("Ljavax/microedition/khronos/egl/EGLDisplay;".to_owned());
                let proto = dex::DexProto {
                    shorty: "LLL".to_owned(),
                    return_type: "Ljavax/microedition/khronos/egl/EGLConfig;".to_owned(),
                    parameters: vec![
                        "Ljavax/microedition/khronos/egl/EGL10;".to_owned(),
                        "Ljavax/microedition/khronos/egl/EGLDisplay;".to_owned(),
                    ],
                };
                match self.invoke_object_method_raw(
                    chooser,
                    "chooseConfig",
                    proto,
                    vec![egl10, egl_display],
                    "GLSurfaceView.chooseConfig",
                    depth + 1,
                )? {
                    DexExecutionResult::Value(value) if value != DexValue::Null => value,
                    _ => self
                        .allocate_object("Ljavax/microedition/khronos/egl/EGLConfig;".to_owned()),
                }
            } else {
                self.allocate_object("Ljavax/microedition/khronos/egl/EGLConfig;".to_owned())
            };

            if let Some(surface) = self
                .runtime
                .framework
                .gles
                .borrow_mut()
                .gl_surface_views
                .get_mut(key)
            {
                surface.egl_config = Some(egl_config.clone());
            }

            let created_proto = dex::DexProto {
                shorty: "VLL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "Ljavax/microedition/khronos/opengles/GL10;".to_owned(),
                    "Ljavax/microedition/khronos/egl/EGLConfig;".to_owned(),
                ],
            };
            let _ = self.invoke_object_method_raw(
                renderer,
                "onSurfaceCreated",
                created_proto,
                vec![gl10.clone(), egl_config],
                "GLSurfaceView.Renderer.onSurfaceCreated",
                depth + 1,
            )?;

            let changed_proto = dex::DexProto {
                shorty: "VLII".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "Ljavax/microedition/khronos/opengles/GL10;".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                ],
            };
            let _ = self.invoke_object_method_raw(
                renderer,
                "onSurfaceChanged",
                changed_proto,
                vec![
                    gl10.clone(),
                    DexValue::Int(surf_w as i32),
                    DexValue::Int(surf_h as i32),
                ],
                "GLSurfaceView.Renderer.onSurfaceChanged",
                depth + 1,
            )?;

            if let Some(surface) = self
                .runtime
                .framework
                .gles
                .borrow_mut()
                .gl_surface_views
                .get_mut(key)
            {
                surface.surface_created = true;
                surface.last_width = surf_w;
                surface.last_height = surf_h;
            }
        } else if last_w != surf_w || last_h != surf_h {
            let changed_proto = dex::DexProto {
                shorty: "VLII".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "Ljavax/microedition/khronos/opengles/GL10;".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                ],
            };
            let _ = self.invoke_object_method_raw(
                renderer,
                "onSurfaceChanged",
                changed_proto,
                vec![
                    gl10.clone(),
                    DexValue::Int(surf_w as i32),
                    DexValue::Int(surf_h as i32),
                ],
                "GLSurfaceView.Renderer.onSurfaceChanged",
                depth + 1,
            )?;

            if let Some(surface) = self
                .runtime
                .framework
                .gles
                .borrow_mut()
                .gl_surface_views
                .get_mut(key)
            {
                surface.last_width = surf_w;
                surface.last_height = surf_h;
            }
        }

        if in_flight_draw {
            return Ok(0);
        }

        let draw_proto = dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljavax/microedition/khronos/opengles/GL10;".to_owned()],
        };
        let draw_result = self.invoke_object_method_raw(
            renderer,
            "onDrawFrame",
            draw_proto,
            vec![gl10.clone()],
            "GLSurfaceView.Renderer.onDrawFrame",
            depth + 1,
        )?;
        match draw_result {
            DexExecutionResult::Void => {
                self.snapshot_gl_surface_framebuffer(key);
                Ok(1)
            }
            DexExecutionResult::Parked(execution) => {
                let cleanup_execution = execution.clone();
                if self
                    .runtime
                    .store_parked_thread(gl_thread, execution)
                    .is_some()
                {
                    if let Some(surface) = self
                        .runtime
                        .framework
                        .gles
                        .borrow_mut()
                        .gl_surface_views
                        .get_mut(key)
                    {
                        surface.in_flight_draw = true;
                    }
                    return Ok(0);
                }
                self.discard_parked_execution(&cleanup_execution);
                Err(FenestraError::new(format!(
                    "GLSurfaceView GLThread could not store parked execution\nthread: {gl_thread}"
                )))
            }
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "GLSurfaceView.Renderer.onDrawFrame threw uncaught exception: {exception}"
            ))),
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => {
                self.snapshot_gl_surface_framebuffer(key);
                Ok(1)
            }
        }
    }

    fn gl_surface_dimensions(
        &self,
        view: &DexValue,
        fallback_width: u32,
        fallback_height: u32,
    ) -> (u32, u32) {
        let fw = self.fw();
        let left = fw.read_view_bound(view, "left");
        let top = fw.read_view_bound(view, "top");
        let right = fw.read_view_bound(view, "right");
        let bottom = fw.read_view_bound(view, "bottom");
        let laid_w = right.saturating_sub(left).max(0) as u32;
        let laid_h = bottom.saturating_sub(top).max(0) as u32;
        if laid_w > 0 && laid_h > 0 {
            return (laid_w, laid_h);
        }
        (fallback_width.max(1), fallback_height.max(1))
    }

    fn snapshot_gl_surface_framebuffer(&self, key: &str) {
        let mut gles = self.runtime.framework.gles.borrow_mut();
        if let Some(surface) = gles.gl_surface_views.get_mut(key) {
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            if crate::gles2::wgpu_presenter::direct_present_enabled()
                && std::env::var_os("AESOP_FENESTRA_RENDER_DUMP_PNG").is_none()
            {
                if let Some((generation, w, h)) =
                    surface.context.flush_and_publish_direct_gpu_frame()
                {
                    surface.framebuffer_width = w;
                    surface.framebuffer_height = h;
                    surface.framebuffer_rgba = None;
                    surface.direct_gpu_generation = Some(generation);
                    surface.in_flight_draw = false;
                    surface.dirty = false;
                    return;
                }
            }
            let rgba = surface.context.snapshot_top_down_rgba();
            surface.framebuffer_width = surface.context.framebuffer_width();
            surface.framebuffer_height = surface.context.framebuffer_height();
            surface.framebuffer_rgba = Some(rgba);
            surface.direct_gpu_generation = None;
            surface.in_flight_draw = false;
            surface.dirty = false;
        }
    }

    fn invoke_object_method_raw(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: dex::DexProto,
        mut arguments: Vec<DexValue>,
        context: &str,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(class_descriptor) = value_class_descriptor(receiver) else {
            return Err(FenestraError::new(format!(
                "{context} requires an object-backed receiver\nreceiver: {receiver}"
            )));
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto,
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Err(FenestraError::new(format!(
                "{context} method was not found\nclass: {class_descriptor}\nmethod: {method_name}{}",
                method.proto.descriptor()
            )));
        };
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(receiver.clone());
        initial_arguments.append(&mut arguments);
        self.execute_method(None, &resolved, Some(&initial_arguments), depth + 1)
    }

    fn current_guest_thread_is_main(&self) -> bool {
        self.runtime.vm.borrow().current_guest_thread == main_guest_thread_reference()
    }

    fn with_current_guest_thread<T>(&self, thread: DexValue, operation: impl FnOnce() -> T) -> T {
        let previous_thread = {
            let mut runtime = self.runtime.vm.borrow_mut();
            std::mem::replace(&mut runtime.current_guest_thread, thread)
        };
        let result = operation();
        self.runtime.vm.borrow_mut().current_guest_thread = previous_thread;
        result
    }

    fn resume_parked_thread_as_current(
        &self,
        thread: DexValue,
        mut execution: DexParkedExecution,
        depth: usize,
    ) -> Result<()> {
        let _object_class_scope = self.enter_object_class_scope();
        let mut invocation_result = DexInvocationResult::Void;

        while let Some(step) = execution.pop_next_step() {
            let step_result = match step {
                DexParkedStep::Frame(frame) => {
                    let resume_result =
                        std::mem::replace(&mut invocation_result, DexInvocationResult::Void);
                    let current_class_descriptor = frame.current_class_descriptor().map(Rc::from);
                    let mut invocation_handler = DexRunInvocationHandler {
                        program: self,
                        current_dex_file_index: frame.dex_file_index(),
                        current_class_descriptor,
                        depth,
                    };
                    dex_interpreter::resume_parked_frame(
                        frame,
                        resume_result,
                        &mut invocation_handler,
                    )
                    .map_err(|error| {
                        FenestraError::new(format!(
                            "while resuming parked Java thread\nthread: {thread}\n{error}"
                        ))
                    })
                    .map(Some)
                }
                DexParkedStep::ReplaceVoidWithValue(value) => {
                    let replacement_result =
                        std::mem::replace(&mut invocation_result, DexInvocationResult::Void);
                    match replacement_result {
                        DexInvocationResult::Void => {
                            invocation_result = DexInvocationResult::Value(value);
                            Ok(None)
                        }
                        DexInvocationResult::Throw(exception) => {
                            invocation_result = DexInvocationResult::Throw(exception);
                            Ok(None)
                        }
                        DexInvocationResult::Value(_)
                        | DexInvocationResult::RawValue(_)
                        | DexInvocationResult::Parked(_) => Err(FenestraError::new(
                            "parked result replacement received a non-void result",
                        )),
                    }
                }
                DexParkedStep::RuntimeAction(action_id) => {
                    let action_result =
                        std::mem::replace(&mut invocation_result, DexInvocationResult::Void);
                    let action = self
                        .runtime
                        .take_parked_runtime_action(action_id)
                        .ok_or_else(|| {
                            FenestraError::new(format!(
                                "parked runtime action is missing\naction: {action_id}"
                            ))
                        });
                    match action {
                        Ok(action) => self
                            .resume_parked_runtime_action(&action, action_result, depth)
                            .map(Some),
                        Err(error) => Err(error),
                    }
                }
            };
            let result = match step_result {
                Ok(Some(result)) => result,
                Ok(None) => continue,
                Err(error) => {
                    self.runtime.discard_parked_runtime_actions(&execution);
                    return Err(error);
                }
            };

            invocation_result = match result {
                DexExecutionResult::Void => DexInvocationResult::Void,
                DexExecutionResult::Int(value) => DexInvocationResult::RawValue(
                    DexPendingResult::from_value(DexValue::Int(value)),
                ),
                DexExecutionResult::Value(value) => {
                    DexInvocationResult::RawValue(DexPendingResult::from_value(value))
                }
                DexExecutionResult::Throw(exception) => DexInvocationResult::Throw(exception),
                DexExecutionResult::Parked(mut resumed_execution) => {
                    resumed_execution.append_remaining_steps(execution);
                    let cleanup_execution = resumed_execution.clone();
                    if self
                        .runtime
                        .store_parked_thread(&thread, resumed_execution)
                        .is_none()
                    {
                        self.runtime
                            .discard_parked_runtime_actions(&cleanup_execution);
                        return Err(FenestraError::new(format!(
                            "parked Java thread could not be stored\nthread: {thread}"
                        )));
                    }
                    return Ok(());
                }
            };
        }

        self.runtime
            .framework
            .app
            .borrow_mut()
            .busy_executor_workers
            .remove(&map_identity_key(&thread));
        match invocation_result {
            DexInvocationResult::Throw(exception) => {
                let detail_field = DexFieldId {
                    class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                    name: "detailMessage".to_owned(),
                    type_descriptor: "Ljava/lang/String;".to_owned(),
                };
                let detail = match self.read_stored_instance_field(&exception, &detail_field) {
                    Some(DexValue::String(msg)) => format!("\nmessage: {msg}"),
                    _ => String::new(),
                };
                Err(FenestraError::new(format!(
                    "parked Java thread threw while resuming\nthread: {thread}\nexception: {exception}{detail}"
                )))
            }
            DexInvocationResult::Void
            | DexInvocationResult::Value(_)
            | DexInvocationResult::RawValue(_) => Ok(()),
            DexInvocationResult::Parked(_) => unreachable!(),
        }
    }

    fn resume_parked_runtime_action(
        &self,
        action: &ParkedRuntimeAction,
        invocation_result: DexInvocationResult,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if let ParkedRuntimeAction::CompleteFutureTask {
            receiver,
            fixed_result,
        } = action
        {
            let result = match invocation_result {
                DexInvocationResult::Void => DexExecutionResult::Void,
                DexInvocationResult::Value(value) => DexExecutionResult::Value(value),
                DexInvocationResult::RawValue(pending) => {
                    DexExecutionResult::Value(pending.into_value()?)
                }
                DexInvocationResult::Throw(exception) => DexExecutionResult::Throw(exception),
                DexInvocationResult::Parked(execution) => DexExecutionResult::Parked(execution),
            };
            return self.future_task_store_result(receiver, fixed_result.as_ref(), result, depth);
        }
        if let ParkedRuntimeAction::ReportFutureTask { receiver } = action {
            return match invocation_result {
                DexInvocationResult::Throw(exception) => Ok(DexExecutionResult::Throw(exception)),
                _ => Ok(self.future_task_report(receiver)),
            };
        }
        if let DexInvocationResult::Throw(exception) = invocation_result {
            match action {
                ParkedRuntimeAction::ContinueClassInitialization(continuation) => {
                    self.abort_class_initialization(&continuation.class_descriptor);
                }
                ParkedRuntimeAction::FinishClassInitialization(class_descriptor) => {
                    self.abort_class_initialization(class_descriptor);
                }
                ParkedRuntimeAction::InvokeExactVoid { .. }
                | ParkedRuntimeAction::InvokeBuiltinVoid { .. }
                | ParkedRuntimeAction::DigestUpdateAfterRead { .. }
                | ParkedRuntimeAction::CompleteFutureTask { .. }
                | ParkedRuntimeAction::ReportFutureTask { .. } => {}
                ParkedRuntimeAction::ResumeGuestStreamRead { stream_key, .. } => {
                    self.runtime.discard_guest_stream(stream_key);
                }
            }
            return Ok(DexExecutionResult::Throw(exception));
        }
        if let ParkedRuntimeAction::DigestUpdateAfterRead { digest, range } = action {
            return self.finish_digest_read(digest, range.as_ref(), &invocation_result, depth);
        }
        if let ParkedRuntimeAction::ResumeGuestStreamRead {
            method,
            invocation,
            stream_key,
            buffer,
        } = action
        {
            let count = match &invocation_result {
                DexInvocationResult::RawValue(pending) => pending.as_int(),
                _ => None,
            }
            .ok_or_else(|| {
                FenestraError::new("parked stream read did not receive an int result")
            })?;
            self.record_guest_stream_chunk(stream_key, buffer, count);
            return self
                .invoke_builtin_method(method, Some(invocation))
                .ok_or_else(|| {
                    FenestraError::new(format!(
                        "parked builtin invocation target is missing\nmethod: {}",
                        method.display_signature()
                    ))
                });
        }
        if !matches!(invocation_result, DexInvocationResult::Void) {
            self.abort_parked_runtime_action(action);
            return Err(FenestraError::new(
                "parked runtime action received a non-void result",
            ));
        }

        let result = (|| {
            match action {
                ParkedRuntimeAction::ContinueClassInitialization(continuation) => {
                    match self.resume_class_initialization(continuation.clone(), depth + 1)? {
                        ClassInitializationResult::Complete => Ok(DexExecutionResult::Void),
                        ClassInitializationResult::Throw(exception) => {
                            Ok(DexExecutionResult::Throw(exception))
                        }
                        ClassInitializationResult::Parked(execution) => {
                            Ok(DexExecutionResult::Parked(execution))
                        }
                    }
                }
                ParkedRuntimeAction::FinishClassInitialization(class_descriptor) => {
                    // cite: art class_linker.cc#ClassLinker::InitializeClass
                    self.finish_class_initialization(class_descriptor);
                    Ok(DexExecutionResult::Void)
                }
                ParkedRuntimeAction::InvokeExactVoid { method, arguments } => {
                    let resolved = self.resolve_exact_method(method)?.ok_or_else(|| {
                        FenestraError::new(format!(
                            "parked exact invocation target is missing\nmethod: {}",
                            method.display_signature()
                        ))
                    })?;
                    self.execute_method(None, &resolved, Some(arguments), depth + 1)
                }
                ParkedRuntimeAction::InvokeBuiltinVoid { method, invocation } => self
                    .invoke_builtin_method(method, Some(invocation))
                    .ok_or_else(|| {
                        FenestraError::new(format!(
                            "parked builtin invocation target is missing\nmethod: {}",
                            method.display_signature()
                        ))
                    }),
                ParkedRuntimeAction::DigestUpdateAfterRead { .. }
                | ParkedRuntimeAction::ResumeGuestStreamRead { .. }
                | ParkedRuntimeAction::CompleteFutureTask { .. }
                | ParkedRuntimeAction::ReportFutureTask { .. } => Err(FenestraError::new(
                    "parked stream read needs the read result",
                )),
            }
        })();
        if result.is_err() {
            self.abort_parked_runtime_action(action);
        }
        result
    }

    fn abort_parked_runtime_action(&self, action: &ParkedRuntimeAction) {
        match action {
            ParkedRuntimeAction::ContinueClassInitialization(continuation) => {
                self.abort_class_initialization(&continuation.class_descriptor);
            }
            ParkedRuntimeAction::FinishClassInitialization(class_descriptor) => {
                self.abort_class_initialization(class_descriptor);
            }
            ParkedRuntimeAction::InvokeExactVoid { .. }
            | ParkedRuntimeAction::InvokeBuiltinVoid { .. }
            | ParkedRuntimeAction::DigestUpdateAfterRead { .. }
            | ParkedRuntimeAction::CompleteFutureTask { .. }
            | ParkedRuntimeAction::ReportFutureTask { .. } => {}
            ParkedRuntimeAction::ResumeGuestStreamRead { stream_key, .. } => {
                self.runtime.discard_guest_stream(stream_key);
            }
        }
    }

    fn record_guest_stream_chunk(&self, stream_key: &str, buffer: &DexValue, count: i32) {
        let Ok(length) = usize::try_from(count) else {
            self.runtime.record_guest_stream_read(stream_key, None);
            return;
        };
        let chunk = self
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_by_value(buffer)
            .map(|array| {
                array
                    .to_dex_values()
                    .iter()
                    .take(length)
                    .map(|value| match value {
                        DexValue::Int(byte) => *byte as u8,
                        _ => 0,
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.runtime
            .record_guest_stream_read(stream_key, Some(chunk));
    }

    // cite: libcore DigestInputStream.java#read
    fn finish_digest_read(
        &self,
        digest: &DexValue,
        range: Option<&(DexValue, DexValue)>,
        read_result: &DexInvocationResult,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let count = match read_result {
            DexInvocationResult::RawValue(pending) => pending.as_int(),
            _ => None,
        }
        .ok_or_else(|| FenestraError::new("parked digest read did not receive an int result"))?;
        match range {
            Some((buffer, offset)) if count > 0 => drop(self.dispatch_object_value_method(
                digest,
                "update",
                dex::DexProto {
                    shorty: "VLII".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec!["[B".to_owned(), "I".to_owned(), "I".to_owned()],
                },
                vec![buffer.clone(), offset.clone(), DexValue::Int(count)],
                "DigestInputStream.read",
                depth + 1,
            )?),
            None if count != -1 => drop(self.dispatch_object_value_method(
                digest,
                "update",
                dex::DexProto {
                    shorty: "VB".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec!["B".to_owned()],
                },
                vec![DexValue::Int(i32::from(count as u8 as i8))],
                "DigestInputStream.read",
                depth + 1,
            )?),
            _ => {}
        }
        Ok(DexExecutionResult::Int(count))
    }

    fn dispatch_object_void_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: dex::DexProto,
        mut arguments: Vec<DexValue>,
        context: &str,
        depth: usize,
    ) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(receiver) else {
            return Err(FenestraError::new(format!(
                "{context} requires an object-backed callback\nargument: {receiver}"
            )));
        };

        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto,
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            if method_name == "run"
                && method.proto.parameters.is_empty()
                && self
                    .descriptor_matches_type(class_descriptor, "Ljava/util/concurrent/FutureTask;")
            {
                self.future_task_run(receiver, depth + 1)?;
                return Ok(());
            }
            // cite: art interpreter_common.h#FindMethodToCall
            let mut builtin_arguments = Vec::with_capacity(arguments.len() + 1);
            builtin_arguments.push(receiver.clone());
            builtin_arguments.append(&mut arguments);
            let invocation = DexInvocation {
                kind: DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: builtin_arguments.into_iter().collect(),
            };
            if let Some(DexExecutionResult::Void) = self
                .invoke_builtin_method_in_hierarchy_at_depth(
                    &method,
                    &invocation,
                    depth + 1,
                    None,
                )?
            {
                return Ok(());
            }
            return Err(FenestraError::new(format!(
                "{context} callback method was not found\ncallback class: {class_descriptor}\nmethod: {method_name}{}\nnext missing primitive: Android UI thread callback dispatch",
                method.proto.descriptor()
            )));
        };

        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(receiver.clone());
        initial_arguments.append(&mut arguments);

        let result = self.execute_method(None, &resolved, Some(&initial_arguments), depth + 1)?;
        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "{context} callback `{method_name}` threw uncaught {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => Err(FenestraError::new(
                format!("{context} callback `{method_name}` did not complete normally"),
            )),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "{context} callback `{method_name}` did not complete normally"
                )))
            }
        }
    }

    fn dispatch_object_value_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: dex::DexProto,
        arguments: Vec<DexValue>,
        context: &str,
        depth: usize,
    ) -> Result<DexValue> {
        let Some(class_descriptor) = value_class_descriptor(receiver) else {
            return Err(FenestraError::new(format!(
                "{context} requires an object-backed receiver\nargument: {receiver}"
            )));
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto,
        };
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(receiver.clone());
        initial_arguments.extend(arguments);

        let result = if let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        {
            self.execute_method(None, &resolved, Some(&initial_arguments), depth + 1)?
        } else {
            let invocation = DexInvocation {
                kind: dex_interpreter::DexInvokeKind::Virtual,
                method_index: 0,
                range: false,
                argument_registers: smallvec::SmallVec::new(),
                arguments: smallvec::SmallVec::from_vec(initial_arguments),
            };
            match self.invoke_builtin_method_in_hierarchy_at_depth(
                &method,
                &invocation,
                depth + 1,
                None,
            )? {
                Some(result) => result,
                None => {
                    return Err(FenestraError::new(format!(
                        "{context} method was not found\nclass: {class_descriptor}\nmethod: {method_name}{}\nnext missing primitive: adapter method dispatch",
                        method.proto.descriptor()
                    )));
                }
            }
        };

        match result {
            DexExecutionResult::Value(value) => Ok(value),
            DexExecutionResult::Int(value) => Ok(DexValue::Int(value)),
            DexExecutionResult::Void => Ok(DexValue::Null),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "{context} method `{method_name}` threw uncaught {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "{context} method `{method_name}` did not complete normally"
                )))
            }
        }
    }

    fn dispatch_object_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: dex::DexProto,
        arguments: Vec<DexValue>,
        context: &str,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(class_descriptor) = value_class_descriptor(receiver) else {
            return Err(FenestraError::new(format!(
                "{context} requires an object-backed receiver\nargument: {receiver}"
            )));
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto,
        };
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(receiver.clone());
        initial_arguments.extend(arguments);
        if let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        {
            return self.execute_method(None, &resolved, Some(&initial_arguments), depth + 1);
        }
        let invocation = DexInvocation {
            kind: dex_interpreter::DexInvokeKind::Virtual,
            method_index: 0,
            range: false,
            argument_registers: smallvec::SmallVec::new(),
            arguments: smallvec::SmallVec::from_vec(initial_arguments),
        };
        self.invoke_builtin_method_in_hierarchy_at_depth(&method, &invocation, depth + 1, None)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "{context} method was not found\nclass: {class_descriptor}\nmethod: {method_name}{}\nnext missing primitive: adapter method dispatch",
                    method.proto.descriptor()
                ))
            })
    }

    fn describe_uncaught_throw(&self, exception: &DexValue) -> String {
        let class_descriptor = value_class_descriptor(exception).unwrap_or("unknown class");
        let field = DexFieldId {
            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
            name: "detailMessage".to_owned(),
        };
        match self.read_stored_instance_field(exception, &field) {
            Some(DexValue::String(message)) => format!("{class_descriptor}: {message}"),
            _ => class_descriptor.to_owned(),
        }
    }

    fn resolve_named_method(
        &self,
        class_descriptor: &str,
        method_name: &str,
    ) -> Result<ResolvedMethod> {
        let _span = trace::stat_span("perf", "dex resolve named method");
        let key = NamedMethodLookupKey {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
        };

        let cached = self.caches.borrow().named_methods.get(&key).cloned();
        let mut matches = if let Some(cached) = cached {
            cached.clone()
        } else {
            let mut matches = Vec::new();

            if let Some(loaded_class) = self.load_class(class_descriptor) {
                collect_method_matches(
                    self,
                    &loaded_class,
                    &loaded_class.class_def.direct_methods,
                    method_name,
                    &mut matches,
                )?;
                collect_method_matches(
                    self,
                    &loaded_class,
                    &loaded_class.class_def.virtual_methods,
                    method_name,
                    &mut matches,
                )?;
            }

            self.caches
                .borrow_mut()
                .named_methods
                .insert(key, matches.clone());

            matches
        };

        if matches.is_empty() {
            return Err(FenestraError::new(format!(
                "DEX method `{method_name}` was not found in class `{class_descriptor}`"
            )));
        }

        if matches.len() > 1 {
            return Err(FenestraError::new(format!(
                "DEX method `{method_name}` is ambiguous in class `{class_descriptor}`\nmatching prototypes: {}",
                matching_prototypes_display(&matches)
            )));
        }

        Ok(matches.remove(0))
    }

    fn resolve_exact_method(&self, method: &DexMethodId) -> Result<Option<Rc<ResolvedMethod>>> {
        let _span = trace::stat_span("perf", "dex resolve exact method");
        let key = MethodLookupKey::from_method(method);
        if let Some(cached) = self.caches.borrow().exact_methods.get(&key).cloned() {
            return Ok(cached);
        }

        let mut matches = Vec::new();
        let proto_descriptor = method.proto.descriptor();

        if let Some(loaded_class) = self.load_class(&method.class_descriptor) {
            collect_exact_method_matches(
                self,
                &loaded_class,
                &loaded_class.class_def.direct_methods,
                method,
                &proto_descriptor,
                &mut matches,
            )?;
            collect_exact_method_matches(
                self,
                &loaded_class,
                &loaded_class.class_def.virtual_methods,
                method,
                &proto_descriptor,
                &mut matches,
            )?;
        }

        if matches.len() > 1 {
            return Err(FenestraError::new(format!(
                "DEX method reference is ambiguous\nmethod: {}.{}",
                method.class_descriptor,
                method.display_signature()
            )));
        }

        let resolved = matches.pop().map(Rc::new);
        self.caches
            .borrow_mut()
            .exact_methods
            .insert(key, resolved.clone());

        Ok(resolved)
    }

    fn resolve_exact_method_in_class_hierarchy(
        &self,
        class_descriptor: &str,
        method: &DexMethodId,
    ) -> Result<Option<Rc<ResolvedMethod>>> {
        let _span = trace::stat_span("perf", "dex resolve class hierarchy method");
        let key = HierarchyMethodLookupKey::from_method(class_descriptor, method);
        if let Some(cached) = self
            .caches
            .borrow()
            .class_hierarchy_methods
            .get(&key)
            .cloned()
        {
            return Ok(cached);
        }

        let mut current_descriptor = Some(class_descriptor.to_owned());
        let mut visited_descriptors = Vec::new();
        let mut resolved = None;

        while let Some(descriptor) = current_descriptor {
            if visited_descriptors.contains(&descriptor) {
                break;
            }
            visited_descriptors.push(descriptor.clone());

            let mut current_method = method.clone();
            current_method.class_descriptor = descriptor.clone();
            if let Some(method) = self.resolve_exact_method(&current_method)? {
                resolved = Some(method);
                break;
            }

            current_descriptor = self.superclass_descriptor(&descriptor);
        }

        self.caches
            .borrow_mut()
            .class_hierarchy_methods
            .insert(key, resolved.clone());

        Ok(resolved)
    }

    fn resolve_interface_method_in_class_hierarchy(
        &self,
        class_descriptor: &str,
        method: &DexMethodId,
    ) -> Result<Option<Rc<ResolvedMethod>>> {
        let _span = trace::stat_span("perf", "dex resolve interface hierarchy method");
        let key = HierarchyMethodLookupKey::from_method(class_descriptor, method);
        if let Some(cached) = self
            .caches
            .borrow()
            .interface_hierarchy_methods
            .get(&key)
            .cloned()
        {
            return Ok(cached);
        }

        let mut current_descriptor = Some(class_descriptor.to_owned());
        let mut visited_classes = Vec::new();
        let mut visited_interfaces = Vec::new();
        let mut resolved = None;

        while let Some(descriptor) = current_descriptor {
            if visited_classes.contains(&descriptor) {
                break;
            }
            visited_classes.push(descriptor.clone());

            for interface_descriptor in self.class_interface_descriptors(&descriptor) {
                if let Some(method) = self.resolve_interface_default_method(
                    &interface_descriptor,
                    method,
                    &mut visited_interfaces,
                )? {
                    resolved = Some(method);
                    break;
                }
            }
            if resolved.is_some() {
                break;
            }

            current_descriptor = self.superclass_descriptor(&descriptor);
        }

        self.caches
            .borrow_mut()
            .interface_hierarchy_methods
            .insert(key, resolved.clone());

        Ok(resolved)
    }

    fn resolve_interface_default_method(
        &self,
        interface_descriptor: &str,
        method: &DexMethodId,
        visited_interfaces: &mut Vec<String>,
    ) -> Result<Option<Rc<ResolvedMethod>>> {
        let _span = trace::stat_span("perf", "dex resolve interface default method");
        if visited_interfaces.contains(&interface_descriptor.to_owned()) {
            return Ok(None);
        }
        visited_interfaces.push(interface_descriptor.to_owned());

        let mut interface_method = method.clone();
        interface_method.class_descriptor = interface_descriptor.to_owned();
        if let Some(resolved) = self.resolve_exact_method(&interface_method)? {
            if resolved.encoded_method.code_offset != 0 {
                return Ok(Some(resolved));
            }
        }

        for parent_interface in self.class_interface_descriptors(interface_descriptor) {
            if let Some(resolved) = self.resolve_interface_default_method(
                &parent_interface,
                method,
                visited_interfaces,
            )? {
                return Ok(Some(resolved));
            }
        }

        Ok(None)
    }

    pub(super) fn is_activity_class(&self, class_descriptor: &str) -> bool {
        let mut current = Some(class_descriptor.to_owned());
        let mut depth = 0;
        while let Some(descriptor) = current {
            if descriptor == "Landroid/app/Activity;" {
                return true;
            }
            depth += 1;
            if depth > 32 {
                return false;
            }
            current = self.superclass_descriptor(&descriptor);
        }
        false
    }

    fn superclass_descriptor(&self, class_descriptor: &str) -> Option<String> {
        if let Some(cached) = self
            .caches
            .borrow()
            .superclass_descriptors
            .get(class_descriptor)
            .cloned()
        {
            return cached;
        }

        let superclass = self
            .load_class(class_descriptor)
            .and_then(|loaded_class| loaded_class.class_def.superclass_descriptor.clone())
            .or_else(|| bootstrap_superclass_descriptor(class_descriptor).map(str::to_owned));

        self.caches
            .borrow_mut()
            .superclass_descriptors
            .insert(class_descriptor.to_owned(), superclass.clone());

        superclass
    }

    fn prepare_entrypoint_initial_arguments(
        &self,
        resolved: &ResolvedMethod,
    ) -> Result<Option<Vec<DexValue>>> {
        if resolved.encoded_method.access_flags & DEX_ACC_STATIC != 0
            || resolved.method.name == "<init>"
            || resolved.encoded_method.code_offset == 0
        {
            return Ok(None);
        }

        let code = self.code_item(resolved)?;
        let receiver = self.allocate_object(resolved.class_descriptor.clone());

        self.initialize_entrypoint_receiver(resolved, receiver.clone())?;

        self.entrypoint_initial_arguments_with_receiver(resolved, &code, Some(receiver))
            .map(Some)
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "DEX entrypoint argument preparation failed\nclass: {}\nmethod: {}",
                    resolved.class_descriptor,
                    resolved.method.display_signature()
                ))
            })
    }

    fn initialize_entrypoint_receiver(
        &self,
        resolved: &ResolvedMethod,
        receiver: DexValue,
    ) -> Result<()> {
        let constructor_method = DexMethodId {
            class_descriptor: resolved.class_descriptor.clone(),
            name: "<init>".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        let Some(constructor) = self.resolve_exact_method(&constructor_method)? else {
            return Ok(());
        };
        let result = self.execute_method(None, &constructor, Some(&[receiver]), 0)?;

        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => Err(FenestraError::new(format!(
                "DEX entrypoint constructor did not complete normally\nclass: {}\nmethod: {}",
                resolved.class_descriptor,
                constructor.method.display_signature()
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "DEX entrypoint constructor did not complete normally\nclass: {}\nmethod: {}",
                    resolved.class_descriptor,
                    constructor.method.display_signature()
                )))
            }
        }
    }

    fn entrypoint_initial_arguments(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<Vec<DexValue>> {
        self.entrypoint_initial_arguments_with_receiver(resolved, code, None)
    }

    fn entrypoint_initial_arguments_with_receiver(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
        receiver: Option<DexValue>,
    ) -> Option<Vec<DexValue>> {
        let mut arguments = Vec::new();

        if resolved.encoded_method.access_flags & DEX_ACC_STATIC == 0 {
            arguments.push(
                receiver.unwrap_or_else(|| self.allocate_object(resolved.class_descriptor.clone())),
            );
        }

        for parameter in &resolved.method.proto.parameters {
            push_default_entrypoint_argument(&mut arguments, parameter)?;
        }

        if arguments.len() != code.ins_size as usize {
            return None;
        }

        Some(arguments)
    }
}

struct DexRunInvocationHandler<'a> {
    program: &'a DexProgram,
    current_dex_file_index: usize,
    current_class_descriptor: Option<Rc<str>>,
    depth: usize,
}

impl DexRunInvocationHandler<'_> {
    fn invoke_receiver_dispatched_method(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
    ) -> Result<Option<DexInvocationResult>> {
        let Some(receiver_descriptor) = receiver_dispatch_descriptor(invocation) else {
            return Ok(None);
        };

        let method_key = method_cache_key(self.current_dex_file_index, invocation.method_index);
        let cached = object_receiver_dispatch_descriptor(invocation).and_then(|receiver| {
            self.program
                .caches
                .borrow()
                .virtual_resolved_methods
                .get(&method_key)
                .and_then(|by_receiver| by_receiver.get(receiver))
                .cloned()
        });
        let resolved = match cached {
            Some(resolved) => Some(resolved),
            None => {
                let resolved = self
                    .program
                    .resolve_exact_method_in_class_hierarchy(receiver_descriptor, method)?;
                if let (Some(cache_receiver), Some(resolved)) =
                    (object_receiver_dispatch_descriptor(invocation), &resolved)
                {
                    let mut caches = self.program.caches.borrow_mut();
                    caches
                        .virtual_resolved_methods
                        .entry(method_key)
                        .or_default()
                        .insert(cache_receiver.to_owned(), resolved.clone());
                    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
                    caches.profile.add_invoke_info(
                        (self.current_dex_file_index, invocation.method_index, 0),
                        cache_receiver,
                    );
                }
                resolved
            }
        };

        if let Some(resolved) = resolved {
            let result = self.program.execute_method(
                None,
                &resolved,
                Some(&invocation.arguments),
                self.depth + 1,
            )?;
            return Ok(Some(invocation_result_from_execution(result)));
        }

        // cite: art class.cc#FindClassMethod
        if !matches!(
            invocation.kind,
            DexInvokeKind::Interface | DexInvokeKind::Virtual
        ) {
            return Ok(None);
        }

        if let Some(resolved) = self
            .program
            .resolve_interface_method_in_class_hierarchy(receiver_descriptor, method)?
        {
            if let Some(cache_receiver) = object_receiver_dispatch_descriptor(invocation) {
                let mut caches = self.program.caches.borrow_mut();
                caches
                    .virtual_resolved_methods
                    .entry(method_key)
                    .or_default()
                    .insert(cache_receiver.to_owned(), resolved.clone());
                #[cfg(all(feature = "jit", not(target_family = "wasm")))]
                caches.profile.add_invoke_info(
                    (self.current_dex_file_index, invocation.method_index, 0),
                    cache_receiver,
                );
            }
            let result = self.program.execute_method(
                None,
                &resolved,
                Some(&invocation.arguments),
                self.depth + 1,
            )?;
            return Ok(Some(invocation_result_from_execution(result)));
        }

        Ok(None)
    }
}

impl DexProgram {
    // cite: frameworks-base Activity.java#runOnUiThread
    pub(in crate::dex_run) fn activity_run_on_ui_thread(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<()> {
        if invocation.arguments.len() != 2 {
            return Err(FenestraError::new(format!(
                "Activity.runOnUiThread expected 2 arguments, got {}",
                invocation.arguments.len()
            )));
        }

        let runnable = invocation.arguments[1].clone();
        if !self.current_guest_thread_is_main() {
            self.runtime.post_handler_runnable(
                MAIN_THREAD_HANDLER_KEY.to_owned(),
                runnable,
                0,
                false,
            );
            return Ok(());
        }

        self.run_runnable_at_depth(runnable, "Activity.runOnUiThread", depth)
    }

    pub(in crate::dex_run) fn run_runnable_at_depth(
        &self,
        runnable: DexValue,
        context: &str,
        depth: usize,
    ) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(&runnable) else {
            return Err(FenestraError::new(format!(
                "{context} requires an object-backed Runnable\nargument: {runnable}"
            )));
        };
        let run_method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "run".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &run_method)?
        else {
            // cite: libcore FutureTask.java#run
            if self.descriptor_matches_type(class_descriptor, "Ljava/util/concurrent/FutureTask;") {
                let result = self.future_task_run_as_current(&runnable, depth + 1)?;
                return match result {
                    DexExecutionResult::Void => Ok(()),
                    DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                        "{context} Runnable.run() threw uncaught {}",
                        self.describe_uncaught_throw(&exception)
                    ))),
                    DexExecutionResult::Parked(execution) => {
                        self.discard_parked_execution(&execution);
                        Err(FenestraError::new(format!(
                            "{context} Runnable.run() did not complete normally"
                        )))
                    }
                    _ => Ok(()),
                };
            }
            return Err(FenestraError::new(format!(
                "{context} Runnable.run() was not found\nrunnable class: {class_descriptor}"
            )));
        };
        let result = self.execute_method(None, &resolved, Some(&[runnable]), depth + 1)?;

        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "{context} Runnable.run() threw uncaught {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => Err(FenestraError::new(
                format!("{context} Runnable.run() did not complete normally"),
            )),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "{context} Runnable.run() did not complete normally"
                )))
            }
        }
    }
}

// cite: art interpreter_common.h#DoInvoke, FindMethodToCall
// cite: art class_linker-inl.h#ResolveMethod
fn invoke_uncached_code_from_frame(
    handler: &mut DexRunInvocationHandler<'_>,
    invocation: &DexInvocationFrame<'_>,
    method_key: MethodCacheKey,
) -> Result<Option<DexInvocationResult>> {
    let method = handler
        .program
        .method_id(handler.current_dex_file_index, invocation.method_index())?;

    if crate::framework::method_has_host_observer(&method) {
        return Ok(None);
    }
    let allow_guest_virtual_override = invocation.kind() == DexInvokeKind::Interface
        || (invocation.kind() == DexInvokeKind::Virtual
            && frame_virtual_call_may_dispatch_guest_dex(&method));
    if frame_invocation_requires_materialized_runtime_contract(&method)
        && !allow_guest_virtual_override
    {
        return Ok(None);
    }

    match invocation.kind() {
        DexInvokeKind::Static => {
            // cite: art class.cc#FindClassMethod
            let Some(resolved) = handler
                .program
                .resolve_exact_method_in_class_hierarchy(&method.class_descriptor, &method)?
            else {
                return Ok(None);
            };
            invoke_resolved_code_from_frame(handler, invocation, method_key, None, resolved)
        }
        DexInvokeKind::Direct => {
            let Some(resolved) = handler.program.resolve_exact_method(&method)? else {
                return Ok(None);
            };
            invoke_resolved_code_from_frame(handler, invocation, method_key, None, resolved)
        }
        DexInvokeKind::Super => {
            // cite: art interpreter_common.h#FindMethodToCall
            let resolved = match handler
                .program
                .resolve_exact_method_in_class_hierarchy(&method.class_descriptor, &method)?
            {
                Some(resolved) => Some(resolved),
                None => handler
                    .program
                    .resolve_interface_method_in_class_hierarchy(
                        &method.class_descriptor,
                        &method,
                    )?,
            };
            let Some(resolved) = resolved else {
                return Ok(None);
            };
            invoke_resolved_code_from_frame(handler, invocation, method_key, None, resolved)
        }
        DexInvokeKind::Virtual | DexInvokeKind::Interface => {
            let Some(receiver_descriptor) = invocation.argument_class_descriptor(0)? else {
                return Ok(None);
            };
            if allow_guest_virtual_override {
                if is_bootstrap_class_descriptor(receiver_descriptor) {
                    return Ok(None);
                }
                if method.class_descriptor == "Ljava/lang/Object;" && method.name == "equals" {
                    if let Some(&arg0) = invocation.argument_registers().first() {
                        if let Some(obj_id) = invocation.frame().read_object_id(arg0) {
                            let collections =
                                handler.program.runtime.framework.collections.borrow();
                            if collections.map_entries.contains_id(obj_id)
                                || collections.list_entries.contains_id(obj_id)
                            {
                                return Ok(None);
                            }
                        }
                    }
                }
            }
            let resolved = handler
                .program
                .resolve_exact_method_in_class_hierarchy(receiver_descriptor, &method)?;
            let resolved = if resolved.is_some() || invocation.kind() != DexInvokeKind::Interface {
                resolved
            } else {
                handler
                    .program
                    .resolve_interface_method_in_class_hierarchy(receiver_descriptor, &method)?
            };
            let Some(resolved) = resolved else {
                return Ok(None);
            };
            invoke_resolved_code_from_frame(
                handler,
                invocation,
                method_key,
                Some(receiver_descriptor),
                resolved,
            )
        }
    }
}

fn invoke_resolved_code_from_frame(
    handler: &mut DexRunInvocationHandler<'_>,
    invocation: &DexInvocationFrame<'_>,
    method_key: MethodCacheKey,
    receiver_descriptor: Option<&str>,
    resolved: Rc<ResolvedMethod>,
) -> Result<Option<DexInvocationResult>> {
    if resolved.encoded_method.code_offset == 0 {
        return Ok(None);
    }

    let direct_kind = matches!(
        invocation.kind(),
        DexInvokeKind::Static | DexInvokeKind::Direct
    );
    let null_assert_arg = if direct_kind {
        handler
            .program
            .code_item(&resolved)
            .ok()
            .and_then(|code| detect_null_assert_arg(handler.program, &resolved, &code))
    } else {
        None
    };
    if let Some(arg_index) = null_assert_arg {
        if null_assert_shortcut_applies(invocation, &resolved, arg_index)? {
            cache_resolved_frame_code_method(
                handler,
                method_key,
                receiver_descriptor,
                &resolved,
                Some(arg_index),
                invocation.kind(),
            );
            return Ok(Some(DexInvocationResult::Void));
        }
    }

    cache_resolved_frame_code_method(
        handler,
        method_key,
        receiver_descriptor,
        &resolved,
        null_assert_arg,
        invocation.kind(),
    );
    let result = handler.program.execute_method_from_invocation_frame(
        &resolved,
        invocation,
        handler.depth + 1,
    )?;
    Ok(Some(invocation_result_from_execution(result)))
}

fn cache_resolved_frame_code_method(
    handler: &mut DexRunInvocationHandler<'_>,
    method_key: MethodCacheKey,
    receiver_descriptor: Option<&str>,
    resolved: &Rc<ResolvedMethod>,
    null_assert_arg: Option<usize>,
    kind: DexInvokeKind,
) {
    match kind {
        DexInvokeKind::Static | DexInvokeKind::Direct => {
            let mut caches = handler.program.caches.borrow_mut();
            caches.direct_code_methods.insert(method_key);
            caches
                .direct_resolved_methods
                .insert(method_key, resolved.clone());
            caches.null_assert_args.insert(method_key, null_assert_arg);
        }
        DexInvokeKind::Super => {
            handler
                .program
                .caches
                .borrow_mut()
                .super_resolved_methods
                .insert(method_key, resolved.clone());
        }
        DexInvokeKind::Virtual | DexInvokeKind::Interface => {
            if let Some(receiver_descriptor) = receiver_descriptor {
                let mut caches = handler.program.caches.borrow_mut();
                caches
                    .virtual_resolved_methods
                    .entry(method_key)
                    .or_default()
                    .insert(receiver_descriptor.to_owned(), resolved.clone());
                caches
                    .virtual_code_methods
                    .entry(method_key)
                    .or_default()
                    .insert(receiver_descriptor.to_owned());
                #[cfg(all(feature = "jit", not(target_family = "wasm")))]
                caches.profile.add_invoke_info(
                    ((method_key >> 32) as usize, method_key as u32, 0),
                    receiver_descriptor,
                );
            }
        }
    }
}

fn frame_virtual_call_may_dispatch_guest_dex(method: &DexMethodId) -> bool {
    java_lang_object_virtual_method(method)
        || java_collection_interface_method(method)
        || matches!(
            method.class_descriptor.as_str(),
            "Ljava/lang/CharSequence;"
                | "Ljava/lang/Comparable;"
                | "Ljava/util/Comparator;"
                | "Ljava/lang/Runnable;"
                | "Ljava/io/InputStream;"
                | "Ljava/io/OutputStream;"
                | "Ljava/io/Reader;"
                | "Ljava/io/Writer;"
                | "Ljava/util/concurrent/locks/Lock;"
                | "Landroid/app/Activity;"
        )
}

fn frame_invocation_requires_materialized_runtime_contract(method: &DexMethodId) -> bool {
    let class_descriptor = method.class_descriptor.as_str();
    class_descriptor.starts_with("Ljava/")
        || class_descriptor.starts_with("Ljavax/")
        || class_descriptor.starts_with("Landroid/")
        || class_descriptor.starts_with("Ldalvik/")
        || class_descriptor.starts_with("Lorg/xml/")
        || class_descriptor.starts_with("Lorg/w3c/")
        || (class_descriptor.starts_with("Landroidx/")
            && crate::framework::FrameworkRegistry::global().is_framework_class(class_descriptor))
}

impl DexInvocationHandler for DexRunInvocationHandler<'_> {
    fn current_class_descriptor(&self) -> Option<&str> {
        self.current_class_descriptor.as_deref()
    }

    fn invoke_from_frame(
        &mut self,
        invocation: DexInvocationFrame<'_>,
    ) -> Result<DexInvocationResult> {
        let method_index = invocation.method_index();
        let result = self.invoke_supported_from_frame(invocation);
        self.finish_invocation(method_index, result)
    }

    fn invoke(&mut self, invocation: DexInvocation) -> Result<DexInvocationResult> {
        let method_index = invocation.method_index;
        let result = self.invoke_supported(invocation);
        self.finish_invocation(method_index, result)
    }

    fn exception_matches(&mut self, exception: &DexValue, type_descriptor: &str) -> Result<bool> {
        Ok(self.program.value_matches_type(exception, type_descriptor))
    }

    fn allocate_generated_exception(
        &mut self,
        exception: DexGeneratedException,
    ) -> Result<DexValue> {
        Ok(self.program.allocate_generated_exception(exception))
    }

    fn read_instance_field(&mut self, access: DexFieldAccess) -> Result<DexValue> {
        let resolved = self
            .program
            .resolved_instance_field(self.current_dex_file_index, access.field_index)?;
        let signature = match &resolved {
            Some(resolved) => Rc::clone(&resolved.signature),
            None => self
                .program
                .field_signature_by_index(self.current_dex_file_index, access.field_index)?,
        };
        let trace_field = if cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
            Some(
                self.program
                    .field_id(self.current_dex_file_index, access.field_index)?,
            )
        } else {
            None
        };

        let stored_value = match &resolved {
            Some(resolved) => self
                .program
                .read_stored_instance_field_resolved(resolved, &access.object)?,
            None => self.program.read_stored_instance_field_ic(
                self.current_dex_file_index,
                access.field_index,
                &access.object,
                &signature,
            ),
        };
        if let Some(value) = stored_value {
            if let DexValue::Object(obj) = &access.object {
                if let Some(resolved) = &resolved {
                    let runtime = self.program.runtime.heap.borrow();
                    if let (Some(layout), Some(class_desc)) = (
                        runtime.instance_fields.object_layout(obj.id),
                        runtime.instance_fields.object_class_rc(obj.id),
                    ) {
                        drop(runtime);
                        if let Some(slot) =
                            self.program.resolved_slot_for_class(resolved, &class_desc)
                        {
                            self.program.store_field_inline_cache(
                                self.current_dex_file_index,
                                access.field_index,
                                Some((layout, slot)),
                            );
                        }
                    }
                }
            }
            if let Some(field) = &trace_field {
                trace_instance_field_read(self.depth, &access, field, &value, "stored");
            }
            return Ok(value);
        }

        let field = match trace_field {
            Some(field) => field,
            None => self
                .program
                .field_id(self.current_dex_file_index, access.field_index)?,
        };

        if let Some(value) = self
            .program
            .read_bootstrap_instance_field(&access.object, &field)
        {
            trace_instance_field_read(self.depth, &access, &field, &value, "bootstrap");
            return Ok(value);
        }

        if let Some(value) = resolved
            .as_ref()
            .and_then(|resolved| resolved.default_value.clone())
            .or_else(|| default_field_value(&field))
        {
            if let DexValue::Object(obj) = &access.object {
                let layout_and_class = {
                    let heap = self.program.runtime.heap.borrow();
                    heap.instance_fields
                        .object_layout(obj.id)
                        .zip(heap.instance_fields.object_class_rc(obj.id))
                };
                if let Some((layout, class_desc)) = layout_and_class {
                    let slot = match &resolved {
                        Some(resolved) => {
                            self.program.resolved_slot_for_class(resolved, &class_desc)
                        }
                        None => self
                            .program
                            .runtime
                            .heap
                            .borrow()
                            .instance_fields
                            .class_field_slot(&class_desc, &signature)
                            .map(|(_, slot)| slot),
                    };
                    if let Some(slot) = slot {
                        self.program
                            .runtime
                            .heap
                            .borrow_mut()
                            .instance_fields
                            .seed_unset_object_field_if_layout(obj.id, layout, slot, value.clone());
                    }
                }
            }
            trace_instance_field_read(self.depth, &access, &field, &value, "default");
            return Ok(value);
        }

        Err(FenestraError::new(format!(
            "DEX instance field read not implemented\nfield: {}\ndestination register: v{}\nobject register: v{}\nnext missing primitive: object field storage",
            field.display_signature(),
            access.destination_register,
            access.object_register
        )))
    }

    fn write_instance_field(&mut self, write: DexFieldWrite) -> Result<()> {
        let resolved = self
            .program
            .resolved_instance_field(self.current_dex_file_index, write.field_index)?;
        let signature = match &resolved {
            Some(resolved) => Rc::clone(&resolved.signature),
            None => self
                .program
                .field_signature_by_index(self.current_dex_file_index, write.field_index)?,
        };
        let trace_field = if cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
            Some(
                self.program
                    .field_id(self.current_dex_file_index, write.field_index)?,
            )
        } else {
            None
        };

        if let Some(field) = &trace_field {
            trace_instance_field_write(self.depth, &write, field);
        }
        let wrote = match &resolved {
            Some(resolved) => self.program.write_stored_instance_field_resolved(
                resolved,
                &write.object,
                write.value.clone(),
            )?,
            None => self.program.write_stored_instance_field_ic(
                self.current_dex_file_index,
                write.field_index,
                &write.object,
                &signature,
                write.value.clone(),
            ),
        };
        if wrote {
            if let DexValue::Object(obj) = &write.object {
                if let Some(resolved) = &resolved {
                    let runtime = self.program.runtime.heap.borrow();
                    if let (Some(layout), Some(class_desc)) = (
                        runtime.instance_fields.object_layout(obj.id),
                        runtime.instance_fields.object_class_rc(obj.id),
                    ) {
                        drop(runtime);
                        if let Some(slot) =
                            self.program.resolved_slot_for_class(resolved, &class_desc)
                        {
                            self.program.store_field_inline_cache(
                                self.current_dex_file_index,
                                write.field_index,
                                Some((layout, slot)),
                            );
                        }
                    }
                }
            }
            return Ok(());
        }

        let field = match trace_field {
            Some(field) => field,
            None => self
                .program
                .field_id(self.current_dex_file_index, write.field_index)?,
        };

        if bootstrap_instance_field_write(&field) {
            return Ok(());
        }

        Err(FenestraError::new(format!(
            "DEX instance field write not implemented\nfield: {}\nvalue register: v{}\nobject register: v{} (holds {})\nnext missing primitive: object field storage",
            field.display_signature(),
            write.value_register,
            write.object_register,
            write.object
        )))
    }

    fn read_static_field(
        &mut self,
        access: DexStaticFieldAccess,
    ) -> Result<DexStaticFieldReadResult> {
        let resolved = self
            .program
            .resolved_static_field(self.current_dex_file_index, access.field_index)?;
        let field = match &resolved {
            Some(resolved) => Rc::clone(&resolved.field),
            None => self
                .program
                .field_id(self.current_dex_file_index, access.field_index)?,
        };

        // cite: art nterp.cc#NterpGetStaticField
        match self
            .program
            .ensure_class_initialized(&field.class_descriptor, self.depth)?
        {
            ClassInitializationResult::Complete => {}
            ClassInitializationResult::Throw(exception) => {
                return Ok(DexStaticFieldReadResult::Throw(exception));
            }
            ClassInitializationResult::Parked(execution) => {
                return Ok(DexStaticFieldReadResult::Parked(execution));
            }
        }

        let stored_value = match &resolved {
            Some(resolved) => self.program.read_stored_static_field_resolved(resolved),
            None => self.program.read_stored_static_field(&field),
        };
        if let Some(value) = stored_value {
            trace_static_field_read(self.depth, &access, &field, &value, "stored");
            return Ok(DexStaticFieldReadResult::Value(value));
        }

        if let Some(value) = FrameworkVm::bootstrap_static_field(self.program, &field) {
            trace_static_field_read(self.depth, &access, &field, &value, "bootstrap");
            return Ok(DexStaticFieldReadResult::Value(value));
        }

        if let Some(value) = resolved
            .as_ref()
            .and_then(|resolved| resolved.default_value.clone())
            .or_else(|| default_field_value(&field))
        {
            trace_static_field_read(self.depth, &access, &field, &value, "default");
            return Ok(DexStaticFieldReadResult::Value(value));
        }

        Err(FenestraError::new(format!(
            "DEX static field read not implemented\nfield: {}\ndestination register: v{}\nnext missing primitive: static field storage",
            field.display_signature(),
            access.destination_register
        )))
    }

    fn write_static_field(
        &mut self,
        write: DexStaticFieldWrite,
    ) -> Result<DexStaticFieldWriteResult> {
        let resolved = self
            .program
            .resolved_static_field(self.current_dex_file_index, write.field_index)?;
        let field = match &resolved {
            Some(resolved) => Rc::clone(&resolved.field),
            None => self
                .program
                .field_id(self.current_dex_file_index, write.field_index)?,
        };

        // cite: art nterp.cc#NterpGetStaticField
        match self
            .program
            .ensure_class_initialized(&field.class_descriptor, self.depth)?
        {
            ClassInitializationResult::Complete => {}
            ClassInitializationResult::Throw(exception) => {
                return Ok(DexStaticFieldWriteResult::Throw(exception));
            }
            ClassInitializationResult::Parked(execution) => {
                return Ok(DexStaticFieldWriteResult::Parked(execution));
            }
        }
        let wrote = match &resolved {
            Some(resolved) => self
                .program
                .write_stored_static_field_resolved(resolved, write.value.clone()),
            None => {
                self.program
                    .write_stored_static_field(&field, write.value.clone());
                true
            }
        };
        if !wrote {
            return Err(FenestraError::new(format!(
                "DEX static field write not implemented\nfield: {}\nvalue register: v{}\nnext missing primitive: static field storage",
                field.display_signature(),
                write.value_register
            )));
        }

        Ok(DexStaticFieldWriteResult::Complete)
    }

    fn load_string(&mut self, access: DexStringAccess) -> Result<DexValue> {
        let value = self
            .program
            .string_value(self.current_dex_file_index, access.string_index)?;

        Ok(DexValue::String(value))
    }

    fn load_class(&mut self, access: DexClassAccess) -> Result<DexValue> {
        let reference = self
            .program
            .class_reference_value(self.current_dex_file_index, access.type_index)?;

        Ok(DexValue::Reference(reference))
    }

    fn allocate_object(&mut self, instance: DexNewInstance) -> Result<DexValue> {
        let descriptor = self
            .program
            .type_descriptor_value(self.current_dex_file_index, instance.type_index)?;

        Ok(self.program.allocate_object_descriptor(&descriptor))
    }

    fn allocate_array(&mut self, array: DexNewArray) -> Result<DexValue> {
        let descriptor = self
            .program
            .type_descriptor_value(self.current_dex_file_index, array.type_index)?;
        let size = array.size;

        self.program
            .allocate_array(descriptor.to_string(), size)
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "DEX new-array allocation failed\nsize register: v{}\nsize: {}",
                    array.size_register, size
                ))
            })
    }

    fn array_length(&mut self, length: DexArrayLength) -> Result<i32> {
        self.program.fw().array_length(&length.array).ok_or_else(|| {
            FenestraError::new(format!(
                "DEX array-length failed\narray register: v{}\narray: {}\nnext missing primitive: array length storage",
                length.array_register, length.array
            ))
        })
    }

    fn array_length_by_id(&mut self, object_id: u64) -> Option<i32> {
        let len = self
            .program
            .runtime
            .heap
            .borrow()
            .array_entries
            .len_by_id(object_id)?;
        i32::try_from(len).ok()
    }

    fn read_array(&mut self, read: DexArrayRead) -> Result<DexValue> {
        self.program
            .fw().read_array_value(&read.array, read.index)
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "DEX array read failed\narray register: v{}\nindex register: v{}\nindex: {}\narray: {}\nnext missing primitive: array value storage",
                    read.array_register, read.index_register, read.index, read.array
                ))
            })
    }

    fn read_array_int_by_id(&mut self, object_id: u64, index: i32) -> Option<i32> {
        let index = usize::try_from(index).ok()?;
        self.program
            .runtime
            .heap
            .borrow()
            .array_entries
            .read_int_by_id(object_id, index)
    }

    fn read_array_long_by_id(&mut self, object_id: u64, index: i32) -> Option<i64> {
        let index = usize::try_from(index).ok()?;
        self.program
            .runtime
            .heap
            .borrow()
            .array_entries
            .read_long_by_id(object_id, index)
    }

    fn read_instance_field_unboxed(
        &mut self,
        object_id: u64,
        field_index: u32,
    ) -> Option<(u8, u64)> {
        if cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
            return None;
        }
        let (ic_layout, ic_slot) = self
            .program
            .field_inline_cache(self.current_dex_file_index, field_index)?;
        let (tag, word) = self
            .program
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_field_tag_word_if_layout(object_id, ic_layout, ic_slot)?;
        (FIELD_TAG_NULL..=FIELD_TAG_OBJECT)
            .contains(&tag)
            .then_some((tag, word))
    }

    fn write_instance_field_unboxed(
        &mut self,
        object_id: u64,
        field_index: u32,
        tag: u8,
        word: u64,
    ) -> bool {
        if cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
            return false;
        }
        let Some((ic_layout, ic_slot)) = self
            .program
            .field_inline_cache(self.current_dex_file_index, field_index)
        else {
            return false;
        };
        self.program
            .runtime
            .heap
            .borrow_mut()
            .instance_fields
            .set_object_field_tag_word_if_layout(object_id, ic_layout, ic_slot, tag, word)
    }

    fn read_array_unboxed_by_id(&mut self, object_id: u64, index: i32) -> Option<(u8, u64)> {
        let idx = usize::try_from(index).ok()?;
        let runtime = self.program.runtime.heap.borrow();
        let entry = runtime.array_entries.get_by_id(object_id)?;
        let (tag, word) = entry.get_tag_word(idx)?;
        (FIELD_TAG_NULL..=FIELD_TAG_OBJECT)
            .contains(&tag)
            .then_some((tag, word))
    }

    fn write_array_unboxed_by_id(
        &mut self,
        object_id: u64,
        index: i32,
        tag: u8,
        word: u64,
    ) -> bool {
        let Ok(idx) = usize::try_from(index) else {
            return false;
        };
        let mut runtime = self.program.runtime.heap.borrow_mut();
        match tag {
            FIELD_TAG_OBJECT => runtime
                .array_entries
                .set_object_id_by_id(object_id, idx, word),
            FIELD_TAG_NULL => runtime.array_entries.set_null_by_id(object_id, idx),
            FIELD_TAG_STRING | FIELD_TAG_REFERENCE => runtime
                .array_entries
                .set_unboxed_tag_word_by_id(object_id, idx, tag, word),
            _ => false,
        }
    }

    fn read_array_by_id(&mut self, object_id: u64, index: i32) -> Option<DexValue> {
        let index = usize::try_from(index).ok()?;
        self.program
            .runtime
            .heap
            .borrow()
            .array_entries
            .read_value_by_id(object_id, index)
    }

    fn write_array(&mut self, write: DexArrayWrite) -> Result<()> {
        self.program
            .fw().write_array_value(&write.array, write.index, write.value.clone())
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "DEX array write failed\narray register: v{}\nindex register: v{}\nvalue register: v{}\nindex: {}\narray: {}\nvalue: {}\nnext missing primitive: array value storage",
                    write.array_register,
                    write.index_register,
                    write.value_register,
                    write.index,
                    write.array,
                    write.value
                ))
            })
    }

    fn write_array_int_by_id(&mut self, object_id: u64, index: i32, value: i32) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        self.program
            .runtime
            .heap
            .borrow_mut()
            .array_entries
            .set_int_by_id(object_id, index, value)
    }

    fn write_array_long_by_id(&mut self, object_id: u64, index: i32, value: i64) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        self.program
            .runtime
            .heap
            .borrow_mut()
            .array_entries
            .set_long_by_id(object_id, index, value)
    }

    fn write_array_by_id(&mut self, object_id: u64, index: i32, value: DexValue) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        self.program
            .runtime
            .heap
            .borrow_mut()
            .array_entries
            .set_value_by_id(object_id, index, value)
    }

    fn allocate_filled_array(&mut self, array: DexFilledNewArray) -> Result<DexValue> {
        let descriptor = self
            .program
            .type_descriptor_value(self.current_dex_file_index, array.type_index)?;

        Ok(self
            .program
            .allocate_filled_array(descriptor.to_string(), array.values))
    }

    fn check_cast(&mut self, check: DexTypeCheck) -> Result<DexCheckCastResult> {
        let target_descriptor = self
            .program
            .type_descriptor_value(self.current_dex_file_index, check.type_index)?;
        // cite: art method_verifier.cc#CodeFlowVerifyInstruction
        if reference_descriptor(&target_descriptor) != Some(target_descriptor.as_ref()) {
            return Err(FenestraError::new(format!(
                "DEX check-cast target is not a reference type\ntype index: {}\ntarget: {}",
                check.type_index, target_descriptor
            )));
        }

        // cite: art interpreter_switch_impl-inl.h#CHECK_CAST
        if matches!(&check.value, DexValue::Null | DexValue::Int(0))
            || self
                .program
                .value_matches_type(&check.value, &target_descriptor)
        {
            return Ok(DexCheckCastResult::Success);
        }
        if !matches!(
            &check.value,
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::String(_)
        ) {
            // cite: art method_verifier.cc#CodeFlowVerifyInstruction
            return Err(FenestraError::new(format!(
                "DEX check-cast expected a reference in v{}; found {}",
                check.register, check.value
            )));
        }

        let source_descriptor = value_class_descriptor(&check.value).ok_or_else(|| {
            FenestraError::new(format!(
                "DEX check-cast source type is unavailable\nregister: v{}\nvalue: {}",
                check.register, check.value
            ))
        })?;
        trace_check_cast_failure(self.depth, source_descriptor, &target_descriptor);
        let source_name = descriptor_to_pretty_name(source_descriptor).ok_or_else(|| {
            FenestraError::new(format!(
                "DEX check-cast source descriptor is invalid\ndescriptor: {source_descriptor}"
            ))
        })?;
        let target_name = descriptor_to_pretty_name(&target_descriptor).ok_or_else(|| {
            FenestraError::new(format!(
                "DEX check-cast target descriptor is invalid\ndescriptor: {target_descriptor}"
            ))
        })?;

        // cite: art common_throws.cc#ThrowClassCastException
        Ok(DexCheckCastResult::Throw(DexGeneratedException {
            class_descriptor: "Ljava/lang/ClassCastException;".to_owned(),
            detail_message: Some(format!("{source_name} cannot be cast to {target_name}")),
        }))
    }

    fn instance_of(&mut self, check: DexInstanceOf) -> Result<i32> {
        let target_descriptor = self
            .program
            .type_descriptor_value(self.current_dex_file_index, check.type_index)?;

        Ok(i32::from(
            self.program
                .value_matches_type(&check.value, &target_descriptor),
        ))
    }
}

fn invocation_result_from_execution(result: DexExecutionResult) -> DexInvocationResult {
    match result {
        DexExecutionResult::Void => DexInvocationResult::Void,
        DexExecutionResult::Int(value) => {
            DexInvocationResult::RawValue(DexPendingResult::from_value(DexValue::Int(value)))
        }
        DexExecutionResult::Value(value) => {
            DexInvocationResult::RawValue(DexPendingResult::from_value(value))
        }
        DexExecutionResult::Throw(value) => DexInvocationResult::Throw(value),
        DexExecutionResult::Parked(execution) => DexInvocationResult::Parked(execution),
    }
}

trait NullAssertResolver {
    fn resolve_null_assert_type(&self, dex_file_index: usize, type_index: u32) -> Option<String>;
    fn resolve_null_assert_method(
        &self,
        dex_file_index: usize,
        method_index: u32,
    ) -> Option<Rc<DexMethodId>>;
    fn null_assert_descriptor_matches(&self, candidate: &str, target: &str) -> bool;
}

impl NullAssertResolver for DexProgram {
    fn resolve_null_assert_type(&self, dex_file_index: usize, type_index: u32) -> Option<String> {
        self.type_descriptor_value(dex_file_index, type_index)
            .ok()
            .map(|descriptor| descriptor.to_string())
    }

    fn resolve_null_assert_method(
        &self,
        dex_file_index: usize,
        method_index: u32,
    ) -> Option<Rc<DexMethodId>> {
        self.method_id(dex_file_index, method_index).ok()
    }

    fn null_assert_descriptor_matches(&self, candidate: &str, target: &str) -> bool {
        self.descriptor_matches_type(candidate, target)
    }
}

// cite: art method_verifier.cc#SetTypesFromSignature, CheckBranchTarget, CodeFlowVerifyInstruction, VerifyInvocationArgsFromIterator
// cite: art dex_instruction_list.h#IF_EQZ, RETURN_VOID, NEW_INSTANCE, INVOKE_DIRECT, INVOKE_DIRECT_RANGE, THROW
fn detect_null_assert_arg<R: NullAssertResolver + ?Sized>(
    resolver: &R,
    resolved: &ResolvedMethod,
    code: &DexCodeItem,
) -> Option<usize> {
    if resolved.encoded_method.access_flags & DEX_ACC_STATIC == 0
        || resolved.method.proto.return_type != "V"
        || code.tries_size != 0
        || !code.try_blocks.is_empty()
    {
        return None;
    }

    let instructions = &code.instructions;
    if instructions.len() < 9
        || instructions[0] & 0x00ff != 0x0038
        || instructions[1] as i16 != 3
        || instructions[2] != 0x000e
        || instructions[3] & 0x00ff != 0x0022
    {
        return None;
    }

    let guarded_register = instructions[0] >> 8;
    let argument_index = null_assert_reference_argument_index(resolved, code, guarded_register)?;
    let exception_register = instructions[3] >> 8;
    if exception_register >= code.registers_size {
        return None;
    }

    let exception_type =
        resolver.resolve_null_assert_type(resolved.dex_file_index, u32::from(instructions[4]))?;
    if !resolver.null_assert_descriptor_matches(&exception_type, "Ljava/lang/Throwable;") {
        return None;
    }

    let mut constructor_seen = false;
    let mut previous_was_invoke = false;
    let mut pc = 5;
    while pc < instructions.len() {
        let instruction = instructions[pc];
        let opcode = (instruction & 0x00ff) as u8;
        if opcode == 0x27 {
            if pc + 1 != instructions.len()
                || instruction >> 8 != exception_register
                || !constructor_seen
            {
                return None;
            }
            return Some(argument_index);
        }

        let width = null_assert_tail_instruction_width(opcode)?;
        pc.checked_add(width)
            .filter(|end| *end <= instructions.len())?;

        if matches!(opcode, 0x0a..=0x0c) && !previous_was_invoke {
            return None;
        }

        if null_assert_tail_overwrites_register(
            instructions,
            pc,
            opcode,
            code.registers_size,
            exception_register,
        )? {
            return None;
        }

        if let Some(source_register) = null_assert_tail_source_register(instructions, pc, opcode)? {
            if source_register >= code.registers_size
                || (!constructor_seen && source_register == exception_register)
            {
                return None;
            }
        }

        let invocation = if null_assert_tail_is_invoke(opcode) {
            Some(null_assert_invocation(instructions, pc, opcode)?)
        } else {
            None
        };
        if let Some((method_index, argument_registers)) = invocation.as_ref() {
            if argument_registers.len() > usize::from(code.outs_size)
                || argument_registers
                    .iter()
                    .any(|register| *register >= code.registers_size)
            {
                return None;
            }

            let first_argument = argument_registers.first().copied();
            if matches!(opcode, 0x70 | 0x76) && first_argument == Some(exception_register) {
                if constructor_seen {
                    return None;
                }
                let constructor =
                    resolver.resolve_null_assert_method(resolved.dex_file_index, *method_index)?;
                let constructor_words = method_parameter_word_count(&constructor.proto.parameters)?;
                if constructor.name != "<init>"
                    || constructor.proto.return_type != "V"
                    || argument_registers.len() != constructor_words.checked_add(1)?
                    || argument_registers
                        .iter()
                        .skip(1)
                        .any(|register| *register == exception_register)
                    || !resolver.null_assert_descriptor_matches(
                        &exception_type,
                        &constructor.class_descriptor,
                    )
                {
                    return None;
                }
                constructor_seen = true;
            } else if !constructor_seen
                && argument_registers
                    .iter()
                    .any(|register| *register == exception_register)
            {
                return None;
            }
        }

        previous_was_invoke = invocation.is_some();
        pc += width;
    }

    None
}

fn null_assert_reference_argument_index(
    resolved: &ResolvedMethod,
    code: &DexCodeItem,
    register: u16,
) -> Option<usize> {
    let parameter_words = method_parameter_word_count(&resolved.method.proto.parameters)?;
    if parameter_words != usize::from(code.ins_size) {
        return None;
    }

    let first_parameter = code.registers_size.checked_sub(code.ins_size)?;
    let word_index = usize::from(register.checked_sub(first_parameter)?);
    let mut parameter_start = 0;
    for descriptor in &resolved.method.proto.parameters {
        let width = method_parameter_word_width(descriptor)?;
        if word_index == parameter_start {
            return valid_reference_parameter_descriptor(descriptor).then_some(word_index);
        }
        if word_index < parameter_start.checked_add(width)? {
            return None;
        }
        parameter_start = parameter_start.checked_add(width)?;
    }

    None
}

fn method_parameter_word_count(parameters: &[String]) -> Option<usize> {
    parameters.iter().try_fold(0usize, |words, descriptor| {
        words.checked_add(method_parameter_word_width(descriptor)?)
    })
}

fn method_parameter_word_width(descriptor: &str) -> Option<usize> {
    match descriptor.as_bytes().first().copied()? {
        b'J' | b'D' if descriptor.len() == 1 => Some(2),
        b'Z' | b'B' | b'S' | b'C' | b'I' | b'F' if descriptor.len() == 1 => Some(1),
        b'L' | b'[' if valid_reference_parameter_descriptor(descriptor) => Some(1),
        _ => None,
    }
}

fn valid_reference_parameter_descriptor(descriptor: &str) -> bool {
    if descriptor.starts_with('L') {
        return descriptor.len() > 2 && descriptor.ends_with(';');
    }

    let component = descriptor.trim_start_matches('[');
    if component.len() == descriptor.len() || component.is_empty() {
        return false;
    }
    if component.starts_with('L') {
        return component.len() > 2 && component.ends_with(';');
    }
    component.len() == 1
        && matches!(
            component.as_bytes()[0],
            b'Z' | b'B' | b'S' | b'C' | b'I' | b'J' | b'F' | b'D'
        )
}

// cite: art dex_instruction.h#SizeInCodeUnits
// cite: art dex_instruction_list.h#MOVE_OBJECT, MOVE_OBJECT_FROM16, MOVE_OBJECT_16, MOVE_RESULT, MOVE_RESULT_WIDE, MOVE_RESULT_OBJECT, CONST_STRING, CONST_STRING_JUMBO, CONST_CLASS, NEW_INSTANCE, IGET_OBJECT, SGET_OBJECT, INVOKE_VIRTUAL, INVOKE_DIRECT, INVOKE_STATIC, INVOKE_INTERFACE, INVOKE_VIRTUAL_RANGE, INVOKE_DIRECT_RANGE, INVOKE_STATIC_RANGE, INVOKE_INTERFACE_RANGE
fn null_assert_tail_instruction_width(opcode: u8) -> Option<usize> {
    match opcode {
        0x07 | 0x0a..=0x0c => Some(1),
        0x08 | 0x1a | 0x1c | 0x22 | 0x54 | 0x62 => Some(2),
        0x09 | 0x1b | 0x6e | 0x70..=0x72 | 0x74 | 0x76..=0x78 => Some(3),
        _ => None,
    }
}

// cite: art dex_instruction.h#VRegA
fn null_assert_tail_destination_register(
    instructions: &[u16],
    pc: usize,
    opcode: u8,
) -> Option<u16> {
    let instruction = *instructions.get(pc)?;
    match opcode {
        0x07 => Some((instruction >> 8) & 0x000f),
        0x08 | 0x0a..=0x0c | 0x1a..=0x1c | 0x22 | 0x62 => Some(instruction >> 8),
        0x09 => instructions.get(pc + 1).copied(),
        0x54 => Some((instruction >> 8) & 0x000f),
        _ => None,
    }
}

fn null_assert_tail_overwrites_register(
    instructions: &[u16],
    pc: usize,
    opcode: u8,
    register_count: u16,
    protected_register: u16,
) -> Option<bool> {
    let destination = null_assert_tail_destination_register(instructions, pc, opcode);
    let Some(destination) = destination else {
        return Some(false);
    };
    let destination_width = if opcode == 0x0b { 2 } else { 1 };
    let end = destination.checked_add(destination_width)?;
    if end > register_count {
        return None;
    }

    Some(destination <= protected_register && protected_register < end)
}

// cite: art dex_instruction.h#VRegB
fn null_assert_tail_source_register(
    instructions: &[u16],
    pc: usize,
    opcode: u8,
) -> Option<Option<u16>> {
    let instruction = *instructions.get(pc)?;
    match opcode {
        0x07 => Some(Some((instruction >> 12) & 0x000f)),
        0x08 => Some(Some(*instructions.get(pc + 1)?)),
        0x09 => Some(Some(*instructions.get(pc + 2)?)),
        0x54 => Some(Some((instruction >> 12) & 0x000f)),
        _ => Some(None),
    }
}

fn null_assert_tail_is_invoke(opcode: u8) -> bool {
    matches!(opcode, 0x6e | 0x70..=0x72 | 0x74 | 0x76..=0x78)
}

// cite: art dex_instruction.h#VRegA, VRegB, VRegC, GetVarArgs
// cite: art method_verifier.cc#VerifyInvocationArgsFromIterator
fn null_assert_invocation(
    instructions: &[u16],
    pc: usize,
    opcode: u8,
) -> Option<(u32, DexInvocationRegisters)> {
    let instruction = *instructions.get(pc)?;
    let method_index = u32::from(*instructions.get(pc + 1)?);
    let register_word = *instructions.get(pc + 2)?;
    let non_static = !matches!(opcode, 0x71 | 0x77);
    let mut argument_registers = DexInvocationRegisters::new();
    match opcode {
        0x6e | 0x70..=0x72 => {
            let argument_count = usize::from((instruction >> 12) & 0x000f);
            if argument_count > 5 || (non_static && argument_count == 0) {
                return None;
            }
            let candidates = [
                register_word & 0x000f,
                (register_word >> 4) & 0x000f,
                (register_word >> 8) & 0x000f,
                (register_word >> 12) & 0x000f,
                (instruction >> 8) & 0x000f,
            ];
            argument_registers.extend(candidates.into_iter().take(argument_count));
        }
        0x74 | 0x76..=0x78 => {
            let argument_count = usize::from(instruction >> 8);
            if non_static && argument_count == 0 {
                return None;
            }
            for offset in 0..argument_count {
                argument_registers.push(register_word.checked_add(u16::try_from(offset).ok()?)?);
            }
        }
        _ => return None,
    }

    Some((method_index, argument_registers))
}

#[cfg(not(all(feature = "jit", not(target_family = "wasm"))))]
fn requested_compiled_runtime_flag() -> Option<&'static str> {
    if std::env::var_os("WD_NO_JIT").is_some() {
        return None;
    }
    [
        "AESOP_FENESTRA_DEX3OAT_GRAPH",
        "AESOP_FENESTRA_DEX3OAT_JIT",
        "WD_CGDIFF",
    ]
    .into_iter()
    .find(|name| std::env::var_os(name).is_some())
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
fn jit_dispatch_enabled() -> bool {
    static JIT_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *JIT_ENABLED.get_or_init(|| std::env::var_os("WD_NO_JIT").is_none())
}

fn record_method_count_histogram(resolved: &ResolvedMethod) {
    if !method_count_histogram_enabled() {
        return;
    }

    thread_local! {
        static HIST: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
        static TOTAL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let sig = format!(
        "{}->{}{}",
        resolved.method.class_descriptor,
        resolved.method.name,
        resolved.method.proto.descriptor()
    );
    HIST.with(|hist| {
        *hist.borrow_mut().entry(sig).or_default() += 1;
    });
    let n = TOTAL.with(|total| {
        let n = total.get() + 1;
        total.set(n);
        n
    });
    if n % 250_000 != 0 {
        return;
    }

    HIST.with(|hist| {
        let hist = hist.borrow();
        let mut rows: Vec<_> = hist.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1));
        eprintln!(
            "=== TOP METHODS BY CALL COUNT (n={n}, distinct={}) ===",
            hist.len()
        );
        for (sig, count) in rows.iter().take(30) {
            eprintln!("{count:>8}  {sig}");
        }
    });
}

fn method_count_histogram_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("WD_METHOD_HISTOGRAM").is_some())
}

fn method_wall_histogram_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("WD_METHOD_TIME_HISTOGRAM").is_some())
}

fn method_execution_observers_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        trace::enabled("perf")
            || method_count_histogram_enabled()
            || method_wall_histogram_enabled()
            || cached_env_flag(&DEX_TRACE_RETURNS, "AESOP_FENESTRA_DEX_TRACE_RETURNS")
    })
}

#[derive(Clone, Copy, Default)]
struct MethodTimeStat {
    count: u64,
    inclusive: Duration,
    self_time: Duration,
}

struct MethodTimeFrame {
    signature: String,
    start: Instant,
    child_elapsed: Duration,
}

struct MethodTimeScope {
    active: bool,
}

thread_local! {
    static METHOD_TIME_STACK: RefCell<Vec<MethodTimeFrame>> = const { RefCell::new(Vec::new()) };
    static METHOD_TIME_HIST: RefCell<HashMap<String, MethodTimeStat>> =
        RefCell::new(HashMap::new());
    static METHOD_TIME_TOTAL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl MethodTimeScope {
    fn enter(resolved: &ResolvedMethod) -> Self {
        let signature = format!(
            "{}->{}{}",
            resolved.method.class_descriptor,
            resolved.method.name,
            resolved.method.proto.descriptor()
        );
        METHOD_TIME_STACK.with(|stack| {
            stack.borrow_mut().push(MethodTimeFrame {
                signature,
                start: Instant::now(),
                child_elapsed: Duration::ZERO,
            });
        });

        Self { active: true }
    }
}

impl Drop for MethodTimeScope {
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        let Some(frame) = METHOD_TIME_STACK.with(|stack| stack.borrow_mut().pop()) else {
            return;
        };
        let inclusive = frame.start.elapsed();
        let self_time = inclusive.saturating_sub(frame.child_elapsed);
        METHOD_TIME_STACK.with(|stack| {
            if let Some(parent) = stack.borrow_mut().last_mut() {
                parent.child_elapsed = parent.child_elapsed.saturating_add(inclusive);
            }
        });
        METHOD_TIME_HIST.with(|hist| {
            let mut hist = hist.borrow_mut();
            let stat = hist.entry(frame.signature).or_default();
            stat.count = stat.count.saturating_add(1);
            stat.inclusive = stat.inclusive.saturating_add(inclusive);
            stat.self_time = stat.self_time.saturating_add(self_time);
        });
        let n = METHOD_TIME_TOTAL.with(|total| {
            let n = total.get() + 1;
            total.set(n);
            n
        });
        if n % 1000 == 0 {
            METHOD_TIME_HIST.with(|hist| {
                let hist = hist.borrow();
                let mut rows: Vec<_> = hist.iter().collect();
                rows.sort_by(|a, b| {
                    (b.1)
                        .self_time
                        .cmp(&(a.1).self_time)
                        .then_with(|| (b.1).inclusive.cmp(&(a.1).inclusive))
                        .then_with(|| (b.1).count.cmp(&(a.1).count))
                });
                eprintln!(
                    "=== TOP METHODS BY SELF TIME (n={n}, distinct={}) ===",
                    hist.len()
                );
                for (sig, stat) in rows.iter().take(30) {
                    eprintln!(
                        "{:>8} self={:>8.2}ms incl={:>8.2}ms  {}",
                        stat.count,
                        stat.self_time.as_secs_f64() * 1000.0,
                        stat.inclusive.as_secs_f64() * 1000.0,
                        sig
                    );
                }
            });
        }
    }
}

fn receiver_dispatch_descriptor(invocation: &DexInvocation) -> Option<&str> {
    if !matches!(
        invocation.kind,
        DexInvokeKind::Virtual | DexInvokeKind::Interface
    ) {
        return None;
    }

    value_class_descriptor(invocation.arguments.first()?)
}

fn object_receiver_dispatch_descriptor(invocation: &DexInvocation) -> Option<&str> {
    if !matches!(
        invocation.kind,
        DexInvokeKind::Virtual | DexInvokeKind::Interface
    ) {
        return None;
    }

    let Some(DexValue::Object(receiver)) = invocation.arguments.first() else {
        return None;
    };

    Some(receiver.class_descriptor.as_ref())
}

fn push_default_entrypoint_argument(arguments: &mut Vec<DexValue>, descriptor: &str) -> Option<()> {
    if descriptor.starts_with('L') || descriptor.starts_with('[') {
        arguments.push(DexValue::Null);
        return Some(());
    }

    match descriptor {
        "Z" | "B" | "C" | "S" | "I" => arguments.push(DexValue::Int(0)),
        "F" => arguments.push(DexValue::Float(0.0)),
        "J" | "D" => {
            arguments.push(DexValue::Long(0));
            arguments.push(DexValue::Long(0));
        }
        _ => return None,
    }

    Some(())
}

fn lifecycle_state_ordinal(value: &DexValue) -> Option<i32> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    if let Some(ordinal) = legacy_r8_fields::lifecycle_state_ordinal(reference) {
        return Some(ordinal);
    }

    if reference.ends_with(".DESTROYED") {
        return Some(0);
    }

    if reference.ends_with(".INITIALIZED") {
        return Some(1);
    }

    if reference.ends_with(".CREATED") {
        return Some(2);
    }

    if reference.ends_with(".STARTED") {
        return Some(3);
    }

    if reference.ends_with(".RESUMED") {
        return Some(4);
    }

    None
}

fn lifecycle_event_ordinal(value: &DexValue) -> Option<i32> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    let name = reference
        .strip_prefix("Landroidx/lifecycle/Lifecycle$Event;.")
        .map(|name| name.split(':').next().unwrap_or(name))
        .or_else(|| legacy_r8_fields::lifecycle_event_name(reference))?;

    match name {
        "ON_CREATE" => Some(0),
        "ON_START" => Some(1),
        "ON_RESUME" => Some(2),
        "ON_PAUSE" => Some(3),
        "ON_STOP" => Some(4),
        "ON_DESTROY" => Some(5),
        "ON_ANY" => Some(6),
        _ => None,
    }
}

fn enum_reference_name(value: &DexValue) -> Option<String> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    let field_start = reference.find(";.")? + 2;
    let field_end = reference[field_start..]
        .find(':')
        .map(|offset| field_start + offset)
        .unwrap_or(reference.len());

    reference.get(field_start..field_end).map(str::to_owned)
}

// cite: frameworks-base ActivityThread.java#main
fn main_guest_thread_reference() -> DexValue {
    DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:main"))
}

// cite: libcore ThreadPoolExecutor.java#runWorker
fn background_pool_thread_reference() -> DexValue {
    DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:pool"))
}

// cite: frameworks-base Activity.java#runOnUiThread
const MAIN_THREAD_HANDLER_KEY: &str = "Landroid/app/Activity;.runOnUiThread";

fn future_task_get_cause_field() -> DexFieldId {
    // cite: libcore Throwable.java#Throwable
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "cause".to_owned(),
    }
}

fn argument_registers_display(registers: &[u16]) -> String {
    if registers.is_empty() {
        return "none".to_owned();
    }

    registers
        .iter()
        .map(|register| format!("v{register}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn cached_env_flag(cell: &'static std::sync::OnceLock<bool>, name: &str) -> bool {
    *cell.get_or_init(|| env::var_os(name).is_some())
}

static DEX_TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static DEX_TRACE_RETURNS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static DEX_TRACE_FIELD_WRITES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

fn method_trace_prefixes() -> Option<&'static [String]> {
    use std::sync::OnceLock;
    static PREFIXES: OnceLock<Option<Vec<String>>> = OnceLock::new();
    PREFIXES
        .get_or_init(|| {
            env::var("AESOP_FENESTRA_METHOD_TRACE").ok().map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|prefix| !prefix.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
        })
        .as_deref()
}

fn trace_invocation(depth: usize, invocation: &DexInvocation, method: &DexMethodId) {
    if let Some(prefixes) = method_trace_prefixes() {
        if prefixes
            .iter()
            .any(|prefix| method.class_descriptor.starts_with(prefix.as_str()))
        {
            eprintln!(
                "[method-trace] d{depth} {}.{} args: {}",
                method.class_descriptor,
                method.display_signature(),
                invocation_arguments_display(&invocation.arguments)
            );
        }
    }
    if !cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
        return;
    }

    eprintln!(
        "{}{} {}.{} args: {}",
        "  ".repeat(depth),
        invocation.instruction_name(),
        method.class_descriptor,
        method.display_signature(),
        invocation_arguments_display(&invocation.arguments)
    );
}

fn trace_method_result(depth: usize, resolved: &ResolvedMethod, result: &DexExecutionResult) {
    if !cached_env_flag(&DEX_TRACE_RETURNS, "AESOP_FENESTRA_DEX_TRACE_RETURNS") {
        return;
    }

    eprintln!(
        "{}return {}.{} -> {}",
        "  ".repeat(depth),
        resolved.class_descriptor,
        resolved.method.display_signature(),
        dex_execution_result_display(result)
    );
}

fn trace_check_cast_failure(depth: usize, source_descriptor: &str, target_descriptor: &str) {
    if !cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
        return;
    }

    eprintln!(
        "{}check-cast {} -> {} failed",
        "  ".repeat(depth),
        source_descriptor,
        target_descriptor
    );
}

fn trace_instance_field_read(
    depth: usize,
    access: &DexFieldAccess,
    field: &DexFieldId,
    value: &DexValue,
    source: &str,
) {
    if !cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
        return;
    }

    eprintln!(
        "{}iget {} -> {} ({source}; object v{}, destination v{})",
        "  ".repeat(depth),
        field.display_signature(),
        value,
        access.object_register,
        access.destination_register
    );
}

fn trace_instance_field_write(depth: usize, write: &DexFieldWrite, field: &DexFieldId) {
    if !cached_env_flag(
        &DEX_TRACE_FIELD_WRITES,
        "AESOP_FENESTRA_DEX_TRACE_FIELD_WRITES",
    ) {
        return;
    }

    eprintln!(
        "{}iput {} <- {} (object {}, value register v{})",
        "  ".repeat(depth),
        field.display_signature(),
        write.value,
        write.object,
        write.value_register
    );
}

fn dex_execution_result_display(result: &DexExecutionResult) -> String {
    match result {
        DexExecutionResult::Void => "void".to_owned(),
        DexExecutionResult::Int(value) => format!("int {value}"),
        DexExecutionResult::Value(value) => value.to_string(),
        DexExecutionResult::Throw(value) => format!("throw {value}"),
        DexExecutionResult::Parked(_) => "parked".to_owned(),
    }
}

fn trace_static_field_read(
    depth: usize,
    access: &DexStaticFieldAccess,
    field: &DexFieldId,
    value: &DexValue,
    source: &str,
) {
    if !cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE") {
        return;
    }

    eprintln!(
        "{}sget {} -> {} ({source}; destination v{})",
        "  ".repeat(depth),
        field.display_signature(),
        value,
        access.destination_register
    );
}

fn invocation_arguments_display(arguments: &[DexValue]) -> String {
    if arguments.is_empty() {
        return "none".to_owned();
    }

    arguments
        .iter()
        .map(|argument| argument.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

struct ApkManifestContext {
    package_name: Option<String>,
    min_sdk_version: i32,
    target_sdk_version: i32,
    request_legacy_external_storage: bool,
    default_private_storage: crate::guest_filesystem::PrivateStorageKind,
    requested_permissions: Vec<String>,
    application_class_descriptor: Option<String>,
    activity_themes: HashMap<String, u32>,
    application_theme: Option<u32>,
    network_security_config: Option<u32>,
    activity_labels: HashMap<String, u32>,
    activity_parents: HashMap<String, String>,
    application_label: Option<u32>,
    providers: Vec<crate::manifest::Provider>,
    services: Vec<crate::manifest::Service>,
    receivers: Vec<crate::manifest::Service>,
    application_meta_data: Vec<crate::manifest::MetaDataEntry>,
}

impl ApkManifestContext {
    fn from_manifest(manifest: manifest::AndroidManifest) -> Result<Self> {
        let min_sdk_version = manifest.effective_min_sdk_version()?;
        let target_sdk_version = manifest.effective_target_sdk_version()?;
        let request_legacy_external_storage = manifest.requests_legacy_external_storage()?;
        // cite: frameworks-base ApplicationInfo.java#initForUser, PRIVATE_FLAG_DEFAULT_TO_DEVICE_PROTECTED_STORAGE
        let default_private_storage = if manifest.defaults_to_device_protected_storage(false) {
            crate::guest_filesystem::PrivateStorageKind::DeviceProtected
        } else {
            crate::guest_filesystem::PrivateStorageKind::CredentialProtected
        };
        let requested_permissions =
            manifest.active_permission_names(BOOTSTRAP_ANDROID_SDK_INT, &HashSet::new());
        let application_class_descriptor = manifest
            .application_name
            .as_deref()
            .map(normalize_class_name);
        let activity_themes = manifest
            .activities
            .iter()
            .filter_map(|activity| {
                let theme = activity.theme?;
                Some((normalize_class_name(&activity.name), theme))
            })
            .collect();
        let activity_labels = manifest
            .activities
            .iter()
            .filter_map(|activity| {
                let label = activity.label?;
                Some((normalize_class_name(&activity.name), label))
            })
            .collect();

        let activity_parents = manifest
            .activities
            .iter()
            .filter_map(|activity| {
                let parent = activity.parent_activity_name.clone()?;
                Some((normalize_class_name(&activity.name), parent))
            })
            .collect();

        Ok(Self {
            package_name: manifest.package_name,
            min_sdk_version,
            target_sdk_version,
            request_legacy_external_storage,
            default_private_storage,
            requested_permissions,
            application_class_descriptor,
            activity_themes,
            application_theme: manifest.application_theme,
            network_security_config: manifest.network_security_config,
            activity_labels,
            activity_parents,
            application_label: manifest.application_label,
            providers: manifest.providers,
            services: manifest.services,
            receivers: manifest.receivers,
            application_meta_data: manifest.application_meta_data,
        })
    }
}

fn load_apk_manifest_context(
    apk_path: &Path,
    runtime_dir: Option<&Path>,
) -> Result<ApkManifestContext> {
    let manifest_data = if let Some(path) = runtime_dir.map(|dir| dir.join("AndroidManifest.xml")) {
        if path.exists() {
            fs::read(&path).map_err(|error| {
                FenestraError::with_source(
                    format!(
                        "failed to read installed AndroidManifest.xml `{}`",
                        path.display()
                    ),
                    error,
                )
            })?
        } else {
            let mut apk = ApkArchive::open(apk_path)?;
            apk.read_required_file("AndroidManifest.xml")?
        }
    } else {
        let mut apk = ApkArchive::open(apk_path)?;
        apk.read_required_file("AndroidManifest.xml")?
    };
    ApkManifestContext::from_manifest(manifest::parse_manifest(&manifest_data)?)
}

fn load_dex_files(apk_path: &Path, runtime_dir: Option<&Path>) -> Result<Vec<DexFile>> {
    if let Some(files) = load_installed_dex_files(runtime_dir)? {
        return Ok(files);
    }

    load_dex_files_from_apk(apk_path)
}

fn load_installed_dex_files(runtime_dir: Option<&Path>) -> Result<Option<Vec<DexFile>>> {
    let Some(dex_dir) = runtime_dir.map(|dir| dir.join("dex")) else {
        return Ok(None);
    };
    if !dex_dir.exists() {
        return Ok(None);
    }

    let entries = fs::read_dir(&dex_dir).map_err(|error| {
        FenestraError::with_source(
            format!(
                "failed to read installed DEX directory `{}`",
                dex_dir.display()
            ),
            error,
        )
    })?;
    let mut dex_paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            FenestraError::with_source(
                format!(
                    "failed to read installed DEX directory `{}`",
                    dex_dir.display()
                ),
                error,
            )
        })?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if dex::is_dex_file(name) {
            dex_paths.push(path);
        }
    }
    dex_paths.sort();
    if dex_paths.is_empty() {
        return Err(FenestraError::new(format!(
            "installed DEX directory `{}` does not contain any DEX files",
            dex_dir.display()
        )));
    }

    let mut files = Vec::with_capacity(dex_paths.len());
    for path in dex_paths {
        let source_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                FenestraError::new(format!("invalid installed DEX path `{}`", path.display()))
            })?
            .to_owned();
        let data = {
            let _span = trace::stat_span("perf", "runtime read installed dex file");
            fs::read(&path).map_err(|error| {
                FenestraError::with_source(
                    format!("failed to read installed DEX file `{}`", path.display()),
                    error,
                )
            })?
        };
        let file = {
            let cache_path = installed_dex_metadata_cache_path(&path)?;
            if cache_path.exists() {
                let cache = {
                    let _span =
                        trace::stat_span("perf", "runtime read installed dex metadata cache");
                    fs::read(&cache_path).map_err(|error| {
                        FenestraError::with_source(
                            format!(
                                "failed to read installed DEX metadata cache `{}`",
                                cache_path.display()
                            ),
                            error,
                        )
                    })?
                };
                let _span = trace::stat_span("perf", "runtime load installed dex metadata cache");
                dex::parse_dex_file_with_metadata_cache(source_name, data, &cache)?
            } else {
                let _span = trace::stat_span("perf", "runtime parse installed dex file");
                dex::parse_dex_file(source_name, data)?
            }
        };
        files.push(file);
    }

    Ok(Some(files))
}

fn installed_dex_metadata_cache_path(dex_path: &Path) -> Result<PathBuf> {
    let file_name = dex_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| FenestraError::new(format!("invalid DEX path `{}`", dex_path.display())))?;
    Ok(dex_path.with_file_name(format!("{file_name}.wdidx")))
}

fn load_dex_files_from_apk(apk_path: &Path) -> Result<Vec<DexFile>> {
    let mut apk = {
        let _span = trace::span("runtime", "open APK for full DEX load");
        ApkArchive::open(apk_path)?
    };
    let mut dex_entries = apk
        .entries()?
        .into_iter()
        .filter(|entry| dex::is_dex_file(&entry.name))
        .collect::<Vec<_>>();

    dex_entries.sort_by(|left, right| left.name.cmp(&right.name));

    if dex_entries.is_empty() {
        return Err(FenestraError::new("APK does not contain any DEX files"));
    }

    let mut files = Vec::with_capacity(dex_entries.len());

    for entry in dex_entries {
        let data = {
            let _span = trace::stat_span("perf", "runtime read full dex entry");
            apk.read_required_file(&entry.name)?
        };
        let file = {
            let _span = trace::stat_span("perf", "runtime parse full dex file");
            dex::parse_dex_file(entry.name, data)?
        };
        files.push(file);
    }

    Ok(files)
}

fn load_apk_resources(apk_path: &Path, runtime_dir: Option<&Path>) -> Result<Option<Vec<u8>>> {
    if let Some(path) = runtime_dir.map(|dir| dir.join("resources.arsc")) {
        if path.exists() {
            return fs::read(&path).map(Some).map_err(|error| {
                FenestraError::with_source(
                    format!(
                        "failed to read installed resources.arsc `{}`",
                        path.display()
                    ),
                    error,
                )
            });
        }
    }

    let mut apk = ApkArchive::open(apk_path)?;

    apk.read_optional_file("resources.arsc")
}

fn collect_method_matches(
    program: &DexProgram,
    loaded_class: &LoadedClass,
    encoded_methods: &[DexEncodedMethod],
    method_name: &str,
    matches: &mut Vec<ResolvedMethod>,
) -> Result<()> {
    let dex_file = &program.dex_files[loaded_class.dex_file_index];

    for encoded_method in encoded_methods {
        let method = program.method_id(loaded_class.dex_file_index, encoded_method.method_index)?;

        if method.name == method_name {
            matches.push(resolved_method(
                loaded_class.dex_file_index,
                dex_file,
                &loaded_class.class_def,
                encoded_method.clone(),
                &method,
            ));
        }
    }

    Ok(())
}

fn collect_exact_method_matches(
    program: &DexProgram,
    loaded_class: &LoadedClass,
    encoded_methods: &[DexEncodedMethod],
    expected_method: &DexMethodId,
    expected_proto_descriptor: &str,
    matches: &mut Vec<ResolvedMethod>,
) -> Result<()> {
    let dex_file = &program.dex_files[loaded_class.dex_file_index];

    for encoded_method in encoded_methods {
        let method = program.method_id(loaded_class.dex_file_index, encoded_method.method_index)?;

        if method.name != expected_method.name {
            continue;
        }

        if method.proto.descriptor() != expected_proto_descriptor {
            continue;
        }

        matches.push(resolved_method(
            loaded_class.dex_file_index,
            dex_file,
            &loaded_class.class_def,
            encoded_method.clone(),
            &method,
        ));
    }

    Ok(())
}

fn resolved_method(
    dex_file_index: usize,
    dex_file: &DexFile,
    class_def: &DexClassDef,
    encoded_method: DexEncodedMethod,
    method: &DexMethodId,
) -> ResolvedMethod {
    ResolvedMethod {
        dex_file_index,
        dex_file_name: dex_file.source_name().to_owned(),
        class_descriptor: class_def.descriptor.clone(),
        encoded_method,
        method: method.clone(),
        has_host_observer: crate::framework::method_has_host_observer(method),
    }
}

fn matching_prototypes_display(matches: &[ResolvedMethod]) -> String {
    matches
        .iter()
        .map(|resolved| resolved.method.proto.descriptor())
        .collect::<Vec<_>>()
        .join(", ")
}

// cite: art class_linker.cc#ResolveField
// cite: frameworks-base ViewGroup.java#LayoutParams
fn framework_field_declaring_class(field: &DexFieldId) -> Option<&'static str> {
    if field.class_descriptor == "Landroid/view/WindowManager$LayoutParams;"
        && matches!(field.name.as_str(), "width" | "height")
        && field.type_descriptor == "I"
    {
        return Some("Landroid/view/ViewGroup$LayoutParams;");
    }

    None
}

fn print_dex_run_summary(apk_path: &Path, resolved: &ResolvedMethod, code: &DexCodeItem) {
    println!("DEX run target");
    println!("  apk: {}", apk_path.display());
    println!("  dex file: {}", resolved.dex_file_name);
    println!("  class: {}", resolved.class_descriptor);
    println!("  method: {}", resolved.method.display_signature());
    println!("  method kind: {}", resolved.encoded_method.kind);
    println!("  code offset: 0x{:x}", resolved.encoded_method.code_offset);
    println!("  registers: {}", code.registers_size);
    println!("  ins: {}", code.ins_size);
    println!("  outs: {}", code.outs_size);
    println!("  tries: {}", code.tries_size);
    println!("  instructions: {}", code.instructions.len());
    println!();
}

fn method_execution_error(resolved: &ResolvedMethod, error: FenestraError) -> FenestraError {
    FenestraError::with_source(
        format!(
            "while executing DEX method\n  dex file: {}\n  class: {}\n  method: {}",
            resolved.dex_file_name,
            resolved.class_descriptor,
            resolved.method.display_signature()
        ),
        error,
    )
}

#[cfg(test)]
mod tests;
