use crate::activity_runtime::{settle_runtime_view_frames, ActivityRuntimeWorker};
use crate::config::{DisplaySize, FenestraConfig};
use crate::dex_run;
use crate::error::{FenestraError, Result};
use crate::host_window;
use crate::inspect;
use crate::install::{self, InstalledApp, InstalledPackageArtifact};
use crate::layout_render;
use crate::native_deps::NativeDependencyPlan;
use crate::native_runtime::{NativeExecutionStrategy, NativeRuntimePlan};
use crate::prefix::FenestraPrefix;
use crate::trace;
use std::path::Path;

mod diagnostics;
mod projection;

use diagnostics::*;

use projection::*;

pub fn launch_apk(apk_path: &Path) -> Result<()> {
    launch_apk_with_display_size(apk_path, None)
}

pub(crate) fn launch_apk_with_display_size(
    apk_path: &Path,
    display_size: Option<DisplaySize>,
) -> Result<()> {
    let _span = trace::span("launch", "launch APK");
    let report = {
        let _span = trace::span("inspect", "inspect APK");
        inspect::inspect_apk(apk_path)?
    };
    let prefix = {
        let _span = trace::span("launch", "resolve prefix");
        FenestraPrefix::default()?
    };
    let mut config = {
        let _span = trace::span("launch", "load Aesop Fenestra config");
        FenestraConfig::load_or_create(&prefix)?
    };
    if let Some(display_size) = display_size {
        config = config.override_display_size(display_size);
    }
    // cite: frameworks-base ActivityInfo.java#SCREEN_ORIENTATION_LANDSCAPE, SCREEN_ORIENTATION_SENSOR_LANDSCAPE
    if report
        .manifest()
        .launchable_activities()
        .first()
        .and_then(|name| report.manifest().activity(name))
        .is_some_and(crate::manifest::Activity::requests_landscape)
    {
        let current = config.display_size();
        if current.width() < current.height() {
            if let Ok(landscape) = DisplaySize::new(current.height(), current.width()) {
                config = config.override_display_size(landscape);
            }
        }
    }
    let installed_app = {
        let _span = trace::span("install", "install APK");
        install::install_apk(&prefix, apk_path, &report)?
    };

    run_installed(
        &prefix,
        installed_app,
        LaunchMetadata::from_report(&report)?,
        config,
        false,
        None,
        false,
    )
}

pub fn install(apk_path: &Path) -> Result<()> {
    let _span = trace::span("install", "install APK");
    let report = {
        let _span = trace::span("inspect", "inspect APK");
        inspect::inspect_apk(apk_path)?
    };
    let prefix = {
        let _span = trace::span("launch", "resolve prefix");
        FenestraPrefix::default()?
    };
    let installed_app = install::install_apk(&prefix, apk_path, &report)?;
    let config = FenestraConfig::load_or_create(&prefix)?;
    let native_plan = report.native_runtime_plan();
    let native_dependency_plan = report.native_dependency_plan(&native_plan);
    println!("Installed {}", installed_app.package_name);
    print_launch_summary(
        &prefix,
        &installed_app,
        &installed_app.launch_activity,
        &native_plan,
        &native_dependency_plan,
        &config,
    );

    Ok(())
}

pub(crate) fn launch_installed_with_window(
    package_name: &str,
    display_size: Option<DisplaySize>,
    fullscreen: bool,
    docked: Option<host_window::DockedPlace>,
    dream: bool,
) -> Result<()> {
    let _span = trace::span("launch", "launch installed package");
    let prefix = {
        let _span = trace::span("launch", "resolve prefix");
        FenestraPrefix::default()?
    };
    let installed_app = {
        let _span = trace::span("install", "load installed package");
        InstalledApp::load(&prefix, package_name)?
    };
    let artifact = {
        let _span = trace::span("install", "load package artifact");
        installed_app.artifact()?
    };
    let mut config = {
        let _span = trace::span("launch", "load Aesop Fenestra config");
        FenestraConfig::load_or_create(&prefix)?
    };
    if let Some(display_size) = display_size {
        config = config.override_display_size(display_size);
    }

    run_installed(
        &prefix,
        installed_app,
        LaunchMetadata::from_artifact(&artifact),
        config,
        fullscreen,
        docked,
        dream,
    )
}

const WINDOW_ICON_PIXELS: u32 = 128;

fn apply_window_identity(
    request: host_window::ActivityWindowRequest,
    installed_app: &InstalledApp,
) -> host_window::ActivityWindowRequest {
    if let Err(error) = crate::app_identity::apply_app_user_model_id(&installed_app.package_name) {
        eprintln!("warning: {error}");
    }

    let label = match crate::package_info::read_apk_metadata(&installed_app.source_apk) {
        Ok(metadata) => metadata.label(&installed_app.package_name),
        Err(error) => {
            eprintln!("warning: could not read the app label: {error}");
            return request;
        }
    };
    let request = request.with_title(label);

    let icon = crate::app_icon::render_launcher_icon(&installed_app.source_apk, WINDOW_ICON_PIXELS)
        .and_then(|icon| icon.rgba());
    match icon {
        Ok(rgba) => request.with_window_icon(Some(host_window::WindowIcon {
            rgba,
            width: WINDOW_ICON_PIXELS,
            height: WINDOW_ICON_PIXELS,
        })),
        Err(error) => {
            eprintln!("warning: the window has no app icon: {error}");
            request
        }
    }
}

struct LaunchMetadata {
    version_name: Option<String>,
    version_code: Option<String>,
    launch_activity: String,
    native_plan: NativeRuntimePlan,
    native_dependency_plan: NativeDependencyPlan,
    manifest: Option<crate::manifest::AndroidManifest>,
}

impl LaunchMetadata {
    fn from_report(report: &inspect::InspectionReport) -> Result<Self> {
        let launch_activity = {
            let _span = trace::span("launch", "resolve launch activity");
            report.single_launch_activity()?
        };
        let native_plan = report.native_runtime_plan();
        let native_dependency_plan = report.native_dependency_plan(&native_plan);

        Ok(Self {
            version_name: report.version_name().map(str::to_owned),
            version_code: report.version_code().map(str::to_owned),
            launch_activity,
            native_plan,
            native_dependency_plan,
            manifest: Some(report.manifest().clone()),
        })
    }

    fn from_artifact(artifact: &InstalledPackageArtifact) -> Self {
        let native_plan = artifact.native_runtime_plan();
        let native_dependency_plan = artifact.native_dependency_plan(&native_plan);

        Self {
            version_name: artifact.version_name.clone(),
            version_code: artifact.version_code.clone(),
            launch_activity: artifact.launch_activity.clone(),
            native_plan,
            native_dependency_plan,
            manifest: None,
        }
    }
}

fn run_installed(
    prefix: &FenestraPrefix,
    installed_app: InstalledApp,
    metadata: LaunchMetadata,
    config: FenestraConfig,
    fullscreen: bool,
    docked: Option<host_window::DockedPlace>,
    dream: bool,
) -> Result<()> {
    if installed_app.launch_activity != metadata.launch_activity {
        return Err(FenestraError::new(format!(
            "installed package launch activity metadata does not match app layout\nmetadata: {launch_activity}\nlayout: {}",
            installed_app.launch_activity,
            launch_activity = metadata.launch_activity
        )));
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    let config = {
        if crate::app_box::needed(&installed_app) {
            return crate::app_box::run(
                prefix,
                &installed_app,
                config.display_size(),
                fullscreen,
                docked,
                dream,
            );
        }
        crate::app_box::displayed(config)?
    };

    print_session_header(
        &installed_app.package_name,
        metadata.version_name.as_deref(),
        metadata.version_code.as_deref(),
        &metadata.native_plan,
    );
    print_launch_summary(
        prefix,
        &installed_app,
        &installed_app.launch_activity,
        &metadata.native_plan,
        &metadata.native_dependency_plan,
        &config,
    );
    print_native_execution_status(&metadata.native_plan);

    let frame_interval_nanos = configured_frame_interval_nanos(&config);
    let display_size = config.display_size();
    let shared_storage_dir = prefix.storage_root();
    let cached_apk = {
        let _span = trace::span("launch", "open cached APK and resources");
        let installed_arsc = installed_app.runtime_dir.join("resources.arsc");
        let preloaded_resources = if installed_arsc.exists() {
            let data = std::fs::read(&installed_arsc).map_err(|error| {
                FenestraError::with_source(
                    format!(
                        "failed to read installed resources.arsc `{}`",
                        installed_arsc.display()
                    ),
                    error,
                )
            })?;
            Some(std::sync::Arc::new(
                crate::resource_table::ResourceTable::parse(data)?,
            ))
        } else {
            None
        };
        crate::apk::CachedApk::open_with_resources(&installed_app.source_apk, preloaded_resources)?
    };
    let gui_back_button = config.gui_back_button() && !dream;
    let back_shortcut = config.back_shortcut();
    let preloaded_resources = cached_apk.resources()?;
    let activity_runtime = {
        let _span = trace::span("runtime", "start activity runtime worker");
        ActivityRuntimeWorker::start(dex_run::ActivityRuntimeLaunchSpec {
            apk_path: installed_app.source_apk.clone(),
            apk: Some(std::sync::Arc::clone(&cached_apk)),
            activity_name: installed_app.launch_activity.clone(),
            dream,
            runtime_dir: Some(installed_app.runtime_dir.clone()),
            app_data_dir: Some(installed_app.data_dir.clone()),
            app_device_data_dir: Some(installed_app.device_data_dir.clone()),
            shared_storage_dir: Some(shared_storage_dir),
            manifest: metadata.manifest,
            resources: preloaded_resources,
            config,
            installed_packages: install::list_installed(prefix)?,
        })?
    };
    let mut window_request = host_window::ActivityWindowRequest::new(
        &installed_app.package_name,
        &installed_app.launch_activity,
        display_size,
    )
    .with_frame_interval_nanos(frame_interval_nanos)
    .with_screenshots_dir(Some(crate::external_storage::screenshots_dir(prefix)?))
    .with_gui_back_button(gui_back_button)
    .with_back_shortcut(back_shortcut)
    .with_fullscreen(fullscreen)
    .with_docked(docked)
    .with_dream(dream);
    window_request = apply_window_identity(window_request, &installed_app);
    {
        let _span = trace::span("ui", "settle runtime view frames");
        settle_runtime_view_frames(
            &activity_runtime,
            window_request.width,
            window_request.height,
        )?;
        activity_runtime.dispatch_view_tree_draw_listeners()?;
    }
    let activity_start = {
        let _span = trace::span("runtime", "read activity start snapshot");
        activity_runtime.activity_start()?
    };
    trace_runtime_canvas_frames(&activity_start.view_snapshot);
    let layout_summary = {
        let _span = trace::span("render", "summarize activity layouts");
        layout_render::summarize_activity_layouts(
            &cached_apk,
            &activity_start.view_snapshot,
            window_request.width,
            window_request.height,
        )?
    };
    {
        let _span = trace::span("ui", "register layout state into runtime");
        register_layout_state(&activity_runtime, &layout_summary)?;
    }
    // cite: frameworks-base ViewRootImpl.java#performTraversals, performLayout, performDraw
    if activity_runtime.place_views(layout_summary.placed_views)? {
        settle_runtime_view_frames(
            &activity_runtime,
            window_request.width,
            window_request.height,
        )?;
    }
    let surface_snapshot = {
        let _span = trace::span("runtime", "read registered activity snapshot");
        activity_runtime.surface_snapshot()?
    };
    let (activity_start, layout_summary, initial_surface) = project_activity_surface(
        &activity_runtime,
        &cached_apk,
        &installed_app.package_name,
        window_request.width,
        window_request.height,
        surface_snapshot,
    )?;
    print_managed_activity_start(&activity_start);
    print_layout_render_summary(&layout_summary);

    window_request = window_request
        .with_detail_lines(activity_window_detail_lines(
            &activity_start.view_snapshot,
            &layout_summary,
        ))
        .with_window_background(initial_surface.window_background)
        .with_text_elements(initial_surface.text_elements)
        .with_runtime_canvas_frames(initial_surface.runtime_canvas_frames)
        .with_window_layers(initial_surface.window_layers)
        .with_action_bar(initial_surface.action_bar)
        .with_resource_id_names(initial_surface.resource_id_names);
    let host_context = std::rc::Rc::new(ActivityHostContext {
        activity_runtime,
        apk: cached_apk,
        package_name: installed_app.package_name.clone(),
        width: window_request.width,
        height: window_request.height,
        view_changed_before_input: std::cell::Cell::new(false),
        views_were_placed: std::cell::Cell::new(false),
    });
    let click_handler = host_window::ActivityClickHandler::new(host_context.clone());
    trace::event(
        "window",
        format!(
            "opening host Activity window {}x{}",
            window_request.width, window_request.height
        ),
    );
    trace::report_stats();
    let shown = host_window::open_activity_window(&window_request, Some(click_handler));
    // cite: frameworks-base ActivityThread.java#handleStopActivity
    let stopped = host_context.activity_runtime.close_window();
    shown.and(stopped)
}

fn configured_frame_interval_nanos(config: &FenestraConfig) -> Option<i64> {
    match config.frame_rate() {
        crate::config::FenestraFrameRate::Host => None,
        crate::config::FenestraFrameRate::Fixed { frames_per_second } => Some(
            crate::frame_clock::frame_interval_nanos_for_fps(frames_per_second),
        ),
    }
}

fn print_launch_summary(
    prefix: &FenestraPrefix,
    installed_app: &InstalledApp,
    launch_activity: &str,
    native_plan: &NativeRuntimePlan,
    native_dependency_plan: &NativeDependencyPlan,
    config: &FenestraConfig,
) {
    if !trace::enabled("launch") {
        return;
    }
    println!("Installed APK");
    println!("  prefix: {}", prefix.root().display());
    println!("  config: {}", prefix.config_path().display());
    println!("  package: {}", installed_app.package_name);
    println!("  app dir: {}", installed_app.app_dir.display());
    println!("  source: {}", installed_app.source_apk.display());
    println!(
        "  package artifact: {}",
        installed_app.package_artifact.display()
    );
    println!("  data: {}", installed_app.data_dir.display());
    println!("  device data: {}", installed_app.device_data_dir.display());
    println!("  cache: {}", installed_app.cache_dir.display());
    println!("  files: {}", installed_app.files_dir.display());
    println!("  native: {}", installed_app.native_dir.display());
    println!(
        "  native libraries: {}",
        installed_app.native_libraries.len()
    );
    println!();
    println!("Launch target");
    println!("  activity: {launch_activity}");
    println!();
    println!("ABI support");
    println!("  host: {}", native_plan.host);
    println!(
        "  APK native ABIs: {}",
        native_plan.inventory.known_display()
    );
    println!(
        "  unknown ABI dirs: {}",
        native_plan.inventory.unknown_display()
    );
    println!(
        "  selected guest ABI: {}",
        native_plan.selected_guest_abi_display()
    );
    println!("  native backend branch: {}", native_plan.branch);
    println!();
    println!("Native dependency plan");
    println!(
        "  app libraries: {}",
        native_dependency_plan.app_libraries_display()
    );
    println!(
        "  Android system libraries: {}",
        native_dependency_plan.android_system_libraries_display()
    );
    println!(
        "  unresolved libraries: {}",
        native_dependency_plan.missing_libraries_display()
    );
    println!();
    println!("Runtime config");
    println!("  uiMode: 0x{:02x}", config.android_configuration_ui_mode());
    println!(
        "  display: {}x{}",
        config.display_size().width(),
        config.display_size().height()
    );
    println!();
}

fn print_native_execution_status(native_plan: &NativeRuntimePlan) {
    if !trace::enabled("launch") {
        return;
    }
    println!("Native execution");
    println!("  status: {}", native_execution_status(native_plan));
    println!();
}

fn native_execution_status(native_plan: &NativeRuntimePlan) -> String {
    match native_plan.execution_strategy() {
        NativeExecutionStrategy::NotRequired => "not required for this APK".to_owned(),
        strategy => strategy.status(),
    }
}

fn print_managed_activity_start(activity_start: &dex_run::DexActivityStart) {
    if !trace::enabled("runtime") {
        return;
    }
    println!("Managed Activity bootstrap");
    println!("  class: {}", activity_start.class_descriptor);
    println!("  method: {}", activity_start.method_signature);
    println!("  result: {}", activity_start.result);
    println!(
        "  content layouts: {}",
        display_i32_list(&activity_start.view_snapshot.content_layouts)
    );
    println!(
        "  inflated layouts: {}",
        display_i32_list(&activity_start.view_snapshot.inflated_layouts)
    );
    println!(
        "  runtime view roots: {}",
        display_runtime_view_roots(&activity_start.view_snapshot.runtime_view_roots)
    );
    println!(
        "  runtime canvas frames: {}",
        display_runtime_canvas_frames(&activity_start.view_snapshot.runtime_canvas_frames)
    );
    println!(
        "  view lookups: {}",
        display_i32_list(&activity_start.view_snapshot.view_lookup_ids)
    );
    println!(
        "  view texts: {}",
        display_view_texts(&activity_start.view_snapshot.view_texts)
    );
    println!(
        "  view images: {}",
        display_view_images(&activity_start.view_snapshot.view_images)
    );
    println!(
        "  view visibilities: {}",
        display_view_visibilities(&activity_start.view_snapshot.view_visibilities)
    );
    println!(
        "  view text cursors: {}",
        display_view_text_cursors(&activity_start.view_snapshot.view_text_cursors)
    );
    println!(
        "  click listeners: {}",
        display_click_listeners(&activity_start.view_snapshot.click_listeners)
    );
    println!(
        "  XML onClick handlers: {}",
        display_declared_on_click_handlers(
            &activity_start.view_snapshot.declared_on_click_handlers
        )
    );
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Activity, AndroidManifest};

    #[test]
    fn rejects_manifest_without_launchable_activity() {
        let report = report_with_activities(Vec::new());
        let error = report
            .single_launch_activity()
            .expect_err("missing launch activity should fail");

        assert!(
            error.to_string().contains("launchable activity"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_manifest_with_multiple_launchable_activities() {
        let report = report_with_activities(vec![activity("one.Main"), activity("two.Main")]);
        let error = report
            .single_launch_activity()
            .expect_err("multiple launch activities should fail");

        assert!(
            error.to_string().contains("multiple launchable activities"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn launch_selection_swaps_alias_for_target_activity() {
        // cite: frameworks-base ActivityThread.java#performLaunchActivity
        let mut target = activity("com.example.Main");
        target.has_main_action = false;
        target.has_launcher_category = false;
        let mut alias = activity("com.example.AliasDefault");
        alias.is_alias = true;
        alias.target_activity = Some("com.example.Main".to_owned());
        let mut disabled_alias = activity("com.example.AliasRed");
        disabled_alias.is_alias = true;
        disabled_alias.target_activity = Some("com.example.Main".to_owned());
        disabled_alias.enabled = Some(false);

        let report = report_with_activities(vec![target, alias, disabled_alias]);

        assert_eq!(report.single_launch_activity().unwrap(), "com.example.Main");
    }

    #[test]
    fn rejects_alias_without_target_activity() {
        // cite: frameworks-base PackageParser.java#parseActivityAlias
        let mut alias = activity("com.example.Alias");
        alias.is_alias = true;

        let report = report_with_activities(vec![alias]);
        let error = report
            .single_launch_activity()
            .expect_err("alias without targetActivity should fail");

        assert!(
            error.to_string().contains("targetActivity"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn appends_runtime_view_root_when_no_text_elements_exist() {
        let snapshot = dex_run::DexViewSnapshot {
            content_layouts: Vec::new(),
            inflated_layouts: Vec::new(),
            theme_styles: Vec::new(),
            resource_sdk_version: 35,
            resource_ui_mode: 0,
            resource_display_width: 420,
            resource_display_height: 760,
            runtime_view_roots: vec![dex_run::DexRuntimeViewRoot {
                view_key: "object:12".to_owned(),
                class_descriptor: "Landroidx/compose/ui/platform/ComposeView;".to_owned(),
            }],
            runtime_canvas_frames: Vec::new(),
            view_lookup_ids: Vec::new(),
            view_texts: Vec::new(),
            view_text_cursors: Vec::new(),
            view_images: Vec::new(),
            view_visibilities: Vec::new(),
            transparent_view_ids: Vec::new(),
            view_ids_to_place: Vec::new(),
            app_placed_children: Vec::new(),
            surface_view_ids: Vec::new(),
            window_wraps_content: false,
            view_enabled_states: Vec::new(),
            view_checked_states: Vec::new(),
            click_listeners: Vec::new(),
            declared_on_click_handlers: Vec::new(),
            adapter_rows: Vec::new(),
            dynamic_children: Vec::new(),
            container_layouts: Vec::new(),
            activity_overlays: Vec::new(),
            dialog_overlays: Vec::new(),
            windows: Vec::new(),
            action_bar_title: None,
            action_bar_nav_icon: None,
            action_bar_overflow_open: false,
            action_bar_present: false,
            action_bar_home_as_up: false,
            options_menu: Vec::new(),
        };
        let mut elements = Vec::new();

        append_runtime_view_root_elements(&mut elements, &snapshot, 420, 760);

        assert_eq!(elements.len(), 1);
        assert_eq!(
            elements[0].kind,
            host_window::ActivityTextKind::RuntimeViewRoot
        );
        assert_eq!(elements[0].width, 420);
        assert_eq!(elements[0].height, 760);
    }

    #[test]
    fn reports_native_backend_as_unsupported_until_native_code_is_reached() {
        let host = crate::abi::HostPlatform {
            os: crate::abi::HostOs::Macos,
            arch: crate::abi::HostArch::Arm64,
        };
        let abi_names = vec!["arm64-v8a".to_owned()];
        let plan = NativeRuntimePlan::new(host, &abi_names);

        assert_eq!(
            native_execution_status(&plan),
            "unsupported until native code is reached; missing primitive: Android ELF loader with Bionic runtime on macOS"
        );
    }

    #[test]
    fn reports_native_backend_as_not_required_for_dex_only_apps() {
        let host = crate::abi::HostPlatform {
            os: crate::abi::HostOs::Linux,
            arch: crate::abi::HostArch::X86_64,
        };
        let plan = NativeRuntimePlan::new(host, &[]);

        assert_eq!(native_execution_status(&plan), "not required for this APK");
    }

    #[test]
    fn maps_layout_text_elements_to_host_window_controls() {
        let summary = layout_render::LayoutRenderSummary {
            lines: Vec::new(),
            view_visibilities: Vec::new(),
            scrollable_view_ids: std::collections::BTreeSet::new(),
            placed_views: Vec::new(),
            text_elements: vec![
                layout_render::LayoutTextElement {
                    text: "Welcome".to_owned(),
                    kind: layout_render::LayoutTextKind::Label,
                    view_id: None,
                    on_click: None,
                    drawable_resource_id: None,
                    drawable_padding: 0,
                    drawable_tint: None,
                    drawable_center_inside: false,
                    drawable: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: layout_render::LayoutTextAlignment::Start,
                    accessory: None,
                    editable: true,
                    enabled: true,
                    depth: 2,
                    frame: Some(layout_render::LayoutFrame {
                        x: 24,
                        y: 100,
                        width: 200,
                        height: 30,
                    }),
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
                layout_render::LayoutTextElement {
                    text: "Accept".to_owned(),
                    kind: layout_render::LayoutTextKind::Button,
                    view_id: Some(2131296342),
                    on_click: Some("acceptClick".to_owned()),
                    drawable_resource_id: None,
                    drawable_padding: 0,
                    drawable_tint: None,
                    drawable_center_inside: false,
                    drawable: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: layout_render::LayoutTextAlignment::Start,
                    accessory: None,
                    editable: false,
                    enabled: true,
                    depth: 1,
                    frame: None,
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
            ],
        };

        let elements = activity_text_elements(&summary, 420, 760);

        assert_eq!(
            elements,
            vec![
                host_window::ActivityTextElement {
                    text: "Welcome".to_owned(),
                    kind: host_window::ActivityTextKind::Label,
                    view_id: None,
                    preference_key: None,
                    accessory: None,
                    image: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: host_window::ActivityTextAlignment::Start,
                    editable: true,
                    enabled: true,
                    cursor: None,
                    x: 24,
                    y: 100,
                    width: 200,
                    height: 30,
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
                host_window::ActivityTextElement {
                    text: "Accept".to_owned(),
                    kind: host_window::ActivityTextKind::Button,
                    view_id: Some(2131296342),
                    preference_key: None,
                    accessory: None,
                    image: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: host_window::ActivityTextAlignment::Start,
                    editable: false,
                    enabled: true,
                    cursor: None,
                    x: 32,
                    y: 86,
                    width: 364,
                    height: 26,
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
            ]
        );
    }

    #[test]
    fn a_view_without_height_is_not_drawn_aosp_draw_child() {
        let summary = layout_render::LayoutRenderSummary {
            lines: Vec::new(),
            view_visibilities: Vec::new(),
            scrollable_view_ids: std::collections::BTreeSet::new(),
            placed_views: Vec::new(),
            text_elements: vec![layout_render::LayoutTextElement {
                text: "7×8".to_owned(),
                kind: layout_render::LayoutTextKind::Label,
                view_id: Some(2131296539),
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: layout_render::LayoutTextAlignment::Start,
                accessory: None,
                editable: true,
                enabled: true,
                depth: 2,
                frame: Some(layout_render::LayoutFrame {
                    x: 8,
                    y: 0,
                    width: 8,
                    height: 0,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
        };

        let elements = activity_text_elements(&summary, 420, 760);

        assert_eq!(elements, Vec::new());
    }

    // cite: frameworks-base ViewGroup.java#dispatchDraw
    #[test]
    fn framed_element_after_many_unframed_elements_is_still_drawn_aosp_dispatch_draw() {
        let element = |text: &str, frame: Option<layout_render::LayoutFrame>| {
            layout_render::LayoutTextElement {
                text: text.to_owned(),
                kind: layout_render::LayoutTextKind::Button,
                view_id: None,
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: layout_render::LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }
        };
        let mut text_elements: Vec<_> = (0..40).map(|_| element("row", None)).collect();
        text_elements.push(element(
            "Menu",
            Some(layout_render::LayoutFrame {
                x: 2,
                y: 78,
                width: 416,
                height: 28,
            }),
        ));
        let summary = layout_render::LayoutRenderSummary {
            lines: Vec::new(),
            view_visibilities: Vec::new(),
            scrollable_view_ids: std::collections::BTreeSet::new(),
            placed_views: Vec::new(),
            text_elements,
        };

        let elements = activity_text_elements(&summary, 420, 760);

        assert!(elements.iter().any(|element| element.text == "Menu"));
    }

    #[test]
    fn expands_overflowing_scrollable_text_to_full_height_with_clip() {
        let long_text = "Wrap me. ".repeat(400);
        let mut elements = vec![host_window::ActivityTextElement {
            text: long_text,
            kind: host_window::ActivityTextKind::Label,
            view_id: Some(0x7f05_0021),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: host_window::ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 8,
            y: 0,
            width: 404,
            height: 28,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        }];
        let mut scrollable_view_ids = std::collections::BTreeSet::new();
        scrollable_view_ids.insert(0x7f05_0021);

        expand_scrollable_text_elements(&mut elements, &scrollable_view_ids, 760);

        assert!(elements[0].height > 760);
        let clip = elements[0].clip.expect("scrollable text should be clipped");
        assert_eq!(clip.y, 0);
        assert_eq!(clip.height, 760);
    }

    #[test]
    fn does_not_expand_text_views_outside_a_scroll_container() {
        let mut elements = vec![host_window::ActivityTextElement {
            text: "Wrap me. ".repeat(400),
            kind: host_window::ActivityTextKind::Label,
            view_id: Some(0x7f05_0021),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: host_window::ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 8,
            y: 0,
            width: 404,
            height: 28,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        }];

        expand_scrollable_text_elements(&mut elements, &std::collections::BTreeSet::new(), 760);

        assert_eq!(elements[0].height, 28);
        assert!(elements[0].clip.is_none());
    }

    #[test]
    fn appends_preference_rows_below_layout_elements() {
        let mut elements = Vec::new();
        let preferences = vec![
            dex_run::DexPreferenceSnapshot {
                runtime_key: "object:1".to_owned(),
                key: None,
                title: "General".to_owned(),
                summary: None,
                icon_resource_id: None,
                class_descriptor: "Landroidx/preference/PreferenceCategory;".to_owned(),
                kind: dex_run::DexPreferenceKind::Category,
                depth: 0,
            },
            dex_run::DexPreferenceSnapshot {
                runtime_key: "object:2".to_owned(),
                key: Some("com.example.LANGUAGE".to_owned()),
                title: "Language".to_owned(),
                summary: Some("English".to_owned()),
                icon_resource_id: None,
                class_descriptor: "Landroidx/preference/Preference;".to_owned(),
                kind: dex_run::DexPreferenceKind::Plain,
                depth: 1,
            },
        ];

        append_preference_text_elements(
            &mut elements,
            &preferences,
            None,
            &test_layout_theme(),
            420,
            760,
        )
        .expect("preference rows without icons should append");

        assert_eq!(
            elements,
            vec![
                host_window::ActivityTextElement {
                    text: "General".to_owned(),
                    kind: host_window::ActivityTextKind::ListItem,
                    view_id: None,
                    preference_key: None,
                    accessory: None,
                    image: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: host_window::ActivityTextAlignment::Start,
                    editable: false,
                    enabled: true,
                    cursor: None,
                    x: 0,
                    y: 8,
                    width: 420,
                    height: 42,
                    parent_clip: None,
                    clip: Some(host_window::ActivityRect {
                        x: 0,
                        y: 8,
                        width: 420,
                        height: 724,
                    }),
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
                host_window::ActivityTextElement {
                    text: "Language\nEnglish".to_owned(),
                    kind: host_window::ActivityTextKind::ListItem,
                    view_id: None,
                    preference_key: Some("object:2".to_owned()),
                    accessory: None,
                    image: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: host_window::ActivityTextAlignment::Start,
                    editable: false,
                    enabled: true,
                    cursor: None,
                    x: 0,
                    y: 50,
                    width: 420,
                    height: 58,
                    parent_clip: None,
                    clip: Some(host_window::ActivityRect {
                        x: 0,
                        y: 8,
                        width: 420,
                        height: 724,
                    }),
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
            ]
        );
    }

    #[test]
    fn appends_preference_rows_with_projected_theme_colors() {
        let mut elements = vec![
            host_window::ActivityTextElement {
                text: String::new(),
                kind: host_window::ActivityTextKind::Label,
                view_id: Some(0x7f09_0107),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: Some(0xff15_1b2c),
                alignment: host_window::ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 0,
                y: 0,
                width: 420,
                height: 620,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
            host_window::ActivityTextElement {
                text: "Settings".to_owned(),
                kind: host_window::ActivityTextKind::Label,
                view_id: Some(0x7f09_0200),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: Some(0xffef_efef),
                background_color: None,
                alignment: host_window::ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 52,
                y: 704,
                width: 320,
                height: 56,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
        ];
        let preferences = vec![dex_run::DexPreferenceSnapshot {
            runtime_key: "object:1".to_owned(),
            key: Some("theme".to_owned()),
            title: "Theme".to_owned(),
            summary: None,
            icon_resource_id: None,
            class_descriptor: "Landroidx/preference/Preference;".to_owned(),
            kind: dex_run::DexPreferenceKind::Plain,
            depth: 0,
        }];

        append_preference_text_elements(
            &mut elements,
            &preferences,
            None,
            &test_layout_theme(),
            420,
            760,
        )
        .expect("preference rows without icons should append");

        let row = elements.last().expect("preference row should append");
        assert_eq!(row.text, "Theme");
        assert_eq!(row.text_color, Some(0xffef_efef));
        assert_eq!(row.background_color, Some(0xff15_1b2c));
    }

    #[test]
    fn preference_rows_ignore_blank_background_placeholders_when_choosing_start_top() {
        let mut elements = vec![
            host_window::ActivityTextElement {
                text: "Settings".to_owned(),
                kind: host_window::ActivityTextKind::Label,
                view_id: Some(0x7f09_0200),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: Some(0xffef_efef),
                background_color: None,
                alignment: host_window::ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 52,
                y: 0,
                width: 320,
                height: 56,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
            host_window::ActivityTextElement {
                text: String::new(),
                kind: host_window::ActivityTextKind::Label,
                view_id: Some(0x7f09_053b),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: Some(0xff12_1212),
                alignment: host_window::ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 48,
                y: 154,
                width: 348,
                height: 26,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
        ];
        let preferences = vec![dex_run::DexPreferenceSnapshot {
            runtime_key: "object:1".to_owned(),
            key: None,
            title: "General".to_owned(),
            summary: None,
            icon_resource_id: None,
            class_descriptor: "Landroidx/preference/PreferenceCategory;".to_owned(),
            kind: dex_run::DexPreferenceKind::Category,
            depth: 0,
        }];

        append_preference_text_elements(
            &mut elements,
            &preferences,
            None,
            &test_layout_theme(),
            420,
            760,
        )
        .expect("preference rows without icons should append");

        let row = elements.last().expect("preference row should append");
        assert_eq!(row.text, "General");
        assert_eq!(row.y, 64);
        assert_eq!(
            row.clip,
            Some(host_window::ActivityRect {
                x: 0,
                y: 64,
                width: 420,
                height: 668,
            })
        );
    }

    #[test]
    fn appends_preference_rows_below_viewport_for_scrolling() {
        let mut elements = Vec::new();
        let preferences = (0..20)
            .map(|index| dex_run::DexPreferenceSnapshot {
                runtime_key: format!("object:{index}"),
                key: Some(format!("key.{index}")),
                title: format!("Setting {index}"),
                summary: Some(format!("Summary {index}")),
                icon_resource_id: None,
                class_descriptor: "Landroidx/preference/Preference;".to_owned(),
                kind: dex_run::DexPreferenceKind::Plain,
                depth: 1,
            })
            .collect::<Vec<_>>();

        append_preference_text_elements(
            &mut elements,
            &preferences,
            None,
            &test_layout_theme(),
            420,
            760,
        )
        .expect("preference rows without icons should append");

        assert_eq!(elements.len(), 20);
        let last_row = elements.last().expect("last row should exist");
        assert!(
            last_row.y + last_row.height as i32 > 760,
            "last row should be below the unscrolled viewport"
        );
        assert!(elements.iter().all(|element| element.clip
            == Some(host_window::ActivityRect {
                x: 0,
                y: 8,
                width: 420,
                height: 724,
            })));
    }

    fn report_with_activities(activities: Vec<Activity>) -> inspect::InspectionReport {
        inspect::InspectionReport::for_test(AndroidManifest {
            package_name: Some("com.example".to_owned()),
            activities,
            ..AndroidManifest::default()
        })
    }

    fn activity(name: &str) -> Activity {
        Activity {
            name: name.to_owned(),
            exported: Some(true),
            enabled: None,
            is_alias: false,
            target_activity: None,
            has_main_action: true,
            has_launcher_category: true,
            label: None,
            icon: None,
            theme: None,
            screen_orientation: None,
            parent_activity_name: None,
        }
    }

    fn test_layout_theme() -> layout_render::LayoutTheme {
        layout_render::LayoutTheme {
            styles: Vec::new(),
            config: crate::resource_table::ResourceResolutionConfig::default(),
        }
    }
}
