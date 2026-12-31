use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{CursorIcon, Fullscreen, Window, WindowAttributes, WindowId};

use crate::error::{FenestraError, Result};
use crate::frame_clock::{frame_interval_nanos_for_fps, FrameClock};
#[cfg(windows)]
use crate::host_window::composition::{AppPicture, Composition};
use crate::host_window::layout_touch::{LayoutTouch, TouchPointer};
use crate::host_window::session::{
    apply_runtime_frame_interval, auto_click_targets, autoclose_after,
    automation_interactive_input, automation_script_from_env, click_rendered_target,
    drive_session_frame, idle_wake_seconds, initial_render_scroll_y, install_render_surface_state,
    interactive_pointer_release_action, layout_content_origin, perform_session_auto_clicks,
    refresh_idle_render_surface, rendered_click_target_at, run_automation_script,
    save_screenshot_png, session_dispatch_host_input, session_key_input, session_touch_swipe,
    should_autoclose, with_scrolled_active_render_surface, ActiveClickHandlerGuard,
    ActiveRenderSurfaceGuard, InteractivePointerMotionState, InteractivePointerReleaseAction,
    RenderedClickTarget, SessionLoopHost, SessionSurfaceHost, FALLBACK_FRAMES_PER_SECOND,
    MAX_EVENT_WAKE_SECONDS, NANOS_PER_SECOND_F64,
};
use crate::host_window::{ActivityClickHandler, ActivityWindowRequest, DockedPlace};
use crate::input::{HostCursorKind, HostInputEvent, InputKey, PointerToolType};
use crate::input_dispatcher::BUTTON_PRIMARY;
use crate::skia_renderer;

// cite: frameworks-base ViewConfiguration.java#TOUCH_SLOP
const MOUSE_TOUCH_SLOP: f64 = 8.0;
const NANOS_PER_SECOND_MILLIHERTZ: u64 = 1_000_000_000_000;

struct PointerGesture {
    start: (f64, f64),
    last: (f64, f64),
    target: Option<RenderedClickTarget>,
    pressed_at: Instant,
    motion: InteractivePointerMotionState,
    live_runtime_pointer: bool,
    layout_touch: LayoutTouch,
    tool_type: PointerToolType,
}

fn desktop_meta_state(modifiers: ModifiersState) -> i32 {
    // cite: frameworks-base KeyEvent.java#META_SHIFT_ON, META_ALT_ON, META_CTRL_ON, META_META_ON
    let mut meta = 0;
    if modifiers.shift_key() {
        meta |= 0x1;
    }
    if modifiers.alt_key() {
        meta |= 0x2;
    }
    if modifiers.control_key() {
        meta |= 0x1000;
    }
    if modifiers.super_key() {
        meta |= 0x10000;
    }
    meta
}

fn host_cursor_to_winit(cursor: HostCursorKind) -> CursorIcon {
    match cursor {
        HostCursorKind::Default => CursorIcon::Default,
        HostCursorKind::Pointer => CursorIcon::Pointer,
        HostCursorKind::Text => CursorIcon::Text,
        HostCursorKind::Crosshair => CursorIcon::Crosshair,
        HostCursorKind::Grab => CursorIcon::Grab,
        HostCursorKind::Grabbing => CursorIcon::Grabbing,
    }
}

/// Shrinks a new window that is larger than the free part of its screen, in the
/// app window's proportions, and moves it inside that part.
#[cfg(windows)]
fn keep_on_screen(window: &Window, logical_width: u32, logical_height: u32) {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|handle| handle.as_raw())
    else {
        return;
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let found = unsafe {
        let monitor = MonitorFromWindow(handle.hwnd.get() as _, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info)
    };
    let Ok(position) = window.outer_position() else {
        return;
    };
    if found == 0 {
        return;
    }
    let free = info.rcWork;
    let (outer, mut inner) = (window.outer_size(), window.inner_size());
    let frame_width = outer.width - inner.width;
    let frame_height = outer.height - inner.height;
    let Some(fit) = crate::ui::fit_fullscreen(
        logical_width,
        logical_height,
        ((free.right - free.left) as u32).saturating_sub(frame_width),
        ((free.bottom - free.top) as u32).saturating_sub(frame_height),
    ) else {
        return;
    };
    if f64::from(fit.scale) < window.scale_factor() {
        inner = PhysicalSize::new(fit.content_width, fit.content_height);
        let _ = window.request_inner_size(inner);
    }
    let right_most = free.right - (inner.width + frame_width) as i32;
    let lowest = free.bottom - (inner.height + frame_height) as i32;
    window.set_outer_position(PhysicalPosition::new(
        position.x.min(right_most).max(free.left),
        position.y.min(lowest).max(free.top),
    ));
}

fn docked_attributes(attributes: WindowAttributes, place: DockedPlace) -> WindowAttributes {
    let attributes = attributes
        .with_decorations(false)
        .with_active(false)
        .with_position(PhysicalPosition::new(place.x, place.y))
        .with_inner_size(PhysicalSize::new(place.width, place.height));
    #[cfg(windows)]
    let attributes =
        winit::platform::windows::WindowAttributesExtWindows::with_skip_taskbar(attributes, true);
    attributes
}

struct ScreenshotFlash {
    started_at: Instant,
    snapshot_png: Vec<u8>,
}

struct DesktopApp {
    context: Context<OwnedDisplayHandle>,
    window: Option<Arc<Window>>,
    surface: Option<Surface<OwnedDisplayHandle, Arc<Window>>>,
    #[cfg(windows)]
    composition: Option<Composition>,
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    wgpu_presenter: Option<crate::gles2::wgpu_presenter::WgpuWindowPresenter>,
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    wgpu_present_scratch: Vec<u32>,
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    cached_nav_strip: Option<(crate::ui::GuiNavBarState, Option<u32>, u32, u32, Vec<u32>)>,
    last_surface_size: Option<(NonZeroU32, NonZeroU32)>,
    title: String,
    window_icon: Option<crate::host_window::WindowIcon>,
    logical_size: (u32, u32),
    fullscreen: bool,
    docked: Option<DockedPlace>,
    fitted_content: Vec<u32>,
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    fitted_surface: Vec<u32>,
    gui_back_button: bool,
    back_shortcut: crate::config::BackShortcut,
    nav_bar_state: crate::ui::GuiNavBarState,
    cursor: (f64, f64),
    gesture: Option<PointerGesture>,
    finger: Option<u64>,
    modifiers: ModifiersState,
    screenshot_flash: Option<ScreenshotFlash>,
    interactive_input: bool,
    dream: bool,
    cursor_unreported: bool,
    alive: bool,
    error: Option<String>,
}

impl DesktopApp {
    fn new(
        context: Context<OwnedDisplayHandle>,
        request: &ActivityWindowRequest,
        interactive_input: bool,
    ) -> Self {
        Self {
            context,
            window: None,
            surface: None,
            #[cfg(windows)]
            composition: None,
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            wgpu_presenter: None,
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            wgpu_present_scratch: Vec::new(),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            cached_nav_strip: None,
            last_surface_size: None,
            title: request.title.clone(),
            window_icon: request.window_icon.clone(),
            logical_size: (request.width, request.height),
            fullscreen: request.fullscreen,
            docked: request.docked,
            fitted_content: Vec::new(),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            fitted_surface: Vec::new(),
            gui_back_button: request.gui_back_button,
            back_shortcut: request.back_shortcut,
            nav_bar_state: crate::ui::GuiNavBarState {
                fullscreen_active: request.fullscreen,
                fullscreen_hidden: request.docked.is_some(),
                ..crate::ui::GuiNavBarState::default()
            },
            cursor: (0.0, 0.0),
            gesture: None,
            finger: None,
            modifiers: ModifiersState::empty(),
            screenshot_flash: None,
            interactive_input,
            dream: request.dream,
            cursor_unreported: true,
            alive: true,
            error: None,
        }
    }

    fn window_logical_size(&self) -> (u32, u32) {
        let extra_height = if self.gui_back_button {
            crate::ui::GUI_NAV_BAR_HEIGHT
        } else {
            0
        };
        (
            self.logical_size.0,
            self.logical_size.1.saturating_add(extra_height),
        )
    }

    fn nav_bar_render_state(&self) -> Option<crate::ui::GuiNavBarState> {
        self.gui_back_button.then_some(self.nav_bar_state)
    }

    fn set_error(&mut self, error: impl std::fmt::Display) {
        self.error = Some(error.to_string());
        self.alive = false;
    }

    fn window_host(&self) -> Option<DesktopWindowHost> {
        self.window
            .as_ref()
            .map(|window| DesktopWindowHost(Arc::clone(window)))
    }

    /// Where the app window sits in the surface when the surface is not the
    /// app window's own size: full screen, maximised, or shrunk to fit a low
    /// screen. `None` when the sizes match.
    fn surface_fit(&self) -> Option<crate::ui::FullscreenFit> {
        let window = self.window.as_ref()?;
        let surface = window.inner_size();
        let (width, height) = self.window_logical_size();
        let own_size =
            skia_renderer::scaled_surface_size(width, height, window.scale_factor() as f32);
        if !self.fullscreen && own_size == (surface.width, surface.height) {
            return None;
        }
        crate::ui::fit_fullscreen(width, height, surface.width, surface.height)
    }

    fn window_pixel_scale(&self) -> Option<f32> {
        let window = self.window.as_ref()?;
        Some(
            self.surface_fit()
                .map_or(window.scale_factor() as f32, |fit| fit.scale),
        )
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        window.set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
        self.fullscreen = fullscreen;
        self.nav_bar_state.fullscreen_active = fullscreen;
        self.last_surface_size = None;
        window.request_redraw();
    }

    fn leave_dock(&mut self) {
        if self.docked.take().is_none() {
            return;
        }
        self.nav_bar_state.fullscreen_hidden = false;
        self.last_surface_size = None;
        let Some(window) = self.window.clone() else {
            return;
        };
        let (width, height) = self.window_logical_size();
        window.set_decorations(true);
        #[cfg(windows)]
        winit::platform::windows::WindowExtWindows::set_skip_taskbar(&*window, false);
        let _ = window.request_inner_size(LogicalSize::new(width, height));
        #[cfg(windows)]
        keep_on_screen(&window, width, height);
        window.request_redraw();
    }

    fn logical_point(&self, position: PhysicalPosition<f64>) -> (f64, f64) {
        if let Some(fit) = self.surface_fit() {
            return fit.logical_point(position.x, position.y);
        }
        let scale = self
            .window
            .as_ref()
            .map(|window| window.scale_factor())
            .unwrap_or(1.0);
        (position.x / scale, position.y / scale)
    }

    fn render_activity_image(
        &self,
        include_png: bool,
    ) -> Result<Option<skia_renderer::SkiaSurfaceImage>> {
        let Some(window) = self.window.as_ref() else {
            return Ok(None);
        };
        let (width, height) = self.logical_size;
        let scale = window.scale_factor() as f32;
        with_scrolled_active_render_surface(width, height, |render_state| {
            if include_png {
                skia_renderer::render_surface_state_pixels_and_png_scaled(
                    width,
                    height,
                    render_state,
                    scale,
                )
            } else {
                skia_renderer::render_surface_state_pixels_scaled(
                    width,
                    height,
                    render_state,
                    scale,
                )
            }
        })
        .transpose()
    }

    fn render_present_image(&mut self) -> Result<Option<skia_renderer::SkiaSurfaceImage>> {
        if let Some(flash) = self.screenshot_flash.as_ref() {
            let elapsed_ms = flash.started_at.elapsed().as_millis() as u32;
            if elapsed_ms < skia_renderer::SCREENSHOT_FLASH_DURATION_MS {
                let Some(window) = self.window.as_ref() else {
                    return Ok(None);
                };
                let (width, height) = self.logical_size;
                let Some(background) = self.render_activity_image(false)? else {
                    return Ok(None);
                };
                return skia_renderer::render_screenshot_flash_pixels_scaled(
                    width,
                    height,
                    &background.pixels,
                    &flash.snapshot_png,
                    elapsed_ms,
                    window.scale_factor() as f32,
                )
                .map(Some);
            }
            self.screenshot_flash = None;
        }

        let include_png = std::env::var_os("AESOP_FENESTRA_RENDER_DUMP_PNG").is_some();
        self.render_activity_image(include_png)
    }

    fn ensure_surface_size(
        &mut self,
        width: u32,
        height: u32,
    ) -> Result<Option<(NonZeroU32, NonZeroU32)>> {
        let Some(surface) = self.surface.as_mut() else {
            return Ok(None);
        };
        let image_width = NonZeroU32::new(width)
            .ok_or_else(|| FenestraError::new("desktop renderer produced zero width"))?;
        let image_height = NonZeroU32::new(height)
            .ok_or_else(|| FenestraError::new("desktop renderer produced zero height"))?;
        let next_size = (image_width, image_height);
        if self.last_surface_size != Some(next_size) {
            surface.resize(image_width, image_height).map_err(|error| {
                FenestraError::new(format!("failed to resize desktop surface\nerror: {error}"))
            })?;
            self.last_surface_size = Some(next_size);
        }
        Ok(Some(next_size))
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    fn try_present_direct_gpu(
        &mut self,
        app_width: u32,
        app_height: u32,
        pixel_w: u32,
        pixel_h: u32,
        scale: f32,
    ) -> Result<bool> {
        let direct_layout =
            with_scrolled_active_render_surface(app_width, app_height, |render_state| {
                if !render_state.text_elements.is_empty()
                    || !render_state.overlays.is_empty()
                    || !render_state.dialogs.is_empty()
                    || !render_state.window_layers.is_empty()
                    || render_state.action_bar.is_some()
                    || render_state.floating_panel.is_some()
                    || render_state.runtime_canvas_frames.len() != 1
                {
                    return None;
                }
                let frame = &render_state.runtime_canvas_frames[0];
                if frame.ops.len() != 1 {
                    return None;
                }
                match &frame.ops[0] {
                    crate::ui::ActivityRuntimeCanvasOp::DirectGpuTexture {
                        left,
                        top,
                        right,
                        bottom,
                        ..
                    } => {
                        let x = (frame.x as f32 + *left) * scale;
                        let y = (frame.y as f32 + *top) * scale;
                        let w = (*right - *left) * scale;
                        let h = (*bottom - *top) * scale;
                        Some(([x, y, w, h], render_state.window_background))
                    }
                    _ => None,
                }
            })
            .flatten();

        let Some((dst_vp, window_bg)) = direct_layout else {
            return Ok(false);
        };
        let Some(gpu_frame) = crate::gles2::wgpu_presenter::latest_direct_frame() else {
            return Ok(false);
        };
        if self.wgpu_presenter.is_none() {
            let Some(window) = self.window.as_ref().map(Arc::clone) else {
                return Ok(false);
            };
            self.surface = None;
            self.last_surface_size = None;
            self.wgpu_presenter = crate::gles2::wgpu_presenter::WgpuWindowPresenter::try_new(
                window, pixel_w, pixel_h,
            );
        }
        let nav_bar = self.nav_bar_render_state();
        if let Some(nav_state) = nav_bar {
            let need_nav = self
                .cached_nav_strip
                .as_ref()
                .map(|(st, bg, _, _, _)| *st != nav_state || *bg != window_bg)
                .unwrap_or(true);
            if need_nav {
                let (pixels, nw, nh) = skia_renderer::render_gui_nav_bar_pixels_scaled(
                    app_width, nav_state, window_bg, scale,
                )?;
                self.cached_nav_strip = Some((nav_state, window_bg, nw, nh, pixels));
            }
        }
        let Some(presenter) = self.wgpu_presenter.as_mut() else {
            return Ok(false);
        };
        presenter.resize(pixel_w, pixel_h);
        let nav_strip = nav_bar.and_then(|_| {
            self.cached_nav_strip.as_ref().map(|(_, _, nw, nh, px)| {
                let app_px_h = (app_height as f32 * scale).round();
                let vp = [
                    0.0,
                    app_px_h,
                    pixel_w as f32,
                    (pixel_h as f32 - app_px_h).max(1.0),
                ];
                (px.as_slice(), *nw, *nh, vp)
            })
        });
        presenter
            .present_direct_frame(&gpu_frame, dst_vp, nav_strip)
            .map_err(FenestraError::new)?;
        Ok(true)
    }

    /// The app window (nav bar included) is rendered at the fit scale and
    /// centred on black. The direct-GPU path is not used here because it
    /// positions the frame with the window scale factor.
    fn present_fitted(&mut self, fit: crate::ui::FullscreenFit) -> Result<()> {
        let Some(window) = self.window.as_ref() else {
            return Ok(());
        };
        let surface_size = window.inner_size();
        let (surface_width, surface_height) = (surface_size.width, surface_size.height);
        let (app_width, app_height) = self.logical_size;
        let (win_width, win_height) = self.window_logical_size();
        let (content_width, content_height) =
            skia_renderer::scaled_surface_size(win_width, win_height, fit.scale);
        if content_width != fit.content_width || content_height != fit.content_height {
            return Err(FenestraError::new(format!(
                "fitted content size mismatch\nfit: {}x{}\nrendered: {content_width}x{content_height}",
                fit.content_width, fit.content_height
            )));
        }
        let nav_bar = self.nav_bar_render_state();
        let mut content = std::mem::take(&mut self.fitted_content);
        content.resize((content_width as usize) * (content_height as usize), 0);
        let rendered = with_scrolled_active_render_surface(app_width, app_height, |render_state| {
            skia_renderer::render_surface_state_pixels_with_nav_bar_into_scaled(
                app_width,
                app_height,
                render_state,
                fit.scale,
                nav_bar,
                &mut content,
            )
        });
        let result = match rendered {
            Some(Ok(_)) => {
                self.present_fitted_pixels(&fit, &content, surface_width, surface_height)
            }
            Some(Err(error)) => Err(error),
            None => Ok(()),
        };
        self.fitted_content = content;
        result
    }

    fn present_fitted_pixels(
        &mut self,
        fit: &crate::ui::FullscreenFit,
        content: &[u32],
        surface_width: u32,
        surface_height: u32,
    ) -> Result<()> {
        let total = (surface_width as usize) * (surface_height as usize);
        #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
        if self.wgpu_presenter.is_some() {
            let mut composed = std::mem::take(&mut self.fitted_surface);
            composed.resize(total, 0);
            crate::ui::compose_centered(fit, content, &mut composed, surface_width);
            let presented = self.wgpu_presenter.as_mut().map(|presenter| {
                presenter.present_xrgb8888(surface_width, surface_height, &composed)
            });
            self.fitted_surface = composed;
            return match presented {
                Some(Err(error)) => Err(FenestraError::new(error)),
                _ => Ok(()),
            };
        }
        if self
            .ensure_surface_size(surface_width, surface_height)?
            .is_none()
        {
            return Ok(());
        }
        let Some(surface) = self.surface.as_mut() else {
            return Ok(());
        };
        let mut buffer = surface.buffer_mut().map_err(|error| {
            FenestraError::new(format!(
                "failed to acquire desktop surface buffer\nerror: {error}"
            ))
        })?;
        if buffer.len() != total {
            return Err(FenestraError::new(format!(
                "desktop surface pixel count mismatch\nbuffer: {}\nexpected: {total}",
                buffer.len()
            )));
        }
        crate::ui::compose_centered(fit, content, &mut buffer, surface_width);
        buffer.present().map_err(|error| {
            FenestraError::new(format!(
                "failed to present desktop surface buffer\nerror: {error}"
            ))
        })
    }

    fn present(&mut self) -> Result<()> {
        #[cfg(windows)]
        {
            let dumps_whole_pictures = std::env::var_os("AESOP_FENESTRA_RENDER_DUMP_PNG").is_some();
            let scale = self.window_pixel_scale().filter(|_| !dumps_whole_pictures);
            crate::framework::android::view::video_layer::show_video_in_window(scale);
            if self.screenshot_flash.is_none() && self.present_over_videos()? {
                return Ok(());
            }
        }
        self.present_whole_picture()?;
        #[cfg(windows)]
        {
            self.composition = None;
        }
        Ok(())
    }

    #[cfg(windows)]
    fn present_over_videos(&mut self) -> Result<bool> {
        let (width, height) = self.logical_size;
        let cut_out =
            with_scrolled_active_render_surface(width, height, |state| state.cut_out_videos());
        let Some((app, videos)) = cut_out.flatten() else {
            return Ok(false);
        };
        if videos.iter().any(|placed| placed.video.queue().is_none()) {
            return Ok(false);
        }
        let had_composition = self.composition.is_some();
        match self.compose(&app, &videos) {
            Err(_) if had_composition => {
                self.composition = None;
                self.compose(&app, &videos)?;
            }
            result => result?,
        }
        Ok(true)
    }

    #[cfg(windows)]
    fn compose(
        &mut self,
        app: &crate::ui::ActivitySurfaceState,
        videos: &[crate::ui::PlacedVideo],
    ) -> Result<()> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

        let Some(window) = self.window.as_ref() else {
            return Ok(());
        };
        let failed = |error: windows::core::Error| {
            FenestraError::new(format!("failed to show the app over its video: {error}"))
        };
        if self.composition.is_none() {
            let Ok(RawWindowHandle::Win32(handle)) =
                window.window_handle().map(|handle| handle.as_raw())
            else {
                return Ok(());
            };
            self.composition = Some(Composition::new(handle.hwnd.get()).map_err(failed)?);
        }
        let window_size = window.inner_size();
        let (scale, offset) = match self.surface_fit() {
            Some(fit) => (fit.scale, (fit.offset_x, fit.offset_y)),
            None => (window.scale_factor() as f32, (0, 0)),
        };
        let nav_bar = self.nav_bar_render_state();
        let (width, height) = self.logical_size;
        let Some(composition) = self.composition.as_mut() else {
            return Ok(());
        };
        let videos = videos.iter().filter_map(|placed| {
            let place = [
                offset.0 as f32 + placed.left * scale,
                offset.1 as f32 + placed.top * scale,
                placed.width * scale,
                placed.height * scale,
            ];
            placed.video.queue().map(|queue| (queue, place))
        });
        skia_renderer::with_premultiplied_surface_pixels(
            width,
            height,
            app,
            scale,
            nav_bar,
            |premultiplied_bgra, size| {
                let picture = AppPicture {
                    premultiplied_bgra,
                    size,
                    offset,
                    window: (window_size.width, window_size.height),
                };
                composition.show(videos, &picture).map_err(failed)
            },
        )
    }

    fn present_whole_picture(&mut self) -> Result<()> {
        let include_png = std::env::var_os("AESOP_FENESTRA_RENDER_DUMP_PNG").is_some();
        if self.screenshot_flash.is_none() {
            if include_png {
                if let Some(image) = self.render_activity_image(true)? {
                    if !image.png.is_empty() {
                        crate::host_window::session::dump_renderer_png_if_requested(&image)?;
                    }
                }
            }
            if let Some(fit) = self.surface_fit() {
                return self.present_fitted(fit);
            }
            let Some(window) = self.window.as_ref() else {
                return Ok(());
            };
            let (app_width, app_height) = self.logical_size;
            let (win_width, win_height) = self.window_logical_size();
            let scale = window.scale_factor() as f32;
            let (pixel_w, pixel_h) =
                skia_renderer::scaled_surface_size(win_width, win_height, scale);
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            if !include_png
                && self.try_present_direct_gpu(app_width, app_height, pixel_w, pixel_h, scale)?
            {
                return Ok(());
            }
            let nav_bar = self.nav_bar_render_state();
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            if self.wgpu_presenter.is_some() {
                let total = (pixel_w as usize).saturating_mul(pixel_h as usize);
                self.wgpu_present_scratch.resize(total, 0);
                let scratch = &mut self.wgpu_present_scratch;
                let rendered =
                    with_scrolled_active_render_surface(app_width, app_height, |render_state| {
                        skia_renderer::render_surface_state_pixels_with_nav_bar_into_scaled(
                            app_width,
                            app_height,
                            render_state,
                            scale,
                            nav_bar,
                            scratch,
                        )
                    });
                if let Some(result) = rendered {
                    result?;
                    if let Some(presenter) = self.wgpu_presenter.as_mut() {
                        presenter
                            .present_xrgb8888(pixel_w, pixel_h, &self.wgpu_present_scratch)
                            .map_err(FenestraError::new)?;
                    }
                }
                return Ok(());
            }
            if self.ensure_surface_size(pixel_w, pixel_h)?.is_none() {
                return Ok(());
            }
            let Some(surface) = self.surface.as_mut() else {
                return Ok(());
            };
            let mut buffer = surface.buffer_mut().map_err(|error| {
                FenestraError::new(format!(
                    "failed to acquire desktop surface buffer\nerror: {error}"
                ))
            })?;
            let rendered =
                with_scrolled_active_render_surface(app_width, app_height, |render_state| {
                    skia_renderer::render_surface_state_pixels_with_nav_bar_into_scaled(
                        app_width,
                        app_height,
                        render_state,
                        scale,
                        nav_bar,
                        &mut buffer,
                    )
                });
            if let Some(result) = rendered {
                result?;
                buffer.present().map_err(|error| {
                    FenestraError::new(format!(
                        "failed to present desktop surface buffer\nerror: {error}"
                    ))
                })?;
            }
            return Ok(());
        }

        let Some(image) = self.render_present_image()? else {
            return Ok(());
        };
        #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
        if let Some(presenter) = self.wgpu_presenter.as_mut() {
            presenter
                .present_xrgb8888(image.width, image.height, &image.pixels)
                .map_err(FenestraError::new)?;
            if !image.png.is_empty() {
                crate::host_window::session::dump_renderer_png_if_requested(&image)?;
            }
            return Ok(());
        }
        if self
            .ensure_surface_size(image.width, image.height)?
            .is_none()
        {
            return Ok(());
        }
        let Some(surface) = self.surface.as_mut() else {
            return Ok(());
        };
        let mut buffer = surface.buffer_mut().map_err(|error| {
            FenestraError::new(format!(
                "failed to acquire desktop surface buffer\nerror: {error}"
            ))
        })?;
        if buffer.len() != image.pixels.len() {
            return Err(FenestraError::new(format!(
                "desktop surface pixel count mismatch\nbuffer: {}\nimage: {}",
                buffer.len(),
                image.pixels.len()
            )));
        }
        buffer.copy_from_slice(&image.pixels);
        buffer.present().map_err(|error| {
            FenestraError::new(format!(
                "failed to present desktop surface buffer\nerror: {error}"
            ))
        })?;
        if !image.png.is_empty() {
            crate::host_window::session::dump_renderer_png_if_requested(&image)?;
        }
        Ok(())
    }

    fn save_screenshot(&mut self) -> Result<()> {
        let Some(image) = self.render_activity_image(true)? else {
            return Ok(());
        };
        let Some(path) = save_screenshot_png(&image.png)? else {
            println!("Host screenshot skipped");
            println!("  reason: no storage directory configured");
            return Ok(());
        };

        println!("Host screenshot saved");
        println!("  path: {}", path.display());
        // The flash animation is drawn at the app window's own size.
        if self.surface_fit().is_some() {
            return Ok(());
        }
        self.screenshot_flash = Some(ScreenshotFlash {
            started_at: Instant::now(),
            snapshot_png: image.png,
        });
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
        Ok(())
    }

    fn screenshot_flash_pending(&self) -> bool {
        self.screenshot_flash.is_some()
    }

    fn pointer_pressed(&mut self, tool_type: PointerToolType) {
        if !self.interactive_input {
            return;
        }
        if self.gui_back_button && self.cursor.1 >= f64::from(self.logical_size.1) {
            if crate::ui::hit_test_gui_nav_bar_back(
                self.cursor,
                self.logical_size.0,
                self.logical_size.1,
            ) {
                self.nav_bar_state.pressed = true;
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            } else if crate::ui::hit_test_gui_nav_bar_fullscreen_button(
                &self.nav_bar_state,
                self.cursor,
                self.logical_size.0,
                self.logical_size.1,
            ) {
                self.nav_bar_state.fullscreen_pressed = true;
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            }
            return;
        }
        let target =
            rendered_click_target_at(self.cursor, self.logical_size.0, self.logical_size.1);
        let live_runtime_pointer =
            self.dream || matches!(target, Some(RenderedClickTarget::Point { .. }));
        if live_runtime_pointer {
            if let Some(host) = self.window_host() {
                let event = HostInputEvent::PointerDown {
                    pointer_id: 0,
                    x: self.cursor.0 as f32,
                    y: self.cursor.1 as f32,
                    button_state: BUTTON_PRIMARY,
                    tool_type: PointerToolType::Mouse,
                    modifiers: desktop_meta_state(self.modifiers),
                    on_projected_target: false,
                };
                if let Err(error) = session_dispatch_host_input(&host, event) {
                    self.set_error(error);
                }
            }
        }
        let mut layout_touch = LayoutTouch::default();
        if !live_runtime_pointer {
            if let Some(host) = self.window_host() {
                let pointer = TouchPointer {
                    tool_type,
                    modifiers: desktop_meta_state(self.modifiers),
                };
                match LayoutTouch::pressed(&host, self.cursor, target.as_ref(), pointer) {
                    Ok(touch) => layout_touch = touch,
                    Err(error) => self.set_error(error),
                }
            }
        }
        self.gesture = Some(PointerGesture {
            start: self.cursor,
            last: self.cursor,
            target,
            pressed_at: Instant::now(),
            motion: InteractivePointerMotionState::new(),
            live_runtime_pointer,
            layout_touch,
            tool_type,
        });
    }

    fn gesture_moved(&mut self) {
        let Some(host) = self.window_host() else {
            return;
        };
        let modifiers = desktop_meta_state(self.modifiers);
        let Some(gesture) = self.gesture.as_mut() else {
            return;
        };
        gesture.last = self.cursor;
        let result = if gesture.live_runtime_pointer {
            let event = HostInputEvent::PointerMove {
                pointer_id: 0,
                x: self.cursor.0 as f32,
                y: self.cursor.1 as f32,
                button_state: BUTTON_PRIMARY,
                tool_type: gesture.tool_type,
                modifiers,
            };
            session_dispatch_host_input(&host, event).map(drop)
        } else {
            gesture.motion.update(
                gesture.start,
                gesture.last,
                MOUSE_TOUCH_SLOP,
                gesture.target.as_ref(),
                self.logical_size.0,
                self.logical_size.1,
            );
            gesture.layout_touch.moved(
                &host,
                gesture.last,
                TouchPointer {
                    tool_type: gesture.tool_type,
                    modifiers,
                },
            )
        };
        if let Err(error) = result {
            self.set_error(error);
        }
    }

    fn time_until_hold(&self) -> Option<Duration> {
        let gesture = self.gesture.as_ref()?;
        let held_millis = gesture.pressed_at.elapsed().as_millis() as i64;
        let target = gesture.target.as_ref();
        let layout_touch = &gesture.layout_touch;
        let millis = layout_touch.millis_until_hold(held_millis, gesture.motion, target)?;
        Some(Duration::from_millis(millis as u64))
    }

    fn check_hold(&mut self) {
        let Some(host) = self.window_host() else {
            return;
        };
        if let Some(gesture) = self.gesture.as_mut() {
            gesture.layout_touch.held(
                &host,
                gesture.pressed_at.elapsed().as_millis() as i64,
                gesture.motion,
                gesture.target.as_ref(),
                "Host renderer long click",
            );
        }
    }

    fn cancel_gesture(&mut self) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        if !gesture.live_runtime_pointer && !gesture.layout_touch.is_streaming() {
            return;
        }
        if let Some(host) = self.window_host() {
            let _ = session_dispatch_host_input(
                &host,
                HostInputEvent::PointerCancel {
                    pointer_id: Some(0),
                },
            );
        }
    }

    // cite: frameworks-base ViewRootImpl.java#processPointerEvent
    fn finger_acts_as_pointer(&mut self, touch: &winit::event::Touch) -> bool {
        if touch.phase == TouchPhase::Started && self.finger.is_none() {
            let point = self.logical_point(touch.location);
            let target = rendered_click_target_at(point, self.logical_size.0, self.logical_size.1);
            let is_drawn_by_app = matches!(target, Some(RenderedClickTarget::Point { .. }));
            if self.dream || is_drawn_by_app || self.gesture.is_some() {
                return false;
            }
            self.finger = Some(touch.id);
            self.cursor = point;
            self.pointer_pressed(PointerToolType::Finger);
            return true;
        }
        let Some(finger) = self.finger else {
            return false;
        };
        if finger != touch.id {
            return true;
        }
        self.cursor = self.logical_point(touch.location);
        match touch.phase {
            TouchPhase::Started => {}
            TouchPhase::Moved => self.gesture_moved(),
            TouchPhase::Ended => {
                self.finger = None;
                self.pointer_released();
            }
            TouchPhase::Cancelled => {
                self.finger = None;
                self.cancel_gesture();
            }
        }
        true
    }

    fn pointer_released(&mut self) {
        if !self.interactive_input {
            return;
        }
        if self.nav_bar_state.fullscreen_pressed {
            self.nav_bar_state.fullscreen_pressed = false;
            if crate::ui::hit_test_gui_nav_bar_fullscreen_button(
                &self.nav_bar_state,
                self.cursor,
                self.logical_size.0,
                self.logical_size.1,
            ) {
                self.set_fullscreen(!self.fullscreen);
            } else if let Some(window) = self.window.as_ref() {
                window.request_redraw();
            }
            return;
        }
        if self.nav_bar_state.pressed {
            self.nav_bar_state.pressed = false;
            if let Some(window) = self.window.as_ref() {
                window.request_redraw();
            }
            if crate::ui::hit_test_gui_nav_bar_back(
                self.cursor,
                self.logical_size.0,
                self.logical_size.1,
            ) {
                if let Some(host) = self.window_host() {
                    if let Err(error) = session_dispatch_host_input(&host, HostInputEvent::Back) {
                        self.set_error(error);
                    }
                }
            }
            return;
        }
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        let Some(host) = self.window_host() else {
            return;
        };
        if gesture.live_runtime_pointer {
            let event = HostInputEvent::PointerUp {
                pointer_id: 0,
                x: gesture.last.0 as f32,
                y: gesture.last.1 as f32,
                button_state: 0,
                tool_type: PointerToolType::Mouse,
                modifiers: desktop_meta_state(self.modifiers),
            };
            if let Err(error) = session_dispatch_host_input(&host, event) {
                self.set_error(error);
            }
            return;
        }
        let was_layout_touch = gesture.layout_touch.released(
            &host,
            gesture.last,
            gesture.motion,
            gesture.target.as_ref(),
            TouchPointer {
                tool_type: gesture.tool_type,
                modifiers: desktop_meta_state(self.modifiers),
            },
        );
        match was_layout_touch {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                self.set_error(error);
                return;
            }
        }
        let (width, height) = self.logical_size;
        match interactive_pointer_release_action(
            gesture.start,
            gesture.last,
            MOUSE_TOUCH_SLOP,
            gesture.motion,
            gesture.target,
            width,
            height,
        ) {
            InteractivePointerReleaseAction::RuntimeSwipe => {
                let clamp = |value: f64, limit: u32| {
                    value.round().clamp(0.0, f64::from(limit.saturating_sub(1))) as u32
                };
                let start = (
                    clamp(gesture.start.0, width),
                    clamp(gesture.start.1, height),
                );
                let end = (clamp(gesture.last.0, width), clamp(gesture.last.1, height));
                let duration_ms = gesture.pressed_at.elapsed().as_millis().max(1) as u64;
                if let Err(error) = session_touch_swipe(&host, start, end, duration_ms, None) {
                    self.set_error(error);
                }
            }
            InteractivePointerReleaseAction::ProjectedScroll(delta_y) => {
                crate::host_window::session::scroll_active_surface(
                    &host,
                    delta_y,
                    gesture.start,
                    width,
                    height,
                );
            }
            InteractivePointerReleaseAction::Click(target) => {
                click_rendered_target(&host, target, "Host renderer click");
            }
            InteractivePointerReleaseAction::Ignore => {}
        }
    }

    fn key_input(&mut self, event: &KeyEvent) {
        if !self.interactive_input {
            return;
        }
        if event.state.is_pressed()
            && !event.repeat
            && is_fullscreen_shortcut_parts(event.physical_key, &event.logical_key)
        {
            self.set_fullscreen(!self.fullscreen);
            return;
        }
        if event.state.is_pressed() && is_screenshot_shortcut(self.modifiers, event) {
            if let Err(error) = self.save_screenshot() {
                eprintln!("Host screenshot failed");
                eprintln!("  error: {error}");
            }
            return;
        }
        let Some(host) = self.window_host() else {
            return;
        };
        let bare_escape_shortcut = is_bare_escape_back_shortcut(self.back_shortcut);
        if event.state.is_pressed()
            && !bare_escape_shortcut
            && is_back_shortcut(self.back_shortcut, self.modifiers, event)
        {
            if let Err(error) = session_dispatch_host_input(&host, HostInputEvent::Back) {
                self.set_error(error);
            }
            return;
        }
        let meta_state = desktop_meta_state(self.modifiers);
        let key_code = desktop_android_key_code(event);
        if event.state.is_pressed() {
            let characters = event
                .text
                .as_deref()
                .filter(|t| !t.is_empty())
                .map(str::to_owned);
            let composed = characters
                .as_deref()
                .is_some_and(|text| text.chars().nth(1).is_some());
            if !composed && (key_code != 0 || characters.is_some()) {
                match session_dispatch_host_input(
                    &host,
                    HostInputEvent::KeyDown {
                        key_code,
                        meta_state,
                        repeat_count: i32::from(event.repeat),
                        characters: characters.clone(),
                    },
                ) {
                    Ok(outcome) if outcome.handled != 0 => return,
                    Ok(_) => {
                        if bare_escape_shortcut
                            && is_back_shortcut(self.back_shortcut, self.modifiers, event)
                        {
                            if let Err(error) =
                                session_dispatch_host_input(&host, HostInputEvent::Back)
                            {
                                self.set_error(error);
                            }
                            return;
                        }
                    }
                    Err(error) => {
                        self.set_error(error);
                        return;
                    }
                }
            }
            if let Some((chars, key)) = desktop_input_key(event, self.modifiers) {
                if let Err(error) = session_key_input(&host, &chars, key) {
                    self.set_error(error);
                }
            }
        } else if key_code != 0 {
            if let Err(error) = session_dispatch_host_input(
                &host,
                HostInputEvent::KeyUp {
                    key_code,
                    meta_state,
                },
            ) {
                self.set_error(error);
            }
        }
    }
}

impl ApplicationHandler for DesktopApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (win_width, win_height) = self.window_logical_size();
        let window_icon = self.window_icon.as_ref().and_then(|icon| {
            winit::window::Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height).ok()
        });
        let attributes = Window::default_attributes()
            .with_title(self.title.clone())
            .with_window_icon(window_icon.clone());
        #[cfg(windows)]
        let attributes = winit::platform::windows::WindowAttributesExtWindows::with_taskbar_icon(
            attributes,
            window_icon,
        );
        let attributes = attributes
            .with_inner_size(LogicalSize::new(win_width, win_height))
            .with_resizable(false)
            .with_fullscreen(self.fullscreen.then_some(Fullscreen::Borderless(None)));
        let attributes = match self.docked {
            Some(place) => docked_attributes(attributes, place),
            None => attributes,
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.set_error(error);
                event_loop.exit();
                return;
            }
        };
        let surface = match Surface::new(&self.context, Arc::clone(&window)) {
            Ok(surface) => surface,
            Err(error) => {
                self.set_error(error);
                event_loop.exit();
                return;
            }
        };
        #[cfg(windows)]
        if !self.fullscreen && self.docked.is_none() {
            keep_on_screen(&window, win_width, win_height);
        }
        window.set_ime_allowed(self.interactive_input);
        window.set_cursor_visible(!self.dream);
        self.surface = Some(surface);
        self.last_surface_size = None;
        self.window = Some(window);
        self.window.as_ref().unwrap().request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.alive = false;
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                let started_at = crate::render_metrics::start_timing();
                if let Err(error) = self.present() {
                    self.set_error(error);
                    event_loop.exit();
                }
                crate::render_metrics::record_surface_present_elapsed(started_at);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = self.logical_point(position);
                if std::mem::take(&mut self.cursor_unreported) && self.dream {
                    return;
                }
                if self.gui_back_button {
                    let hovered = crate::ui::hit_test_gui_nav_bar_back(
                        self.cursor,
                        self.logical_size.0,
                        self.logical_size.1,
                    );
                    let fullscreen_hovered = crate::ui::hit_test_gui_nav_bar_fullscreen_button(
                        &self.nav_bar_state,
                        self.cursor,
                        self.logical_size.0,
                        self.logical_size.1,
                    );
                    if hovered != self.nav_bar_state.hovered
                        || fullscreen_hovered != self.nav_bar_state.fullscreen_hovered
                    {
                        self.nav_bar_state.hovered = hovered;
                        self.nav_bar_state.fullscreen_hovered = fullscreen_hovered;
                        if let Some(window) = self.window.as_ref() {
                            window.request_redraw();
                        }
                    }
                    if self.gesture.is_none() && self.cursor.1 >= f64::from(self.logical_size.1) {
                        if let Some(window) = self.window.as_ref() {
                            window.set_cursor(if hovered || fullscreen_hovered {
                                CursorIcon::Pointer
                            } else {
                                CursorIcon::Default
                            });
                        }
                        return;
                    }
                }
                if self.gesture.is_some() {
                    self.gesture_moved();
                } else if self.interactive_input && self.gesture.is_none() {
                    if let Some(host) = self.window_host() {
                        let event = HostInputEvent::PointerHover {
                            x: self.cursor.0 as f32,
                            y: self.cursor.1 as f32,
                            modifiers: desktop_meta_state(self.modifiers),
                        };
                        if let Ok(outcome) = session_dispatch_host_input(&host, event) {
                            if let Some(window) = self.window.as_ref() {
                                window.set_cursor(host_cursor_to_winit(outcome.cursor));
                            }
                        }
                    }
                }
            }
            WindowEvent::CursorLeft { .. } if self.interactive_input => {
                if self.nav_bar_state.hovered
                    || self.nav_bar_state.pressed
                    || self.nav_bar_state.fullscreen_hovered
                    || self.nav_bar_state.fullscreen_pressed
                {
                    self.nav_bar_state = crate::ui::GuiNavBarState {
                        fullscreen_active: self.fullscreen,
                        fullscreen_hidden: self.nav_bar_state.fullscreen_hidden,
                        ..crate::ui::GuiNavBarState::default()
                    };
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
                if let Some(host) = self.window_host() {
                    let event = HostInputEvent::PointerHoverExit {
                        x: self.cursor.0 as f32,
                        y: self.cursor.1 as f32,
                    };
                    let _ = session_dispatch_host_input(&host, event);
                }
                if let Some(window) = self.window.as_ref() {
                    window.set_cursor(CursorIcon::Default);
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match state {
                ElementState::Pressed => self.pointer_pressed(PointerToolType::Mouse),
                ElementState::Released => self.pointer_released(),
            },
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Back,
                ..
            } if self.interactive_input => {
                if let Some(host) = self.window_host() {
                    if let Err(error) = session_dispatch_host_input(&host, HostInputEvent::Back) {
                        self.set_error(error);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.interactive_input => {
                let (hscroll, vscroll, delta_y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x, y, (y * -48.0).round() as i32),
                    MouseScrollDelta::PixelDelta(position) => (
                        (position.x / 48.0) as f32,
                        (position.y / 48.0) as f32,
                        (-position.y).round() as i32,
                    ),
                };
                if let Some(host) = self.window_host() {
                    let origin = layout_content_origin(self.cursor);
                    let dispatched = session_dispatch_host_input(
                        &host,
                        HostInputEvent::Scroll {
                            x: (self.cursor.0 - origin.0) as f32,
                            y: (self.cursor.1 - origin.1) as f32,
                            delta_x: hscroll,
                            delta_y: vscroll,
                            modifiers: desktop_meta_state(self.modifiers),
                        },
                    );
                    let handled = matches!(dispatched, Ok(outcome) if outcome.handled != 0);
                    if !handled && delta_y != 0 {
                        crate::host_window::session::scroll_active_surface(
                            &host,
                            delta_y,
                            self.cursor,
                            self.logical_size.0,
                            self.logical_size.1,
                        );
                    }
                }
            }
            WindowEvent::Focused(focused) if self.interactive_input => {
                if !focused {
                    self.finger = None;
                    self.cancel_gesture();
                }
                if let Some(host) = self.window_host() {
                    let _ =
                        session_dispatch_host_input(&host, HostInputEvent::WindowFocus { focused });
                }
            }
            WindowEvent::ThemeChanged(theme) => {
                if let Some(host) = self.window_host() {
                    let dark = matches!(theme, winit::window::Theme::Dark);
                    let _ = session_dispatch_host_input(
                        &host,
                        HostInputEvent::SystemNightModeChanged { dark },
                    );
                }
            }
            WindowEvent::Touch(touch) if self.interactive_input => {
                if self.finger_acts_as_pointer(&touch) {
                    return;
                }
                let (x, y) = self.logical_point(touch.location);
                let pointer_id = (touch.id & 0x7fff_ffff) as i32;
                let event = match touch.phase {
                    TouchPhase::Started => HostInputEvent::PointerDown {
                        pointer_id,
                        x: x as f32,
                        y: y as f32,
                        button_state: 0,
                        tool_type: PointerToolType::Finger,
                        modifiers: desktop_meta_state(self.modifiers),
                        on_projected_target: false,
                    },
                    TouchPhase::Moved => HostInputEvent::PointerMove {
                        pointer_id,
                        x: x as f32,
                        y: y as f32,
                        button_state: 0,
                        tool_type: PointerToolType::Finger,
                        modifiers: desktop_meta_state(self.modifiers),
                    },
                    TouchPhase::Ended => HostInputEvent::PointerUp {
                        pointer_id,
                        x: x as f32,
                        y: y as f32,
                        button_state: 0,
                        tool_type: PointerToolType::Finger,
                        modifiers: desktop_meta_state(self.modifiers),
                    },
                    TouchPhase::Cancelled => HostInputEvent::PointerCancel {
                        pointer_id: Some(pointer_id),
                    },
                };
                if let Some(host) = self.window_host() {
                    if let Err(error) = session_dispatch_host_input(&host, event) {
                        self.set_error(error);
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                self.key_input(&event);
            }
            WindowEvent::Ime(Ime::Commit(text)) if self.interactive_input => {
                if let Some(host) = self.window_host() {
                    match session_dispatch_host_input(
                        &host,
                        HostInputEvent::TextInput { text: text.clone() },
                    ) {
                        Ok(outcome) if outcome.handled != 0 => {}
                        Ok(_) => {
                            if let Err(error) = session_key_input(&host, &text, InputKey::Text) {
                                self.set_error(error);
                            }
                        }
                        Err(error) => self.set_error(error),
                    }
                }
            }
            _ => {}
        }
    }
}

struct DesktopWindowHost(Arc<Window>);

impl SessionSurfaceHost for DesktopWindowHost {
    fn request_redraw(&self) {
        crate::render_metrics::record_host_redraw_request();
        self.0.request_redraw();
    }
}

struct DesktopSession {
    event_loop: RefCell<EventLoop<()>>,
    app: RefCell<DesktopApp>,
    alive: Cell<bool>,
    undock_requested: Rc<Cell<bool>>,
}

#[cfg(windows)]
const UNDOCK_MESSAGE: &str = "AesopFenestra.Undock";

#[cfg(windows)]
fn watch_for_undock_message(
    builder: &mut winit::event_loop::EventLoopBuilder<()>,
    requested: Rc<Cell<bool>>,
) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{RegisterWindowMessageW, MSG};
    use winit::platform::windows::EventLoopBuilderExtWindows;

    let name: Vec<u16> = UNDOCK_MESSAGE
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let message = unsafe { RegisterWindowMessageW(name.as_ptr()) };
    builder.with_msg_hook(move |pending| {
        let pending = unsafe { &*(pending as *const MSG) };
        if pending.message != message {
            return false;
        }
        requested.set(true);
        true
    });
}

impl DesktopSession {
    fn new(request: &ActivityWindowRequest, interactive_input: bool) -> Result<Self> {
        let undock_requested = Rc::new(Cell::new(false));
        let mut builder = EventLoop::builder();
        #[cfg(windows)]
        watch_for_undock_message(&mut builder, Rc::clone(&undock_requested));
        let event_loop = builder.build().map_err(|error| {
            FenestraError::with_source("failed to create desktop event loop", error)
        })?;
        let context = Context::new(event_loop.owned_display_handle()).map_err(|error| {
            FenestraError::new(format!(
                "failed to create desktop presentation context\nerror: {error}"
            ))
        })?;
        Ok(Self {
            event_loop: RefCell::new(event_loop),
            app: RefCell::new(DesktopApp::new(context, request, interactive_input)),
            alive: Cell::new(true),
            undock_requested,
        })
    }

    fn check_error(&self) -> Result<()> {
        let error = self.app.borrow_mut().error.take();
        match error {
            Some(error) => Err(FenestraError::new(error)),
            None => Ok(()),
        }
    }

    fn host_refresh_rate_millihertz(&self) -> Option<u32> {
        self.app
            .borrow()
            .window
            .as_ref()?
            .current_monitor()?
            .refresh_rate_millihertz()
            .filter(|refresh_rate| *refresh_rate > 0)
    }

    fn screenshot_flash_pending(&self) -> bool {
        self.app.borrow().screenshot_flash_pending()
    }
}

impl SessionSurfaceHost for DesktopSession {
    fn request_redraw(&self) {
        if let Some(window) = self.app.borrow().window.as_ref() {
            crate::render_metrics::record_host_redraw_request();
            window.request_redraw();
        }
    }
}

impl SessionLoopHost for DesktopSession {
    fn pump_events(&self, wake_seconds: f64) -> Result<()> {
        let mut timeout = Duration::from_secs_f64(wake_seconds.max(0.0));
        if let Some(until_hold) = self.app.borrow().time_until_hold() {
            timeout = timeout.min(until_hold);
        }
        let status = self
            .event_loop
            .borrow_mut()
            .pump_app_events(Some(timeout), &mut *self.app.borrow_mut());
        if matches!(status, PumpStatus::Exit(_)) {
            self.alive.set(false);
        }
        if self.undock_requested.replace(false) {
            self.app.borrow_mut().leave_dock();
        }
        self.app.borrow_mut().check_hold();
        self.check_error()
    }

    fn after_pump(&self) -> Result<()> {
        self.check_error()
    }

    fn is_alive(&self) -> bool {
        self.alive.get()
            && self.app.borrow().alive
            && !crate::host_window::session::session_finished()
    }
}

pub fn open_activity_window(
    request: &ActivityWindowRequest,
    click_handler: Option<ActivityClickHandler>,
) -> Result<()> {
    let autoclose = autoclose_after()?;
    let auto_clicks = auto_click_targets()?;
    let automation_active =
        std::env::var_os("AESOP_FENESTRA_AUTOMATION_SCRIPT").is_some() || !auto_clicks.is_empty();
    let interactive_input = !automation_active || automation_interactive_input()?;
    let _click_handler_guard = ActiveClickHandlerGuard::install(click_handler);
    let _render_surface_guard = ActiveRenderSurfaceGuard::install(initial_render_scroll_y()?);
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    let _direct_present_guard = crate::gles2::wgpu_presenter::DirectPresentGuard::enable();
    crate::host_window::session::set_screenshot_dir(request.screenshots_dir.clone());
    install_render_surface_state(request)?;
    let session = Rc::new(DesktopSession::new(request, interactive_input)?);
    session.pump_events(0.0)?;
    if !session.is_alive() {
        return session.check_error();
    }
    let interval_nanos = request.frame_interval_nanos.unwrap_or_else(|| {
        frame_interval_nanos_for_refresh_rate(session.host_refresh_rate_millihertz())
    });
    apply_runtime_frame_interval(interval_nanos)?;

    if let Some((script, log, opcode, usage, render, method)) = automation_script_from_env()? {
        return run_automation_script(
            session.as_ref(),
            script,
            autoclose,
            interval_nanos,
            log,
            opcode,
            usage,
            render,
            method,
        );
    }

    perform_session_auto_clicks(session.as_ref(), &auto_clicks)?;

    let started_at = Instant::now();
    let wake_seconds = (interval_nanos as f64 / NANOS_PER_SECOND_F64).min(MAX_EVENT_WAKE_SECONDS);
    let mut frame_clock = FrameClock::new(interval_nanos);
    let mut screenshot_flash_clock = FrameClock::new(interval_nanos);
    let mut wants_frames = true;
    while session.is_alive() {
        if should_autoclose(started_at, autoclose) {
            break;
        }
        let this_wake_seconds = if wants_frames {
            let now_nanos = started_at.elapsed().as_nanos() as i64;
            (frame_clock.nanos_until_next_frame(now_nanos) as f64 / NANOS_PER_SECOND_F64)
                .min(wake_seconds)
        } else if session.screenshot_flash_pending() {
            wake_seconds
        } else {
            idle_wake_seconds(wake_seconds)
        };
        session.pump_events(this_wake_seconds)?;

        if refresh_idle_render_surface() {
            wants_frames = true;
            frame_clock.reset();
        }

        let host_now_nanos = started_at.elapsed().as_nanos() as i64;
        if wants_frames {
            if let Some(pace) = frame_clock.poll(host_now_nanos) {
                wants_frames = drive_session_frame(session.as_ref(), pace.skipped_intervals())?;
                if !wants_frames {
                    frame_clock.reset();
                }
            }
        }

        if session.screenshot_flash_pending() {
            if screenshot_flash_clock.poll(host_now_nanos).is_some() {
                session.request_redraw();
            }
        } else {
            screenshot_flash_clock.reset();
        }

        session.after_pump()?;
    }
    session.check_error()
}

fn frame_interval_nanos_for_refresh_rate(refresh_rate_millihertz: Option<u32>) -> i64 {
    let Some(refresh_rate_millihertz) = refresh_rate_millihertz.filter(|rate| *rate > 0) else {
        return frame_interval_nanos_for_fps(FALLBACK_FRAMES_PER_SECOND);
    };
    (NANOS_PER_SECOND_MILLIHERTZ / u64::from(refresh_rate_millihertz)) as i64
}

/// F11 switches between windowed and full screen.
fn is_fullscreen_shortcut_parts(physical_key: PhysicalKey, logical_key: &Key) -> bool {
    physical_key == PhysicalKey::Code(KeyCode::F11) || *logical_key == Key::Named(NamedKey::F11)
}

fn is_screenshot_shortcut(modifiers: ModifiersState, event: &KeyEvent) -> bool {
    is_screenshot_shortcut_parts(modifiers, event.physical_key, &event.logical_key)
}

fn is_bare_escape_back_shortcut(shortcut: crate::config::BackShortcut) -> bool {
    matches!(
        shortcut.0,
        Some(crate::config::BackShortcutChord {
            modifiers: crate::config::BackShortcutModifiers {
                super_key: false,
                ctrl: false,
                alt: false,
                shift: false,
            },
            key: crate::config::BackShortcutKey::Escape,
        })
    )
}

fn is_back_shortcut(
    shortcut: crate::config::BackShortcut,
    modifiers: ModifiersState,
    event: &KeyEvent,
) -> bool {
    if matches!(
        &event.logical_key,
        Key::Named(NamedKey::GoBack | NamedKey::BrowserBack)
    ) {
        return true;
    }
    let Some(chord) = shortcut.0 else {
        return false;
    };
    is_back_shortcut_parts(chord, modifiers, event.physical_key, &event.logical_key)
}

fn is_back_shortcut_parts(
    chord: crate::config::BackShortcutChord,
    modifiers: ModifiersState,
    physical_key: PhysicalKey,
    logical_key: &Key,
) -> bool {
    if modifiers.super_key() != chord.modifiers.super_key
        || modifiers.control_key() != chord.modifiers.ctrl
        || modifiers.alt_key() != chord.modifiers.alt
        || modifiers.shift_key() != chord.modifiers.shift
    {
        return false;
    }
    use crate::config::BackShortcutKey;
    match chord.key {
        BackShortcutKey::Backspace => {
            physical_key == PhysicalKey::Code(KeyCode::Backspace)
                || matches!(logical_key, Key::Named(NamedKey::Backspace))
        }
        BackShortcutKey::Escape => {
            physical_key == PhysicalKey::Code(KeyCode::Escape)
                || matches!(logical_key, Key::Named(NamedKey::Escape))
        }
        BackShortcutKey::Enter => {
            matches!(
                physical_key,
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
            ) || matches!(logical_key, Key::Named(NamedKey::Enter))
        }
        BackShortcutKey::Tab => {
            physical_key == PhysicalKey::Code(KeyCode::Tab)
                || matches!(logical_key, Key::Named(NamedKey::Tab))
        }
        BackShortcutKey::Space => {
            physical_key == PhysicalKey::Code(KeyCode::Space)
                || matches!(logical_key, Key::Named(NamedKey::Space))
        }
        BackShortcutKey::Delete => {
            physical_key == PhysicalKey::Code(KeyCode::Delete)
                || matches!(logical_key, Key::Named(NamedKey::Delete))
        }
        BackShortcutKey::BracketLeft => {
            physical_key == PhysicalKey::Code(KeyCode::BracketLeft)
                || matches!(logical_key, Key::Character(text) if text == "[")
        }
        BackShortcutKey::BracketRight => {
            physical_key == PhysicalKey::Code(KeyCode::BracketRight)
                || matches!(logical_key, Key::Character(text) if text == "]")
        }
        BackShortcutKey::ArrowLeft => {
            physical_key == PhysicalKey::Code(KeyCode::ArrowLeft)
                || matches!(logical_key, Key::Named(NamedKey::ArrowLeft))
        }
        BackShortcutKey::ArrowRight => {
            physical_key == PhysicalKey::Code(KeyCode::ArrowRight)
                || matches!(logical_key, Key::Named(NamedKey::ArrowRight))
        }
        BackShortcutKey::ArrowUp => {
            physical_key == PhysicalKey::Code(KeyCode::ArrowUp)
                || matches!(logical_key, Key::Named(NamedKey::ArrowUp))
        }
        BackShortcutKey::ArrowDown => {
            physical_key == PhysicalKey::Code(KeyCode::ArrowDown)
                || matches!(logical_key, Key::Named(NamedKey::ArrowDown))
        }
        BackShortcutKey::Home => {
            physical_key == PhysicalKey::Code(KeyCode::Home)
                || matches!(logical_key, Key::Named(NamedKey::Home))
        }
        BackShortcutKey::End => {
            physical_key == PhysicalKey::Code(KeyCode::End)
                || matches!(logical_key, Key::Named(NamedKey::End))
        }
        BackShortcutKey::PageUp => {
            physical_key == PhysicalKey::Code(KeyCode::PageUp)
                || matches!(logical_key, Key::Named(NamedKey::PageUp))
        }
        BackShortcutKey::PageDown => {
            physical_key == PhysicalKey::Code(KeyCode::PageDown)
                || matches!(logical_key, Key::Named(NamedKey::PageDown))
        }
        BackShortcutKey::GoBack => {
            matches!(
                logical_key,
                Key::Named(NamedKey::GoBack | NamedKey::BrowserBack)
            )
        }
        BackShortcutKey::Letter(ch) => {
            let expected_code = match ch {
                'a' => Some(KeyCode::KeyA),
                'b' => Some(KeyCode::KeyB),
                'c' => Some(KeyCode::KeyC),
                'd' => Some(KeyCode::KeyD),
                'e' => Some(KeyCode::KeyE),
                'f' => Some(KeyCode::KeyF),
                'g' => Some(KeyCode::KeyG),
                'h' => Some(KeyCode::KeyH),
                'i' => Some(KeyCode::KeyI),
                'j' => Some(KeyCode::KeyJ),
                'k' => Some(KeyCode::KeyK),
                'l' => Some(KeyCode::KeyL),
                'm' => Some(KeyCode::KeyM),
                'n' => Some(KeyCode::KeyN),
                'o' => Some(KeyCode::KeyO),
                'p' => Some(KeyCode::KeyP),
                'q' => Some(KeyCode::KeyQ),
                'r' => Some(KeyCode::KeyR),
                's' => Some(KeyCode::KeyS),
                't' => Some(KeyCode::KeyT),
                'u' => Some(KeyCode::KeyU),
                'v' => Some(KeyCode::KeyV),
                'w' => Some(KeyCode::KeyW),
                'x' => Some(KeyCode::KeyX),
                'y' => Some(KeyCode::KeyY),
                'z' => Some(KeyCode::KeyZ),
                _ => None,
            };
            expected_code.is_some_and(|code| physical_key == PhysicalKey::Code(code))
                || matches!(logical_key, Key::Character(text) if text.chars().next().is_some_and(|c| c.to_ascii_lowercase() == ch))
        }
        BackShortcutKey::Digit(digit) => {
            let expected_code = match digit {
                0 => Some(KeyCode::Digit0),
                1 => Some(KeyCode::Digit1),
                2 => Some(KeyCode::Digit2),
                3 => Some(KeyCode::Digit3),
                4 => Some(KeyCode::Digit4),
                5 => Some(KeyCode::Digit5),
                6 => Some(KeyCode::Digit6),
                7 => Some(KeyCode::Digit7),
                8 => Some(KeyCode::Digit8),
                9 => Some(KeyCode::Digit9),
                _ => None,
            };
            let expected_char = char::from(b'0' + digit);
            expected_code.is_some_and(|code| physical_key == PhysicalKey::Code(code))
                || matches!(logical_key, Key::Character(text) if text.chars().next() == Some(expected_char))
        }
        BackShortcutKey::Function(number) => {
            let expected_named = match number {
                1 => Some(NamedKey::F1),
                2 => Some(NamedKey::F2),
                3 => Some(NamedKey::F3),
                4 => Some(NamedKey::F4),
                5 => Some(NamedKey::F5),
                6 => Some(NamedKey::F6),
                7 => Some(NamedKey::F7),
                8 => Some(NamedKey::F8),
                9 => Some(NamedKey::F9),
                10 => Some(NamedKey::F10),
                11 => Some(NamedKey::F11),
                12 => Some(NamedKey::F12),
                _ => None,
            };
            expected_named.is_some_and(|named| matches!(logical_key, Key::Named(k) if *k == named))
        }
    }
}

fn is_screenshot_shortcut_parts(
    modifiers: ModifiersState,
    physical_key: PhysicalKey,
    logical_key: &Key,
) -> bool {
    if !modifiers.super_key() {
        return false;
    }
    if physical_key == PhysicalKey::Code(KeyCode::KeyS) {
        return true;
    }
    matches!(logical_key, Key::Character(text) if text.eq_ignore_ascii_case("s"))
}

fn desktop_android_key_code(event: &KeyEvent) -> i32 {
    use crate::framework::android::view::key_event::*;
    match &event.logical_key {
        Key::Named(NamedKey::Escape) => return KEYCODE_ESCAPE,
        Key::Named(NamedKey::GoBack) | Key::Named(NamedKey::BrowserBack) => return KEYCODE_BACK,
        Key::Named(NamedKey::Enter) => {
            return if event.physical_key == PhysicalKey::Code(KeyCode::NumpadEnter) {
                KEYCODE_NUMPAD_ENTER
            } else {
                KEYCODE_ENTER
            };
        }
        Key::Named(NamedKey::Tab) => return KEYCODE_TAB,
        Key::Named(NamedKey::Space) => return KEYCODE_SPACE,
        Key::Named(NamedKey::Backspace) => return KEYCODE_DEL,
        Key::Named(NamedKey::Delete) => return KEYCODE_FORWARD_DEL,
        Key::Named(NamedKey::ArrowUp) => return KEYCODE_DPAD_UP,
        Key::Named(NamedKey::ArrowDown) => return KEYCODE_DPAD_DOWN,
        Key::Named(NamedKey::ArrowLeft) => return KEYCODE_DPAD_LEFT,
        Key::Named(NamedKey::ArrowRight) => return KEYCODE_DPAD_RIGHT,
        Key::Named(NamedKey::Home) => return KEYCODE_MOVE_HOME,
        Key::Named(NamedKey::End) => return KEYCODE_MOVE_END,
        Key::Named(NamedKey::PageUp) => return KEYCODE_PAGE_UP,
        Key::Named(NamedKey::PageDown) => return KEYCODE_PAGE_DOWN,
        Key::Named(NamedKey::GoHome) | Key::Named(NamedKey::BrowserHome) => return KEYCODE_HOME,
        Key::Named(NamedKey::ContextMenu) => return KEYCODE_MENU,
        Key::Named(NamedKey::AudioVolumeUp) => return KEYCODE_VOLUME_UP,
        Key::Named(NamedKey::AudioVolumeDown) => return KEYCODE_VOLUME_DOWN,
        Key::Named(NamedKey::AudioVolumeMute) => return KEYCODE_VOLUME_MUTE,
        Key::Named(NamedKey::F1) => return KEYCODE_F1,
        Key::Named(NamedKey::F2) => return KEYCODE_F1 + 1,
        Key::Named(NamedKey::F3) => return KEYCODE_F1 + 2,
        Key::Named(NamedKey::F4) => return KEYCODE_F1 + 3,
        Key::Named(NamedKey::F5) => return KEYCODE_F1 + 4,
        Key::Named(NamedKey::F6) => return KEYCODE_F1 + 5,
        Key::Named(NamedKey::F7) => return KEYCODE_F1 + 6,
        Key::Named(NamedKey::F8) => return KEYCODE_F1 + 7,
        Key::Named(NamedKey::F9) => return KEYCODE_F1 + 8,
        Key::Named(NamedKey::F10) => return KEYCODE_F1 + 9,
        Key::Named(NamedKey::F11) => return KEYCODE_F1 + 10,
        Key::Named(NamedKey::F12) => return KEYCODE_F12,
        Key::Character(s) => {
            if let Some(ch) = s.chars().next() {
                match ch.to_ascii_lowercase() {
                    'a'..='z' => {
                        return KEYCODE_A + i32::from(ch.to_ascii_lowercase() as u8 - b'a')
                    }
                    '0'..='9' => return KEYCODE_0 + i32::from(ch as u8 - b'0'),
                    ',' | '<' => return KEYCODE_COMMA,
                    '.' | '>' => return KEYCODE_PERIOD,
                    '`' | '~' => return KEYCODE_GRAVE,
                    '-' | '_' => return KEYCODE_MINUS,
                    '=' | '+' => return KEYCODE_EQUALS,
                    '[' | '{' => return KEYCODE_LEFT_BRACKET,
                    ']' | '}' => return KEYCODE_RIGHT_BRACKET,
                    '\\' | '|' => return KEYCODE_BACKSLASH,
                    ';' | ':' => return KEYCODE_SEMICOLON,
                    '\'' | '"' => return KEYCODE_APOSTROPHE,
                    '/' | '?' => return KEYCODE_SLASH,
                    ' ' => return KEYCODE_SPACE,
                    _ => {}
                }
            }
        }
        _ => {}
    }
    match event.physical_key {
        PhysicalKey::Code(KeyCode::KeyA) => KEYCODE_A,
        PhysicalKey::Code(KeyCode::KeyB) => KEYCODE_A + 1,
        PhysicalKey::Code(KeyCode::KeyC) => KEYCODE_C,
        PhysicalKey::Code(KeyCode::KeyD) => KEYCODE_A + 3,
        PhysicalKey::Code(KeyCode::KeyE) => KEYCODE_A + 4,
        PhysicalKey::Code(KeyCode::KeyF) => KEYCODE_A + 5,
        PhysicalKey::Code(KeyCode::KeyG) => KEYCODE_A + 6,
        PhysicalKey::Code(KeyCode::KeyH) => KEYCODE_A + 7,
        PhysicalKey::Code(KeyCode::KeyI) => KEYCODE_A + 8,
        PhysicalKey::Code(KeyCode::KeyJ) => KEYCODE_A + 9,
        PhysicalKey::Code(KeyCode::KeyK) => KEYCODE_A + 10,
        PhysicalKey::Code(KeyCode::KeyL) => KEYCODE_A + 11,
        PhysicalKey::Code(KeyCode::KeyM) => KEYCODE_A + 12,
        PhysicalKey::Code(KeyCode::KeyN) => KEYCODE_A + 13,
        PhysicalKey::Code(KeyCode::KeyO) => KEYCODE_A + 14,
        PhysicalKey::Code(KeyCode::KeyP) => KEYCODE_A + 15,
        PhysicalKey::Code(KeyCode::KeyQ) => KEYCODE_A + 16,
        PhysicalKey::Code(KeyCode::KeyR) => KEYCODE_A + 17,
        PhysicalKey::Code(KeyCode::KeyS) => KEYCODE_A + 18,
        PhysicalKey::Code(KeyCode::KeyT) => KEYCODE_A + 19,
        PhysicalKey::Code(KeyCode::KeyU) => KEYCODE_A + 20,
        PhysicalKey::Code(KeyCode::KeyV) => KEYCODE_V,
        PhysicalKey::Code(KeyCode::KeyW) => KEYCODE_A + 22,
        PhysicalKey::Code(KeyCode::KeyX) => KEYCODE_X,
        PhysicalKey::Code(KeyCode::KeyY) => KEYCODE_A + 24,
        PhysicalKey::Code(KeyCode::KeyZ) => KEYCODE_Z,
        PhysicalKey::Code(KeyCode::Digit0) => KEYCODE_0,
        PhysicalKey::Code(KeyCode::Digit1) => KEYCODE_1,
        PhysicalKey::Code(KeyCode::Digit2) => KEYCODE_2,
        PhysicalKey::Code(KeyCode::Digit3) => KEYCODE_3,
        PhysicalKey::Code(KeyCode::Digit4) => KEYCODE_4,
        PhysicalKey::Code(KeyCode::Digit5) => KEYCODE_5,
        PhysicalKey::Code(KeyCode::Digit6) => KEYCODE_6,
        PhysicalKey::Code(KeyCode::Digit7) => KEYCODE_7,
        PhysicalKey::Code(KeyCode::Digit8) => KEYCODE_8,
        PhysicalKey::Code(KeyCode::Digit9) => KEYCODE_9,
        PhysicalKey::Code(KeyCode::ShiftLeft) => KEYCODE_SHIFT_LEFT,
        PhysicalKey::Code(KeyCode::ShiftRight) => KEYCODE_SHIFT_RIGHT,
        PhysicalKey::Code(KeyCode::ControlLeft) => KEYCODE_CTRL_LEFT,
        PhysicalKey::Code(KeyCode::ControlRight) => KEYCODE_CTRL_RIGHT,
        PhysicalKey::Code(KeyCode::AltLeft) => KEYCODE_ALT_LEFT,
        PhysicalKey::Code(KeyCode::AltRight) => KEYCODE_ALT_RIGHT,
        PhysicalKey::Code(KeyCode::SuperLeft) => KEYCODE_META_LEFT,
        PhysicalKey::Code(KeyCode::SuperRight) => KEYCODE_META_RIGHT,
        _ => KEYCODE_UNKNOWN,
    }
}

fn desktop_input_key(event: &KeyEvent, modifiers: ModifiersState) -> Option<(String, InputKey)> {
    desktop_input_key_parts(&event.logical_key, event.text.as_deref(), modifiers)
}

fn desktop_input_key_parts(
    key: &Key,
    text: Option<&str>,
    modifiers: ModifiersState,
) -> Option<(String, InputKey)> {
    let shortcut = modifiers.super_key() || modifiers.control_key() && !modifiers.alt_key();
    match key {
        Key::Named(NamedKey::Enter) => Some((String::new(), InputKey::Enter)),
        Key::Named(NamedKey::Backspace) => Some((String::new(), InputKey::DeleteBackward)),
        Key::Named(NamedKey::Delete) => Some((String::new(), InputKey::DeleteForward)),
        Key::Named(NamedKey::ArrowLeft) => Some((String::new(), InputKey::Left)),
        Key::Named(NamedKey::ArrowRight) => Some((String::new(), InputKey::Right)),
        Key::Named(NamedKey::Home) => Some((String::new(), InputKey::Home)),
        Key::Named(NamedKey::End) => Some((String::new(), InputKey::End)),
        Key::Character(_) if !shortcut => text.map(|text| (text.to_owned(), InputKey::Text)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_docked_window_has_no_title_bar_is_not_activated_and_sits_at_its_place() {
        let place = DockedPlace {
            x: -1920,
            y: 32,
            width: 367,
            height: 754,
        };

        let attributes = docked_attributes(Window::default_attributes(), place);

        assert!(!attributes.decorations);
        assert!(!attributes.active);
        assert_eq!(
            attributes.position,
            Some(PhysicalPosition::new(-1920, 32).into())
        );
        assert_eq!(
            attributes.inner_size,
            Some(PhysicalSize::new(367, 754).into())
        );
    }

    #[test]
    fn winit_millihertz_refresh_rate_maps_to_nanosecond_interval() {
        assert_eq!(
            frame_interval_nanos_for_refresh_rate(Some(60_000)),
            16_666_666
        );
        assert_eq!(
            frame_interval_nanos_for_refresh_rate(Some(59_940)),
            16_683_350
        );
        assert_eq!(
            frame_interval_nanos_for_refresh_rate(Some(120_000)),
            8_333_333
        );
    }

    #[test]
    fn unavailable_winit_refresh_rate_uses_documented_fallback() {
        assert_eq!(
            frame_interval_nanos_for_refresh_rate(None),
            frame_interval_nanos_for_fps(FALLBACK_FRAMES_PER_SECOND)
        );
    }

    #[test]
    fn winit_keyboard_input_uses_produced_text_instead_of_logical_key_label() {
        let logical_key = Key::Character("e".into());

        assert_eq!(
            desktop_input_key_parts(&logical_key, Some("é"), ModifiersState::empty()),
            Some(("é".to_owned(), InputKey::Text))
        );
    }

    #[test]
    fn a_shortcut_types_nothing_but_control_alt_still_types_its_character() {
        let key = Key::Character("v".into());

        for held in [ModifiersState::CONTROL, ModifiersState::SUPER] {
            assert_eq!(desktop_input_key_parts(&key, Some("v"), held), None);
        }
        assert_eq!(
            desktop_input_key_parts(
                &key,
                Some("@"),
                ModifiersState::CONTROL | ModifiersState::ALT
            ),
            Some(("@".to_owned(), InputKey::Text))
        );
    }

    #[test]
    fn winit_dead_key_waits_for_ime_commit() {
        assert_eq!(
            desktop_input_key_parts(&Key::Dead(Some('`')), None, ModifiersState::empty()),
            None
        );
    }

    // Truth origin: REPORT.md 7b asks for "a key to switch" but names none; F11
    // is the common desktop key for it and is this change's choice, pinned here.
    #[test]
    fn winit_f11_toggles_full_screen_and_other_keys_do_not() {
        assert!(is_fullscreen_shortcut_parts(
            PhysicalKey::Code(KeyCode::F11),
            &Key::Named(NamedKey::F11)
        ));
        assert!(is_fullscreen_shortcut_parts(
            PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
            &Key::Named(NamedKey::F11)
        ));
        assert!(!is_fullscreen_shortcut_parts(
            PhysicalKey::Code(KeyCode::F10),
            &Key::Named(NamedKey::F10)
        ));
    }

    #[test]
    fn winit_command_s_is_consumed_as_the_host_screenshot_shortcut() {
        assert!(is_screenshot_shortcut_parts(
            ModifiersState::SUPER,
            PhysicalKey::Code(KeyCode::KeyS),
            &Key::Character("ß".into())
        ));
        assert!(is_screenshot_shortcut_parts(
            ModifiersState::SUPER,
            PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
            &Key::Character("S".into())
        ));
        assert!(!is_screenshot_shortcut_parts(
            ModifiersState::empty(),
            PhysicalKey::Code(KeyCode::KeyS),
            &Key::Character("s".into())
        ));
        assert!(!is_screenshot_shortcut_parts(
            ModifiersState::SUPER,
            PhysicalKey::Code(KeyCode::KeyA),
            &Key::Character("a".into())
        ));
    }

    #[test]
    fn configurable_back_shortcut_matches_cmd_backspace_escape_and_cmd_bracket() {
        let default_chord = crate::config::BackShortcut::default().0.unwrap();
        assert!(is_back_shortcut_parts(
            default_chord,
            ModifiersState::SUPER,
            PhysicalKey::Code(KeyCode::Backspace),
            &Key::Named(NamedKey::Backspace)
        ));
        assert!(!is_back_shortcut_parts(
            default_chord,
            ModifiersState::empty(),
            PhysicalKey::Code(KeyCode::Backspace),
            &Key::Named(NamedKey::Backspace)
        ));

        let escape_shortcut = crate::config::BackShortcut::parse_str("escape").unwrap();
        assert!(is_bare_escape_back_shortcut(escape_shortcut));
        assert!(is_back_shortcut_parts(
            escape_shortcut.0.unwrap(),
            ModifiersState::empty(),
            PhysicalKey::Code(KeyCode::Escape),
            &Key::Named(NamedKey::Escape)
        ));

        let bracket_shortcut = crate::config::BackShortcut::parse_str("cmd+[").unwrap();
        assert!(!is_bare_escape_back_shortcut(bracket_shortcut));
        assert!(is_back_shortcut_parts(
            bracket_shortcut.0.unwrap(),
            ModifiersState::SUPER,
            PhysicalKey::Code(KeyCode::BracketLeft),
            &Key::Character("[".into())
        ));
    }
}
