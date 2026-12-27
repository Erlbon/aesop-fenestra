use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::automation::profile::{
    capture_automation_usage, csv_field, drain_opcode_step_histogram, format_opcode_step_entries,
    optional_u64_csv_field, reset_opcode_step_histogram,
};
use crate::automation::{
    AssertKind, AutomationAction, AutomationScript, DumpKind, KeyName, TapTarget,
};
use crate::error::{FenestraError, Result};
use crate::input::InputKey;
use crate::ui::{
    build_activity_surface_dump_tree, ActivityRuntimeCanvasOp, ActivitySurfaceState, UiDumpNode,
};

const NANOS_PER_SECOND_F64: f64 = 1_000_000_000.0;
const MAX_EVENT_WAKE_SECONDS: f64 = 0.05;

pub(crate) trait AutomationHost {
    fn is_alive(&self) -> bool;
    fn pump_events(&self, wake_seconds: f64) -> Result<()>;
    fn pump_once(&self, wake_seconds: f64) -> Result<()>;
    fn pump_until(&self, wake_seconds: f64, deadline: Instant) -> Result<()>;
    fn apply_frame_interval(&self, interval_nanos: i64) -> Result<()>;
    fn initialize_frame_pacer(&self, interval_nanos: i64);
    fn drive_frame_paced(&self) -> Result<bool>;
    fn drive_frame_for_wait(&self) -> Result<()>;
    fn is_idle(&self) -> bool;
    fn active_surface(&self) -> Option<ActivitySurfaceState>;
    fn scrolled_active_surface(&self) -> Option<(u32, u32, ActivitySurfaceState)>;
    fn click_surface_size(&self) -> Option<(u32, u32)>;
    fn tap_point(&self, x: u32, y: u32, hold_ms: u64) -> Result<()>;
    fn swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<()>;
    fn scroll(&self, delta_y: i32, point: (f64, f64), width: u32, height: u32) -> Result<bool>;
    fn key_input(&self, characters: &str, key: InputKey) -> Result<()>;
    fn dispatch_host_input(
        &self,
        _event: crate::input::HostInputEvent,
    ) -> Result<crate::input::InputDispatchOutcome> {
        Ok(crate::input::InputDispatchOutcome::default())
    }
    fn screenshot(&self, path: &Path) -> Result<()>;
    fn dump_ui(&self, path: Option<&Path>) -> Result<()>;
    fn dump_bounds(&self);
}

pub(crate) fn automation_script_from_env() -> Result<
    Option<(
        AutomationScript,
        Option<PathBuf>,
        Option<PathBuf>,
        Option<PathBuf>,
        Option<PathBuf>,
        Option<PathBuf>,
    )>,
> {
    let path = match env::var("AESOP_FENESTRA_AUTOMATION_SCRIPT") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => return Ok(None),
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_AUTOMATION_SCRIPT",
                error,
            ));
        }
    };

    let contents = fs::read_to_string(&path).map_err(|error| {
        FenestraError::with_source(format!("failed to read automation script `{path}`"), error)
    })?;
    let script = AutomationScript::parse(&contents)?;

    let log_path = optional_env_path("AESOP_FENESTRA_AUTOMATION_LOG")?;
    let opcode_log_path = optional_env_path("AESOP_FENESTRA_AUTOMATION_OPCODE_LOG")?;
    let usage_log_path = optional_env_path("AESOP_FENESTRA_AUTOMATION_USAGE_LOG")?;
    let render_log_path = optional_env_path("AESOP_FENESTRA_AUTOMATION_RENDER_LOG")?;
    let method_log_path = optional_env_path("AESOP_FENESTRA_AUTOMATION_METHOD_LOG")?;

    Ok(Some((
        script,
        log_path,
        opcode_log_path,
        usage_log_path,
        render_log_path,
        method_log_path,
    )))
}

fn optional_env_path(key: &str) -> Result<Option<PathBuf>> {
    match env::var(key) {
        Ok(value) => Ok(Some(PathBuf::from(value))),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(FenestraError::with_source(
            format!("failed to read {key}"),
            error,
        )),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_automation_script(
    host: &dyn AutomationHost,
    script: AutomationScript,
    autoclose_after: Option<Duration>,
    interval_nanos: i64,
    log_path: Option<PathBuf>,
    opcode_log_path: Option<PathBuf>,
    usage_log_path: Option<PathBuf>,
    render_log_path: Option<PathBuf>,
    method_log_path: Option<PathBuf>,
) -> Result<()> {
    let started_at = Instant::now();
    host.apply_frame_interval(interval_nanos)?;
    host.initialize_frame_pacer(interval_nanos);
    crate::render_metrics::set_enabled(render_log_path.is_some());
    crate::method_metrics::set_enabled(method_log_path.is_some());
    let wake_seconds = (interval_nanos as f64 / NANOS_PER_SECOND_F64).min(MAX_EVENT_WAKE_SECONDS);

    let _ = host.drive_frame_paced()?;

    let mut log_lines = vec!["step,t_inject_ms,action,latency_ms,result".to_owned()];
    let mut opcode_log_lines =
        vec!["step,t_inject_ms,action,latency_ms,result,opcode_total,top_opcodes".to_owned()];
    let mut usage_log_lines = vec![
        "step,t_inject_ms,action,latency_ms,result,user_us,system_us,instructions,cycles"
            .to_owned(),
    ];
    let mut render_log_lines = vec![
        "step,t_inject_ms,action,latency_ms,result,frame_count,work_frame_count,dropped_frame_count,jank_frame_count,frame_total_us,frame_max_us,traversal_count,traversal_us,measure_layout_count,measure_layout_us,draw_count,draw_us,retained_replay_count,retained_replay_us,surface_read_count,surface_read_us,surface_present_count,surface_present_us,host_redraw_requests"
            .to_owned(),
    ];
    let mut method_log_lines = vec![
        "step,t_inject_ms,action,latency_ms,result,call_count,call_us,field_op_count,field_op_us,array_op_count,array_op_us,branch_count,branch_us,object_alloc_count,object_alloc_us,builtin_call_count,builtin_call_us,render_callback_count,render_callback_us"
            .to_owned(),
    ];
    let mut step_finished_at = started_at;
    let mut failure: Option<FenestraError> = None;

    for (index, step) in script.steps.iter().enumerate() {
        let due = step_finished_at + Duration::from_millis(step.delay_ms);
        host.pump_until(wake_seconds, due)?;
        if !host.is_alive() {
            break;
        }

        let t_inject_ms = started_at.elapsed().as_millis() as u64;
        let action_text = describe_automation_action(&step.action);
        if opcode_log_path.is_some() {
            reset_opcode_step_histogram();
        }
        if render_log_path.is_some() {
            crate::render_metrics::reset();
        }
        if method_log_path.is_some() {
            crate::method_metrics::reset();
        }
        let usage_before = if usage_log_path.is_some() {
            capture_automation_usage()
        } else {
            None
        };
        let outcome = execute_automation_step(host, wake_seconds, &step.action);
        let usage_after = if usage_log_path.is_some() {
            capture_automation_usage()
        } else {
            None
        };
        let opcode_snapshot = opcode_log_path
            .as_ref()
            .and_then(|_| drain_opcode_step_histogram(256));
        let render_snapshot = render_log_path
            .as_ref()
            .map(|_| crate::render_metrics::drain());
        let method_snapshot = method_log_path
            .as_ref()
            .map(|_| crate::method_metrics::drain());
        let usage_delta = match (usage_before, usage_after) {
            (Some(before), Some(after)) => Some(after.delta_since(before)),
            _ => None,
        };

        let (latency_ms, result_text) = match &outcome {
            Ok(latency_ms) => (*latency_ms, "ok".to_owned()),
            Err(error) => (0, format!("error: {error}")),
        };
        if outcome.is_err() || crate::trace::enabled("automation") {
            println!(
                "[automation] step {} t={t_inject_ms}ms {action_text} latency={latency_ms}ms -> {result_text}",
                index + 1
            );
        }
        log_lines.push(format!(
            "{},{t_inject_ms},{action_text},{latency_ms},{result_text}",
            index + 1
        ));
        if opcode_log_path.is_some() {
            let (opcode_total, top_opcodes) = match opcode_snapshot {
                Some(snapshot) => (
                    snapshot.total,
                    format_opcode_step_entries(&snapshot.entries),
                ),
                None => (0, String::new()),
            };
            opcode_log_lines.push(format!(
                "{},{t_inject_ms},{action_text},{latency_ms},{result_text},{opcode_total},{}",
                index + 1,
                csv_field(&top_opcodes)
            ));
        }
        if usage_log_path.is_some() {
            let (user_us, system_us, instructions, cycles) = match usage_delta {
                Some(delta) => (
                    Some(delta.user_us),
                    Some(delta.system_us),
                    delta.instructions,
                    delta.cycles,
                ),
                None => (None, None, None, None),
            };
            usage_log_lines.push(format!(
                "{},{t_inject_ms},{action_text},{latency_ms},{result_text},{},{},{},{}",
                index + 1,
                optional_u64_csv_field(user_us),
                optional_u64_csv_field(system_us),
                optional_u64_csv_field(instructions),
                optional_u64_csv_field(cycles),
            ));
        }
        if let Some(metrics) = render_snapshot {
            render_log_lines.push(format!(
                "{},{t_inject_ms},{action_text},{latency_ms},{result_text},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                index + 1,
                metrics.frame_count,
                metrics.work_frame_count,
                metrics.dropped_frame_count,
                metrics.jank_frame_count,
                metrics.frame_total_us,
                metrics.frame_max_us,
                metrics.traversal_count,
                metrics.traversal_us,
                metrics.measure_layout_count,
                metrics.measure_layout_us,
                metrics.draw_count,
                metrics.draw_us,
                metrics.retained_replay_count,
                metrics.retained_replay_us,
                metrics.surface_read_count,
                metrics.surface_read_us,
                metrics.surface_present_count,
                metrics.surface_present_us,
                metrics.host_redraw_requests,
            ));
        }
        if let Some(metrics) = method_snapshot {
            method_log_lines.push(format!(
                "{},{t_inject_ms},{action_text},{latency_ms},{result_text},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                index + 1,
                metrics.call_count,
                metrics.call_us,
                metrics.field_op_count,
                metrics.field_op_us,
                metrics.array_op_count,
                metrics.array_op_us,
                metrics.branch_count,
                metrics.branch_us,
                metrics.object_alloc_count,
                metrics.object_alloc_us,
                metrics.builtin_call_count,
                metrics.builtin_call_us,
                metrics.render_callback_count,
                metrics.render_callback_us,
            ));
        }

        step_finished_at = Instant::now();

        if let Err(error) = outcome {
            failure = Some(FenestraError::new(format!(
                "automation step {} ({action_text}) failed: {error}",
                index + 1
            )));
            break;
        }
    }

    write_optional_log(&log_path, "automation log", &log_lines)?;
    write_optional_log(&opcode_log_path, "automation opcode log", &opcode_log_lines)?;
    write_optional_log(&usage_log_path, "automation usage log", &usage_log_lines)?;
    write_optional_log(&render_log_path, "automation render log", &render_log_lines)?;
    write_optional_log(&method_log_path, "automation method log", &method_log_lines)?;

    crate::render_metrics::set_enabled(false);
    crate::method_metrics::set_enabled(false);

    if let Some(error) = failure {
        return Err(error);
    }

    while host.is_alive() && !autoclose_after.is_some_and(|limit| started_at.elapsed() >= limit) {
        host.pump_once(wake_seconds)?;
    }
    Ok(())
}

fn write_optional_log(path: &Option<PathBuf>, label: &str, lines: &[String]) -> Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let body = format!("{}\n", lines.join("\n"));
    fs::write(path, body).map_err(|error| {
        FenestraError::with_source(
            format!("failed to write {label} `{}`", path.display()),
            error,
        )
    })
}

fn execute_automation_step(
    host: &dyn AutomationHost,
    wake_seconds: f64,
    action: &AutomationAction,
) -> Result<u64> {
    match action {
        AutomationAction::Tap { target, hold_ms } => {
            let injected_at = Instant::now();
            let (x, y) = resolve_automation_tap_target(host, target)?;
            host.tap_point(x, y, *hold_ms)?;
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::Scroll { delta_y, point } => {
            let injected_at = Instant::now();
            let Some((width, height)) = host.click_surface_size() else {
                return Err(FenestraError::new(
                    "scroll has no active render surface size",
                ));
            };
            let point = point.unwrap_or((width / 2, height / 2));
            let changed = host.scroll(*delta_y, (point.0 as f64, point.1 as f64), width, height)?;
            if crate::trace::enabled("click") {
                println!("Host automation scroll");
                println!("  delta y: {delta_y}");
                println!("  point: {}:{}", point.0, point.1);
                println!("  changed: {changed}");
            }
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::WaitIdle { timeout_ms } => {
            let injected_at = Instant::now();
            let deadline = injected_at + Duration::from_millis(*timeout_ms);
            loop {
                host.drive_frame_for_wait()?;
                if host.is_idle() {
                    break;
                }
                if Instant::now() >= deadline {
                    return Err(FenestraError::new(
                        "waitidle timed out before the runtime settled",
                    ));
                }
                host.pump_events(wake_seconds)?;
            }
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::WaitText { text, timeout_ms } => {
            let injected_at = Instant::now();
            let deadline = injected_at + Duration::from_millis(*timeout_ms);
            loop {
                host.drive_frame_for_wait()?;
                if surface_contains_text(host.active_surface().as_ref(), text) {
                    break;
                }
                if Instant::now() >= deadline {
                    return Err(FenestraError::new(format!(
                        "waittext `{text}` timed out before it appeared"
                    )));
                }
                host.pump_events(wake_seconds)?;
            }
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::Assert { kind } => {
            assert_automation_condition(host, kind)?;
            Ok(0)
        }
        AutomationAction::Screenshot { path } => {
            let target = path
                .clone()
                .unwrap_or_else(|| PathBuf::from("automation-screenshot.png"));
            host.screenshot(&target)?;
            Ok(0)
        }
        AutomationAction::Dump { kind, path } => {
            match kind {
                DumpKind::Ui => host.dump_ui(path.as_deref())?,
                DumpKind::Bounds | DumpKind::Surface => host.dump_bounds(),
            }
            Ok(0)
        }
        AutomationAction::Swipe {
            start,
            end,
            duration_ms,
            steps,
        } => {
            let injected_at = Instant::now();
            host.swipe(*start, *end, *duration_ms, *steps)?;
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::Pointer {
            kind,
            pointer,
            x,
            y,
        } => {
            let injected_at = Instant::now();
            let event = match kind {
                crate::automation::PointerKind::Down => crate::input::HostInputEvent::PointerDown {
                    pointer_id: *pointer as i32,
                    x: *x as f32,
                    y: *y as f32,
                    button_state: 0,
                    tool_type: crate::input::PointerToolType::Finger,
                    modifiers: 0,
                    on_projected_target: false,
                },
                crate::automation::PointerKind::Move => crate::input::HostInputEvent::PointerMove {
                    pointer_id: *pointer as i32,
                    x: *x as f32,
                    y: *y as f32,
                    button_state: 0,
                    tool_type: crate::input::PointerToolType::Finger,
                    modifiers: 0,
                },
                crate::automation::PointerKind::Up => crate::input::HostInputEvent::PointerUp {
                    pointer_id: *pointer as i32,
                    x: *x as f32,
                    y: *y as f32,
                    button_state: 0,
                    tool_type: crate::input::PointerToolType::Finger,
                    modifiers: 0,
                },
            };
            let _ = host.dispatch_host_input(event)?;
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::Hover { x, y } => {
            let injected_at = Instant::now();
            let _ = host.dispatch_host_input(crate::input::HostInputEvent::PointerHover {
                x: *x as f32,
                y: *y as f32,
                modifiers: 0,
            })?;
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::Key { name } => {
            let injected_at = Instant::now();
            if *name == KeyName::Back {
                let _ = host.dispatch_host_input(crate::input::HostInputEvent::Back)?;
            } else {
                let code = name.android_key_code();
                let meta_state = name.android_meta_state();
                let characters = if *name == KeyName::Space {
                    Some(" ".to_owned())
                } else {
                    None
                };
                let _ = host.dispatch_host_input(crate::input::HostInputEvent::KeyDown {
                    key_code: code,
                    meta_state,
                    repeat_count: 0,
                    characters,
                })?;
                let _ = host.dispatch_host_input(crate::input::HostInputEvent::KeyUp {
                    key_code: code,
                    meta_state,
                })?;
            }
            Ok(injected_at.elapsed().as_millis() as u64)
        }
        AutomationAction::Text { text } => {
            let injected_at = Instant::now();
            host.key_input(text, InputKey::Text)?;
            Ok(injected_at.elapsed().as_millis() as u64)
        }
    }
}

fn resolve_automation_tap_target(
    host: &dyn AutomationHost,
    target: &TapTarget,
) -> Result<(u32, u32)> {
    match target {
        TapTarget::Point { x, y } => Ok((*x, *y)),
        TapTarget::Text(text) => {
            resolve_tap_node_center(host, &format!("text {text:?}"), |node| node.text == *text)
        }
        TapTarget::ViewId(view_id) => {
            let expected = expected_tap_resource_id(host, view_id)?;
            resolve_tap_node_center(
                host,
                &format!("id `{view_id}`"),
                move |node| match &expected {
                    TapResourceIdMatch::Exact(name) => node.resource_id == *name,
                    TapResourceIdMatch::Suffix(suffix) => node.resource_id.ends_with(suffix),
                },
            )
        }
    }
}

enum TapResourceIdMatch {
    Exact(String),
    Suffix(String),
}

fn expected_tap_resource_id(
    host: &dyn AutomationHost,
    view_id: &str,
) -> Result<TapResourceIdMatch> {
    let numeric =
        if let Some(hex) = view_id.strip_prefix("0x") {
            Some(u32::from_str_radix(hex, 16).map_err(|_| {
                FenestraError::new(format!("tap id `{view_id}` is not a valid hex view id"))
            })? as i32)
        } else if view_id.chars().all(|c| c.is_ascii_digit()) {
            Some(view_id.parse::<i64>().map_err(|_| {
                FenestraError::new(format!("tap id `{view_id}` is not a valid view id"))
            })? as i32)
        } else {
            None
        };

    if let Some(numeric) = numeric {
        let surface = host.active_surface();
        let name = surface
            .as_ref()
            .and_then(|surface| surface.resource_id_names.get(&numeric).cloned())
            .unwrap_or_else(|| format!("0x{:08x}", numeric as u32));
        return Ok(TapResourceIdMatch::Exact(name));
    }

    if view_id.contains(":id/") {
        return Ok(TapResourceIdMatch::Exact(view_id.to_owned()));
    }

    Ok(TapResourceIdMatch::Suffix(format!(":id/{view_id}")))
}

fn resolve_tap_node_center(
    host: &dyn AutomationHost,
    description: &str,
    matcher: impl Fn(&UiDumpNode) -> bool,
) -> Result<(u32, u32)> {
    let Some((width, height, surface)) = host.scrolled_active_surface() else {
        return Err(FenestraError::new(format!(
            "tap {description} has no active render surface"
        )));
    };
    let root = build_activity_surface_dump_tree(width, height, &surface);

    let Some(node) = find_topmost_dump_node(&root, &matcher) else {
        return Err(FenestraError::new(format!(
            "tap {description} matched no on-screen node"
        )));
    };

    Ok((
        node.left.saturating_add(node.right) / 2,
        node.top.saturating_add(node.bottom) / 2,
    ))
}

fn find_topmost_dump_node<'a>(
    node: &'a UiDumpNode,
    matcher: &impl Fn(&UiDumpNode) -> bool,
) -> Option<&'a UiDumpNode> {
    for child in node.children.iter().rev() {
        if let Some(found) = find_topmost_dump_node(child, matcher) {
            return Some(found);
        }
    }

    if matcher(node) {
        return Some(node);
    }

    None
}

fn assert_automation_condition(host: &dyn AutomationHost, kind: &AssertKind) -> Result<()> {
    let surface = host.active_surface();
    match kind {
        AssertKind::Text(text) => {
            if surface_contains_text(surface.as_ref(), text) {
                Ok(())
            } else {
                Err(FenestraError::new(format!(
                    "assert text `{text}` was not present on the surface"
                )))
            }
        }
        AssertKind::NoText(text) => {
            if surface_contains_text(surface.as_ref(), text) {
                Err(FenestraError::new(format!(
                    "assert notext `{text}` was present on the surface"
                )))
            } else {
                Ok(())
            }
        }
        AssertKind::View(view_id) => {
            if surface_contains_view(surface.as_ref(), *view_id) {
                Ok(())
            } else {
                Err(FenestraError::new(format!(
                    "assert view {view_id} was not present on the surface"
                )))
            }
        }
        AssertKind::Display(text) => {
            if surface_has_exact_text(surface.as_ref(), text) {
                Ok(())
            } else {
                Err(FenestraError::new(format!(
                    "assert display `{text}` did not exactly match any text element"
                )))
            }
        }
    }
}

pub(crate) fn surface_contains_text(surface: Option<&ActivitySurfaceState>, needle: &str) -> bool {
    surface_matches_text(surface, |text| text.contains(needle))
}

fn surface_has_exact_text(surface: Option<&ActivitySurfaceState>, needle: &str) -> bool {
    surface_matches_text(surface, |text| text == needle)
}

fn surface_matches_text(
    surface: Option<&ActivitySurfaceState>,
    matches: impl Fn(&str) -> bool,
) -> bool {
    surface.is_some_and(|surface| {
        surface
            .text_elements
            .iter()
            .any(|element| matches(&element.text))
            || surface
                .overlays
                .iter()
                .flat_map(|overlay| overlay.items.iter())
                .any(|item| matches(&item.text))
            || surface.dialogs.iter().any(|dialog| {
                dialog.title.as_deref().is_some_and(&matches)
                    || dialog
                        .text_elements
                        .iter()
                        .any(|element| matches(&element.text))
                    || dialog.items.iter().any(|item| matches(&item.text))
                    || dialog.buttons.iter().any(|button| matches(&button.text))
            })
            || surface
                .action_bar
                .as_ref()
                .is_some_and(|bar| matches(&bar.title))
            || surface
                .runtime_canvas_frames
                .iter()
                .any(|frame| canvas_ops_match_text(&frame.ops, &matches))
    })
}

fn canvas_ops_match_text(ops: &[ActivityRuntimeCanvasOp], matches: &impl Fn(&str) -> bool) -> bool {
    ops.iter().any(|op| match op {
        ActivityRuntimeCanvasOp::Text { text, .. } => matches(text),
        ActivityRuntimeCanvasOp::Bitmap { ops, .. }
        | ActivityRuntimeCanvasOp::RenderNode { ops, .. } => canvas_ops_match_text(ops, matches),
        _ => false,
    })
}

fn surface_contains_view(surface: Option<&ActivitySurfaceState>, view_id: i32) -> bool {
    surface.is_some_and(|surface| {
        surface
            .text_elements
            .iter()
            .any(|element| element.view_id == Some(view_id))
    })
}

fn describe_automation_action(action: &AutomationAction) -> String {
    match action {
        AutomationAction::Tap { target, hold_ms } => {
            let described = match target {
                TapTarget::Point { x, y } => format!("tap {x}:{y}"),
                TapTarget::Text(text) => format!("tap text {text:?}"),
                TapTarget::ViewId(view_id) => format!("tap id {view_id}"),
            };
            if *hold_ms > 0 {
                format!("{described} hold {hold_ms}ms")
            } else {
                described
            }
        }
        AutomationAction::Swipe {
            start,
            end,
            duration_ms,
            ..
        } => format!(
            "swipe {}:{} {}:{} {duration_ms}ms",
            start.0, start.1, end.0, end.1
        ),
        AutomationAction::Pointer {
            kind,
            pointer,
            x,
            y,
            ..
        } => format!("pointer {kind:?} ptr{pointer} {x}:{y}"),
        AutomationAction::Hover { x, y } => format!("hover {x}:{y}"),
        AutomationAction::Scroll { delta_y, point } => match point {
            Some((x, y)) => format!("scroll {delta_y} {x}:{y}"),
            None => format!("scroll {delta_y}"),
        },
        AutomationAction::Key { name } => format!("key {name:?}"),
        AutomationAction::Text { text } => format!("text {text:?}"),
        AutomationAction::WaitIdle { timeout_ms } => format!("waitidle {timeout_ms}ms"),
        AutomationAction::WaitText { text, timeout_ms } => {
            format!("waittext {text:?} {timeout_ms}ms")
        }
        AutomationAction::Assert { kind } => format!("assert {kind:?}"),
        AutomationAction::Screenshot { .. } => "screenshot".to_owned(),
        AutomationAction::Dump { .. } => "dump".to_owned(),
    }
}
