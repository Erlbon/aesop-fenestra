use std::cell::{Cell, RefCell};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::automation::runner::{
    automation_script_from_env as runner_script_from_env,
    run_automation_script as runner_run_script, AutomationHost,
};
use crate::automation::AutomationScript;
use crate::error::{FenestraError, Result};
use crate::frame_clock::FrameClock;
use crate::host_window::{
    activity_dialog_content_rect, activity_dialog_frame, text_element_view_click_target,
    ActivityClickHandler, ActivityDialogOverlay, ActivitySurfaceState, ActivityTextElement,
    ActivityTextKind, ActivityWindowRequest, ACTIVITY_DIALOG_ITEM_HEIGHT,
};
use crate::input::InputKey;
use crate::skia_renderer;

pub(in crate::host_window) const POST_CLICK_IDLE_REFRESH_LIMIT: usize = 24;
pub(in crate::host_window) const DEFERRED_INPUT_FRAME_DRIVE_LIMIT: usize = 1;
pub(in crate::host_window) const NANOS_PER_SECOND_F64: f64 = 1_000_000_000.0;
pub(in crate::host_window) const MAX_EVENT_WAKE_SECONDS: f64 = 0.05;
pub(in crate::host_window) const MAX_IDLE_WAKE_SECONDS: f64 = 1.0;
pub(in crate::host_window) const FALLBACK_FRAMES_PER_SECOND: u32 = 60;

struct SessionState {
    active_click_handler: RefCell<Option<ActivityClickHandler>>,
    next_wake_delay_ms: Cell<Option<i64>>,
    main_thread_idle: Cell<bool>,
    session_finished: Cell<bool>,
    automation_frame_pacer: RefCell<Option<(FrameClock, Instant)>>,
    active_render_surface: RefCell<Option<ActivitySurfaceState>>,
    active_render_surface_size: RefCell<Option<(u32, u32)>>,
    active_render_identity: RefCell<Option<(String, String)>>,
    active_render_scroll_y: RefCell<i32>,
    active_dialog_item_scroll_offset: RefCell<usize>,
    pending_render_scroll_y: RefCell<Option<i32>>,
    last_click_result: RefCell<Option<NativeClickResult>>,
    pending_idle_surface_refreshes: Cell<usize>,
    screenshot_dir: RefCell<Option<crate::external_storage::ScreenshotDirectory>>,
    metrics_present_pixels: RefCell<Vec<u32>>,
}

impl SessionState {
    const fn new() -> Self {
        Self {
            active_click_handler: RefCell::new(None),
            next_wake_delay_ms: Cell::new(None),
            main_thread_idle: Cell::new(false),
            session_finished: Cell::new(false),
            automation_frame_pacer: RefCell::new(None),
            active_render_surface: RefCell::new(None),
            active_render_surface_size: RefCell::new(None),
            active_render_identity: RefCell::new(None),
            active_render_scroll_y: RefCell::new(0),
            active_dialog_item_scroll_offset: RefCell::new(0),
            pending_render_scroll_y: RefCell::new(None),
            last_click_result: RefCell::new(None),
            pending_idle_surface_refreshes: Cell::new(0),
            screenshot_dir: RefCell::new(None),
            metrics_present_pixels: RefCell::new(Vec::new()),
        }
    }
}

thread_local! {
    static SESSION: SessionState = const { SessionState::new() };
}
impl SessionState {
    fn with_active_click_handler<R>(
        f: impl FnOnce(&RefCell<Option<ActivityClickHandler>>) -> R,
    ) -> R {
        SESSION.with(|s| f(&s.active_click_handler))
    }
    fn with_next_wake_delay_ms<R>(f: impl FnOnce(&Cell<Option<i64>>) -> R) -> R {
        SESSION.with(|s| f(&s.next_wake_delay_ms))
    }
    fn with_main_thread_idle<R>(f: impl FnOnce(&Cell<bool>) -> R) -> R {
        SESSION.with(|s| f(&s.main_thread_idle))
    }
    fn with_session_finished<R>(f: impl FnOnce(&Cell<bool>) -> R) -> R {
        SESSION.with(|s| f(&s.session_finished))
    }
    fn with_automation_frame_pacer<R>(
        f: impl FnOnce(&RefCell<Option<(FrameClock, Instant)>>) -> R,
    ) -> R {
        SESSION.with(|s| f(&s.automation_frame_pacer))
    }
    fn with_active_render_surface_size<R>(f: impl FnOnce(&RefCell<Option<(u32, u32)>>) -> R) -> R {
        SESSION.with(|s| f(&s.active_render_surface_size))
    }
    fn with_active_render_surface<R>(
        f: impl FnOnce(&RefCell<Option<ActivitySurfaceState>>) -> R,
    ) -> R {
        SESSION.with(|s| f(&s.active_render_surface))
    }
    fn with_active_render_identity<R>(
        f: impl FnOnce(&RefCell<Option<(String, String)>>) -> R,
    ) -> R {
        SESSION.with(|s| f(&s.active_render_identity))
    }
    fn with_active_render_scroll_y<R>(f: impl FnOnce(&RefCell<i32>) -> R) -> R {
        SESSION.with(|s| f(&s.active_render_scroll_y))
    }
    fn with_active_dialog_item_scroll_offset<R>(f: impl FnOnce(&RefCell<usize>) -> R) -> R {
        SESSION.with(|s| f(&s.active_dialog_item_scroll_offset))
    }
    fn with_pending_render_scroll_y<R>(f: impl FnOnce(&RefCell<Option<i32>>) -> R) -> R {
        SESSION.with(|s| f(&s.pending_render_scroll_y))
    }
    fn with_last_click_result<R>(f: impl FnOnce(&RefCell<Option<NativeClickResult>>) -> R) -> R {
        SESSION.with(|s| f(&s.last_click_result))
    }
    fn with_pending_idle_surface_refreshes<R>(f: impl FnOnce(&Cell<usize>) -> R) -> R {
        SESSION.with(|s| f(&s.pending_idle_surface_refreshes))
    }
    fn with_screenshot_dir<R>(
        f: impl FnOnce(&RefCell<Option<crate::external_storage::ScreenshotDirectory>>) -> R,
    ) -> R {
        SESSION.with(|s| f(&s.screenshot_dir))
    }
    fn with_metrics_present_pixels<R>(f: impl FnOnce(&RefCell<Vec<u32>>) -> R) -> R {
        SESSION.with(|s| f(&s.metrics_present_pixels))
    }
}

#[allow(dead_code)]
pub(in crate::host_window) fn active_render_surface() -> Option<ActivitySurfaceState> {
    SESSION.with(|s| s.active_render_surface.borrow().clone())
}

#[allow(dead_code)]
pub(in crate::host_window) fn active_render_surface_size() -> Option<(u32, u32)> {
    SESSION.with(|s| *s.active_render_surface_size.borrow())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::host_window) struct NativeTextUpdate {
    pub(in crate::host_window) view_id: i32,
    pub(in crate::host_window) text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::host_window) struct NativeRefreshResult {
    pub(in crate::host_window) text_updates: Vec<NativeTextUpdate>,
    pub(in crate::host_window) surface_changed: bool,
    pub(in crate::host_window) structure_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::host_window) enum NativeClickResult {
    Handled(bool),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::host_window) enum RenderedClickTarget {
    View(i32),
    FocusView(i32),
    Preference(String),
    DialogButton {
        dialog_index: usize,
        button_index: usize,
    },
    DialogItem {
        dialog_index: usize,
        item_index: usize,
    },
    DialogSurface {
        dialog_index: usize,
    },
    Point {
        x: u32,
        y: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::host_window) enum PostInputRefresh {
    ReadCommittedSurface,
    DeferToScheduledFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::host_window) enum RenderScrollResult {
    ConsumedChanged,
    ConsumedUnchanged,
    NotConsumed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::host_window) enum InteractivePointerReleaseAction {
    RuntimeSwipe,
    ProjectedScroll(i32),
    Click(RenderedClickTarget),
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::host_window) struct InteractivePointerMotionState {
    pub(in crate::host_window) moved_beyond_slop: bool,
    pub(in crate::host_window) vertical_moved_beyond_slop: bool,
    vertical_scroll_slop_sign: i8,
    pub(in crate::host_window) target_retained: bool,
}

impl InteractivePointerMotionState {
    pub(in crate::host_window) fn new() -> Self {
        Self {
            moved_beyond_slop: false,
            vertical_moved_beyond_slop: false,
            vertical_scroll_slop_sign: 0,
            target_retained: true,
        }
    }

    pub(in crate::host_window) fn update(
        &mut self,
        start: (f64, f64),
        current: (f64, f64),
        touch_slop: f64,
        initial_target: Option<&RenderedClickTarget>,
        surface_width: u32,
        surface_height: u32,
    ) {
        let horizontal_moved = (current.0 - start.0).abs() > touch_slop;
        let vertical_moved = (current.1 - start.1).abs() > touch_slop;
        self.moved_beyond_slop |= horizontal_moved || vertical_moved;
        // cite: frameworks-base ScrollView.java#onInterceptTouchEvent, onTouchEvent
        if vertical_moved && self.vertical_scroll_slop_sign == 0 {
            self.vertical_scroll_slop_sign = if start.1 > current.1 { 1 } else { -1 };
        }
        self.vertical_moved_beyond_slop |= vertical_moved;
        // cite: frameworks-base View.java#onTouchEvent, pointInView
        if (horizontal_moved || vertical_moved)
            && !initial_target.is_some_and(|target| {
                rendered_touch_target_contains_point(
                    target,
                    current,
                    touch_slop,
                    surface_width,
                    surface_height,
                )
            })
        {
            self.target_retained = false;
        }
    }
}

pub(in crate::host_window) trait SessionSurfaceHost {
    fn request_redraw(&self);
}

pub(in crate::host_window) trait SessionLoopHost:
    SessionSurfaceHost
{
    fn pump_events(&self, wake_seconds: f64) -> Result<()>;
    fn after_pump(&self) -> Result<()>;
    fn is_alive(&self) -> bool;
}

pub(in crate::host_window) struct ActiveClickHandlerGuard;

impl ActiveClickHandlerGuard {
    pub(in crate::host_window) fn install(click_handler: Option<ActivityClickHandler>) -> Self {
        SessionState::with_active_click_handler(|handler| {
            *handler.borrow_mut() = click_handler;
        });

        Self
    }
}

impl Drop for ActiveClickHandlerGuard {
    fn drop(&mut self) {
        SessionState::with_active_click_handler(|handler| {
            *handler.borrow_mut() = None;
        });
    }
}

pub(in crate::host_window) struct ActiveRenderSurfaceGuard;

impl ActiveRenderSurfaceGuard {
    pub(in crate::host_window) fn install(initial_scroll_y: i32) -> Self {
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = None;
        });
        SessionState::with_active_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = 0;
        });
        reset_active_dialog_item_scroll();
        SessionState::with_pending_render_scroll_y(|scroll_y| {
            let initial_scroll_y = initial_scroll_y.max(0);
            *scroll_y.borrow_mut() = (initial_scroll_y > 0).then_some(initial_scroll_y);
        });

        Self
    }
}

impl Drop for ActiveRenderSurfaceGuard {
    fn drop(&mut self) {
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = None;
        });
        SessionState::with_active_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = 0;
        });
        reset_active_dialog_item_scroll();
        SessionState::with_pending_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = None;
        });
    }
}

pub(in crate::host_window) fn set_screenshot_dir(
    dir: Option<crate::external_storage::ScreenshotDirectory>,
) {
    SessionState::with_screenshot_dir(|screenshot_dir| *screenshot_dir.borrow_mut() = dir);
}

pub(in crate::host_window) fn window_message(request: &ActivityWindowRequest) -> String {
    let mut lines = vec![
        request.package_name.clone(),
        request.activity_name.clone(),
        "managed onCreate completed".to_owned(),
    ];
    lines.extend(request.detail_lines.clone());
    lines.join("\n")
}

pub(in crate::host_window) fn install_render_surface_state(
    request: &ActivityWindowRequest,
) -> Result<()> {
    let surface = ActivitySurfaceState {
        message: window_message(request),
        text_elements: request.text_elements.clone(),
        runtime_canvas_frames: request.runtime_canvas_frames.clone(),
        overlays: request.overlays.clone(),
        dialogs: request.dialogs.clone(),
        window_layers: request.window_layers.clone(),
        action_bar: request.action_bar.clone(),
        floating_panel: None,
        window_background: request.window_background,
        resource_id_names: request.resource_id_names.clone(),
    };

    SessionState::with_active_render_surface_size(|size| {
        *size.borrow_mut() = Some((request.width, request.height));
    });
    SessionState::with_active_render_identity(|identity| {
        *identity.borrow_mut() =
            Some((request.package_name.clone(), request.activity_name.clone()));
    });
    dump_render_surface_if_requested(request.width, request.height, &surface)?;
    dump_ui_if_requested(request.width, request.height, &surface)?;
    crate::host_window::trace_activity_surface_bounds(
        "initial",
        request.width,
        request.height,
        &surface,
    );
    SessionState::with_active_render_surface(|active_surface| {
        *active_surface.borrow_mut() = Some(surface);
    });
    reset_active_dialog_item_scroll();
    reconcile_active_render_scroll(request.height);
    reconcile_active_dialog_item_scroll(request.width, request.height);
    Ok(())
}

fn dump_render_surface_if_requested(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
) -> Result<()> {
    if env::var_os("AESOP_FENESTRA_RENDER_DUMP_PNG").is_none() {
        return Ok(());
    }

    let image = skia_renderer::render_surface_state(width, height, surface)?;
    dump_renderer_png_if_requested(&image)
}

pub(in crate::host_window) fn dump_active_render_surface_if_requested() -> Result<()> {
    if env::var_os("AESOP_FENESTRA_RENDER_DUMP_PNG").is_none() {
        return Ok(());
    }

    let Some((width, height)) =
        SessionState::with_active_render_surface_size(|size| *size.borrow())
    else {
        return Ok(());
    };
    let Some(surface) =
        SessionState::with_active_render_surface(|surface| surface.borrow().clone())
    else {
        return Ok(());
    };
    let surface = scrolled_render_surface(&surface, width, height);
    let image = skia_renderer::render_surface_state(width, height, &surface)?;

    dump_renderer_png_if_requested(&image)
}

pub(in crate::host_window) fn render_active_surface_for_metrics() {
    if !crate::render_metrics::enabled() {
        return;
    }
    let started_at = crate::render_metrics::start_timing();
    let result = render_active_surface_image_for_metrics();
    crate::render_metrics::record_surface_present_elapsed(started_at);
    if let Err(error) = result {
        crate::trace::event("render", format!("headless render metric failed: {error}"));
    }
}

fn render_active_surface_image_for_metrics() -> Result<()> {
    let Some((width, height)) =
        SessionState::with_active_render_surface_size(|size| *size.borrow())
    else {
        return Ok(());
    };
    let (pixel_w, pixel_h) = skia_renderer::scaled_surface_size(width, height, 1.0);
    let pixel_len = (pixel_w as usize) * (pixel_h as usize);
    with_scrolled_active_render_surface(width, height, |surface| {
        SessionState::with_metrics_present_pixels(|pixels| {
            let mut pixels = pixels.borrow_mut();
            if pixels.len() != pixel_len {
                pixels.resize(pixel_len, 0);
            }
            skia_renderer::render_surface_state_pixels_into_scaled(
                width,
                height,
                surface,
                1.0,
                &mut pixels,
            )
            .map(|_| ())
        })
    })
    .transpose()?;
    Ok(())
}

pub(in crate::host_window) fn dump_renderer_png_if_requested(
    image: &skia_renderer::SkiaSurfaceImage,
) -> Result<()> {
    let Ok(path) = env::var("AESOP_FENESTRA_RENDER_DUMP_PNG") else {
        return Ok(());
    };

    fs::write(&path, &image.png).map_err(|error| {
        FenestraError::with_source(
            format!("failed to write Skia renderer dump PNG to `{path}`"),
            error,
        )
    })
}

fn dump_ui_if_requested(width: u32, height: u32, surface: &ActivitySurfaceState) -> Result<()> {
    let Some(path) = env::var_os("AESOP_FENESTRA_UI_DUMP") else {
        return Ok(());
    };
    let (package, _activity) =
        SessionState::with_active_render_identity(|identity| identity.borrow().clone())
            .unwrap_or_else(|| ("unknown".to_owned(), "unknown".to_owned()));
    let dump = crate::host_window::activity_surface_ui_dump(width, height, &package, surface);
    let path = PathBuf::from(path);
    fs::write(&path, &dump).map_err(|error| {
        FenestraError::with_source(
            format!(
                "failed to write AESOP_FENESTRA_UI_DUMP to `{}`",
                path.display()
            ),
            error,
        )
    })
}

pub(in crate::host_window) fn initial_render_scroll_y() -> Result<i32> {
    let value = match env::var("AESOP_FENESTRA_RENDER_SCROLL_Y") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => return Ok(0),
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_RENDER_SCROLL_Y",
                error,
            ));
        }
    };

    let parsed = value.parse::<i32>().map_err(|error| {
        FenestraError::with_source(
            format!("AESOP_FENESTRA_RENDER_SCROLL_Y must be a nonnegative integer: {value}"),
            error,
        )
    })?;

    Ok(parsed.max(0))
}

pub(in crate::host_window) fn with_scrolled_active_render_surface<R>(
    surface_width: u32,
    surface_height: u32,
    f: impl FnOnce(&ActivitySurfaceState) -> R,
) -> Option<R> {
    SessionState::with_active_render_surface(|active| {
        let borrow = active.borrow();
        let surface = borrow.as_ref()?;
        let scroll_y = SessionState::with_active_render_scroll_y(|scroll_y| *scroll_y.borrow());
        let dialog_item_scroll_offset =
            SessionState::with_active_dialog_item_scroll_offset(|offset| *offset.borrow());
        if scroll_y == 0 && (surface.dialogs.is_empty() || dialog_item_scroll_offset == 0) {
            return Some(f(surface));
        }
        let scrolled = scrolled_render_surface(surface, surface_width, surface_height);
        Some(f(&scrolled))
    })
}

pub(in crate::host_window) fn scrolled_render_surface(
    surface: &ActivitySurfaceState,
    surface_width: u32,
    surface_height: u32,
) -> ActivitySurfaceState {
    let scroll_y = SessionState::with_active_render_scroll_y(|scroll_y| *scroll_y.borrow());
    let max_scroll_y = max_render_scroll_y(surface, surface_height);
    let scroll_y = scroll_y.clamp(0, max_scroll_y);
    let dialog_item_scroll_offset =
        SessionState::with_active_dialog_item_scroll_offset(|offset| *offset.borrow());
    let mut scrolled = surface.clone();

    for element in &mut scrolled.text_elements {
        if !is_scrollable_render_element(element) {
            continue;
        }

        element.y = element.y.saturating_sub(scroll_y);
    }

    if let Some(dialog) = scrolled.dialogs.last_mut() {
        let max_offset = max_dialog_item_scroll_offset(surface_width, surface_height, dialog);
        let offset = dialog_item_scroll_offset.min(max_offset);
        if dialog.items.is_empty() {
            for element in &mut dialog.text_elements {
                if is_scrollable_render_element(element) {
                    element.y = element.y.saturating_sub_unsigned(offset as u32);
                }
            }
        } else {
            dialog.item_scroll_offset = offset;
        }
    }

    scrolled
}

pub(in crate::host_window) fn adjust_active_render_scroll(
    delta_y: i32,
    surface_height: u32,
) -> RenderScrollResult {
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let Some(surface) = surface.as_ref() else {
            return RenderScrollResult::NotConsumed;
        };
        let max_scroll_y = max_render_scroll_y(surface, surface_height);
        if max_scroll_y == 0 {
            SessionState::with_active_render_scroll_y(|scroll_y| {
                *scroll_y.borrow_mut() = 0;
            });
            return RenderScrollResult::NotConsumed;
        }

        SessionState::with_active_render_scroll_y(|scroll_y| {
            let mut current = scroll_y.borrow_mut();
            let next = current.saturating_add(delta_y).clamp(0, max_scroll_y);
            if next == *current {
                return RenderScrollResult::ConsumedUnchanged;
            }

            *current = next;
            crate::trace::event("click", format!("Host renderer scroll offset y: {next}"));
            RenderScrollResult::ConsumedChanged
        })
    })
}

pub(in crate::host_window) fn adjust_active_dialog_item_scroll(
    delta_y: i32,
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> RenderScrollResult {
    if point.0 < 0.0 || point.1 < 0.0 {
        return RenderScrollResult::NotConsumed;
    }

    let x = point.0 as u32;
    let y = point.1 as u32;
    if x >= surface_width || y >= surface_height {
        return RenderScrollResult::NotConsumed;
    }

    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let Some(surface) = surface.as_ref() else {
            return RenderScrollResult::NotConsumed;
        };
        let Some(dialog) = surface.dialogs.last() else {
            return RenderScrollResult::NotConsumed;
        };

        let dialog_frame = activity_dialog_frame(surface_width, surface_height, dialog);
        if !dialog_frame.contains_host_point(x, y) {
            return RenderScrollResult::ConsumedUnchanged;
        }

        let max_offset = max_dialog_item_scroll_offset(surface_width, surface_height, dialog);
        if max_offset == 0 {
            SessionState::with_active_dialog_item_scroll_offset(|offset| {
                *offset.borrow_mut() = 0;
            });
            return RenderScrollResult::ConsumedUnchanged;
        }

        SessionState::with_active_dialog_item_scroll_offset(|offset| {
            let mut current = offset.borrow_mut();
            let next = if dialog.items.is_empty() {
                current
                    .saturating_add_signed(delta_y as isize)
                    .min(max_offset)
            } else {
                next_dialog_item_scroll_offset(*current, delta_y, max_offset)
            };
            if next == *current {
                return RenderScrollResult::ConsumedUnchanged;
            }

            *current = next;
            crate::trace::event(
                "click",
                format!("Host renderer dialog scroll item offset: {next}"),
            );
            RenderScrollResult::ConsumedChanged
        })
    })
}

fn next_dialog_item_scroll_offset(current: usize, delta_y: i32, max_offset: usize) -> usize {
    let row_delta = dialog_scroll_row_delta(delta_y);
    if row_delta == 0 {
        return current;
    }

    if row_delta > 0 {
        return current.saturating_add(row_delta as usize).min(max_offset);
    }

    current.saturating_sub(row_delta.unsigned_abs() as usize)
}

fn dialog_scroll_row_delta(delta_y: i32) -> i32 {
    let magnitude = delta_y.unsigned_abs();
    let rows = (magnitude / ACTIVITY_DIALOG_ITEM_HEIGHT)
        .max(1)
        .min(i32::MAX as u32) as i32;

    if delta_y > 0 {
        rows
    } else {
        -rows
    }
}

fn max_dialog_item_scroll_offset(
    surface_width: u32,
    surface_height: u32,
    dialog: &ActivityDialogOverlay,
) -> usize {
    let content = activity_dialog_content_rect(surface_width, surface_height, dialog);
    // cite: frameworks-base AbsListView.java#trackMotionScroll
    if dialog.items.is_empty() {
        return dialog
            .text_elements
            .iter()
            .filter_map(|element| {
                let clip = element.clip?;
                let content_bottom = element.y.saturating_add_unsigned(element.height);
                let visible_bottom = clip.y.saturating_add(clip.height).min(content.height);
                usize::try_from(content_bottom.saturating_sub_unsigned(visible_bottom)).ok()
            })
            .max()
            .unwrap_or(0);
    }

    if content.height == 0 {
        return 0;
    }

    let visible_rows = content.height.div_ceil(ACTIVITY_DIALOG_ITEM_HEIGHT) as usize;
    dialog.items.len().saturating_sub(visible_rows.max(1))
}

pub(in crate::host_window) fn reset_active_dialog_item_scroll() {
    SessionState::with_active_dialog_item_scroll_offset(|offset| {
        *offset.borrow_mut() = 0;
    });
}

fn reconcile_active_dialog_item_scroll(surface_width: u32, surface_height: u32) {
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let Some(surface) = surface.as_ref() else {
            reset_active_dialog_item_scroll();
            return;
        };
        let Some(dialog) = surface.dialogs.last() else {
            reset_active_dialog_item_scroll();
            return;
        };

        let max_offset = max_dialog_item_scroll_offset(surface_width, surface_height, dialog);
        SessionState::with_active_dialog_item_scroll_offset(|offset| {
            let mut offset = offset.borrow_mut();
            *offset = (*offset).min(max_offset);
        });
    });
}

fn reconcile_active_render_scroll(surface_height: u32) {
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let Some(surface) = surface.as_ref() else {
            return;
        };
        let max_scroll_y = max_render_scroll_y(surface, surface_height);

        let pending_scroll_y =
            SessionState::with_pending_render_scroll_y(|scroll_y| *scroll_y.borrow());
        if let Some(pending_scroll_y) = pending_scroll_y {
            if max_scroll_y > 0 {
                SessionState::with_active_render_scroll_y(|scroll_y| {
                    *scroll_y.borrow_mut() = pending_scroll_y.clamp(0, max_scroll_y);
                });
                SessionState::with_pending_render_scroll_y(|scroll_y| {
                    *scroll_y.borrow_mut() = None;
                });
                return;
            }
        }

        SessionState::with_active_render_scroll_y(|scroll_y| {
            let mut scroll_y = scroll_y.borrow_mut();
            *scroll_y = (*scroll_y).clamp(0, max_scroll_y);
        });
    });
}

fn max_render_scroll_y(surface: &ActivitySurfaceState, _surface_height: u32) -> i32 {
    let mut max_scroll_y = 0;

    for element in &surface.text_elements {
        if !is_scrollable_render_element(element) {
            continue;
        }
        let Some(clip) = element.clip else {
            continue;
        };
        let content_bottom = element
            .y
            .saturating_add(i32::try_from(element.height).unwrap_or(i32::MAX));
        let clip_bottom = i32::try_from(clip.y.saturating_add(clip.height)).unwrap_or(i32::MAX);
        max_scroll_y = max_scroll_y.max(content_bottom.saturating_sub(clip_bottom));
    }

    max_scroll_y
}

fn is_scrollable_render_element(element: &ActivityTextElement) -> bool {
    element.clip.is_some()
}

pub(in crate::host_window) fn session_click_surface_size() -> Option<(u32, u32)> {
    SessionState::with_active_render_surface_size(|size| *size.borrow())
}

pub(in crate::host_window) fn rendered_click_target_at(
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> Option<RenderedClickTarget> {
    if point.0 < 0.0 || point.1 < 0.0 {
        return None;
    }

    let x = point.0 as u32;
    let y = point.1 as u32;
    if x >= surface_width || y >= surface_height {
        return None;
    }

    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let surface = surface.as_ref()?;
        let surface = scrolled_render_surface(surface, surface_width, surface_height);

        for (dialog_index, dialog) in surface.dialogs.iter().enumerate().rev() {
            let content = activity_dialog_content_rect(surface_width, surface_height, dialog);
            let frames = crate::host_window::activity_dialog_button_frames(
                surface_width,
                surface_height,
                dialog_index,
                dialog,
            );
            if let Some(frame) = frames
                .iter()
                .rev()
                .find(|frame| frame.button.enabled && frame.frame.contains_host_point(x, y))
            {
                return Some(RenderedClickTarget::DialogButton {
                    dialog_index: frame.dialog_index,
                    button_index: frame.button_index,
                });
            }

            let frames = crate::host_window::activity_dialog_item_frames(
                surface_width,
                surface_height,
                dialog_index,
                dialog,
            );
            if let Some(frame) = frames.iter().rev().find(|frame| {
                frame.item.enabled
                    && content.contains_host_point(x, y)
                    && frame.frame.contains_host_point(x, y)
            }) {
                return Some(RenderedClickTarget::DialogItem {
                    dialog_index: frame.dialog_index,
                    item_index: frame.item_index,
                });
            }

            if let Some(target) = dialog.text_elements.iter().rev().find_map(|element| {
                let view_id = element.view_id?;
                if !element.enabled {
                    return None;
                }
                let placed = crate::ui::offset_dialog_element(element, content.x, content.y);
                if !content.contains_host_point(x, y) || !placed.contains_host_point(x, y) {
                    return None;
                }
                // cite: frameworks-base View.java#onTouchEvent, requestFocus
                if element.editable {
                    Some(RenderedClickTarget::FocusView(view_id))
                } else {
                    Some(RenderedClickTarget::View(view_id))
                }
            }) {
                return Some(target);
            }

            return Some(RenderedClickTarget::DialogSurface { dialog_index });
        }

        for overlay in surface.overlays.iter().rev() {
            let frames = crate::host_window::activity_overlay_item_frames(
                surface_width,
                surface_height,
                &surface.text_elements,
                overlay,
            );
            if let Some(frame) = frames
                .iter()
                .rev()
                .find(|frame| frame.item.enabled && frame.frame.contains_host_point(x, y))
            {
                return Some(RenderedClickTarget::View(frame.item.item_id));
            }
        }

        if surface.overlays.iter().any(|overlay| {
            [
                Some(crate::ui::ACTION_BAR_OVERFLOW_TOGGLE_ID),
                Some(crate::ui::OPTIONS_PANEL_ID),
            ]
            .contains(&overlay.anchor_view_id)
        }) {
            return Some(RenderedClickTarget::View(
                crate::host_window::ACTION_BAR_OVERFLOW_TOGGLE_ID,
            ));
        }

        if let Some(action_bar) = &surface.action_bar {
            if y < crate::ui::ACTION_BAR_HEIGHT {
                let layout = crate::ui::activity_action_bar_layout(surface_width, action_bar);
                if layout
                    .home_rect
                    .is_some_and(|rect| x >= rect.x && x < rect.x.saturating_add(rect.width))
                {
                    return Some(RenderedClickTarget::View(crate::ui::ANDROID_R_ID_HOME));
                }
                if layout
                    .overflow_rect
                    .is_some_and(|rect| x >= rect.x && x < rect.x.saturating_add(rect.width))
                {
                    return Some(RenderedClickTarget::View(
                        crate::ui::ACTION_BAR_OVERFLOW_TOGGLE_ID,
                    ));
                }
                for slot in &layout.action_items {
                    if x >= slot.rect.x && x < slot.rect.x.saturating_add(slot.rect.width) {
                        return Some(RenderedClickTarget::View(slot.item_id));
                    }
                }
                return None;
            }
        }

        surface
            .text_elements
            .iter()
            .rev()
            .find(|element| {
                element.kind == ActivityTextKind::ListItem
                    && element.preference_key.is_some()
                    && element.contains_host_point(x, y)
            })
            .and_then(|element| element.preference_key.clone())
            .map(RenderedClickTarget::Preference)
            .or_else(|| {
                surface
                    .text_elements
                    .iter()
                    .rev()
                    .find(|element| {
                        text_element_view_click_target(element).is_some()
                            && element.contains_host_point(x, y)
                    })
                    .and_then(|element| {
                        let view_id = text_element_view_click_target(element)?;
                        if element.editable {
                            Some(RenderedClickTarget::FocusView(view_id))
                        } else {
                            Some(RenderedClickTarget::View(view_id))
                        }
                    })
            })
            .or_else(|| {
                if surface.runtime_canvas_frames.is_empty() {
                    return None;
                }

                surface
                    .text_elements
                    .iter()
                    .rev()
                    .find(|element| {
                        element.kind == ActivityTextKind::RuntimeViewRoot
                            && element.contains_host_point(x, y)
                    })
                    .map(|_| RenderedClickTarget::Point { x, y })
                    .or_else(|| {
                        let px = x as i32;
                        let py = y as i32;
                        surface
                            .runtime_canvas_frames
                            .iter()
                            .rev()
                            .find(|frame| {
                                px >= frame.x
                                    && px < frame.x.saturating_add(frame.width as i32)
                                    && py >= frame.y
                                    && py < frame.y.saturating_add(frame.height as i32)
                            })
                            .map(|_| RenderedClickTarget::Point { x, y })
                    })
            })
    })
}

fn rendered_touch_targets_match(
    initial: Option<&RenderedClickTarget>,
    current: Option<&RenderedClickTarget>,
) -> bool {
    // cite: frameworks-base ViewGroup.java#dispatchTouchEvent
    match (initial, current) {
        (Some(RenderedClickTarget::Point { .. }), Some(RenderedClickTarget::Point { .. })) => true,
        (Some(initial), Some(current)) => initial == current,
        (None, None) => true,
        _ => false,
    }
}

#[derive(Clone, Copy)]
struct RenderedPointerBounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl RenderedPointerBounds {
    fn contains_with_slop(self, point: (f64, f64), touch_slop: f64) -> bool {
        // cite: frameworks-base View.java#pointInView
        point.0 >= self.left - touch_slop
            && point.0 < self.right + touch_slop
            && point.1 >= self.top - touch_slop
            && point.1 < self.bottom + touch_slop
    }
}

fn rendered_touch_target_contains_point(
    target: &RenderedClickTarget,
    point: (f64, f64),
    touch_slop: f64,
    surface_width: u32,
    surface_height: u32,
) -> bool {
    if matches!(
        target,
        RenderedClickTarget::Point { .. } | RenderedClickTarget::DialogSurface { .. }
    ) {
        return RenderedPointerBounds {
            left: 0.0,
            top: 0.0,
            right: f64::from(surface_width),
            bottom: f64::from(surface_height),
        }
        .contains_with_slop(point, touch_slop);
    }

    let bounds = SessionState::with_active_render_surface(|active_surface| {
        let active_surface = active_surface.borrow();
        let surface = active_surface.as_ref()?;
        let surface = scrolled_render_surface(surface, surface_width, surface_height);
        rendered_touch_target_bounds(target, &surface, surface_width, surface_height)
    });
    if let Some(bounds) = bounds {
        return bounds.contains_with_slop(point, touch_slop);
    }

    let current = rendered_click_target_at(point, surface_width, surface_height);
    rendered_touch_targets_match(Some(target), current.as_ref())
}

fn rendered_touch_target_bounds(
    target: &RenderedClickTarget,
    surface: &ActivitySurfaceState,
    surface_width: u32,
    surface_height: u32,
) -> Option<RenderedPointerBounds> {
    match target {
        RenderedClickTarget::View(view_id) | RenderedClickTarget::FocusView(view_id) => {
            rendered_view_bounds(*view_id, surface, surface_width, surface_height)
        }
        RenderedClickTarget::Preference(preference_key) => surface
            .text_elements
            .iter()
            .rev()
            .find(|element| element.preference_key.as_ref() == Some(preference_key))
            .map(|element| text_element_pointer_bounds(element, surface_height)),
        RenderedClickTarget::DialogButton {
            dialog_index,
            button_index,
        } => {
            let dialog = surface.dialogs.get(*dialog_index)?;
            crate::host_window::activity_dialog_button_frames(
                surface_width,
                surface_height,
                *dialog_index,
                dialog,
            )
            .into_iter()
            .find(|frame| frame.button_index == *button_index)
            .map(|frame| activity_rect_pointer_bounds(frame.frame, surface_height))
        }
        RenderedClickTarget::DialogItem {
            dialog_index,
            item_index,
        } => {
            let dialog = surface.dialogs.get(*dialog_index)?;
            crate::host_window::activity_dialog_item_frames(
                surface_width,
                surface_height,
                *dialog_index,
                dialog,
            )
            .into_iter()
            .find(|frame| frame.item_index == *item_index)
            .map(|frame| activity_rect_pointer_bounds(frame.frame, surface_height))
        }
        RenderedClickTarget::DialogSurface { .. } => Some(RenderedPointerBounds {
            left: 0.0,
            top: 0.0,
            right: f64::from(surface_width),
            bottom: f64::from(surface_height),
        }),
        RenderedClickTarget::Point { .. } => surface
            .text_elements
            .iter()
            .rev()
            .find(|element| element.kind == ActivityTextKind::RuntimeViewRoot)
            .map(|element| text_element_pointer_bounds(element, surface_height))
            .or(Some(RenderedPointerBounds {
                left: 0.0,
                top: 0.0,
                right: f64::from(surface_width),
                bottom: f64::from(surface_height),
            })),
    }
}

fn rendered_view_bounds(
    view_id: i32,
    surface: &ActivitySurfaceState,
    surface_width: u32,
    surface_height: u32,
) -> Option<RenderedPointerBounds> {
    for overlay in surface.overlays.iter().rev() {
        if let Some(frame) = crate::host_window::activity_overlay_item_frames(
            surface_width,
            surface_height,
            &surface.text_elements,
            overlay,
        )
        .into_iter()
        .rev()
        .find(|frame| frame.item.item_id == view_id)
        {
            return Some(activity_rect_pointer_bounds(frame.frame, surface_height));
        }
    }

    if let Some(bounds) = action_bar_view_bounds(view_id, surface, surface_width) {
        return Some(bounds);
    }

    surface
        .text_elements
        .iter()
        .rev()
        .find(|element| text_element_view_click_target(element) == Some(view_id))
        .map(|element| text_element_pointer_bounds(element, surface_height))
}

fn action_bar_view_bounds(
    view_id: i32,
    surface: &ActivitySurfaceState,
    surface_width: u32,
) -> Option<RenderedPointerBounds> {
    let action_bar = surface.action_bar.as_ref()?;
    let layout = crate::ui::activity_action_bar_layout(surface_width, action_bar);
    let to_bounds = |rect: crate::ui::ActivityRect| RenderedPointerBounds {
        left: f64::from(rect.x),
        top: f64::from(rect.y),
        right: f64::from(rect.x.saturating_add(rect.width)),
        bottom: f64::from(rect.y.saturating_add(rect.height)),
    };
    if view_id == crate::ui::ANDROID_R_ID_HOME {
        return layout.home_rect.map(to_bounds);
    }
    if view_id == crate::ui::ACTION_BAR_OVERFLOW_TOGGLE_ID {
        return layout.overflow_rect.map(to_bounds);
    }
    layout
        .action_items
        .iter()
        .find(|slot| slot.item_id == view_id)
        .map(|slot| to_bounds(slot.rect))
}

fn activity_rect_pointer_bounds(
    rect: crate::host_window::ActivityRect,
    _surface_height: u32,
) -> RenderedPointerBounds {
    RenderedPointerBounds {
        left: f64::from(rect.x),
        top: f64::from(rect.y),
        right: f64::from(rect.x.saturating_add(rect.width)),
        bottom: f64::from(rect.y.saturating_add(rect.height)),
    }
}

fn text_element_pointer_bounds(
    element: &ActivityTextElement,
    _surface_height: u32,
) -> RenderedPointerBounds {
    let top = i64::from(element.y);
    let bottom = top.saturating_add(i64::from(element.height));
    RenderedPointerBounds {
        left: f64::from(element.x),
        top: top as f64,
        right: f64::from(element.x.saturating_add_unsigned(element.width)),
        bottom: bottom as f64,
    }
}

pub(in crate::host_window) fn interactive_pointer_release_action(
    start: (f64, f64),
    end: (f64, f64),
    touch_slop: f64,
    motion: InteractivePointerMotionState,
    target: Option<RenderedClickTarget>,
    surface_width: u32,
    surface_height: u32,
) -> InteractivePointerReleaseAction {
    SessionState::with_active_render_surface(|active_surface| {
        let active_surface = active_surface.borrow();
        let Some(surface) = active_surface.as_ref() else {
            return InteractivePointerReleaseAction::Ignore;
        };

        let scroll_delta_y =
            pointer_scroll_delta_y(start, end, touch_slop, motion.vertical_scroll_slop_sign);
        if let Some(dialog) = surface.dialogs.last() {
            // cite: frameworks-base WindowManagerGlobal.java#addView
            // cite: frameworks-base ScrollView.java#onInterceptTouchEvent, onTouchEvent
            if motion.vertical_moved_beyond_slop
                && dialog_scroll_contains_point(dialog, start, surface_width, surface_height)
            {
                return InteractivePointerReleaseAction::ProjectedScroll(scroll_delta_y);
            }
            return projected_pointer_release_action(motion, target);
        }

        // cite: frameworks-base WindowManagerGlobal.java#addView
        if !surface.overlays.is_empty() {
            return projected_pointer_release_action(motion, target);
        }

        // cite: frameworks-base ViewGroup.java#dispatchTouchEvent
        if surface.action_bar.is_some()
            && start.1 >= 0.0
            && start.1 < f64::from(crate::host_window::ACTION_BAR_HEIGHT)
        {
            return projected_pointer_release_action(motion, target);
        }

        // cite: frameworks-base ViewRootImpl.java#processPointerEvent
        // cite: frameworks-base View.java#dispatchPointerEvent
        if motion.moved_beyond_slop && !surface.runtime_canvas_frames.is_empty() {
            return InteractivePointerReleaseAction::RuntimeSwipe;
        }

        // cite: frameworks-base ScrollView.java#onInterceptTouchEvent, onTouchEvent
        if motion.vertical_moved_beyond_slop
            && render_scroll_contains_point(surface, start, surface_width, surface_height)
        {
            return InteractivePointerReleaseAction::ProjectedScroll(scroll_delta_y);
        }

        projected_pointer_release_action(motion, target)
    })
}

fn projected_pointer_release_action(
    motion: InteractivePointerMotionState,
    target: Option<RenderedClickTarget>,
) -> InteractivePointerReleaseAction {
    // cite: frameworks-base View.java#onTouchEvent, pointInView
    if !motion.moved_beyond_slop || motion.target_retained {
        if let Some(target) = target {
            return InteractivePointerReleaseAction::Click(target);
        }
    }

    InteractivePointerReleaseAction::Ignore
}

fn pointer_scroll_delta_y(
    start: (f64, f64),
    end: (f64, f64),
    touch_slop: f64,
    vertical_scroll_slop_sign: i8,
) -> i32 {
    // cite: frameworks-base ScrollView.java#onTouchEvent
    let delta_y =
        start.1 - end.1 - f64::from(vertical_scroll_slop_sign).clamp(-1.0, 1.0) * touch_slop;
    delta_y
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

fn dialog_scroll_contains_point(
    dialog: &ActivityDialogOverlay,
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> bool {
    if max_dialog_item_scroll_offset(surface_width, surface_height, dialog) == 0 {
        return false;
    }
    let Some((x, hit_y)) = render_hit_point(point, surface_width, surface_height) else {
        return false;
    };
    activity_dialog_content_rect(surface_width, surface_height, dialog)
        .contains_host_point(x, hit_y)
}

// cite: frameworks-base WindowManagerGlobal.java#addView
pub(in crate::host_window) fn touch_can_reach_layout(point: (f64, f64)) -> bool {
    SessionState::with_active_render_surface(|surface| {
        surface.borrow().as_ref().is_some_and(|surface| {
            let is_on_action_bar = surface.action_bar.is_some()
                && point.1 < f64::from(crate::host_window::ACTION_BAR_HEIGHT);
            surface.dialogs.is_empty()
                && surface.overlays.is_empty()
                && surface.runtime_canvas_frames.is_empty()
                && !is_on_action_bar
        })
    })
}

// cite: frameworks-base PhoneWindow.java#generateLayout
// cite: frameworks-base View.java#getLocationOnScreen
pub(in crate::host_window) fn layout_content_origin(point: (f64, f64)) -> (f64, f64) {
    let Some((width, height)) = session_click_surface_size() else {
        return (0.0, 0.0);
    };
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let Some(surface) = surface
            .as_ref()
            .filter(|s| s.runtime_canvas_frames.is_empty())
        else {
            return (0.0, 0.0);
        };
        let has_decor_bar = surface.action_bar.as_ref().is_some_and(|bar| bar.is_decor);
        let bar_height = if has_decor_bar {
            f64::from(crate::host_window::ACTION_BAR_HEIGHT)
        } else {
            0.0
        };
        let (panel_x, panel_y) = surface
            .floating_panel
            .map_or((0.0, 0.0), |panel| (f64::from(panel.x), f64::from(panel.y)));
        let scrolled = if render_scroll_contains_point(surface, point, width, height) {
            SessionState::with_active_render_scroll_y(|scroll_y| f64::from(*scroll_y.borrow()))
        } else {
            0.0
        };
        (panel_x, panel_y + bar_height - scrolled)
    })
}

fn render_scroll_contains_point(
    surface: &ActivitySurfaceState,
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> bool {
    if max_render_scroll_y(surface, surface_height) == 0 {
        return false;
    }
    let Some((x, hit_y)) = render_hit_point(point, surface_width, surface_height) else {
        return false;
    };
    surface.text_elements.iter().any(|element| {
        is_scrollable_render_element(element)
            && element
                .clip
                .is_some_and(|clip| clip.contains_host_point(x, hit_y))
    })
}

fn render_hit_point(
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> Option<(u32, u32)> {
    if point.0 < 0.0 || point.1 < 0.0 {
        return None;
    }
    let x = point.0 as u32;
    let y = point.1 as u32;
    if x >= surface_width || y >= surface_height {
        return None;
    }
    Some((x, y))
}

pub(in crate::host_window) fn click_rendered_view(
    host: &dyn SessionSurfaceHost,
    view_id: i32,
    label: &str,
) {
    click_rendered_target(host, RenderedClickTarget::View(view_id), label);
}

pub(in crate::host_window) fn click_rendered_point(
    host: &dyn SessionSurfaceHost,
    x: u32,
    y: u32,
    label: &str,
) -> Result<()> {
    let Some((width, height)) = session_click_surface_size() else {
        return Err(FenestraError::new(
            "renderer point autoclick has no active render surface size",
        ));
    };
    let Some(target) = rendered_click_target_at((x as f64, y as f64), width, height) else {
        return Err(FenestraError::new(format!(
            "renderer point autoclick did not hit a rendered target\npoint: {x}:{y}"
        )));
    };

    click_rendered_target(host, target, label);
    Ok(())
}

pub(in crate::host_window) fn click_rendered_target(
    host: &dyn SessionSurfaceHost,
    target: RenderedClickTarget,
    label: &str,
) {
    let result = SessionState::with_active_click_handler(|handler| {
        let Some(handler) = handler.borrow().clone() else {
            return Err(FenestraError::new(
                "renderer click has no active Activity click handler",
            ));
        };

        let handled = match &target {
            RenderedClickTarget::View(view_id) => handler.click_view_id(*view_id)?,
            RenderedClickTarget::FocusView(view_id) => handler.focus_view(*view_id)?,
            RenderedClickTarget::Preference(preference_key) => {
                handler.click_preference(preference_key)?
            }
            RenderedClickTarget::DialogButton {
                dialog_index,
                button_index,
            } => handler.click_dialog_button(*dialog_index, *button_index)?,
            RenderedClickTarget::DialogItem {
                dialog_index,
                item_index,
            } => handler.click_dialog_item(*dialog_index, *item_index)?,
            RenderedClickTarget::DialogSurface { .. } => 0,
            RenderedClickTarget::Point { x, y } => handler.click_touch(*x, *y)?,
        };
        let post_input_refresh = post_input_refresh_for_target(&target);
        let mut refresh = NativeRefreshResult::default();
        if handled != 0 {
            refresh = refresh_after_click(host, &handler, post_input_refresh)?;
        }

        Ok((handled, post_input_refresh, refresh))
    });

    match result {
        Ok((handled, post_input_refresh, refresh)) => {
            request_redraw_after_post_input(host, post_input_refresh);
            SessionState::with_last_click_result(|result| {
                *result.borrow_mut() = Some(NativeClickResult::Handled(handled != 0));
            });
            if crate::trace::enabled("click") {
                println!("{label}");
                print_click_target(target);
                println!("  handled: {}", handled != 0);
                print_refresh_result(&refresh);
                if let Some(overlays) = display_active_overlays() {
                    println!("  overlays: {overlays}");
                }
                if let Some(dialogs) = display_active_dialogs() {
                    println!("  dialogs: {dialogs}");
                }
                if let Some(cursors) = display_active_cursors() {
                    println!("  cursors: {cursors}");
                }
            }
        }
        Err(error) => {
            SessionState::with_last_click_result(|result| {
                *result.borrow_mut() = Some(NativeClickResult::Error(error.to_string()));
            });
            eprintln!("{label} failed");
            print_click_target_error(target);
            eprintln!("  error: {error}");
        }
    }
}

// cite: frameworks-base AbsListView.java#performLongPress
// cite: frameworks-base View.java#performLongClick
pub(in crate::host_window) fn long_click_rendered_target(
    host: &dyn SessionSurfaceHost,
    view_id: i32,
    label: &str,
) -> bool {
    let result = SessionState::with_active_click_handler(|handler| {
        let Some(handler) = handler.borrow().clone() else {
            return Err(FenestraError::new(
                "renderer long click has no active Activity click handler",
            ));
        };

        let handled = handler.long_click_view_id(view_id)?;
        let mut refresh = NativeRefreshResult::default();
        if handled != 0 {
            refresh = refresh_after_click(host, &handler, PostInputRefresh::ReadCommittedSurface)?;
        }

        Ok((handled, refresh))
    });

    match result {
        Ok((handled, refresh)) => {
            if handled != 0 {
                request_redraw_after_post_input(host, PostInputRefresh::ReadCommittedSurface);
            }
            SessionState::with_last_click_result(|result| {
                *result.borrow_mut() = Some(NativeClickResult::Handled(handled != 0));
            });
            if crate::trace::enabled("click") {
                println!("{label}");
                println!("  view id: {view_id}");
                println!("  handled: {}", handled != 0);
                print_refresh_result(&refresh);
            }
            handled != 0
        }
        Err(error) => {
            SessionState::with_last_click_result(|result| {
                *result.borrow_mut() = Some(NativeClickResult::Error(error.to_string()));
            });
            eprintln!("{label} failed");
            eprintln!("  view id: {view_id}");
            eprintln!("  error: {error}");
            false
        }
    }
}

pub(in crate::host_window) fn session_key_input(
    host: &dyn SessionSurfaceHost,
    characters: &str,
    key: InputKey,
) -> Result<()> {
    let handler = SessionState::with_active_click_handler(|handler| handler.borrow().clone())
        .ok_or_else(|| FenestraError::new("key event has no active Activity click handler"))?;

    let handled = handler.key_input(characters, key)?;
    if handled != 0 {
        refresh_after_click(host, &handler, PostInputRefresh::ReadCommittedSurface)?;
        request_redraw_after_post_input(host, PostInputRefresh::ReadCommittedSurface);
    }

    Ok(())
}

pub(in crate::host_window) fn scroll_active_surface(
    host: &dyn SessionSurfaceHost,
    delta_y: i32,
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> bool {
    match adjust_active_dialog_item_scroll(delta_y, point, surface_width, surface_height) {
        RenderScrollResult::ConsumedChanged => {
            host.request_redraw();
            return true;
        }
        RenderScrollResult::ConsumedUnchanged => return false,
        RenderScrollResult::NotConsumed => {}
    }

    match adjust_active_render_scroll(delta_y, surface_height) {
        RenderScrollResult::ConsumedChanged => {
            host.request_redraw();
            true
        }
        RenderScrollResult::ConsumedUnchanged | RenderScrollResult::NotConsumed => false,
    }
}

fn session_touch_hold(host: &dyn SessionSurfaceHost, x: u32, y: u32, hold_ms: u64) -> Result<()> {
    let Some((width, height)) = session_click_surface_size() else {
        return Err(FenestraError::new(
            "tap hold has no active render surface size",
        ));
    };
    let target = rendered_click_target_at((x as f64, y as f64), width, height);
    match target {
        Some(RenderedClickTarget::Point { x, y }) => {
            let handler =
                SessionState::with_active_click_handler(|handler| handler.borrow().clone())
                    .ok_or_else(|| {
                        FenestraError::new("tap hold has no active Activity click handler")
                    })?;
            let handled = handler.touch_hold(x, y, hold_ms)?;
            let mut refresh = NativeRefreshResult::default();
            if handled != 0 {
                refresh =
                    refresh_after_click(host, &handler, PostInputRefresh::DeferToScheduledFrame)?;
            }
            if crate::trace::enabled("click") {
                println!("Host automation tap hold");
                println!("  point: {x}:{y}");
                println!("  hold ms: {hold_ms}");
                println!("  handled: {}", handled != 0);
                print_refresh_result(&refresh);
            }
            Ok(())
        }
        Some(RenderedClickTarget::View(view_id)) => {
            // cite: frameworks-base AbsListView.java#performLongPress
            // cite: frameworks-base View.java#performLongClick
            let handler =
                SessionState::with_active_click_handler(|handler| handler.borrow().clone())
                    .ok_or_else(|| {
                        FenestraError::new("tap hold has no active Activity click handler")
                    })?;
            let handled = handler.long_click_view_id(view_id)?;
            let mut refresh = NativeRefreshResult::default();
            if handled != 0 {
                refresh =
                    refresh_after_click(host, &handler, PostInputRefresh::ReadCommittedSurface)?;
                request_redraw_after_post_input(host, PostInputRefresh::ReadCommittedSurface);
            }
            if crate::trace::enabled("click") {
                println!("Host automation tap hold");
                println!("  view id: {view_id}");
                println!("  hold ms: {hold_ms}");
                println!("  handled: {}", handled != 0);
                print_refresh_result(&refresh);
            }
            Ok(())
        }
        Some(_) => Err(FenestraError::new(format!(
            "tap hold only dispatches to runtime canvas or view targets\npoint: {x}:{y}\nnext missing primitive: View long-press dispatch"
        ))),
        None => Err(FenestraError::new(format!(
            "tap hold did not hit a rendered target\npoint: {x}:{y}"
        ))),
    }
}

pub(in crate::host_window) fn session_touch_swipe(
    host: &dyn SessionSurfaceHost,
    start: (u32, u32),
    end: (u32, u32),
    duration_ms: u64,
    steps: Option<u32>,
) -> Result<()> {
    let handler = SessionState::with_active_click_handler(|handler| handler.borrow().clone())
        .ok_or_else(|| FenestraError::new("swipe has no active Activity click handler"))?;

    let origin = layout_content_origin((f64::from(start.0), f64::from(start.1)));
    let in_layout = |point: (u32, u32)| {
        (
            (f64::from(point.0) - origin.0).max(0.0) as u32,
            (f64::from(point.1) - origin.1).max(0.0) as u32,
        )
    };
    let handled = handler.touch_swipe(in_layout(start), in_layout(end), duration_ms, steps)?;
    let mut refresh = NativeRefreshResult::default();
    if handled != 0 {
        refresh = refresh_after_click(host, &handler, PostInputRefresh::DeferToScheduledFrame)?;
    } else if let Some((width, height)) = session_click_surface_size() {
        // cite: frameworks-base ScrollView.java#onInterceptTouchEvent, onTouchEvent
        let delta_y = i64::from(start.1) - i64::from(end.1);
        let start = (f64::from(start.0), f64::from(start.1));
        scroll_active_surface(host, delta_y as i32, start, width, height);
    }
    if crate::trace::enabled("click") {
        println!("Host automation swipe");
        println!("  start: {}:{}", start.0, start.1);
        println!("  end: {}:{}", end.0, end.1);
        println!("  duration ms: {duration_ms}");
        println!("  handled: {}", handled != 0);
        print_refresh_result(&refresh);
    }

    Ok(())
}

pub(in crate::host_window) fn session_dispatch_host_input(
    host: &dyn SessionSurfaceHost,
    event: crate::input::HostInputEvent,
) -> Result<crate::input::InputDispatchOutcome> {
    let Some(handler) = SessionState::with_active_click_handler(|handler| handler.borrow().clone())
    else {
        return Ok(crate::input::InputDispatchOutcome::default());
    };
    let post_input_refresh = match &event {
        crate::input::HostInputEvent::PointerMove { .. }
        | crate::input::HostInputEvent::PointerHover { .. }
        | crate::input::HostInputEvent::PointerHoverExit { .. } => {
            PostInputRefresh::DeferToScheduledFrame
        }
        _ => PostInputRefresh::ReadCommittedSurface,
    };
    let outcome = handler.dispatch_host_input(event)?;
    if outcome.handled != 0 {
        let _ = refresh_after_click(host, &handler, post_input_refresh)?;
        request_redraw_after_post_input(host, post_input_refresh);
    }
    Ok(outcome)
}

pub(in crate::host_window) fn print_click_target(target: RenderedClickTarget) {
    match target {
        RenderedClickTarget::View(view_id) => println!("  view id: {view_id}"),
        RenderedClickTarget::FocusView(view_id) => {
            println!("  focus view id: {view_id}");
        }
        RenderedClickTarget::Preference(preference_key) => {
            println!("  preference key: {preference_key}");
        }
        RenderedClickTarget::DialogButton {
            dialog_index,
            button_index,
        } => {
            println!("  dialog index: {dialog_index}");
            println!("  button index: {button_index}");
        }
        RenderedClickTarget::DialogItem {
            dialog_index,
            item_index,
        } => {
            println!("  dialog index: {dialog_index}");
            println!("  item index: {item_index}");
        }
        RenderedClickTarget::DialogSurface { dialog_index } => {
            println!("  dialog index: {dialog_index}");
            println!("  dialog surface");
        }
        RenderedClickTarget::Point { x, y } => {
            println!("  point: {x}:{y}");
        }
    }
}

pub(in crate::host_window) fn print_click_target_error(target: RenderedClickTarget) {
    match target {
        RenderedClickTarget::View(view_id) => eprintln!("  view id: {view_id}"),
        RenderedClickTarget::FocusView(view_id) => eprintln!("  focus view id: {view_id}"),
        RenderedClickTarget::Preference(preference_key) => {
            eprintln!("  preference key: {preference_key}");
        }
        RenderedClickTarget::DialogButton {
            dialog_index,
            button_index,
        } => {
            eprintln!("  dialog index: {dialog_index}");
            eprintln!("  button index: {button_index}");
        }
        RenderedClickTarget::DialogItem {
            dialog_index,
            item_index,
        } => {
            eprintln!("  dialog index: {dialog_index}");
            eprintln!("  item index: {item_index}");
        }
        RenderedClickTarget::DialogSurface { dialog_index } => {
            eprintln!("  dialog index: {dialog_index}");
            eprintln!("  dialog surface");
        }
        RenderedClickTarget::Point { x, y } => {
            eprintln!("  point: {x}:{y}");
        }
    }
}

pub(in crate::host_window) fn refresh_after_click(
    _host: &dyn SessionSurfaceHost,
    handler: &ActivityClickHandler,
    post_input_refresh: PostInputRefresh,
) -> Result<NativeRefreshResult> {
    // cite: frameworks-base ViewRootImpl.java#scheduleTraversals, doTraversal
    let mut refresh = NativeRefreshResult::default();
    if post_input_refresh == PostInputRefresh::ReadCommittedSurface {
        let committed_refresh = apply_refreshed_surface(handler.read_surface()?)?;
        refresh.text_updates.extend(committed_refresh.text_updates);
        refresh.surface_changed = committed_refresh.surface_changed;
        refresh.structure_changed = committed_refresh.structure_changed;
    }
    schedule_post_input_idle_surface_refreshes(post_input_refresh);

    Ok(refresh)
}

fn request_redraw_after_post_input(
    host: &dyn SessionSurfaceHost,
    post_input_refresh: PostInputRefresh,
) {
    if post_input_refresh == PostInputRefresh::ReadCommittedSurface {
        host.request_redraw();
    }
}

fn post_input_refresh_for_target(target: &RenderedClickTarget) -> PostInputRefresh {
    match target {
        RenderedClickTarget::Point { .. } => PostInputRefresh::DeferToScheduledFrame,
        RenderedClickTarget::View(_)
        | RenderedClickTarget::FocusView(_)
        | RenderedClickTarget::Preference(_)
        | RenderedClickTarget::DialogButton { .. }
        | RenderedClickTarget::DialogItem { .. }
        | RenderedClickTarget::DialogSurface { .. } => PostInputRefresh::ReadCommittedSurface,
    }
}

pub(in crate::host_window) fn apply_refreshed_surface(
    next_surface: ActivitySurfaceState,
) -> Result<NativeRefreshResult> {
    let mut refresh = NativeRefreshResult::default();
    let Some((surface_width, surface_height)) =
        SessionState::with_active_render_surface_size(|size| *size.borrow())
    else {
        return Err(FenestraError::new(
            "refreshed Activity surface has no installed display size",
        ));
    };

    SessionState::with_active_render_surface(|surface| -> Result<()> {
        let mut surface = surface.borrow_mut();
        let Some(current_surface) = surface.as_ref() else {
            reset_active_dialog_item_scroll();
            crate::host_window::trace_activity_surface_bounds(
                "refreshed",
                surface_width,
                surface_height,
                &next_surface,
            );
            *surface = Some(next_surface);
            return Ok(());
        };
        refresh.surface_changed = current_surface != &next_surface;
        refresh.structure_changed =
            activity_surface_structure_changed(current_surface, &next_surface);
        let dialogs_changed = current_surface.dialogs != next_surface.dialogs;

        for element in &next_surface.text_elements {
            let Some(view_id) = element.view_id else {
                continue;
            };
            let old_text = current_surface
                .text_elements
                .iter()
                .find(|old| old.view_id == Some(view_id))
                .map(|old| old.text.as_str());
            if old_text == Some(element.text.as_str()) {
                continue;
            }

            refresh.text_updates.push(NativeTextUpdate {
                view_id,
                text: element.text.clone(),
            });
        }

        if dialogs_changed {
            reset_active_dialog_item_scroll();
        }
        crate::host_window::trace_activity_surface_bounds(
            "refreshed",
            surface_width,
            surface_height,
            &next_surface,
        );
        *surface = Some(next_surface);

        Ok(())
    })?;
    reconcile_active_render_scroll(surface_height);
    reconcile_active_dialog_item_scroll(surface_width, surface_height);
    dump_active_render_surface_if_requested()?;

    Ok(refresh)
}

pub(in crate::host_window) fn schedule_post_input_idle_surface_refreshes(
    post_input_refresh: PostInputRefresh,
) {
    // cite: frameworks-base ViewRootImpl.java#scheduleTraversals, doTraversal
    let refresh_count = match post_input_refresh {
        PostInputRefresh::ReadCommittedSurface => POST_CLICK_IDLE_REFRESH_LIMIT,
        PostInputRefresh::DeferToScheduledFrame => DEFERRED_INPUT_FRAME_DRIVE_LIMIT,
    };
    SessionState::with_pending_idle_surface_refreshes(|refreshes| {
        refreshes.set(refresh_count);
    });
}

pub(in crate::host_window) fn take_pending_idle_surface_refresh() -> bool {
    SessionState::with_pending_idle_surface_refreshes(|refreshes| {
        let remaining = refreshes.get();
        if remaining == 0 {
            return false;
        }

        refreshes.set(remaining - 1);
        true
    })
}

pub(in crate::host_window) fn pending_idle_surface_refreshes() -> usize {
    SessionState::with_pending_idle_surface_refreshes(|refreshes| refreshes.get())
}

pub(in crate::host_window) fn refresh_idle_render_surface() -> bool {
    take_pending_idle_surface_refresh()
}

fn activity_surface_structure_changed(
    current: &ActivitySurfaceState,
    next: &ActivitySurfaceState,
) -> bool {
    if current.text_elements != next.text_elements
        || current.overlays != next.overlays
        || current.dialogs != next.dialogs
    {
        return true;
    }

    if current.runtime_canvas_frames.len() != next.runtime_canvas_frames.len() {
        return true;
    }

    current
        .runtime_canvas_frames
        .iter()
        .zip(next.runtime_canvas_frames.iter())
        .any(|(current, next)| {
            current.width != next.width || current.height != next.height || current.ops != next.ops
        })
}

fn display_text_updates(updates: &[NativeTextUpdate]) -> String {
    updates
        .iter()
        .map(|update| format!("{} -> {:?}", update.view_id, update.text))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(in crate::host_window) fn print_refresh_result(refresh: &NativeRefreshResult) {
    if !refresh.text_updates.is_empty() {
        println!(
            "  text updates: {}",
            display_text_updates(&refresh.text_updates)
        );
    }
    if refresh.surface_changed || refresh.structure_changed || refresh.text_updates.is_empty() {
        println!("  surface changed: {}", refresh.surface_changed);
        println!("  structure changed: {}", refresh.structure_changed);
    }
}

pub(in crate::host_window) fn display_active_overlays() -> Option<String> {
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let surface = surface.as_ref()?;
        if surface.overlays.is_empty() {
            return None;
        }

        let overlays = surface
            .overlays
            .iter()
            .flat_map(|overlay| overlay.items.iter())
            .map(|item| format!("{} -> {:?}", item.item_id, item.text))
            .collect::<Vec<_>>();

        if overlays.is_empty() {
            None
        } else {
            Some(overlays.join(", "))
        }
    })
}

pub(in crate::host_window) fn display_active_dialogs() -> Option<String> {
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let surface = surface.as_ref()?;
        let dialogs = surface
            .dialogs
            .iter()
            .map(|dialog| {
                let title = dialog.title.as_deref().unwrap_or("");
                let buttons = dialog
                    .buttons
                    .iter()
                    .map(|button| button.text.as_str())
                    .collect::<Vec<_>>()
                    .join("|");
                let items = dialog
                    .items
                    .iter()
                    .map(|item| item.text.as_str())
                    .collect::<Vec<_>>()
                    .join("|");
                format!(
                    "title={title:?} layouts={:?} elements={} items={items:?} buttons={buttons:?}",
                    dialog.content_layouts,
                    dialog.text_elements.len()
                )
            })
            .collect::<Vec<_>>();

        if dialogs.is_empty() {
            None
        } else {
            Some(dialogs.join(", "))
        }
    })
}

pub(in crate::host_window) fn display_active_cursors() -> Option<String> {
    SessionState::with_active_render_surface(|surface| {
        let surface = surface.borrow();
        let surface = surface.as_ref()?;
        let cursors = surface
            .text_elements
            .iter()
            .filter_map(|element| {
                let view_id = element.view_id?;
                let cursor = element.cursor.as_ref()?;
                Some(format!(
                    "{} -> {}..{} visible={}",
                    view_id, cursor.selection_start, cursor.selection_end, cursor.visible
                ))
            })
            .collect::<Vec<_>>();

        if cursors.is_empty() {
            None
        } else {
            Some(cursors.join(", "))
        }
    })
}

pub(in crate::host_window) fn apply_runtime_frame_interval(interval_nanos: i64) -> Result<()> {
    let Some(handler) = SessionState::with_active_click_handler(|handler| handler.borrow().clone())
    else {
        return Ok(());
    };
    handler.set_frame_interval(interval_nanos)
}

pub(in crate::host_window) fn initialize_automation_frame_pacer(interval_nanos: i64) {
    SessionState::with_automation_frame_pacer(|pacer| {
        *pacer.borrow_mut() = Some((FrameClock::new(interval_nanos), Instant::now()));
    });
}

pub(in crate::host_window) fn drive_session_frame_paced(
    host: &dyn SessionSurfaceHost,
) -> Result<bool> {
    let pace = SessionState::with_automation_frame_pacer(|pacer| {
        let mut pacer = pacer.borrow_mut();
        match pacer.as_mut() {
            Some((clock, started_at)) => clock.poll(started_at.elapsed().as_nanos() as i64),
            None => Some(crate::frame_clock::FramePace {
                elapsed_intervals: 1,
            }),
        }
    });
    let Some(pace) = pace else {
        return Ok(true);
    };

    drive_session_frame(host, pace.skipped_intervals())
}

pub(in crate::host_window) fn drive_session_frame(
    host: &dyn SessionSurfaceHost,
    skipped_intervals: i64,
) -> Result<bool> {
    let Some(handler) = SessionState::with_active_click_handler(|handler| handler.borrow().clone())
    else {
        return Ok(false);
    };

    let outcome = handler.drive_frame(skipped_intervals)?;
    SessionState::with_next_wake_delay_ms(|cell| cell.set(outcome.next_wake_delay_millis));
    SessionState::with_main_thread_idle(|cell| cell.set(outcome.main_thread_idle));
    SessionState::with_session_finished(|cell| cell.set(outcome.session_finished));
    if let Some(surface) = outcome.surface {
        let refresh = apply_refreshed_surface(surface)?;
        if refresh.surface_changed {
            host.request_redraw();
        }
    }

    Ok(outcome.wants_more_frames)
}

pub(in crate::host_window) fn session_finished() -> bool {
    SessionState::with_session_finished(Cell::get)
}

pub(in crate::host_window) fn idle_wake_seconds(base_wake_seconds: f64) -> f64 {
    // cite: frameworks-base ViewRootImpl.java#scheduleTraversals
    // cite: androidx AndroidUiDispatcher.android.kt#postFrameCallback
    if pending_idle_surface_refreshes() > 0 {
        return base_wake_seconds;
    }

    match SessionState::with_next_wake_delay_ms(|cell| cell.get()) {
        Some(0) => base_wake_seconds,
        Some(delay_ms) => {
            ((delay_ms as f64) / 1000.0).clamp(base_wake_seconds, MAX_IDLE_WAKE_SECONDS)
        }
        None => MAX_IDLE_WAKE_SECONDS,
    }
}

pub(in crate::host_window) fn should_autoclose(
    started_at: Instant,
    autoclose_after: Option<Duration>,
) -> bool {
    match autoclose_after {
        Some(limit) => started_at.elapsed() >= limit,
        None => false,
    }
}

pub(in crate::host_window) fn automation_interactive_input() -> Result<bool> {
    let value = match env::var("AESOP_FENESTRA_AUTOMATION_INTERACTIVE") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => return Ok(false),
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_AUTOMATION_INTERACTIVE",
                error,
            ));
        }
    };

    Ok(value == "1" || value.eq_ignore_ascii_case("true"))
}

pub(in crate::host_window) fn autoclose_after() -> Result<Option<Duration>> {
    let value = match env::var("AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => return Ok(None),
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS",
                error,
            ));
        }
    };
    let millis = value.parse::<u64>().map_err(|error| {
        FenestraError::with_source(
            format!("AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS is not a valid millisecond value: {value}"),
            error,
        )
    })?;

    Ok(Some(Duration::from_millis(millis)))
}

pub(in crate::host_window) fn save_screenshot_png(png: &[u8]) -> Result<Option<PathBuf>> {
    let Some(dir) = SessionState::with_screenshot_dir(|dir| dir.borrow().clone()) else {
        return Ok(None);
    };

    let path = dir.save(&screenshot_file_name(), png)?;

    Ok(Some(path))
}

fn screenshot_file_name() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_millis())
        .unwrap_or(0);

    format!("Screenshot_{millis}.png")
}

pub(in crate::host_window) fn automation_script_from_env() -> Result<
    Option<(
        AutomationScript,
        Option<PathBuf>,
        Option<PathBuf>,
        Option<PathBuf>,
        Option<PathBuf>,
        Option<PathBuf>,
    )>,
> {
    runner_script_from_env()
}

struct SessionAutomationHost<'a>(&'a dyn SessionLoopHost);

impl AutomationHost for SessionAutomationHost<'_> {
    fn is_alive(&self) -> bool {
        self.0.is_alive()
    }
    fn pump_events(&self, wake_seconds: f64) -> Result<()> {
        self.0.pump_events(wake_seconds)
    }
    fn pump_once(&self, wake_seconds: f64) -> Result<()> {
        pump_session_once(self.0, wake_seconds)
    }
    fn pump_until(&self, wake_seconds: f64, deadline: Instant) -> Result<()> {
        pump_session_until(self.0, wake_seconds, deadline)
    }
    fn apply_frame_interval(&self, interval_nanos: i64) -> Result<()> {
        apply_runtime_frame_interval(interval_nanos)
    }
    fn initialize_frame_pacer(&self, interval_nanos: i64) {
        initialize_automation_frame_pacer(interval_nanos)
    }
    fn drive_frame_paced(&self) -> Result<bool> {
        drive_session_frame_paced(self.0)
    }
    fn drive_frame_for_wait(&self) -> Result<()> {
        // cite: frameworks-base ViewRootImpl.java#scheduleTraversals, doTraversal
        if refresh_idle_render_surface() {
            let _ = drive_session_frame(self.0, 0)?;
            return Ok(());
        }
        let _ = drive_session_frame_paced(self.0)?;
        Ok(())
    }
    fn is_idle(&self) -> bool {
        SESSION.with(|s| s.main_thread_idle.get()) && pending_idle_surface_refreshes() == 0
    }
    fn active_surface(&self) -> Option<ActivitySurfaceState> {
        SESSION.with(|s| s.active_render_surface.borrow().clone())
    }
    fn scrolled_active_surface(&self) -> Option<(u32, u32, ActivitySurfaceState)> {
        let (width, height) = SESSION.with(|s| *s.active_render_surface_size.borrow())?;
        let surface = SESSION.with(|s| s.active_render_surface.borrow().clone())?;
        Some((
            width,
            height,
            scrolled_render_surface(&surface, width, height),
        ))
    }
    fn click_surface_size(&self) -> Option<(u32, u32)> {
        session_click_surface_size()
    }
    fn tap_point(&self, x: u32, y: u32, hold_ms: u64) -> Result<()> {
        if hold_ms > 0 {
            session_touch_hold(self.0, x, y, hold_ms)
        } else {
            click_rendered_point(self.0, x, y, "Host automation tap")
        }
    }
    fn swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<()> {
        session_touch_swipe(self.0, start, end, duration_ms, steps)
    }
    fn scroll(&self, delta_y: i32, point: (f64, f64), width: u32, height: u32) -> Result<bool> {
        crate::host_window::layout_touch::scroll_at(self.0, delta_y, point, width, height)
    }
    fn key_input(&self, characters: &str, key: InputKey) -> Result<()> {
        session_key_input(self.0, characters, key)
    }
    fn dispatch_host_input(
        &self,
        event: crate::input::HostInputEvent,
    ) -> Result<crate::input::InputDispatchOutcome> {
        session_dispatch_host_input(self.0, event)
    }
    fn screenshot(&self, path: &Path) -> Result<()> {
        screenshot_active_surface(path)
    }
    fn dump_ui(&self, path: Option<&Path>) -> Result<()> {
        dump_active_surface_ui(path)
    }
    fn dump_bounds(&self) {
        dump_active_surface_bounds()
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::host_window) fn run_automation_script(
    host: &dyn SessionLoopHost,
    script: AutomationScript,
    autoclose_after: Option<Duration>,
    interval_nanos: i64,
    log_path: Option<PathBuf>,
    opcode_log_path: Option<PathBuf>,
    usage_log_path: Option<PathBuf>,
    render_log_path: Option<PathBuf>,
    method_log_path: Option<PathBuf>,
) -> Result<()> {
    runner_run_script(
        &SessionAutomationHost(host),
        script,
        autoclose_after,
        interval_nanos,
        log_path,
        opcode_log_path,
        usage_log_path,
        render_log_path,
        method_log_path,
    )
}

#[cfg(test)]
fn active_surface_contains_text(needle: &str) -> bool {
    let surface = SESSION.with(|s| s.active_render_surface.borrow().clone());
    crate::automation::runner::surface_contains_text(surface.as_ref(), needle)
}

fn screenshot_active_surface(path: &Path) -> Result<()> {
    let Some((width, height)) =
        SessionState::with_active_render_surface_size(|size| *size.borrow())
    else {
        return Err(FenestraError::new(
            "automation screenshot has no active render surface size",
        ));
    };
    let Some(surface) =
        SessionState::with_active_render_surface(|surface| surface.borrow().clone())
    else {
        return Err(FenestraError::new(
            "automation screenshot has no active render surface",
        ));
    };
    let surface = scrolled_render_surface(&surface, width, height);
    let image = skia_renderer::render_surface_state(width, height, &surface)?;
    fs::write(path, &image.png).map_err(|error| {
        FenestraError::with_source(
            format!("failed to write automation screenshot `{}`", path.display()),
            error,
        )
    })
}

pub(in crate::host_window) fn dump_active_surface_bounds() {
    let size = SessionState::with_active_render_surface_size(|size| *size.borrow());
    let surface = SessionState::with_active_render_surface(|surface| surface.borrow().clone());
    if let (Some((width, height)), Some(surface)) = (size, surface) {
        let surface = scrolled_render_surface(&surface, width, height);
        crate::host_window::trace_activity_surface_bounds(
            "automation dump",
            width,
            height,
            &surface,
        );
        crate::host_window::trace_activity_surface_runtime_canvas_ops("automation dump", &surface);
    }
}

pub(in crate::host_window) fn active_surface_ui_dump() -> Option<String> {
    let (width, height) = SessionState::with_active_render_surface_size(|size| *size.borrow())?;
    let surface = SessionState::with_active_render_surface(|surface| surface.borrow().clone())?;
    let surface = scrolled_render_surface(&surface, width, height);
    let (package, _activity) =
        SessionState::with_active_render_identity(|identity| identity.borrow().clone())
            .unwrap_or_else(|| ("unknown".to_owned(), "unknown".to_owned()));
    Some(crate::host_window::activity_surface_ui_dump(
        width, height, &package, &surface,
    ))
}

pub(in crate::host_window) fn dump_active_surface_ui(path: Option<&Path>) -> Result<()> {
    let Some(dump) = active_surface_ui_dump() else {
        return Ok(());
    };
    match path {
        Some(path) => fs::write(path, &dump).map_err(|error| {
            FenestraError::with_source(
                format!("failed to write UI dump to `{}`", path.display()),
                error,
            )
        }),
        None => {
            print!("{dump}");
            Ok(())
        }
    }
}

pub(in crate::host_window) fn pump_session_until(
    host: &dyn SessionLoopHost,
    wake_seconds: f64,
    deadline: Instant,
) -> Result<()> {
    while host.is_alive() && Instant::now() < deadline {
        pump_session_once(host, wake_seconds)?;
    }
    Ok(())
}

pub(in crate::host_window) fn pump_session_once(
    host: &dyn SessionLoopHost,
    wake_seconds: f64,
) -> Result<()> {
    host.pump_events(wake_seconds)?;
    let _ = refresh_idle_render_surface();
    let _ = drive_session_frame_paced(host)?;
    host.after_pump()?;
    Ok(())
}

pub(in crate::host_window) fn drain_idle_surface_refreshes(
    host: &dyn SessionSurfaceHost,
) -> Result<()> {
    if SessionState::with_active_click_handler(|handler| handler.borrow().is_none()) {
        return Ok(());
    }

    let mut refresh_count = 0usize;
    while take_pending_idle_surface_refresh() {
        // cite: frameworks-base ViewRootImpl.java#scheduleTraversals, doTraversal
        let wants_more_frames = drive_session_frame(host, 0)?;
        refresh_count = refresh_count.saturating_add(1);

        if !wants_more_frames {
            break;
        }
    }

    if refresh_count > 0 {
        crate::trace::event(
            "ui",
            format!("host autoclick drained {refresh_count} idle surface refreshes"),
        );
    }

    Ok(())
}

pub(in crate::host_window) fn auto_click_target_error_detail(
    target: RenderedClickTarget,
) -> String {
    match target {
        RenderedClickTarget::View(view_id) => format!("view id: {view_id}"),
        RenderedClickTarget::FocusView(view_id) => format!("focus view id: {view_id}"),
        RenderedClickTarget::Preference(preference_key) => {
            format!("preference key: {preference_key}")
        }
        RenderedClickTarget::DialogButton {
            dialog_index,
            button_index,
        } => format!("dialog index: {dialog_index}\nbutton index: {button_index}"),
        RenderedClickTarget::DialogItem {
            dialog_index,
            item_index,
        } => format!("dialog index: {dialog_index}\nitem index: {item_index}"),
        RenderedClickTarget::DialogSurface { dialog_index } => {
            format!("dialog index: {dialog_index}\ndialog surface")
        }
        RenderedClickTarget::Point { x, y } => format!("point: {x}:{y}"),
    }
}

pub(in crate::host_window) fn perform_session_auto_click_target(
    host: &dyn SessionSurfaceHost,
    target: RenderedClickTarget,
) -> Result<()> {
    SessionState::with_last_click_result(|result| {
        *result.borrow_mut() = None;
    });

    match &target {
        RenderedClickTarget::View(view_id) => {
            click_rendered_view(host, *view_id, "Host renderer autoclick");
        }
        RenderedClickTarget::Point { x, y } => {
            click_rendered_point(host, *x, *y, "Host renderer autoclick")?;
        }
        _ => {
            click_rendered_target(host, target.clone(), "Host renderer autoclick");
        }
    }

    let result = SessionState::with_last_click_result(|result| result.borrow_mut().take());
    match result {
        Some(NativeClickResult::Handled(_)) => Ok(()),
        Some(NativeClickResult::Error(error)) => Err(FenestraError::new(format!(
            "host autoclick failed\n{}\nerror: {error}",
            auto_click_target_error_detail(target)
        ))),
        None => Err(FenestraError::new(format!(
            "host autoclick did not reach target/action\n{}",
            auto_click_target_error_detail(target)
        ))),
    }
}

pub(in crate::host_window) fn perform_session_auto_clicks(
    host: &dyn SessionSurfaceHost,
    targets: &[RenderedClickTarget],
) -> Result<()> {
    for target in targets {
        perform_session_auto_click_target(host, target.clone())?;
        drain_idle_surface_refreshes(host)?;
    }

    Ok(())
}

pub(in crate::host_window) fn auto_click_targets() -> Result<Vec<RenderedClickTarget>> {
    let ordered_targets = ordered_auto_click_targets()?;
    let view_ids = auto_click_view_ids()?;
    let dialog_buttons = auto_click_dialog_buttons()?;

    if let Some(targets) = ordered_targets {
        if !view_ids.is_empty() || !dialog_buttons.is_empty() {
            return Err(FenestraError::new(
                    "set either AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS or the legacy autoclick env vars, not both",
                ));
        }

        return Ok(targets);
    }

    let mut targets = Vec::new();
    targets.extend(view_ids.into_iter().map(RenderedClickTarget::View));
    targets.extend(
        dialog_buttons
            .into_iter()
            .map(
                |(dialog_index, button_index)| RenderedClickTarget::DialogButton {
                    dialog_index,
                    button_index,
                },
            ),
    );

    Ok(targets)
}

fn ordered_auto_click_targets() -> Result<Option<Vec<RenderedClickTarget>>> {
    let value = match env::var("AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => return Ok(None),
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
                error,
            ));
        }
    };
    let value = value.trim();

    if value.is_empty() {
        return Err(FenestraError::new(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS is empty",
        ));
    }

    let mut targets = Vec::new();
    for item in value.split(',') {
        targets.push(parse_auto_click_target(item.trim())?);
    }

    Ok(Some(targets))
}

fn parse_auto_click_target(value: &str) -> Result<RenderedClickTarget> {
    if value.is_empty() {
        return Err(FenestraError::new(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS contains an empty target",
        ));
    }

    let Some((kind, argument)) = value.split_once(':') else {
        return Err(FenestraError::new(format!(
                "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS target must use view:id, preference:runtime-key, dialog:dialog_index:button_index, dialog-item:dialog_index:item_index, or point:x:y: {value}"
            )));
    };

    match kind {
        "view" => Ok(RenderedClickTarget::View(
            parse_positive_auto_click_view_id("AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS", argument)?,
        )),
        "preference" => parse_auto_click_preference_target(argument),
        "dialog" => parse_auto_click_dialog_target(argument),
        "dialog-item" => parse_auto_click_dialog_item_target(argument),
        "point" => parse_auto_click_point_target(argument),
        _ => Err(FenestraError::new(format!(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS contains unsupported target kind: {kind}"
        ))),
    }
}

fn parse_auto_click_preference_target(value: &str) -> Result<RenderedClickTarget> {
    if value.is_empty() {
        return Err(FenestraError::new(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS preference target is empty",
        ));
    }

    Ok(RenderedClickTarget::Preference(value.to_owned()))
}

fn parse_auto_click_dialog_target(value: &str) -> Result<RenderedClickTarget> {
    let Some((dialog_index, button_index)) = value.split_once(':') else {
        return Err(FenestraError::new(format!(
                "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS dialog target must use dialog:dialog_index:button_index: dialog:{value}"
            )));
    };
    let dialog_index = parse_auto_click_dialog_button_index(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
        "dialog index",
        dialog_index.trim(),
    )?;
    let button_index = parse_auto_click_dialog_button_index(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
        "button index",
        button_index.trim(),
    )?;

    Ok(RenderedClickTarget::DialogButton {
        dialog_index,
        button_index,
    })
}

fn parse_auto_click_dialog_item_target(value: &str) -> Result<RenderedClickTarget> {
    let Some((dialog_index, item_index)) = value.split_once(':') else {
        return Err(FenestraError::new(format!(
                "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS dialog item target must use dialog-item:dialog_index:item_index: dialog-item:{value}"
            )));
    };
    let dialog_index = parse_auto_click_dialog_button_index(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
        "dialog index",
        dialog_index.trim(),
    )?;
    let item_index = parse_auto_click_dialog_button_index(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
        "item index",
        item_index.trim(),
    )?;

    Ok(RenderedClickTarget::DialogItem {
        dialog_index,
        item_index,
    })
}

fn parse_auto_click_point_target(value: &str) -> Result<RenderedClickTarget> {
    let Some((x, y)) = value.split_once(':') else {
        return Err(FenestraError::new(format!(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS point target must use point:x:y: point:{value}"
        )));
    };
    let x = parse_auto_click_point_coordinate(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
        "x",
        x.trim(),
    )?;
    let y = parse_auto_click_point_coordinate(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS",
        "y",
        y.trim(),
    )?;

    Ok(RenderedClickTarget::Point { x, y })
}

fn parse_auto_click_point_coordinate(env_name: &str, label: &str, value: &str) -> Result<u32> {
    if value.is_empty() {
        return Err(FenestraError::new(format!(
            "{env_name} contains an empty {label} coordinate"
        )));
    }

    value.parse::<u32>().map_err(|error| {
        FenestraError::with_source(
            format!("{env_name} contains an invalid {label} coordinate: {value}"),
            error,
        )
    })
}

fn auto_click_view_ids() -> Result<Vec<i32>> {
    let single_value = match env::var("AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_ID") {
        Ok(value) => Some(value),
        Err(env::VarError::NotPresent) => None,
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_ID",
                error,
            ));
        }
    };
    let sequence_value = match env::var("AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_IDS") {
        Ok(value) => Some(value),
        Err(env::VarError::NotPresent) => None,
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_IDS",
                error,
            ));
        }
    };

    if single_value.is_some() && sequence_value.is_some() {
        return Err(FenestraError::new(
                "set only one autoclick env var: AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_ID or AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_IDS",
            ));
    }

    if let Some(value) = single_value {
        return Ok(vec![parse_positive_auto_click_view_id(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_ID",
            &value,
        )?]);
    }

    let Some(value) = sequence_value else {
        return Ok(Vec::new());
    };

    if value.trim().is_empty() {
        return Err(FenestraError::new(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_IDS is empty",
        ));
    }

    let mut view_ids = Vec::new();
    for item in value.split(',') {
        view_ids.push(parse_positive_auto_click_view_id(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_IDS",
            item.trim(),
        )?);
    }

    Ok(view_ids)
}

fn parse_positive_auto_click_view_id(env_name: &str, value: &str) -> Result<i32> {
    if value.is_empty() {
        return Err(FenestraError::new(format!(
            "{env_name} contains an empty view id"
        )));
    }

    let view_id = parse_view_id(value).map_err(|error| {
        FenestraError::with_source(
            format!("{env_name} contains an invalid view id: {value}"),
            error,
        )
    })?;

    if view_id <= 0 {
        return Err(FenestraError::new(format!(
            "{env_name} view ids must be positive: {view_id}"
        )));
    }

    Ok(view_id)
}

fn auto_click_dialog_buttons() -> Result<Vec<(usize, usize)>> {
    let value = match env::var("AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => return Ok(Vec::new()),
        Err(error) => {
            return Err(FenestraError::with_source(
                "failed to read AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON",
                error,
            ));
        }
    };
    let value = value.trim();

    if value.is_empty() {
        return Err(FenestraError::new(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON is empty",
        ));
    }

    let Some((dialog_index, button_index)) = value.split_once(':') else {
        return Err(FenestraError::new(
            "AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON must use dialog_index:button_index",
        ));
    };
    let dialog_index = parse_auto_click_dialog_button_index(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON",
        "dialog index",
        dialog_index.trim(),
    )?;
    let button_index = parse_auto_click_dialog_button_index(
        "AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON",
        "button index",
        button_index.trim(),
    )?;

    Ok(vec![(dialog_index, button_index)])
}

fn parse_auto_click_dialog_button_index(env_name: &str, label: &str, value: &str) -> Result<usize> {
    if value.is_empty() {
        return Err(FenestraError::new(format!(
            "{env_name} contains an empty {label}"
        )));
    }

    value.parse::<usize>().map_err(|error| {
        FenestraError::with_source(
            format!("{env_name} contains an invalid {label}: {value}"),
            error,
        )
    })
}

fn parse_view_id(value: &str) -> std::result::Result<i32, std::num::ParseIntError> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        i32::from_str_radix(hex, 16)
    } else {
        value.parse::<i32>()
    }
}

#[cfg(test)]
mod scheduled_surface_tests {
    use std::rc::Rc;

    use super::*;
    use crate::host_window::layout_touch::{LayoutTouch, TouchPointer};
    use crate::host_window::{ActivityHostBridge, FrameDriveOutcome};
    use crate::input::{HostInputEvent, InputDispatchOutcome, PointerToolType};

    struct TestHost {
        redraws: Cell<usize>,
    }

    #[derive(Default)]
    struct TestCallbacks {
        read_surface_calls: Cell<usize>,
        drive_frame_calls: Cell<usize>,
        clicked_views: RefCell<Vec<i32>>,
        long_clicked_views: RefCell<Vec<i32>>,
        inputs: RefCell<Vec<HostInputEvent>>,
        up_is_handled: bool,
    }

    impl SessionSurfaceHost for TestHost {
        fn request_redraw(&self) {
            self.redraws.set(self.redraws.get() + 1);
        }
    }

    impl ActivityHostBridge for TestCallbacks {
        fn click_view_id(&self, view_id: i32) -> Result<i32> {
            self.clicked_views.borrow_mut().push(view_id);
            Ok(1)
        }

        fn long_click_view_id(&self, view_id: i32) -> Result<i32> {
            self.long_clicked_views.borrow_mut().push(view_id);
            Ok(1)
        }

        fn dispatch_host_input(&self, event: HostInputEvent) -> Result<InputDispatchOutcome> {
            let handled = match event {
                HostInputEvent::PointerUp { .. } => self.up_is_handled,
                _ => true,
            };
            self.inputs.borrow_mut().push(event);
            Ok(InputDispatchOutcome {
                handled: i32::from(handled),
                ..InputDispatchOutcome::default()
            })
        }

        fn click_preference(&self, _key: &str) -> Result<i32> {
            Ok(1)
        }

        fn click_touch(&self, _x: u32, _y: u32) -> Result<i32> {
            Ok(1)
        }

        fn touch_hold(&self, _x: u32, _y: u32, _hold_ms: u64) -> Result<i32> {
            Ok(1)
        }

        fn touch_swipe(
            &self,
            _start: (u32, u32),
            _end: (u32, u32),
            _duration_ms: u64,
            _steps: Option<u32>,
        ) -> Result<i32> {
            Ok(1)
        }

        fn click_dialog_button(&self, _dialog_index: usize, _button_index: usize) -> Result<i32> {
            Ok(1)
        }

        fn click_dialog_item(&self, _dialog_index: usize, _item_index: usize) -> Result<i32> {
            Ok(1)
        }

        fn focus_view(&self, _view_id: i32) -> Result<i32> {
            Ok(1)
        }

        fn key_input(&self, _characters: &str, _key: InputKey) -> Result<i32> {
            Ok(1)
        }

        fn read_surface(&self) -> Result<ActivitySurfaceState> {
            self.read_surface_calls
                .set(self.read_surface_calls.get() + 1);
            Ok(test_surface("read"))
        }

        fn set_frame_interval(&self, _frame_interval_nanos: i64) -> Result<()> {
            Ok(())
        }

        fn drive_frame(&self, _skipped_intervals: i64) -> Result<FrameDriveOutcome> {
            self.drive_frame_calls.set(self.drive_frame_calls.get() + 1);
            Ok(FrameDriveOutcome {
                surface: Some(test_surface("driven")),
                wants_more_frames: false,
                main_thread_idle: true,
                next_wake_delay_millis: None,
                session_finished: false,
            })
        }
    }

    #[test]
    fn aosp_viewroot_scheduletraversals_refresh_after_click_defers_surface_read_to_frame() {
        reset_scheduled_surface_test_state();
        let host = TestHost {
            redraws: Cell::new(0),
        };
        let callbacks = Rc::new(TestCallbacks {
            read_surface_calls: Cell::new(0),
            drive_frame_calls: Cell::new(0),
            ..TestCallbacks::default()
        });
        let handler =
            ActivityClickHandler::new(Rc::clone(&callbacks) as Rc<dyn ActivityHostBridge>);

        let refresh = refresh_after_click(&host, &handler, PostInputRefresh::DeferToScheduledFrame)
            .expect("post-click refresh should defer");

        assert_eq!(callbacks.read_surface_calls.get(), 0);
        assert_eq!(callbacks.drive_frame_calls.get(), 0);
        assert_eq!(
            pending_idle_surface_refreshes(),
            DEFERRED_INPUT_FRAME_DRIVE_LIMIT
        );
        assert!(refresh.text_updates.is_empty());
        assert!(!refresh.surface_changed);
        assert!(!refresh.structure_changed);
        reset_scheduled_surface_test_state();
    }

    #[test]
    fn aosp_viewroot_scheduletraversals_refresh_after_click_reads_committed_surface_without_frame()
    {
        reset_scheduled_surface_test_state();
        let host = TestHost {
            redraws: Cell::new(0),
        };
        let callbacks = Rc::new(TestCallbacks {
            read_surface_calls: Cell::new(0),
            drive_frame_calls: Cell::new(0),
            ..TestCallbacks::default()
        });
        let handler =
            ActivityClickHandler::new(Rc::clone(&callbacks) as Rc<dyn ActivityHostBridge>);
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(test_surface("old"));
        });

        let refresh = refresh_after_click(&host, &handler, PostInputRefresh::ReadCommittedSurface)
            .expect("post-click refresh should read");

        assert_eq!(callbacks.read_surface_calls.get(), 1);
        assert_eq!(callbacks.drive_frame_calls.get(), 0);
        assert_eq!(
            pending_idle_surface_refreshes(),
            POST_CLICK_IDLE_REFRESH_LIMIT
        );
        assert!(refresh.surface_changed);
        assert!(!refresh.structure_changed);
        SessionState::with_active_render_surface(|surface| {
            let surface = surface.borrow();
            assert_eq!(
                surface.as_ref().map(|surface| surface.message.as_str()),
                Some("read")
            );
        });
        reset_scheduled_surface_test_state();
    }

    #[test]
    fn aosp_viewroot_scheduletraversals_deferred_input_does_not_redraw_before_frame_commit() {
        reset_scheduled_surface_test_state();
        let host = TestHost {
            redraws: Cell::new(0),
        };

        request_redraw_after_post_input(&host, PostInputRefresh::DeferToScheduledFrame);
        assert_eq!(host.redraws.get(), 0);

        request_redraw_after_post_input(&host, PostInputRefresh::ReadCommittedSurface);
        assert_eq!(host.redraws.get(), 1);
        reset_scheduled_surface_test_state();
    }

    #[test]
    fn aosp_viewroot_dotraversal_drive_session_frame_commits_changed_surface() {
        reset_scheduled_surface_test_state();
        let host = TestHost {
            redraws: Cell::new(0),
        };
        let callbacks = Rc::new(TestCallbacks {
            read_surface_calls: Cell::new(0),
            drive_frame_calls: Cell::new(0),
            ..TestCallbacks::default()
        });
        let handler =
            ActivityClickHandler::new(Rc::clone(&callbacks) as Rc<dyn ActivityHostBridge>);
        let _guard = ActiveClickHandlerGuard::install(Some(handler));

        let wants_more = drive_session_frame(&host, 0).expect("frame drive should commit surface");

        assert!(!wants_more);
        assert_eq!(callbacks.drive_frame_calls.get(), 1);
        assert_eq!(callbacks.read_surface_calls.get(), 0);
        assert_eq!(host.redraws.get(), 0);
        SessionState::with_active_render_surface(|surface| {
            let surface = surface.borrow();
            assert_eq!(
                surface.as_ref().map(|surface| surface.message.as_str()),
                Some("driven")
            );
        });
        reset_scheduled_surface_test_state();
    }

    // cite: frameworks-base ViewGroup.java#dispatchTouchEvent, onInterceptTouchEvent
    // cite: frameworks-base View.java#onTouchEvent
    #[test]
    fn a_press_on_a_button_reaches_the_app_and_clicks_only_if_no_group_took_it() {
        for (up_is_handled, expected_clicks) in [(true, vec![]), (false, vec![7])] {
            let (host, callbacks, _guard) = button_under_the_pointer(TestCallbacks {
                up_is_handled,
                ..TestCallbacks::default()
            });
            let button = RenderedClickTarget::View(7);
            let motion = InteractivePointerMotionState::new();
            let touch =
                LayoutTouch::pressed(&host, (50.0, 100.0), Some(&button), FINGER).expect("press");
            touch.moved(&host, (50.0, 120.0), FINGER).expect("move");
            assert!(touch
                .released(&host, (50.0, 130.0), motion, Some(&button), FINGER)
                .expect("release"));

            let sent: Vec<_> = callbacks
                .inputs
                .borrow()
                .iter()
                .map(|event| match event {
                    HostInputEvent::PointerDown {
                        y,
                        on_projected_target,
                        ..
                    } => ("down", *y, *on_projected_target),
                    HostInputEvent::PointerMove { y, .. } => ("move", *y, false),
                    HostInputEvent::PointerUp { y, .. } => ("up", *y, false),
                    other => panic!("unexpected input: {other:?}"),
                })
                .collect();
            assert_eq!(
                sent,
                [
                    ("down", 100.0, true),
                    ("move", 120.0, false),
                    ("up", 130.0, false),
                ]
            );
            assert_eq!(*callbacks.clicked_views.borrow(), expected_clicks);
        }
        reset_scheduled_surface_test_state();
    }

    // cite: frameworks-base View.java#onTouchEvent, CheckForLongPress, mHasPerformedLongPress
    // cite: frameworks-base ViewConfiguration.java#DEFAULT_LONG_PRESS_TIMEOUT
    #[test]
    fn a_hold_long_clicks_while_the_button_is_down_and_then_does_not_click() {
        for (moved_beyond_slop, long_clicks, clicks) in
            [(false, vec![7], vec![]), (true, vec![], vec![7])]
        {
            let (host, callbacks, _guard) = button_under_the_pointer(TestCallbacks::default());
            let button = RenderedClickTarget::View(7);
            let mut motion = InteractivePointerMotionState::new();
            motion.moved_beyond_slop = moved_beyond_slop;
            let mut touch =
                LayoutTouch::pressed(&host, (50.0, 100.0), Some(&button), FINGER).expect("press");
            touch.held(&host, 399, motion, Some(&button), "test");
            assert!(callbacks.long_clicked_views.borrow().is_empty());
            touch.held(&host, 400, motion, Some(&button), "test");
            touch.held(&host, 500, motion, Some(&button), "test");
            assert_eq!(*callbacks.long_clicked_views.borrow(), long_clicks);
            touch
                .released(&host, (50.0, 100.0), motion, Some(&button), FINGER)
                .expect("release");
            assert_eq!(*callbacks.clicked_views.borrow(), clicks);
        }
        reset_scheduled_surface_test_state();
    }

    const FINGER: TouchPointer = TouchPointer {
        tool_type: PointerToolType::Finger,
        modifiers: 0,
    };

    fn button_under_the_pointer(
        callbacks: TestCallbacks,
    ) -> (TestHost, Rc<TestCallbacks>, ActiveClickHandlerGuard) {
        reset_scheduled_surface_test_state();
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(test_surface("app"));
        });
        let callbacks = Rc::new(callbacks);
        let bridge = Rc::clone(&callbacks) as Rc<dyn ActivityHostBridge>;
        let guard = ActiveClickHandlerGuard::install(Some(ActivityClickHandler::new(bridge)));
        let host = TestHost {
            redraws: Cell::new(0),
        };
        (host, callbacks, guard)
    }

    fn reset_scheduled_surface_test_state() {
        SessionState::with_pending_idle_surface_refreshes(|refreshes| refreshes.set(0));
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = None;
        });
        SessionState::with_active_render_surface_size(|size| {
            *size.borrow_mut() = Some((420, 760));
        });
        SessionState::with_next_wake_delay_ms(|cell| cell.set(None));
        SessionState::with_main_thread_idle(|cell| cell.set(false));
    }

    fn test_surface(message: &str) -> ActivitySurfaceState {
        ActivitySurfaceState {
            message: message.to_owned(),
            text_elements: Vec::new(),
            runtime_canvas_frames: Vec::new(),
            overlays: Vec::new(),
            dialogs: Vec::new(),
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
        }
    }
}

#[cfg(test)]
mod render_scroll_tests {
    use super::*;
    use crate::host_window::{
        ActivityDialogItem, ActivityRect, ActivityRuntimeCanvasFrame, ActivityTextAlignment,
    };

    #[test]
    fn max_render_scroll_uses_clipped_list_content_extent() {
        reset_render_scroll_state();
        let surface = scrollable_surface();

        assert_eq!(max_render_scroll_y(&surface, 200), 60);
    }

    #[test]
    fn scrolled_render_surface_moves_only_clipped_list_items() {
        reset_render_scroll_state();
        let surface = scrollable_surface();
        SessionState::with_active_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = 60;
        });

        let scrolled = scrolled_render_surface(&surface, 200, 200);

        assert_eq!(scrolled.text_elements[0].y, 0);
        assert_eq!(scrolled.text_elements[1].y, 150);
        assert_eq!(scrolled.text_elements[2].y, 40);
        reset_render_scroll_state();
    }

    #[test]
    fn pending_scroll_waits_for_a_scrollable_surface() {
        reset_render_scroll_state();
        SessionState::with_pending_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = Some(40);
        });
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Main".to_owned(),
                text_elements: Vec::new(),
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        reconcile_active_render_scroll(200);

        SessionState::with_active_render_scroll_y(|scroll_y| {
            assert_eq!(*scroll_y.borrow(), 0);
        });
        SessionState::with_pending_render_scroll_y(|scroll_y| {
            assert_eq!(*scroll_y.borrow(), Some(40));
        });

        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(scrollable_surface());
        });
        reconcile_active_render_scroll(200);

        SessionState::with_active_render_scroll_y(|scroll_y| {
            assert_eq!(*scroll_y.borrow(), 40);
        });
        SessionState::with_pending_render_scroll_y(|scroll_y| {
            assert_eq!(*scroll_y.borrow(), None);
        });
        reset_render_scroll_state();
    }

    #[test]
    fn active_dialog_surface_consumes_empty_clicks() {
        reset_render_scroll_state();
        let dialog = modal_dialog(Vec::new());
        let frame = activity_dialog_frame(420, 760, &dialog);
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Dialog".to_owned(),
                text_elements: vec![text_element(ActivityTextKind::Button, 100, None)],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: vec![dialog],
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let target = rendered_click_target_at(
            (
                frame.x.saturating_add(8) as f64,
                frame.y.saturating_add(8) as f64,
            ),
            420,
            760,
        );

        assert_eq!(
            target,
            Some(RenderedClickTarget::DialogSurface { dialog_index: 0 })
        );
        reset_render_scroll_state();
    }

    #[test]
    fn active_dialog_scrim_consumes_background_clicks() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Dialog".to_owned(),
                text_elements: vec![text_element(ActivityTextKind::Button, 100, None)],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: vec![modal_dialog(Vec::new())],
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let target = rendered_click_target_at((4.0, 4.0), 420, 760);

        assert_eq!(
            target,
            Some(RenderedClickTarget::DialogSurface { dialog_index: 0 })
        );
        reset_render_scroll_state();
    }

    #[test]
    fn background_only_elements_do_not_hide_clickable_elements() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Calculator".to_owned(),
                text_elements: vec![
                    ActivityTextElement {
                        text: "7".to_owned(),
                        kind: ActivityTextKind::Button,
                        view_id: Some(2131296745),
                        preference_key: None,
                        accessory: None,
                        image: None,
                        text_size: None,
                        text_padding_left: 0,
                        text_padding_right: 0,
                        text_color: None,
                        background_color: None,
                        alignment: ActivityTextAlignment::Center,
                        editable: false,
                        enabled: true,
                        cursor: None,
                        x: 8,
                        y: 303,
                        width: 101,
                        height: 101,
                        parent_clip: None,
                        clip: None,
                        background_corner_radius: 0,
                        background_border_color: None,
                        background_border_width: 0,
                        elevation_px: 0,
                    },
                    ActivityTextElement {
                        text: String::new(),
                        kind: ActivityTextKind::Label,
                        view_id: Some(2131296519),
                        preference_key: None,
                        accessory: None,
                        image: None,
                        text_size: None,
                        text_padding_left: 0,
                        text_padding_right: 0,
                        text_color: None,
                        background_color: Some(0xffee_f0ff),
                        alignment: ActivityTextAlignment::Start,
                        editable: false,
                        enabled: true,
                        cursor: None,
                        x: 0,
                        y: 51,
                        width: 420,
                        height: 511,
                        parent_clip: None,
                        clip: None,
                        background_corner_radius: 0,
                        background_border_color: None,
                        background_border_width: 0,
                        elevation_px: 0,
                    },
                ],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let target = rendered_click_target_at((58.0, 353.0), 420, 760);

        assert_eq!(target, Some(RenderedClickTarget::View(2131296745)));
        reset_render_scroll_state();
    }

    #[test]
    fn point_click_resolves_to_the_button_drawn_under_it_not_the_mirrored_row() {
        reset_render_scroll_state();
        let stacked_button = |text: &str, view_id: i32, y: i32| ActivityTextElement {
            text: text.to_owned(),
            kind: ActivityTextKind::Button,
            view_id: Some(view_id),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Center,
            editable: false,
            enabled: true,
            cursor: None,
            x: 109,
            y,
            width: 101,
            height: 101,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Calculator".to_owned(),
                text_elements: vec![
                    stacked_button("(", 2131296676, 255),
                    stacked_button("8", 2131296466, 356),
                ],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let target = rendered_click_target_at((159.0, 406.0), 420, 760);
        assert_eq!(target, Some(RenderedClickTarget::View(2131296466)));

        let target = rendered_click_target_at((159.0, 305.0), 420, 760);
        assert_eq!(target, Some(RenderedClickTarget::View(2131296676)));
        reset_render_scroll_state();
    }

    #[test]
    fn runtime_canvas_root_receives_point_clicks() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Meditation Timer".to_owned(),
                text_elements: vec![ActivityTextElement {
                    text: "Runtime View root\nLxt;".to_owned(),
                    kind: ActivityTextKind::RuntimeViewRoot,
                    view_id: None,
                    preference_key: None,
                    accessory: None,
                    image: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: ActivityTextAlignment::Start,
                    editable: false,
                    enabled: true,
                    cursor: None,
                    x: 0,
                    y: 0,
                    width: 420,
                    height: 760,
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                }],
                runtime_canvas_frames: vec![ActivityRuntimeCanvasFrame {
                    x: 0,
                    y: 0,
                    width: 420,
                    height: 760,
                    ops: Vec::new(),
                }],
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let target = rendered_click_target_at((388.0, 725.0), 420, 760);

        assert_eq!(target, Some(RenderedClickTarget::Point { x: 388, y: 725 }));
        reset_render_scroll_state();
    }

    #[test]
    fn aosp_view_on_touch_event_move_inside_projected_button_still_clicks() {
        reset_render_scroll_state();
        let mut button = text_element(ActivityTextKind::Button, 150, None);
        button.view_id = Some(7);
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Calculator".to_owned(),
                text_elements: vec![button],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });
        let target = rendered_click_target_at((50.0, 165.0), 100, 200);

        let action = interactive_pointer_release_action(
            (50.0, 165.0),
            (62.0, 165.0),
            8.0,
            pointer_motion(true, false, true),
            target,
            100,
            200,
        );

        assert_eq!(
            action,
            InteractivePointerReleaseAction::Click(RenderedClickTarget::View(7))
        );
        reset_render_scroll_state();
    }

    #[test]
    fn aosp_view_on_touch_event_move_outside_projected_button_cancels_click() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Calculator".to_owned(),
                text_elements: Vec::new(),
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let action = interactive_pointer_release_action(
            (50.0, 165.0),
            (150.0, 165.0),
            8.0,
            pointer_motion(true, false, false),
            Some(RenderedClickTarget::View(7)),
            200,
            200,
        );

        assert_eq!(action, InteractivePointerReleaseAction::Ignore);
        reset_render_scroll_state();
    }

    #[test]
    fn aosp_scrollview_on_intercept_touch_event_routes_projected_vertical_drag_to_scroll() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(scrollable_surface());
        });

        let action = interactive_pointer_release_action(
            (50.0, 100.0),
            (50.0, 80.0),
            8.0,
            pointer_motion(true, true, true),
            Some(RenderedClickTarget::View(7)),
            200,
            200,
        );

        assert_eq!(action, InteractivePointerReleaseAction::ProjectedScroll(12));
        reset_render_scroll_state();
    }

    #[test]
    fn aosp_viewroot_process_pointer_event_routes_runtime_drag_independent_of_projected_target() {
        reset_render_scroll_state();
        let mut surface = scrollable_surface();
        surface.runtime_canvas_frames = vec![ActivityRuntimeCanvasFrame {
            x: 0,
            y: 0,
            width: 200,
            height: 200,
            ops: Vec::new(),
        }];
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(surface);
        });

        let action = interactive_pointer_release_action(
            (50.0, 100.0),
            (50.0, 80.0),
            8.0,
            pointer_motion(true, true, true),
            Some(RenderedClickTarget::View(7)),
            200,
            200,
        );

        assert_eq!(action, InteractivePointerReleaseAction::RuntimeSwipe);
        reset_render_scroll_state();
    }

    #[test]
    fn aosp_window_manager_dialog_blocks_drag_from_underlying_runtime_viewroot() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Dialog".to_owned(),
                text_elements: Vec::new(),
                runtime_canvas_frames: vec![ActivityRuntimeCanvasFrame {
                    x: 0,
                    y: 0,
                    width: 420,
                    height: 760,
                    ops: Vec::new(),
                }],
                overlays: Vec::new(),
                dialogs: vec![modal_dialog(Vec::new())],
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let action = interactive_pointer_release_action(
            (200.0, 380.0),
            (200.0, 350.0),
            8.0,
            pointer_motion(true, true, true),
            Some(RenderedClickTarget::DialogSurface { dialog_index: 0 }),
            420,
            760,
        );

        assert_eq!(
            action,
            InteractivePointerReleaseAction::Click(RenderedClickTarget::DialogSurface {
                dialog_index: 0
            })
        );
        reset_render_scroll_state();
    }

    #[test]
    fn aosp_viewgroup_touch_target_keeps_runtime_root_across_pointer_coordinates() {
        assert!(rendered_touch_targets_match(
            Some(&RenderedClickTarget::Point { x: 10, y: 20 }),
            Some(&RenderedClickTarget::Point { x: 40, y: 80 })
        ));
        assert!(!rendered_touch_targets_match(
            Some(&RenderedClickTarget::View(1)),
            Some(&RenderedClickTarget::View(2))
        ));
    }

    #[test]
    fn aosp_view_on_touch_event_motion_state_keeps_slop_and_target_cancellation_sticky() {
        reset_render_scroll_state();
        let mut seven = text_element(ActivityTextKind::Button, 150, None);
        seven.view_id = Some(1);
        seven.x = 8;
        seven.width = 101;
        let mut eight = text_element(ActivityTextKind::Button, 150, None);
        eight.view_id = Some(2);
        eight.x = 109;
        eight.width = 101;
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Calculator".to_owned(),
                text_elements: vec![seven, eight],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });
        let initial = RenderedClickTarget::View(1);
        let mut motion = InteractivePointerMotionState::new();
        assert_eq!(
            rendered_click_target_at((114.0, 165.0), 220, 200),
            Some(RenderedClickTarget::View(2))
        );

        motion.update(
            (105.0, 165.0),
            (114.0, 165.0),
            8.0,
            Some(&initial),
            220,
            200,
        );
        assert_eq!(motion, pointer_motion(true, false, true));

        motion.update(
            (105.0, 165.0),
            (105.0, 153.0),
            8.0,
            Some(&initial),
            220,
            200,
        );
        assert_eq!(motion, pointer_motion(true, true, true));

        motion.update(
            (105.0, 165.0),
            (105.0, 165.0),
            8.0,
            Some(&initial),
            220,
            200,
        );
        assert_eq!(motion, pointer_motion(true, true, true));

        motion.update(
            (105.0, 165.0),
            (118.0, 165.0),
            8.0,
            Some(&initial),
            220,
            200,
        );
        assert_eq!(motion, pointer_motion(true, true, false));
        reset_render_scroll_state();
    }

    #[test]
    fn active_dialog_items_scroll_without_activity_scroll() {
        reset_render_scroll_state();
        let dialog = modal_dialog(
            (0..28)
                .map(|index| ActivityDialogItem {
                    text: index.to_string(),
                    enabled: true,
                    selected: false,
                })
                .collect(),
        );
        let frame = activity_dialog_frame(420, 760, &dialog);
        let surface = ActivitySurfaceState {
            message: "Settings".to_owned(),
            text_elements: vec![text_element(
                ActivityTextKind::ListItem,
                -40,
                Some(scroll_clip()),
            )],
            runtime_canvas_frames: Vec::new(),
            overlays: Vec::new(),
            dialogs: vec![dialog],
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
        };
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(surface.clone());
        });

        let result = adjust_active_dialog_item_scroll(
            48,
            (
                frame.x.saturating_add(20) as f64,
                frame.y.saturating_add(frame.height / 2) as f64,
            ),
            420,
            760,
        );
        let scrolled = scrolled_render_surface(&surface, 420, 760);

        assert_eq!(result, RenderScrollResult::ConsumedChanged);
        assert_eq!(scrolled.dialogs[0].item_scroll_offset, 1);
        SessionState::with_active_render_scroll_y(|scroll_y| {
            assert_eq!(*scroll_y.borrow(), 0);
        });
        reset_render_scroll_state();
    }

    // cite: frameworks-base AbsListView.java#trackMotionScroll
    #[test]
    fn list_inside_a_dialog_layout_scrolls_and_is_tapped_where_it_is_drawn() {
        reset_render_scroll_state();
        let mut dialog = modal_dialog(Vec::new());
        dialog.text_elements = (0..20)
            .map(|index| ActivityTextElement {
                view_id: Some(index),
                height: 48,
                ..text_element(
                    ActivityTextKind::Label,
                    index * 48,
                    Some(ActivityRect {
                        x: 0,
                        y: 0,
                        width: 100,
                        height: 480,
                    }),
                )
            })
            .collect();
        let content = activity_dialog_content_rect(420, 760, &dialog);
        let surface = ActivitySurfaceState {
            dialogs: vec![dialog],
            ..scrollable_surface()
        };
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(surface);
        });
        let first_row = (f64::from(content.x + 10), f64::from(content.y + 10));
        assert_eq!(
            rendered_click_target_at(first_row, 420, 760),
            Some(RenderedClickTarget::View(0))
        );

        let result = adjust_active_dialog_item_scroll(96, first_row, 420, 760);
        assert_eq!(result, RenderScrollResult::ConsumedChanged);
        assert_eq!(
            rendered_click_target_at(first_row, 420, 760),
            Some(RenderedClickTarget::View(2))
        );

        adjust_active_dialog_item_scroll(5000, first_row, 420, 760);
        let last_row = (first_row.0, f64::from(content.y + 480 - 10));
        assert_eq!(
            rendered_click_target_at(last_row, 420, 760),
            Some(RenderedClickTarget::View(19))
        );
        reset_render_scroll_state();
    }

    #[test]
    fn active_non_list_dialog_consumes_scroll_without_activity_scroll() {
        reset_render_scroll_state();
        SessionState::with_active_render_surface(|active_surface| {
            *active_surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Support Us".to_owned(),
                text_elements: vec![text_element(
                    ActivityTextKind::ListItem,
                    -40,
                    Some(scroll_clip()),
                )],
                runtime_canvas_frames: Vec::new(),
                overlays: Vec::new(),
                dialogs: vec![modal_dialog(Vec::new())],
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        let result = adjust_active_dialog_item_scroll(48, (200.0, 380.0), 420, 760);

        assert_eq!(result, RenderScrollResult::ConsumedUnchanged);
        SessionState::with_active_render_scroll_y(|scroll_y| {
            assert_eq!(*scroll_y.borrow(), 0);
        });
        reset_render_scroll_state();
    }

    fn scrollable_surface() -> ActivitySurfaceState {
        ActivitySurfaceState {
            message: "Settings".to_owned(),
            text_elements: vec![
                text_element(ActivityTextKind::ListItem, 60, Some(scroll_clip())),
                text_element(ActivityTextKind::ListItem, 210, Some(scroll_clip())),
                text_element(ActivityTextKind::Label, 40, None),
            ],
            runtime_canvas_frames: Vec::new(),
            overlays: Vec::new(),
            dialogs: Vec::new(),
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
        }
    }

    fn modal_dialog(items: Vec<ActivityDialogItem>) -> ActivityDialogOverlay {
        ActivityDialogOverlay {
            title: Some("Dialog".to_owned()),
            content_layouts: Vec::new(),
            text_elements: Vec::new(),
            items,
            item_scroll_offset: 0,
            buttons: Vec::new(),
        }
    }

    fn text_element(
        kind: ActivityTextKind,
        y: i32,
        clip: Option<ActivityRect>,
    ) -> ActivityTextElement {
        ActivityTextElement {
            text: "Row".to_owned(),
            kind,
            view_id: None,
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 0,
            y,
            width: 100,
            height: 30,
            parent_clip: None,
            clip,
        }
    }

    fn scroll_clip() -> ActivityRect {
        ActivityRect {
            x: 0,
            y: 80,
            width: 100,
            height: 100,
        }
    }

    fn pointer_motion(
        moved_beyond_slop: bool,
        vertical_moved_beyond_slop: bool,
        target_retained: bool,
    ) -> InteractivePointerMotionState {
        InteractivePointerMotionState {
            moved_beyond_slop,
            vertical_moved_beyond_slop,
            vertical_scroll_slop_sign: i8::from(vertical_moved_beyond_slop),
            target_retained,
        }
    }

    fn reset_render_scroll_state() {
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = None;
        });
        SessionState::with_active_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = 0;
        });
        reset_active_dialog_item_scroll();
        SessionState::with_pending_render_scroll_y(|scroll_y| {
            *scroll_y.borrow_mut() = None;
        });
    }
}

#[cfg(test)]
mod surface_text_tests {
    use super::*;
    use crate::host_window::{ActivityRuntimeCanvasFrame, ActivityRuntimeCanvasOp};

    #[test]
    fn surface_text_search_includes_runtime_canvas_text_ops() {
        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = Some(ActivitySurfaceState {
                message: "Compose".to_owned(),
                text_elements: Vec::new(),
                runtime_canvas_frames: vec![ActivityRuntimeCanvasFrame {
                    x: 0,
                    y: 0,
                    width: 420,
                    height: 760,
                    ops: vec![ActivityRuntimeCanvasOp::RenderNode {
                        left: 0.0,
                        top: 0.0,
                        right: 420.0,
                        bottom: 760.0,
                        alpha: 1.0,
                        scale_x: 1.0,
                        scale_y: 1.0,
                        clip_to_bounds: true,
                        ops: vec![ActivityRuntimeCanvasOp::Text {
                            text: "Create".to_owned(),
                            x: 10.0,
                            y: 20.0,
                            paint: crate::ui::ActivityRuntimeCanvasPaint::fill(0xff00_0000),
                            text_size: 14.0,
                            align: crate::ui::ActivityRuntimeCanvasTextAlign::Left,
                            underline: false,
                            strike_through: false,
                        }],
                    }],
                }],
                overlays: Vec::new(),
                dialogs: Vec::new(),
                window_layers: Vec::new(),
                action_bar: None,
                floating_panel: None,
                window_background: None,
                resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            });
        });

        assert!(active_surface_contains_text("Create"));
        assert!(!active_surface_contains_text("Delete"));

        SessionState::with_active_render_surface(|surface| {
            *surface.borrow_mut() = None;
        });
    }
}

#[cfg(test)]
mod screenshot_tests {
    use super::*;

    #[test]
    fn screenshot_file_name_is_timestamped_png() {
        let name = screenshot_file_name();
        assert!(name.starts_with("Screenshot_"), "unexpected name: {name}");
        assert!(name.ends_with(".png"), "unexpected name: {name}");
    }

    #[test]
    fn save_writes_png_into_configured_dir_and_skips_without_one() {
        SessionState::with_screenshot_dir(|dir| *dir.borrow_mut() = None);
        assert_eq!(
            save_screenshot_png(b"PNG").expect("save should not error"),
            None
        );

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "aesopfenestra-screenshot-test-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("screenshot directory should exist");
        let screenshot_dir = crate::external_storage::ScreenshotDirectory::from_host_root(&dir)
            .expect("screenshot capability should open");
        SessionState::with_screenshot_dir(|slot| *slot.borrow_mut() = Some(screenshot_dir));

        let saved = save_screenshot_png(b"PNGDATA")
            .expect("save should succeed")
            .expect("a path should be returned when a directory is configured");
        assert!(saved.starts_with(&dir));
        assert_eq!(
            fs::read(&saved).expect("screenshot should exist"),
            b"PNGDATA"
        );

        SessionState::with_screenshot_dir(|slot| *slot.borrow_mut() = None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn save_uses_the_held_screenshot_root_after_visible_replacement() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "aesopfenestra-screenshot-swap-test-{}-{nanos}",
            std::process::id()
        ));
        let visible = root.join("visible");
        let moved = root.join("moved");
        let outside = root.join("outside");
        fs::create_dir_all(&visible).expect("visible root should exist");
        fs::create_dir_all(&outside).expect("outside root should exist");
        let screenshot_dir = crate::external_storage::ScreenshotDirectory::from_host_root(&visible)
            .expect("screenshot capability should open");
        fs::rename(&visible, &moved).expect("visible root should move");
        std::os::unix::fs::symlink(&outside, &visible)
            .expect("replacement root should be a symlink");
        SessionState::with_screenshot_dir(|slot| *slot.borrow_mut() = Some(screenshot_dir));

        save_screenshot_png(b"PNGDATA").expect("save should succeed");

        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        let saved = fs::read_dir(&moved)
            .unwrap()
            .next()
            .expect("held root should contain screenshot")
            .unwrap()
            .path();
        assert_eq!(fs::read(saved).unwrap(), b"PNGDATA");
        SessionState::with_screenshot_dir(|slot| *slot.borrow_mut() = None);
        fs::remove_file(&visible).ok();
        fs::remove_dir_all(&root).ok();
    }
}
