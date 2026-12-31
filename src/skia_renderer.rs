use std::cell::RefCell;
use std::sync::OnceLock;

#[cfg(not(target_os = "emscripten"))]
use skia_safe::FontStyle;
use skia_safe::{
    canvas, paint, surfaces, AlphaType, BlurStyle, Color, ColorType, Data, EncodedImageFormat,
    FilterMode, Font, FontMgr, Image, ImageInfo, MaskFilter, Matrix, MipmapMode, Paint, Path,
    Point, Point3, RRect, Rect, SamplingOptions, Typeface,
};

use crate::error::{FenestraError, Result};
use crate::font_fallback::{draw_text, has_glyph, text_width};
use crate::render_metrics;
use crate::ui::{
    activity_action_bar_layout, activity_dialog_button_frames, activity_dialog_content_rect,
    activity_dialog_frame, activity_dialog_item_frames, activity_overlay_frame,
    activity_overlay_item_frames, offset_dialog_element, toast_pill_frame,
    window_layer_scrim_color, ActivityActionBar, ActivityDialogOverlay, ActivityImage,
    ActivityImageContent, ActivityOverlay, ActivityRect, ActivityRuntimeCanvasFrame,
    ActivityRuntimeCanvasOp, ActivityRuntimeCanvasPaint, ActivityRuntimeCanvasStrokeJoin,
    ActivityRuntimeCanvasTextAlign, ActivitySurfaceState, ActivityTextAccessory,
    ActivityTextAlignment, ActivityTextElement, ActivityTextKind, ActivityWindowLayer,
    ActivityWindowLayerContent, ActivityWindowLayerKind, ResolvedDrawableLayer,
    ResolvedShapeDrawable, ResolvedShapeKind, ResolvedVectorDrawable, ResolvedVectorPath,
    ACTION_BAR_HEIGHT, ACTIVITY_DIALOG_ITEM_HEIGHT, ACTIVITY_OVERLAY_ITEM_HEIGHT,
};

use crate::layout_render::{CHOICE_MARK_SIZE, SWITCH_WIDTH};

const BACKGROUND: Color = Color::from_argb(255, 244, 246, 248);
const FLOATING_SCRIM: u32 = 0x99_00_00_00;
const FLOATING_PANEL_FILL: u32 = 0xff_fa_fa_fa;
const FALLBACK_CONTROL_FILL: Color = Color::from_argb(255, 255, 255, 255);
const FALLBACK_CONTROL_STROKE: Color = Color::from_argb(255, 206, 212, 222);
const FALLBACK_CONTROL_TEXT: Color = Color::from_argb(255, 15, 23, 42);
const LABEL_TEXT: Color = Color::from_argb(255, 32, 34, 38);
const OVERFLOW_ONLY_FOREGROUND: u32 = 0xff20_2226;
const TEXT_CURSOR: Color = Color::from_argb(255, 32, 34, 38);
const LIST_ITEM_FILL: Color = Color::from_argb(255, 255, 255, 255);
const LIST_ITEM_PRIMARY_TEXT: Color = Color::from_argb(255, 28, 32, 38);
const LIST_ITEM_SECONDARY_TEXT: Color = Color::from_argb(255, 93, 101, 112);
const LIST_ITEM_DIVIDER: Color = Color::from_argb(255, 224, 229, 236);
const SWITCH_TRACK_ON: Color = Color::from_argb(255, 70, 120, 220);
const SWITCH_TRACK_OFF: Color = Color::from_argb(255, 183, 190, 202);
const SWITCH_THUMB: Color = Color::from_argb(255, 255, 255, 255);
const LIST_VALUE_CHEVRON: Color = Color::from_argb(255, 112, 122, 138);
const POPUP_FILL: Color = Color::from_argb(255, 255, 255, 255);
const POPUP_STROKE: Color = Color::from_argb(255, 196, 202, 212);
const POPUP_DIVIDER: Color = Color::from_argb(255, 226, 232, 240);
const POPUP_TEXT: Color = Color::from_argb(255, 24, 28, 36);
const POPUP_DISABLED_TEXT: Color = Color::from_argb(255, 148, 158, 172);
// cite: frameworks-base PhoneWindow.java#Window_backgroundDimAmount
const DIALOG_SCRIM: Color = Color::from_argb(128, 0, 0, 0);
const DIALOG_FILL: Color = Color::from_argb(255, 255, 255, 255);
const DIALOG_STROKE: Color = Color::from_argb(255, 210, 216, 226);
const DIALOG_TITLE: Color = Color::from_argb(255, 20, 24, 32);
const DIALOG_BUTTON_TEXT: Color = Color::from_argb(255, 37, 99, 235);
const TOAST_PILL_FILL: Color = Color::from_argb(228, 30, 34, 42);
const TOAST_PILL_TEXT: Color = Color::from_argb(255, 255, 255, 255);

// cite: frameworks-base themes.xml#lightY, lightZ, lightRadius, ambientShadowAlpha, spotShadowAlpha
// cite: frameworks-base dimens.xml#light_y, light_z, light_radius, ambient_shadow_alpha, spot_shadow_alpha
const SHADOW_LIGHT_Y: f32 = 0.0;
const SHADOW_LIGHT_Z: f32 = 500.0;
const SHADOW_LIGHT_RADIUS: f32 = 800.0;
const SHADOW_AMBIENT_ALPHA: f32 = 0.039;
const SHADOW_SPOT_ALPHA: f32 = 0.19;
// cite: frameworks-base styles_material.xml#Widget.Material.ActionBar
// cite: frameworks-base dimens_material.xml#action_bar_elevation_material
const DECOR_ACTION_BAR_ELEVATION_PX: f32 = 4.0;
// cite: frameworks-base themes_material.xml#windowElevation
// cite: frameworks-base dimens_material.xml#floating_window_z
const FLOATING_WINDOW_ELEVATION_PX: f32 = 16.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkiaSurfaceImage {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
    pub pixels: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkiaSurfaceOutput {
    Png,
    Pixels,
    PixelsAndPng,
}

pub fn render_surface_state(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
) -> Result<SkiaSurfaceImage> {
    render_surface_state_scaled(width, height, surface, 1.0)
}

pub fn render_surface_state_scaled(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled_internal(
        width,
        height,
        &surface.message,
        &surface.text_elements,
        &surface.runtime_canvas_frames,
        &surface.overlays,
        &surface.dialogs,
        &surface.window_layers,
        surface.action_bar.as_ref(),
        surface.floating_panel,
        surface.window_background,
        pixel_scale,
        SkiaSurfaceOutput::Png,
    )
}

pub fn render_surface_state_pixels_scaled(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled_internal(
        width,
        height,
        &surface.message,
        &surface.text_elements,
        &surface.runtime_canvas_frames,
        &surface.overlays,
        &surface.dialogs,
        &surface.window_layers,
        surface.action_bar.as_ref(),
        surface.floating_panel,
        surface.window_background,
        pixel_scale,
        SkiaSurfaceOutput::Pixels,
    )
}

pub fn render_surface_state_pixels_and_png_scaled(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled_internal(
        width,
        height,
        &surface.message,
        &surface.text_elements,
        &surface.runtime_canvas_frames,
        &surface.overlays,
        &surface.dialogs,
        &surface.window_layers,
        surface.action_bar.as_ref(),
        surface.floating_panel,
        surface.window_background,
        pixel_scale,
        SkiaSurfaceOutput::PixelsAndPng,
    )
}

pub fn render_surface_state_pixels_into_scaled(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
    pixel_scale: f32,
    out_pixels: &mut [u32],
) -> Result<(u32, u32)> {
    render_surface_state_pixels_with_nav_bar_into_scaled(
        width,
        height,
        surface,
        pixel_scale,
        None,
        out_pixels,
    )
}

pub fn render_gui_nav_bar_pixels_scaled(
    width: u32,
    nav_bar: crate::ui::GuiNavBarState,
    window_background: Option<u32>,
    pixel_scale: f32,
) -> Result<(Vec<u32>, u32, u32)> {
    let nav_height = crate::ui::GUI_NAV_BAR_HEIGHT;
    let (pixel_w, pixel_h) = scaled_surface_size(width, nav_height, pixel_scale);
    let mut surface = skia_safe::surfaces::raster_n32_premul((pixel_w as i32, pixel_h as i32))
        .ok_or_else(|| FenestraError::new("failed to allocate Skia nav bar surface"))?;
    {
        let canvas = surface.canvas();
        let scale_x = pixel_w as f32 / width.max(1) as f32;
        let scale_y = pixel_h as f32 / nav_height.max(1) as f32;
        canvas.scale((scale_x, scale_y));
        draw_gui_nav_bar(
            canvas,
            width,
            0,
            nav_bar,
            SurfaceThemeColors::default(),
            window_background,
        );
    }
    let image = surface.image_snapshot();
    let info = ImageInfo::new(
        (pixel_w as i32, pixel_h as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let row_bytes = (pixel_w as usize) * 4;
    let mut pixel_bytes = vec![0u8; row_bytes * (pixel_h as usize)];
    if !image.read_pixels(
        &info,
        &mut pixel_bytes,
        row_bytes,
        (0, 0),
        skia_safe::image::CachingHint::Disallow,
    ) {
        return Err(FenestraError::new("failed to read Skia nav bar pixels"));
    }
    let mut out = vec![0u32; (pixel_w as usize) * (pixel_h as usize)];
    write_opaque_softbuffer_pixels(&pixel_bytes, BACKGROUND, &mut out);
    Ok((out, pixel_w, pixel_h))
}

pub fn render_surface_state_pixels_with_nav_bar_into_scaled(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
    pixel_scale: f32,
    nav_bar: Option<crate::ui::GuiNavBarState>,
    out_pixels: &mut [u32],
) -> Result<(u32, u32)> {
    with_rendered_activity_surface(
        width,
        height,
        &surface.message,
        &surface.text_elements,
        &surface.runtime_canvas_frames,
        &surface.overlays,
        &surface.dialogs,
        &surface.window_layers,
        surface.action_bar.as_ref(),
        surface.floating_panel,
        surface.window_background,
        nav_bar,
        pixel_scale,
        false,
        |_png, pixel_bytes, surface_width, surface_height| {
            let expected = (surface_width as usize) * (surface_height as usize);
            if out_pixels.len() != expected {
                return Err(FenestraError::new(format!(
                    "Skia softbuffer output pixel count mismatch\nexpected: {expected}\ngot: {}",
                    out_pixels.len()
                )));
            }
            write_opaque_softbuffer_pixels(pixel_bytes, BACKGROUND, out_pixels);
            Ok((surface_width as u32, surface_height as u32))
        },
    )
}

#[cfg(windows)]
pub(crate) fn with_premultiplied_surface_pixels<R>(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
    pixel_scale: f32,
    nav_bar: Option<crate::ui::GuiNavBarState>,
    use_pixels: impl FnOnce(&[u8], (u32, u32)) -> Result<R>,
) -> Result<R> {
    with_rendered_activity_surface(
        width,
        height,
        &surface.message,
        &surface.text_elements,
        &surface.runtime_canvas_frames,
        &surface.overlays,
        &surface.dialogs,
        &surface.window_layers,
        surface.action_bar.as_ref(),
        surface.floating_panel,
        surface.window_background,
        nav_bar,
        pixel_scale,
        false,
        |_png, pixel_bytes, width, height| use_pixels(pixel_bytes, (width as u32, height as u32)),
    )
}

#[cfg(test)]
pub fn render_activity_surface(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled(
        width,
        height,
        message,
        elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        action_bar,
        floating_panel,
        window_background,
        1.0,
    )
}

#[cfg(test)]
pub fn render_activity_surface_scaled(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled_internal(
        width,
        height,
        message,
        elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        &[],
        action_bar,
        floating_panel,
        window_background,
        pixel_scale,
        SkiaSurfaceOutput::Png,
    )
}

#[cfg(test)]
pub fn render_activity_surface_pixels_scaled(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled_internal(
        width,
        height,
        message,
        elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        &[],
        action_bar,
        floating_panel,
        window_background,
        pixel_scale,
        SkiaSurfaceOutput::Pixels,
    )
}

#[cfg(test)]
pub fn render_activity_surface_pixels_and_png_scaled(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    render_activity_surface_scaled_internal(
        width,
        height,
        message,
        elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        &[],
        action_bar,
        floating_panel,
        window_background,
        pixel_scale,
        SkiaSurfaceOutput::PixelsAndPng,
    )
}

pub fn scaled_surface_size(width: u32, height: u32, pixel_scale: f32) -> (u32, u32) {
    let (surface_width, surface_height, _) = scaled_surface_dimensions(width, height, pixel_scale);
    (surface_width as u32, surface_height as u32)
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn render_activity_surface_pixels_into_scaled(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
    pixel_scale: f32,
    out_pixels: &mut [u32],
) -> Result<(u32, u32)> {
    with_rendered_activity_surface(
        width,
        height,
        message,
        elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        &[],
        action_bar,
        floating_panel,
        window_background,
        None,
        pixel_scale,
        false,
        |_png, pixel_bytes, surface_width, surface_height| {
            let expected = (surface_width as usize) * (surface_height as usize);
            if out_pixels.len() != expected {
                return Err(FenestraError::new(format!(
                    "Skia softbuffer output pixel count mismatch\nexpected: {expected}\ngot: {}",
                    out_pixels.len()
                )));
            }
            write_opaque_softbuffer_pixels(pixel_bytes, BACKGROUND, out_pixels);
            Ok((surface_width as u32, surface_height as u32))
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn render_activity_surface_scaled_internal(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    window_layers: &[ActivityWindowLayer],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
    pixel_scale: f32,
    output: SkiaSurfaceOutput,
) -> Result<SkiaSurfaceImage> {
    let want_png = matches!(
        output,
        SkiaSurfaceOutput::Png | SkiaSurfaceOutput::PixelsAndPng
    );
    with_rendered_activity_surface(
        width,
        height,
        message,
        elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        window_layers,
        action_bar,
        floating_panel,
        window_background,
        None,
        pixel_scale,
        want_png,
        |png, pixel_bytes, surface_width, surface_height| {
            let pixels = match output {
                SkiaSurfaceOutput::Pixels | SkiaSurfaceOutput::PixelsAndPng => {
                    opaque_softbuffer_pixels(pixel_bytes, BACKGROUND)
                }
                SkiaSurfaceOutput::Png => Vec::new(),
            };

            Ok(SkiaSurfaceImage {
                width: surface_width as u32,
                height: surface_height as u32,
                png,
                pixels,
            })
        },
    )
}

thread_local! {
    static RASTER_SCRATCH: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[allow(clippy::too_many_arguments)]
fn with_rendered_activity_surface<R>(
    width: u32,
    height: u32,
    message: &str,
    elements: &[ActivityTextElement],
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    overlays: &[ActivityOverlay],
    dialogs: &[ActivityDialogOverlay],
    window_layers: &[ActivityWindowLayer],
    action_bar: Option<&ActivityActionBar>,
    floating_panel: Option<ActivityRect>,
    window_background: Option<u32>,
    nav_bar: Option<crate::ui::GuiNavBarState>,
    pixel_scale: f32,
    want_png: bool,
    finish: impl FnOnce(Vec<u8>, &[u8], i32, i32) -> Result<R>,
) -> Result<R> {
    if width == 0 || height == 0 {
        return Err(FenestraError::new(format!(
            "Skia render surface requires nonzero dimensions\nsize: {width}x{height}"
        )));
    }

    let total_height = if nav_bar.is_some() {
        height.saturating_add(crate::ui::GUI_NAV_BAR_HEIGHT)
    } else {
        height
    };
    let (surface_width, surface_height, scale) =
        scaled_surface_dimensions(width, total_height, pixel_scale);
    let image_info = ImageInfo::new(
        (surface_width, surface_height),
        ColorType::BGRA8888,
        AlphaType::Premul,
        None,
    );
    let row_bytes = surface_width as usize * 4;
    let byte_len = row_bytes * surface_height as usize;
    RASTER_SCRATCH.with(|scratch| {
        let mut pixel_bytes = scratch.borrow_mut();
        if pixel_bytes.len() != byte_len {
            pixel_bytes.resize(byte_len, 0);
        }
        let mut surface = surfaces::wrap_pixels(&image_info, &mut pixel_bytes, row_bytes, None)
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "failed to create Skia raster surface\nsize: {surface_width}x{surface_height}"
                ))
            })?;

        {
            let canvas = surface.canvas();
            let theme_colors = surface_theme_colors(elements);
            // cite: frameworks-base PhoneWindow.java#Window_windowBackground
            canvas.clear(
                window_background
                    .map(android_argb_color)
                    .or(theme_colors.background_color())
                    .unwrap_or(BACKGROUND),
            );
            canvas.scale((scale, scale));
            if nav_bar.is_some() {
                canvas.save();
                canvas.clip_rect(
                    Rect::from_xywh(0.0, 0.0, width as f32, height as f32),
                    None,
                    Some(false),
                );
            }

            if let Some(panel) = floating_panel {
                canvas.draw_rect(
                    Rect::from_xywh(0.0, 0.0, width as f32, height as f32),
                    &fill_paint(android_argb_color(FLOATING_SCRIM)),
                );
                let panel_rect = Rect::from_xywh(
                    panel.x as f32,
                    panel.y as f32,
                    panel.width as f32,
                    panel.height as f32,
                );
                let panel_color = theme_colors
                    .background_color()
                    .unwrap_or(android_argb_color(FLOATING_PANEL_FILL));
                canvas.draw_round_rect(panel_rect, 6.0, 6.0, &fill_paint(panel_color));
                canvas.save();
                canvas.clip_rect(panel_rect, None, Some(true));
            }

            if elements.is_empty() {
                if runtime_canvas_frames.is_empty() {
                    draw_bootstrap_message(canvas, message);
                } else {
                    let frame = Rect::from_xywh(0.0, 0.0, width as f32, height as f32);
                    for (frame_index, runtime_canvas_frame) in
                        runtime_canvas_frames.iter().enumerate()
                    {
                        draw_runtime_canvas_frame_with_window_layer(
                            canvas,
                            &frame,
                            width,
                            height,
                            frame_index,
                            runtime_canvas_frame,
                            window_layers,
                        );
                    }
                }
            } else {
                // cite: frameworks-base ViewOutlineProvider.java#BACKGROUND
                for element in elements {
                    if element.elevation_px == 0 || element.background_color.is_none() {
                        continue;
                    }
                    let frame = element_rect(element);
                    draw_elevation_shadow(
                        canvas,
                        width,
                        height,
                        frame,
                        element.background_corner_radius as f32,
                        element.elevation_px as f32,
                    );
                }
                // cite: frameworks-base SurfaceView.java#dispatchDraw, clearSurfaceViewPort
                let first_above_canvas = if runtime_canvas_frames.is_empty() {
                    0
                } else {
                    elements
                        .iter()
                        .rposition(|element| element.kind == ActivityTextKind::Surface)
                        .unwrap_or(elements.len())
                };
                for element in &elements[..first_above_canvas] {
                    if !is_background_only_element(element) {
                        continue;
                    }
                    draw_text_element(
                        canvas,
                        width,
                        height,
                        element,
                        runtime_canvas_frames,
                        theme_colors,
                    )?;
                }
                if !runtime_canvas_frames.is_empty()
                    && !elements
                        .iter()
                        .any(|element| matches!(element.kind, ActivityTextKind::RuntimeViewRoot))
                {
                    let frame = Rect::from_xywh(0.0, 0.0, width as f32, height as f32);
                    for (frame_index, runtime_canvas_frame) in
                        runtime_canvas_frames.iter().enumerate()
                    {
                        draw_runtime_canvas_frame_with_window_layer(
                            canvas,
                            &frame,
                            width,
                            height,
                            frame_index,
                            runtime_canvas_frame,
                            window_layers,
                        );
                    }
                }
                // cite: frameworks-base ViewGroup.java#dispatchDraw, drawChild
                for (index, element) in elements.iter().enumerate() {
                    if index < first_above_canvas && is_background_only_element(element) {
                        continue;
                    }
                    draw_text_element(
                        canvas,
                        width,
                        height,
                        element,
                        runtime_canvas_frames,
                        theme_colors,
                    )?;
                }
            }

            let floating_colors = SurfaceThemeColors {
                background: theme_colors.background.or(window_background),
                ..theme_colors
            };
            for overlay in overlays {
                draw_activity_overlay(canvas, width, height, elements, overlay, floating_colors);
            }

            if floating_panel.is_some() {
                canvas.restore();
            }

            if let Some(action_bar) = action_bar {
                draw_action_bar(canvas, width, height, action_bar, theme_colors)?;
            }

            for dialog in dialogs {
                draw_dialog_overlay(canvas, width, height, dialog, floating_colors)?;
            }

            draw_top_window_layers(canvas, width, height, window_layers);

            if let Some(nav_bar_state) = nav_bar {
                canvas.restore();
                draw_gui_nav_bar(
                    canvas,
                    width,
                    height,
                    nav_bar_state,
                    theme_colors,
                    window_background,
                );
            }
        }

        let png = if want_png {
            encode_surface_png(&mut surface)?
        } else {
            Vec::new()
        };
        drop(surface);
        finish(png, &pixel_bytes, surface_width, surface_height)
    })
}

fn draw_runtime_canvas_frame_with_window_layer(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    width: u32,
    height: u32,
    frame_index: usize,
    runtime_canvas_frame: &ActivityRuntimeCanvasFrame,
    window_layers: &[ActivityWindowLayer],
) {
    let matching_layer = window_layers.iter().find(|layer| {
        matches!(
            layer.content,
            ActivityWindowLayerContent::RuntimeCanvasFrame { frame_index: idx } if idx == frame_index
        )
    });
    if let Some(layer) = matching_layer {
        if layer.kind != ActivityWindowLayerKind::Activity && layer.draws_own_scrim {
            if let Some(dim) = layer.dim_amount {
                if dim > 0.0 {
                    canvas.draw_rect(
                        Rect::from_xywh(0.0, 0.0, width as f32, height as f32),
                        &fill_paint(android_argb_color(window_layer_scrim_color(dim))),
                    );
                }
            }
        }
        if layer.alpha < 0.999 {
            canvas.save_layer_alpha_f(None, layer.alpha.clamp(0.0, 1.0));
            draw_runtime_canvas_frame(canvas, frame, width, height, runtime_canvas_frame);
            canvas.restore();
            return;
        }
    }
    draw_runtime_canvas_frame(canvas, frame, width, height, runtime_canvas_frame);
}

fn draw_gui_nav_bar(
    canvas: &skia_safe::Canvas,
    width: u32,
    app_height: u32,
    nav_bar_state: crate::ui::GuiNavBarState,
    theme_colors: SurfaceThemeColors,
    window_background: Option<u32>,
) {
    let layout = crate::ui::gui_nav_bar_layout(width, app_height);
    let base_bg = theme_colors
        .background_color()
        .or(window_background.map(android_argb_color))
        .unwrap_or(BACKGROUND);
    let luminance = (u32::from(base_bg.r()) * 299
        + u32::from(base_bg.g()) * 587
        + u32::from(base_bg.b()) * 114)
        / 1000;
    let dark = luminance < 128;
    let (bar_fill, divider_color, icon_color, hover_fill, press_fill) = if dark {
        (
            Color::from_argb(0xff, 0x16, 0x18, 0x1c),
            Color::from_argb(0xff, 0x2c, 0x2f, 0x36),
            Color::from_argb(0xff, 0xd8, 0xdb, 0xe2),
            Color::from_argb(0x1f, 0xff, 0xff, 0xff),
            Color::from_argb(0x38, 0xff, 0xff, 0xff),
        )
    } else {
        (
            Color::from_argb(0xff, 0xf2, 0xf3, 0xf5),
            Color::from_argb(0xff, 0xdc, 0xdf, 0xe4),
            Color::from_argb(0xff, 0x3c, 0x40, 0x43),
            Color::from_argb(0x14, 0x00, 0x00, 0x00),
            Color::from_argb(0x28, 0x00, 0x00, 0x00),
        )
    };

    let bar_rect = Rect::from_xywh(
        layout.bar_rect.x as f32,
        layout.bar_rect.y as f32,
        layout.bar_rect.width as f32,
        layout.bar_rect.height as f32,
    );
    canvas.draw_rect(bar_rect, &fill_paint(bar_fill));
    canvas.draw_rect(
        Rect::from_xywh(bar_rect.left, bar_rect.top, bar_rect.width(), 1.0),
        &fill_paint(divider_color),
    );

    let button_rect = Rect::from_xywh(
        layout.back_button_rect.x as f32,
        layout.back_button_rect.y as f32,
        layout.back_button_rect.width as f32,
        layout.back_button_rect.height as f32,
    );
    if nav_bar_state.pressed {
        let radius = button_rect.height() * 0.5;
        canvas.draw_round_rect(button_rect, radius, radius, &fill_paint(press_fill));
    } else if nav_bar_state.hovered {
        let radius = button_rect.height() * 0.5;
        canvas.draw_round_rect(button_rect, radius, radius, &fill_paint(hover_fill));
    }

    let cx = button_rect.center_x();
    let cy = button_rect.center_y();
    let mut path = skia_safe::PathBuilder::new();
    path.move_to((cx - 6.0, cy));
    path.line_to((cx + 5.0, cy - 6.5));
    path.line_to((cx + 5.0, cy + 6.5));
    path.close();
    let mut icon_paint = fill_paint(icon_color);
    icon_paint.set_anti_alias(true);
    icon_paint.set_stroke_join(paint::Join::Round);
    canvas.draw_path(&path.detach(), &icon_paint);

    let fullscreen_rect = layout.fullscreen_button_rect;
    if nav_bar_state.fullscreen_hidden || fullscreen_rect.width == 0 {
        return;
    }
    let fullscreen_button = Rect::from_xywh(
        fullscreen_rect.x as f32,
        fullscreen_rect.y as f32,
        fullscreen_rect.width as f32,
        fullscreen_rect.height as f32,
    );
    if nav_bar_state.fullscreen_pressed {
        let radius = fullscreen_button.height() * 0.5;
        canvas.draw_round_rect(fullscreen_button, radius, radius, &fill_paint(press_fill));
    } else if nav_bar_state.fullscreen_hovered {
        let radius = fullscreen_button.height() * 0.5;
        canvas.draw_round_rect(fullscreen_button, radius, radius, &fill_paint(hover_fill));
    }
    // Four corner brackets: pointing outwards to enter full screen, inwards to
    // leave it.
    let fx = fullscreen_button.center_x();
    let fy = fullscreen_button.center_y();
    // Enter: corners far from the centre, arms pointing at it. Leave: corners
    // near the centre, arms pointing away.
    let (corner_distance, arm_direction) = if nav_bar_state.fullscreen_active {
        (3.0_f32, 1.0_f32)
    } else {
        (7.0_f32, -1.0_f32)
    };
    let arm = 4.0_f32;
    let mut bracket_paint = fill_paint(icon_color);
    bracket_paint.set_anti_alias(true);
    bracket_paint.set_style(paint::Style::Stroke);
    bracket_paint.set_stroke_width(1.6);
    for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = (fx + sx * corner_distance, fy + sy * corner_distance * 0.7);
        let mut bracket = skia_safe::PathBuilder::new();
        bracket.move_to((corner.0 + sx * arm * arm_direction, corner.1));
        bracket.line_to(corner);
        bracket.line_to((corner.0, corner.1 + sy * arm * 0.7 * arm_direction));
        canvas.draw_path(&bracket.detach(), &bracket_paint);
    }
}

fn draw_top_window_layers(
    canvas: &skia_safe::Canvas,
    width: u32,
    height: u32,
    window_layers: &[ActivityWindowLayer],
) {
    for layer in window_layers {
        if let ActivityWindowLayerContent::Toast { text } = &layer.content {
            if text.is_empty() {
                continue;
            }
            let pill = toast_pill_frame(width, height, layer.frame, text);
            let pill_rect = Rect::from_xywh(
                pill.x as f32,
                pill.y as f32,
                pill.width as f32,
                pill.height as f32,
            );
            let apply_alpha = layer.alpha < 0.999;
            if apply_alpha {
                canvas.save_layer_alpha_f(None, layer.alpha.clamp(0.0, 1.0));
            }
            let radius = (pill.height as f32 * 0.5).min(22.0);
            canvas.draw_round_rect(pill_rect, radius, radius, &fill_paint(TOAST_PILL_FILL));
            let font = ui_font(14.0, false);
            let line_height = pill_rect.height() / text.lines().count() as f32;
            for (index, line) in text.lines().enumerate() {
                let (_, bounds) = font.measure_str(line, None);
                let text_x =
                    pill_rect.left + ((pill_rect.width() - text_width(line, &font)).max(0.0) * 0.5);
                let text_y = pill_rect.top
                    + line_height * index as f32
                    + ((line_height - bounds.height()).max(0.0) * 0.5)
                    - bounds.top;
                draw_text(
                    canvas,
                    line,
                    Point::new(text_x, text_y),
                    &font,
                    &fill_paint(TOAST_PILL_TEXT),
                );
            }
            if apply_alpha {
                canvas.restore();
            }
        }
    }
}

fn opaque_softbuffer_pixels(pixel_bytes: &[u8], backdrop: Color) -> Vec<u32> {
    let mut pixels = vec![0u32; pixel_bytes.len() / 4];
    write_opaque_softbuffer_pixels(pixel_bytes, backdrop, &mut pixels);
    pixels
}

fn write_opaque_softbuffer_pixels(pixel_bytes: &[u8], backdrop: Color, out: &mut [u32]) {
    let backdrop_blue = backdrop.b();
    let backdrop_green = backdrop.g();
    let backdrop_red = backdrop.r();

    for (dst, pixel) in out.iter_mut().zip(pixel_bytes.chunks_exact(4)) {
        let alpha = pixel[3];
        *dst = if alpha == 255 {
            u32::from(pixel[2]) << 16 | u32::from(pixel[1]) << 8 | u32::from(pixel[0])
        } else {
            let blue = composite_premultiplied_channel(pixel[0], alpha, backdrop_blue);
            let green = composite_premultiplied_channel(pixel[1], alpha, backdrop_green);
            let red = composite_premultiplied_channel(pixel[2], alpha, backdrop_red);
            u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
        };
    }
}

// cite: frameworks-base ColorUtils.java#compositeColors, compositeComponent
fn composite_premultiplied_channel(source: u8, source_alpha: u8, backdrop: u8) -> u8 {
    let inverse_alpha = 255 - u32::from(source_alpha);
    let backdrop_component = u32::from(backdrop) * inverse_alpha / 255;
    (u32::from(source) + backdrop_component) as u8
}

fn encode_surface_png(surface: &mut skia_safe::Surface) -> Result<Vec<u8>> {
    let image = surface.image_snapshot();
    let encoded = image
        .encode(None, EncodedImageFormat::PNG, 100)
        .ok_or_else(|| FenestraError::new("failed to encode Skia renderer surface as PNG"))?;
    Ok(encoded.as_bytes().to_vec())
}

fn scaled_surface_dimensions(width: u32, height: u32, pixel_scale: f32) -> (i32, i32, f32) {
    let scale = if pixel_scale.is_finite() && pixel_scale > 0.0 {
        pixel_scale
    } else {
        1.0
    };
    let surface_width = ((width as f32 * scale).round() as i32).max(1);
    let surface_height = ((height as f32 * scale).round() as i32).max(1);

    (surface_width, surface_height, scale)
}

const SCREENSHOT_FLASH_SHRINK_MS: u32 = 400;
const SCREENSHOT_FLASH_HOLD_MS: u32 = 400;
const SCREENSHOT_FLASH_RISE_MS: u32 = 500;
pub const SCREENSHOT_FLASH_DURATION_MS: u32 =
    SCREENSHOT_FLASH_SHRINK_MS + SCREENSHOT_FLASH_HOLD_MS + SCREENSHOT_FLASH_RISE_MS;
const SCREENSHOT_FLASH_MIN_SCALE: f32 = 0.5;
const SCREENSHOT_FLASH_BORDER: f32 = 10.0;
const SCREENSHOT_FLASH_CORNER_RADIUS: f32 = 8.0;
const SCREENSHOT_FLASH_RISE_ABOVE: f32 = 1000.0;
const SCREENSHOT_FLASH_SHADOW_OFFSET_Y: f32 = 6.0;
const SCREENSHOT_FLASH_SHADOW_BLUR: f32 = 8.0;

pub fn render_screenshot_flash_pixels_scaled(
    width: u32,
    height: u32,
    background_pixels: &[u32],
    snapshot_png: &[u8],
    elapsed_ms: u32,
    pixel_scale: f32,
) -> Result<SkiaSurfaceImage> {
    if width == 0 || height == 0 {
        return Err(FenestraError::new(format!(
            "screenshot flash requires nonzero dimensions\nsize: {width}x{height}"
        )));
    }

    let snapshot = Image::from_encoded(Data::new_copy(snapshot_png))
        .ok_or_else(|| FenestraError::new("failed to decode screenshot flash snapshot PNG"))?;
    let (surface_width, surface_height, scale) =
        scaled_surface_dimensions(width, height, pixel_scale);
    let image_info = ImageInfo::new(
        (surface_width, surface_height),
        ColorType::BGRA8888,
        AlphaType::Premul,
        None,
    );
    let row_bytes = surface_width as usize * 4;
    let expected_pixels = surface_width as usize * surface_height as usize;
    if background_pixels.len() != expected_pixels {
        return Err(FenestraError::new(format!(
            "screenshot flash background pixel count mismatch\nexpected: {expected_pixels}\nactual: {}",
            background_pixels.len()
        )));
    }
    let mut pixel_bytes = softbuffer_pixels_to_opaque_bgra(background_pixels);
    let mut surface = surfaces::wrap_pixels(&image_info, &mut pixel_bytes, row_bytes, None)
        .ok_or_else(|| {
            FenestraError::new(format!(
                "failed to create Skia screenshot flash surface\nsize: {surface_width}x{surface_height}"
            ))
        })?;

    {
        let canvas = surface.canvas();
        canvas.scale((scale, scale));

        if elapsed_ms < SCREENSHOT_FLASH_DURATION_MS {
            draw_screenshot_flash_frame(canvas, width, height, &snapshot, elapsed_ms);
        }
    }

    drop(surface);
    let pixels = opaque_softbuffer_pixels(&pixel_bytes, BACKGROUND);

    Ok(SkiaSurfaceImage {
        width: surface_width as u32,
        height: surface_height as u32,
        png: Vec::new(),
        pixels,
    })
}

fn softbuffer_pixels_to_opaque_bgra(pixels: &[u32]) -> Vec<u8> {
    let mut pixel_bytes = Vec::with_capacity(pixels.len() * 4);
    for pixel in pixels {
        pixel_bytes.push(*pixel as u8);
        pixel_bytes.push((*pixel >> 8) as u8);
        pixel_bytes.push((*pixel >> 16) as u8);
        pixel_bytes.push(255);
    }
    pixel_bytes
}

fn draw_screenshot_flash_frame(
    canvas: &skia_safe::Canvas,
    width: u32,
    height: u32,
    snapshot: &Image,
    elapsed_ms: u32,
) {
    let scale = screenshot_flash_scale(elapsed_ms);
    let rise = screenshot_flash_rise(elapsed_ms, height);

    let inner_width = width as f32 * scale;
    let inner_height = height as f32 * scale;
    let inner_x = (width as f32 - inner_width) / 2.0;
    let inner_y = (height as f32 - inner_height) / 2.0 - rise;
    let inner = Rect::from_xywh(inner_x, inner_y, inner_width, inner_height);
    let border = Rect::from_xywh(
        inner_x - SCREENSHOT_FLASH_BORDER,
        inner_y - SCREENSHOT_FLASH_BORDER,
        inner_width + 2.0 * SCREENSHOT_FLASH_BORDER,
        inner_height + 2.0 * SCREENSHOT_FLASH_BORDER,
    );

    let shadow = Rect::from_xywh(
        border.left(),
        border.top() + SCREENSHOT_FLASH_SHADOW_OFFSET_Y,
        border.width(),
        border.height(),
    );
    let mut shadow_paint = fill_paint(Color::from_argb(70, 0, 0, 0));
    if let Some(blur) = MaskFilter::blur(BlurStyle::Normal, SCREENSHOT_FLASH_SHADOW_BLUR, false) {
        shadow_paint.set_mask_filter(blur);
    }
    canvas.draw_round_rect(
        shadow,
        SCREENSHOT_FLASH_CORNER_RADIUS,
        SCREENSHOT_FLASH_CORNER_RADIUS,
        &shadow_paint,
    );

    canvas.draw_round_rect(
        border,
        SCREENSHOT_FLASH_CORNER_RADIUS,
        SCREENSHOT_FLASH_CORNER_RADIUS,
        &fill_paint(Color::WHITE),
    );

    let src = Rect::from_xywh(0.0, 0.0, snapshot.width() as f32, snapshot.height() as f32);
    let mut image_paint = Paint::default();
    image_paint.set_anti_alias(true);
    canvas.draw_image_rect(
        snapshot,
        Some((&src, canvas::SrcRectConstraint::Strict)),
        inner,
        &image_paint,
    );
}

fn screenshot_flash_scale(elapsed_ms: u32) -> f32 {
    if elapsed_ms >= SCREENSHOT_FLASH_SHRINK_MS {
        return SCREENSHOT_FLASH_MIN_SCALE;
    }

    let progress = elapsed_ms as f32 / SCREENSHOT_FLASH_SHRINK_MS as f32;
    1.0 - (1.0 - SCREENSHOT_FLASH_MIN_SCALE) * progress
}

fn screenshot_flash_rise(elapsed_ms: u32, height: u32) -> f32 {
    let rise_start = SCREENSHOT_FLASH_SHRINK_MS + SCREENSHOT_FLASH_HOLD_MS;
    let rise_distance = height as f32 + SCREENSHOT_FLASH_RISE_ABOVE;

    if elapsed_ms <= rise_start {
        return 0.0;
    }
    if elapsed_ms >= SCREENSHOT_FLASH_DURATION_MS {
        return rise_distance;
    }

    let progress = (elapsed_ms - rise_start) as f32 / SCREENSHOT_FLASH_RISE_MS as f32;
    rise_distance * progress
}

fn is_background_only_element(element: &ActivityTextElement) -> bool {
    element.kind == ActivityTextKind::Label
        && element.background_color.is_some()
        && element.text.is_empty()
        && element.image.is_none()
        && element.cursor.is_none()
}

#[cfg(test)]
fn surface_background_color(elements: &[ActivityTextElement]) -> Option<Color> {
    surface_background_argb(elements).map(android_argb_color)
}

fn surface_background_argb(elements: &[ActivityTextElement]) -> Option<u32> {
    dominant_element_background_argb(elements, |element| {
        element.clip.is_none() && is_background_only_element(element)
    })
    .or_else(|| {
        dominant_element_background_argb(elements, |element| {
            element.kind == ActivityTextKind::ListItem
        })
    })
}

fn dominant_element_background_argb(
    elements: &[ActivityTextElement],
    predicate: impl Fn(&ActivityTextElement) -> bool,
) -> Option<u32> {
    elements
        .iter()
        .filter(|element| predicate(element))
        .filter_map(|element| {
            let color = element.background_color?;
            let area = u64::from(element.width) * u64::from(element.height);
            Some((area, color))
        })
        .max_by_key(|(area, _color)| *area)
        .map(|(_area, color)| color)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SurfaceThemeColors {
    background: Option<u32>,
    foreground: Option<u32>,
}

impl SurfaceThemeColors {
    fn background_color(self) -> Option<Color> {
        self.background.map(android_argb_color)
    }

    fn foreground_color_or(self, fallback: Color) -> Color {
        self.foreground.map(android_argb_color).unwrap_or(fallback)
    }

    fn secondary_foreground_color_or(self, fallback: Color) -> Color {
        self.foreground
            .map(secondary_android_argb_color)
            .unwrap_or(fallback)
    }

    fn disabled_foreground_color_or(self, fallback: Color) -> Color {
        self.foreground
            .map(disabled_android_argb_color)
            .unwrap_or(fallback)
    }

    fn divider_color_or(self, fallback: Color) -> Color {
        self.background
            .map(divider_android_argb_color)
            .unwrap_or(fallback)
    }
}

fn surface_theme_colors(elements: &[ActivityTextElement]) -> SurfaceThemeColors {
    SurfaceThemeColors {
        background: surface_background_argb(elements),
        foreground: surface_foreground_argb(elements),
    }
}

fn surface_foreground_argb(elements: &[ActivityTextElement]) -> Option<u32> {
    let mut best = None;

    for element in elements {
        if element.text.trim().is_empty() {
            continue;
        }
        let Some(color) = element.text_color else {
            continue;
        };

        match best {
            Some((best_y, _, _)) if best_y > element.y => {}
            Some((best_y, best_x, _)) if best_y == element.y && best_x <= element.x => {}
            _ => best = Some((element.y, element.x, color)),
        }
    }

    best.map(|(_, _, color)| color)
}

fn popup_fill_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.background_color().unwrap_or(POPUP_FILL)
}

fn popup_stroke_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.divider_color_or(POPUP_STROKE)
}

fn popup_divider_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.divider_color_or(POPUP_DIVIDER)
}

fn popup_text_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.foreground_color_or(POPUP_TEXT)
}

fn popup_disabled_text_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.disabled_foreground_color_or(POPUP_DISABLED_TEXT)
}

fn dialog_fill_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.background_color().unwrap_or(DIALOG_FILL)
}

fn dialog_stroke_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.divider_color_or(DIALOG_STROKE)
}

fn dialog_divider_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.divider_color_or(LIST_ITEM_DIVIDER)
}

fn dialog_title_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.foreground_color_or(DIALOG_TITLE)
}

fn dialog_text_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.foreground_color_or(LIST_ITEM_PRIMARY_TEXT)
}

fn dialog_disabled_text_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.disabled_foreground_color_or(POPUP_DISABLED_TEXT)
}

fn dialog_button_text_color(theme_colors: SurfaceThemeColors) -> Color {
    theme_colors.secondary_foreground_color_or(DIALOG_BUTTON_TEXT)
}

fn draw_text_element(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    element: &ActivityTextElement,
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    canvas.save();
    for clip in [element.clip, element.parent_clip].into_iter().flatten() {
        canvas.clip_rect(activity_rect_to_skia_rect(clip), None, Some(false));
    }

    let result = match element.kind {
        ActivityTextKind::Label => {
            draw_label(canvas, surface_width, surface_height, element, theme_colors)
        }
        ActivityTextKind::Button => draw_button(canvas, surface_height, element, theme_colors),
        ActivityTextKind::ListItem => draw_list_item(canvas, surface_height, element, theme_colors),
        ActivityTextKind::RuntimeViewRoot => draw_runtime_view_root(
            canvas,
            surface_width,
            surface_height,
            element,
            runtime_canvas_frames,
        ),
        ActivityTextKind::Surface => Ok(()),
    };

    canvas.restore();

    result
}

fn draw_activity_overlay(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    elements: &[ActivityTextElement],
    overlay: &ActivityOverlay,
    theme_colors: SurfaceThemeColors,
) {
    if overlay.items.is_empty() {
        return;
    }

    let frame = activity_overlay_frame(surface_width, surface_height, elements, overlay);
    let rect = activity_rect_to_skia_rect(frame);
    // cite: frameworks-base themes_material.xml#windowElevation
    draw_elevation_shadow(
        canvas,
        surface_width,
        surface_height,
        rect,
        6.0,
        FLOATING_WINDOW_ELEVATION_PX,
    );
    let mut paint = fill_paint(popup_fill_color(theme_colors));
    canvas.draw_round_rect(rect, 6.0, 6.0, &paint);

    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_width(1.0);
    paint.set_color(popup_stroke_color(theme_colors));
    canvas.draw_round_rect(rect, 6.0, 6.0, &paint);

    let item_frames =
        activity_overlay_item_frames(surface_width, surface_height, elements, overlay);
    for (index, item_frame) in item_frames.iter().enumerate() {
        draw_activity_overlay_item(canvas, item_frame, theme_colors);

        if index + 1 < item_frames.len() {
            let item_rect = activity_rect_to_skia_rect(item_frame.frame);
            let divider_y = item_rect.bottom();
            let divider_paint = fill_paint(popup_divider_color(theme_colors));
            canvas.draw_line(
                Point::new(item_rect.left() + 12.0, divider_y),
                Point::new(item_rect.right() - 12.0, divider_y),
                &divider_paint,
            );
        }
    }
}

fn draw_activity_overlay_item(
    canvas: &skia_safe::Canvas,
    item_frame: &crate::ui::ActivityOverlayItemFrame,
    theme_colors: SurfaceThemeColors,
) {
    let rect = activity_rect_to_skia_rect(item_frame.frame);
    let text = clean_render_text(&item_frame.item.text);
    let font = ui_font(15.0, false);
    let color = if item_frame.item.enabled {
        popup_text_color(theme_colors)
    } else {
        popup_disabled_text_color(theme_colors)
    };
    let paint = fill_paint(color);
    let baseline = rect.top() + (ACTIVITY_OVERLAY_ITEM_HEIGHT as f32 / 2.0) + 5.0;

    draw_text(
        canvas,
        &text,
        Point::new(rect.left() + 16.0, baseline),
        &font,
        &paint,
    );
    // cite: frameworks-base ListMenuItemView.java#insertCheckBox, insertRadioButton
    if let Some(mark) = item_frame.item.check_mark {
        let center = Point::new(
            rect.right() - 16.0 - CHOICE_MARK_SIZE as f32 / 2.0,
            rect.center_y(),
        );
        draw_choice_mark(canvas, center, mark.is_exclusive, mark.checked, color);
    }
}

fn draw_dialog_overlay(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    dialog: &ActivityDialogOverlay,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    let scrim = Rect::from_xywh(0.0, 0.0, surface_width as f32, surface_height as f32);
    canvas.draw_rect(scrim, &fill_paint(DIALOG_SCRIM));

    let frame = activity_dialog_frame(surface_width, surface_height, dialog);
    let rect = activity_rect_to_skia_rect(frame);
    // cite: frameworks-base themes_material.xml#windowElevation
    draw_elevation_shadow(
        canvas,
        surface_width,
        surface_height,
        rect,
        8.0,
        FLOATING_WINDOW_ELEVATION_PX,
    );
    let mut paint = fill_paint(dialog_fill_color(theme_colors));
    canvas.draw_round_rect(rect, 8.0, 8.0, &paint);

    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_width(1.0);
    paint.set_color(dialog_stroke_color(theme_colors));
    canvas.draw_round_rect(rect, 8.0, 8.0, &paint);

    draw_dialog_title(canvas, rect, dialog.title.as_deref(), theme_colors);
    draw_dialog_content(canvas, surface_width, surface_height, dialog, theme_colors)?;
    draw_dialog_buttons(canvas, surface_width, surface_height, dialog, theme_colors);

    Ok(())
}

fn draw_dialog_title(
    canvas: &skia_safe::Canvas,
    rect: Rect,
    title: Option<&str>,
    theme_colors: SurfaceThemeColors,
) {
    let Some(title) = title else {
        return;
    };

    let font = ui_font(19.0, true);
    let paint = fill_paint(dialog_title_color(theme_colors));
    draw_text(
        canvas,
        &clean_render_text(title),
        Point::new(rect.left() + 22.0, rect.top() + 34.0),
        &font,
        &paint,
    );
}

fn draw_dialog_content(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    dialog: &ActivityDialogOverlay,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    let content = activity_dialog_content_rect(surface_width, surface_height, dialog);

    if content.width == 0 || content.height == 0 {
        return Ok(());
    }

    let clip = activity_rect_to_skia_rect(content);
    canvas.save();
    canvas.clip_rect(clip, None, Some(false));

    if dialog.items.is_empty() {
        for element in &dialog.text_elements {
            let mut offset = offset_dialog_element(element, content.x, content.y);
            if offset.text_color.is_none() {
                offset.text_color = theme_colors.foreground;
            }
            draw_text_element(
                canvas,
                content.width,
                surface_height,
                &offset,
                &[],
                theme_colors,
            )?;
        }
    } else {
        draw_dialog_items(canvas, surface_width, surface_height, dialog, theme_colors)?;
    }

    canvas.restore();
    Ok(())
}

fn draw_dialog_items(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    dialog: &ActivityDialogOverlay,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    let frames = activity_dialog_item_frames(surface_width, surface_height, 0, dialog);

    for (index, frame) in frames.iter().enumerate() {
        draw_dialog_item(canvas, frame, theme_colors);

        if index + 1 < frames.len() {
            let rect = activity_rect_to_skia_rect(frame.frame);
            let divider = fill_paint(dialog_divider_color(theme_colors));
            canvas.draw_line(
                Point::new(rect.left() + 12.0, rect.bottom()),
                Point::new(rect.right() - 12.0, rect.bottom()),
                &divider,
            );
        }
    }

    Ok(())
}

fn draw_dialog_item(
    canvas: &skia_safe::Canvas,
    item_frame: &crate::ui::ActivityDialogItemFrame,
    theme_colors: SurfaceThemeColors,
) {
    let rect = activity_rect_to_skia_rect(item_frame.frame);
    let fill = fill_paint(dialog_fill_color(theme_colors));
    canvas.draw_rect(rect, &fill);

    let text = clean_render_text(&item_frame.item.text);
    let font = ui_font(15.0, false);
    let paint = fill_paint(if item_frame.item.enabled {
        dialog_text_color(theme_colors)
    } else {
        dialog_disabled_text_color(theme_colors)
    });
    let baseline = rect.top() + (ACTIVITY_DIALOG_ITEM_HEIGHT as f32 / 2.0) + 5.0;

    canvas.save();
    canvas.clip_rect(
        Rect::new(rect.left(), rect.top(), rect.right() - 40.0, rect.bottom()),
        None,
        Some(false),
    );
    draw_text(
        canvas,
        &text,
        Point::new(rect.left() + 14.0, baseline),
        &font,
        &paint,
    );
    canvas.restore();

    if item_frame.item.selected {
        draw_dialog_selected_check(canvas, &rect, theme_colors);
    }
}

fn draw_dialog_selected_check(
    canvas: &skia_safe::Canvas,
    rect: &Rect,
    theme_colors: SurfaceThemeColors,
) {
    let center_x = rect.right() - 24.0;
    let center_y = rect.top() + rect.height() / 2.0;
    let paint = stroke_paint(dialog_button_text_color(theme_colors), 2.0);

    canvas.draw_line(
        Point::new(center_x - 8.0, center_y),
        Point::new(center_x - 2.0, center_y + 6.0),
        &paint,
    );
    canvas.draw_line(
        Point::new(center_x - 2.0, center_y + 6.0),
        Point::new(center_x + 9.0, center_y - 7.0),
        &paint,
    );
}

fn draw_dialog_buttons(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    dialog: &ActivityDialogOverlay,
    theme_colors: SurfaceThemeColors,
) {
    if dialog.buttons.is_empty() {
        return;
    }

    let font = ui_font(14.0, true);
    let paint = fill_paint(dialog_button_text_color(theme_colors));
    let button_frames = activity_dialog_button_frames(surface_width, surface_height, 0, dialog);

    for button_frame in button_frames {
        if !button_frame.button.enabled {
            continue;
        }

        let text = clean_render_text(&button_frame.button.text);
        let button_rect = activity_rect_to_skia_rect(button_frame.frame);
        let baseline = button_rect.top() + 25.0;
        draw_text(
            canvas,
            &text,
            Point::new(button_rect.left() + 12.0, baseline),
            &font,
            &paint,
        );
    }
}

fn draw_bootstrap_message(canvas: &skia_safe::Canvas, message: &str) {
    let paint = fill_paint(LABEL_TEXT);
    let font = ui_font(14.0, false);
    let mut y = 28.0;

    for line in message.lines().take(24) {
        draw_text(canvas, line, Point::new(18.0, y), &font, &paint);
        y += 20.0;
    }
}

fn draw_action_bar(
    canvas: &skia_safe::Canvas,
    width: u32,
    height: u32,
    action_bar: &ActivityActionBar,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    let bar_height = ACTION_BAR_HEIGHT as f32;
    let background_argb = action_bar_background_argb(action_bar, theme_colors);
    let foreground_argb = if action_bar.is_decor || !action_bar.title.is_empty() {
        on_action_bar_argb(background_argb)
    } else {
        OVERFLOW_ONLY_FOREGROUND
    };

    if action_bar.is_decor || !action_bar.title.is_empty() {
        let bar_frame = Rect::from_xywh(0.0, 0.0, width as f32, bar_height);
        // cite: frameworks-base styles_material.xml#Widget.Material.ActionBar
        draw_elevation_shadow(
            canvas,
            width,
            height,
            bar_frame,
            0.0,
            DECOR_ACTION_BAR_ELEVATION_PX,
        );
        canvas.draw_rect(bar_frame, &fill_paint(android_argb_color(background_argb)));

        let mut title_x = 16.0_f32;
        if let Some(icon) = &action_bar.navigation_icon {
            let icon_size = 26.0_f32;
            let rect = Rect::from_xywh(12.0, (bar_height - icon_size) / 2.0, icon_size, icon_size);
            draw_button_image_with_fallback_tint(canvas, &rect, icon, Some(foreground_argb))?;
            title_x = 56.0;
        } else if action_bar.navigation_is_up {
            draw_up_chevron(
                canvas,
                Rect::from_xywh(12.0, (bar_height - 26.0) / 2.0, 26.0, 26.0),
                android_argb_color(foreground_argb),
            );
            title_x = 56.0;
        }

        if !action_bar.title.is_empty() {
            let title_font = ui_font(20.0, true);
            draw_text(
                canvas,
                &clean_render_text(&action_bar.title),
                Point::new(title_x, bar_height / 2.0 + 7.0),
                &title_font,
                &fill_paint(android_argb_color(foreground_argb)),
            );
        }
    }

    let layout = activity_action_bar_layout(width, action_bar);
    let icon = 26.0_f32;

    if let Some(overflow_rect) = layout.overflow_rect {
        draw_overflow_indicator(
            canvas,
            overflow_rect.x as f32 + overflow_rect.width as f32 / 2.0,
            bar_height / 2.0,
            android_argb_color(foreground_argb),
        );
    }

    for slot in &layout.action_items {
        let item = &action_bar.items[slot.item_index];
        let rect = Rect::from_xywh(
            slot.rect.x as f32 + (slot.rect.width as f32 - icon) / 2.0,
            (bar_height - icon) / 2.0,
            icon,
            icon,
        );
        if let Some(image) = &item.image {
            draw_button_image_with_fallback_tint(canvas, &rect, image, Some(foreground_argb))?;
        }
    }

    Ok(())
}

fn action_bar_background_argb(
    action_bar: &ActivityActionBar,
    theme_colors: SurfaceThemeColors,
) -> u32 {
    if let Some(color) = action_bar.background_color {
        return color;
    }
    let base = theme_colors.background.unwrap_or(0xff44_46_48);
    darken_argb(base, 0.86)
}

fn darken_argb(argb: u32, factor: f32) -> u32 {
    let scale = |shift: u32| {
        let channel = ((argb >> shift) & 0xff) as f32 * factor;
        (channel.round() as u32).min(255) << shift
    };
    (argb & 0xff00_0000) | scale(16) | scale(8) | scale(0)
}

fn on_action_bar_argb(background_argb: u32) -> u32 {
    let red = ((background_argb >> 16) & 0xff) as f32;
    let green = ((background_argb >> 8) & 0xff) as f32;
    let blue = (background_argb & 0xff) as f32;
    let luminance = 0.299 * red + 0.587 * green + 0.114 * blue;
    if luminance > 140.0 {
        0xff20_2024
    } else {
        0xffff_ffff
    }
}

fn draw_up_chevron(canvas: &skia_safe::Canvas, rect: Rect, color: Color) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(skia_safe::paint::Style::Stroke);
    paint.set_stroke_width(2.4);
    paint.set_stroke_cap(skia_safe::paint::Cap::Round);
    paint.set_stroke_join(skia_safe::paint::Join::Round);
    paint.set_color(color);

    let mid_y = rect.center_y();
    let tip_x = rect.left() + rect.width() * 0.34;
    let back_x = rect.left() + rect.width() * 0.66;
    let arm = rect.height() * 0.22;

    canvas.draw_line(Point::new(tip_x, mid_y), Point::new(back_x, mid_y), &paint);
    canvas.draw_line(
        Point::new(tip_x, mid_y),
        Point::new(tip_x + arm, mid_y - arm),
        &paint,
    );
    canvas.draw_line(
        Point::new(tip_x, mid_y),
        Point::new(tip_x + arm, mid_y + arm),
        &paint,
    );
}

fn draw_overflow_indicator(canvas: &skia_safe::Canvas, center_x: f32, center_y: f32, color: Color) {
    let paint = fill_paint(color);
    for offset in [-7.0_f32, 0.0, 7.0] {
        canvas.draw_circle(Point::new(center_x, center_y + offset), 2.0, &paint);
    }
}

fn draw_runtime_view_root(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    element: &ActivityTextElement,
    runtime_canvas_frames: &[ActivityRuntimeCanvasFrame],
) -> Result<()> {
    if element.width == 0 || element.height == 0 {
        return Ok(());
    }

    let frame = label_rect(element, surface_width, surface_height);
    let surface_fill = fill_paint(Color::from_argb(255, 250, 250, 250));
    canvas.draw_rect(frame, &surface_fill);

    if !runtime_canvas_frames.is_empty() {
        for runtime_canvas_frame in runtime_canvas_frames {
            draw_runtime_canvas_frame(
                canvas,
                &frame,
                surface_width,
                surface_height,
                runtime_canvas_frame,
            );
        }
        return Ok(());
    }

    let top_bar = Rect::from_xywh(frame.left(), frame.top(), frame.width(), 64.0);
    let top_bar_fill = fill_paint(Color::from_argb(255, 255, 255, 255));
    canvas.draw_rect(top_bar, &top_bar_fill);

    let divider = fill_paint(LIST_ITEM_DIVIDER);
    canvas.draw_line(
        Point::new(frame.left(), top_bar.bottom()),
        Point::new(frame.right(), top_bar.bottom()),
        &divider,
    );

    let lines = element
        .text
        .lines()
        .map(clean_render_text)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let title = lines.first().map(String::as_str).unwrap_or("Runtime View");
    let detail = lines.get(1).map(String::as_str).unwrap_or("");
    let title_font = ui_font(19.0, true);
    let detail_font = ui_font(12.0, false);
    let title_paint = fill_paint(LIST_ITEM_PRIMARY_TEXT);
    let detail_paint = fill_paint(LIST_ITEM_SECONDARY_TEXT);
    let text_x = frame.left() + 24.0;

    draw_text(
        canvas,
        title,
        Point::new(text_x, frame.top() + 37.0),
        &title_font,
        &title_paint,
    );

    if !detail.is_empty() {
        draw_text(
            canvas,
            detail,
            Point::new(text_x, frame.top() + 54.0),
            &detail_font,
            &detail_paint,
        );
    }

    Ok(())
}

fn draw_runtime_canvas_frame(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    window_width: u32,
    window_height: u32,
    runtime_canvas_frame: &ActivityRuntimeCanvasFrame,
) {
    if runtime_canvas_frame.width == 0
        || runtime_canvas_frame.height == 0
        || window_width == 0
        || window_height == 0
    {
        return;
    }

    let window_to_frame_x = frame.width() / window_width as f32;
    let window_to_frame_y = frame.height() / window_height as f32;
    let target = Rect::from_xywh(
        frame.left() + runtime_canvas_frame.x as f32 * window_to_frame_x,
        frame.top() + runtime_canvas_frame.y as f32 * window_to_frame_y,
        runtime_canvas_frame.width as f32 * window_to_frame_x,
        runtime_canvas_frame.height as f32 * window_to_frame_y,
    );
    let save_count = canvas.save();
    canvas.clip_rect(target, None, Some(false));
    canvas.translate((target.left(), target.top()));
    canvas.scale((window_to_frame_x, window_to_frame_y));
    let render_metric_start = render_metrics::start_timing();
    draw_runtime_canvas_ops(canvas, &runtime_canvas_frame.ops);
    render_metrics::record_retained_replay_elapsed(render_metric_start);
    canvas.restore_to_count(save_count);
}

fn draw_runtime_canvas_ops(canvas: &skia_safe::Canvas, ops: &[ActivityRuntimeCanvasOp]) {
    for op in ops {
        draw_runtime_canvas_op(canvas, op);
    }
}

fn draw_runtime_canvas_op(canvas: &skia_safe::Canvas, op: &ActivityRuntimeCanvasOp) {
    match op {
        ActivityRuntimeCanvasOp::Save => {
            canvas.save();
        }
        ActivityRuntimeCanvasOp::SaveLayer { bounds, paint } => {
            let bounds =
                bounds.map(|[left, top, right, bottom]| Rect::new(left, top, right, bottom));
            let paint = runtime_canvas_paint(paint);
            let mut layer = canvas::SaveLayerRec::default().paint(&paint);
            if let Some(bounds) = &bounds {
                layer = layer.bounds(bounds);
            }
            canvas.save_layer(&layer);
        }
        ActivityRuntimeCanvasOp::Restore => {
            canvas.restore();
        }
        ActivityRuntimeCanvasOp::Translate { dx, dy } => {
            canvas.translate((*dx, *dy));
        }
        ActivityRuntimeCanvasOp::Scale { sx, sy } => {
            canvas.scale((*sx, *sy));
        }
        ActivityRuntimeCanvasOp::Rotate { degrees } => {
            canvas.rotate(*degrees, None);
        }
        ActivityRuntimeCanvasOp::ConcatMatrix { values } => {
            let matrix = Matrix::new_all(
                values[0], values[1], values[2], values[3], values[4], values[5], values[6],
                values[7], values[8],
            );
            canvas.concat(&matrix);
        }
        ActivityRuntimeCanvasOp::ClipRect {
            left,
            top,
            right,
            bottom,
            op,
        } => {
            let rect = Rect::new(*left, *top, *right, *bottom);
            canvas.clip_rect(rect, runtime_canvas_clip_op(op), Some(false));
        }
        ActivityRuntimeCanvasOp::ClipPath { ops, op } => {
            let path = runtime_canvas_path(ops);
            canvas.clip_path(&path, runtime_canvas_clip_op(op), Some(true));
        }
        ActivityRuntimeCanvasOp::Line {
            x1,
            y1,
            x2,
            y2,
            paint,
        } => draw_with_runtime_paint(canvas, paint, |canvas, paint| {
            canvas.draw_line(Point::new(*x1, *y1), Point::new(*x2, *y2), paint);
        }),
        ActivityRuntimeCanvasOp::Rect {
            left,
            top,
            right,
            bottom,
            paint,
        } => draw_with_runtime_paint(canvas, paint, |canvas, paint| {
            canvas.draw_rect(Rect::new(*left, *top, *right, *bottom), paint);
        }),
        ActivityRuntimeCanvasOp::Circle {
            cx,
            cy,
            radius,
            paint,
        } => draw_with_runtime_paint(canvas, paint, |canvas, paint| {
            canvas.draw_circle(Point::new(*cx, *cy), *radius, paint);
        }),
        ActivityRuntimeCanvasOp::Arc {
            left,
            top,
            right,
            bottom,
            start_angle,
            sweep_angle,
            use_center,
            paint,
        } => draw_with_runtime_paint(canvas, paint, |canvas, paint| {
            let oval = Rect::new(*left, *top, *right, *bottom);
            canvas.draw_arc(oval, *start_angle, *sweep_angle, *use_center, paint);
        }),
        ActivityRuntimeCanvasOp::Points { points, paint } => {
            let points = points
                .iter()
                .map(|(x, y)| Point::new(*x, *y))
                .collect::<Vec<_>>();
            draw_with_runtime_paint(canvas, paint, |canvas, paint| {
                canvas.draw_points(canvas::PointMode::Points, &points, paint);
            });
        }
        ActivityRuntimeCanvasOp::FillClip { paint } => {
            canvas.draw_paint(&runtime_canvas_paint(paint));
        }
        ActivityRuntimeCanvasOp::RoundRect {
            left,
            top,
            right,
            bottom,
            rx,
            ry,
            paint,
        } => draw_with_runtime_paint(canvas, paint, |canvas, paint| {
            canvas.draw_round_rect(Rect::new(*left, *top, *right, *bottom), *rx, *ry, paint);
        }),
        ActivityRuntimeCanvasOp::Path { ops, paint } => {
            let path = runtime_canvas_path(ops);
            draw_with_runtime_paint(canvas, paint, |canvas, paint| {
                canvas.draw_path(&path, paint);
            });
        }
        ActivityRuntimeCanvasOp::Text {
            text,
            x,
            y,
            paint,
            text_size,
            align,
            underline,
            strike_through,
        } => {
            if text.is_empty() {
                return;
            }

            let font = ui_font((*text_size).max(1.0), false);
            let width = text_width(text, &font);
            // cite: frameworks-base Paint.java#Align
            let left = match align {
                ActivityRuntimeCanvasTextAlign::Left => *x,
                ActivityRuntimeCanvasTextAlign::Center => *x - width / 2.0,
                ActivityRuntimeCanvasTextAlign::Right => *x - width,
            };
            let metrics = font.metrics().1;
            // cite: frameworks-base Paint.java#getUnderlinePosition, getUnderlineThickness, getStrikeThruPosition, getStrikeThruThickness
            let decorations = [
                underline
                    .then(|| {
                        metrics
                            .underline_position()
                            .zip(metrics.underline_thickness())
                    })
                    .flatten(),
                strike_through
                    .then(|| {
                        metrics
                            .strikeout_position()
                            .zip(metrics.strikeout_thickness())
                    })
                    .flatten(),
            ];
            draw_with_runtime_paint(canvas, paint, |canvas, paint| {
                draw_text(canvas, text, Point::new(left, *y), &font, paint);
                for (position, thickness) in decorations.into_iter().flatten() {
                    let line = Rect::from_xywh(left, *y + position, width, thickness);
                    canvas.draw_rect(line, paint);
                }
            });
        }
        ActivityRuntimeCanvasOp::Bitmap {
            left,
            top,
            right,
            bottom,
            source_left,
            source_top,
            source_right,
            source_bottom,
            bitmap_width,
            bitmap_height,
            color,
            blend_mode,
            color_filter,
            alpha_mask,
            encoded_image,
            ops,
        } => draw_runtime_canvas_bitmap(
            canvas,
            RuntimeCanvasBitmap {
                left: *left,
                top: *top,
                right: *right,
                bottom: *bottom,
                source_left: *source_left,
                source_top: *source_top,
                source_right: *source_right,
                source_bottom: *source_bottom,
                bitmap_width: *bitmap_width,
                bitmap_height: *bitmap_height,
                color: *color,
                blend_mode: *blend_mode,
                color_filter: *color_filter,
                alpha_mask: *alpha_mask,
                encoded_image: encoded_image.as_deref(),
                ops,
            },
        ),
        ActivityRuntimeCanvasOp::RenderNode {
            left,
            top,
            right,
            bottom,
            alpha,
            scale_x,
            scale_y,
            clip_to_bounds,
            ops,
        } => {
            // cite: frameworks-base RenderNode.java#setPosition, setAlpha, setScaleX, setScaleY, setClipToBounds
            let save_count = canvas.save();
            let width = (right - left).max(0.0);
            let height = (bottom - top).max(0.0);
            canvas.translate((*left, *top));
            if *clip_to_bounds && width > 0.0 && height > 0.0 {
                canvas.clip_rect(Rect::from_xywh(0.0, 0.0, width, height), None, Some(false));
            }
            if *alpha < 1.0 {
                let mut layer_paint = Paint::default();
                layer_paint.set_alpha_f(alpha.clamp(0.0, 1.0));
                if width > 0.0 && height > 0.0 {
                    let bounds = Rect::from_xywh(0.0, 0.0, width, height);
                    canvas.save_layer(
                        &canvas::SaveLayerRec::default()
                            .bounds(&bounds)
                            .paint(&layer_paint),
                    );
                } else {
                    canvas.save_layer(&canvas::SaveLayerRec::default().paint(&layer_paint));
                }
            }
            if *scale_x != 1.0 || *scale_y != 1.0 {
                canvas.scale((*scale_x, *scale_y));
            }
            draw_runtime_canvas_ops(canvas, ops);
            canvas.restore_to_count(save_count);
        }
        ActivityRuntimeCanvasOp::RgbaImage {
            left,
            top,
            right,
            bottom,
            width,
            height,
            rgba,
        } => {
            draw_rgba_image_op(canvas, *left, *top, *right, *bottom, *width, *height, rgba);
        }
        ActivityRuntimeCanvasOp::Video {
            left,
            top,
            right,
            bottom,
            video,
        } => match video.rgba() {
            Ok((width, height, rgba)) => {
                draw_rgba_image_op(canvas, *left, *top, *right, *bottom, width, height, &rgba);
            }
            Err(error) => eprintln!("video picture not drawn: {error}"),
        },
        ActivityRuntimeCanvasOp::DirectGpuTexture {
            left,
            top,
            right,
            bottom,
            width,
            height,
            ..
        } => {
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            if let Some(frame) = crate::gles2::wgpu_presenter::latest_direct_frame() {
                let rgba = crate::gles2::wgpu_presenter::readback_direct_frame_rgba(&frame);
                draw_rgba_image_op(
                    canvas,
                    *left,
                    *top,
                    *right,
                    *bottom,
                    frame.width.min(*width).max(frame.width),
                    frame.height.min(*height).max(frame.height),
                    &rgba,
                );
            }
            #[cfg(not(all(feature = "gpu", not(target_family = "wasm"))))]
            {
                let _ = (left, top, right, bottom, width, height);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_rgba_image_op(
    canvas: &skia_safe::Canvas,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    width: u32,
    height: u32,
    rgba: &[u8],
) {
    let dst_w = right - left;
    let dst_h = bottom - top;
    if width == 0 || height == 0 || dst_w <= 0.0 || dst_h <= 0.0 {
        return;
    }
    let row_bytes = (width as usize).saturating_mul(4);
    if rgba.len() < row_bytes.saturating_mul(height as usize) {
        return;
    }
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    if let Some(image) = skia_safe::images::raster_from_data(&info, Data::new_copy(rgba), row_bytes)
    {
        let dst = Rect::new(left, top, right, bottom);
        let paint = Paint::default();
        let sampling = rgba_image_sampling(canvas, &dst, width, height);
        canvas.draw_image_rect_with_sampling_options(image, None, dst, sampling, &paint);
    }
}

fn rgba_image_sampling(
    canvas: &skia_safe::Canvas,
    dst: &Rect,
    width: u32,
    height: u32,
) -> SamplingOptions {
    let (device_dst, _) = canvas.local_to_device_as_3x3().map_rect(dst);
    // cite: frameworks-native OutputLayer.cpp#needsFiltering
    let needs_filtering =
        device_dst.width() != width as f32 || device_dst.height() != height as f32;
    // cite: frameworks-native SkiaRenderEngine.cpp#drawLayersInternal, useTextureFiltering
    if needs_filtering {
        SamplingOptions::new(FilterMode::Linear, MipmapMode::None)
    } else {
        SamplingOptions::default()
    }
}

fn runtime_canvas_paint(paint: &ActivityRuntimeCanvasPaint) -> Paint {
    let mut skia_paint = fill_paint(android_argb_color(paint.color));
    skia_paint.set_stroke_width(paint.stroke_width.max(0.0));
    skia_paint.set_stroke_miter(paint.stroke_miter);
    apply_runtime_canvas_blend_mode(&mut skia_paint, &paint.blend_mode);
    apply_runtime_canvas_paint_style(&mut skia_paint, &paint.style);
    apply_runtime_canvas_stroke_cap(&mut skia_paint, &paint.stroke_cap);
    skia_paint.set_stroke_join(match paint.stroke_join {
        ActivityRuntimeCanvasStrokeJoin::Miter => paint::Join::Miter,
        ActivityRuntimeCanvasStrokeJoin::Round => paint::Join::Round,
        ActivityRuntimeCanvasStrokeJoin::Bevel => paint::Join::Bevel,
    });
    skia_paint.set_color_filter(
        paint
            .color_filter
            .as_ref()
            .and_then(runtime_canvas_color_filter),
    );
    skia_paint
}

fn draw_with_runtime_paint(
    canvas: &skia_safe::Canvas,
    paint: &ActivityRuntimeCanvasPaint,
    draw: impl Fn(&skia_safe::Canvas, &Paint),
) {
    let skia_paint = runtime_canvas_paint(paint);
    if let Some(shadow) = paint.shadow {
        let shadow_color = android_argb_color(shadow.color);
        // cite: frameworks-base Paint.java#setShadowLayer
        let alpha = if shadow_color.a() == 255 {
            skia_paint.alpha()
        } else {
            shadow_color.a()
        };
        let mut shadow_paint = skia_paint.clone();
        shadow_paint.set_color(shadow_color.with_a(alpha));
        shadow_paint.set_color_filter(None);
        // cite: frameworks-native GaussianBlurFilter.cpp#BLUR_SIGMA_SCALE
        shadow_paint.set_mask_filter(MaskFilter::blur(
            BlurStyle::Normal,
            shadow.radius * 0.577_35 + 0.5,
            true,
        ));
        canvas.save();
        canvas.translate((shadow.dx, shadow.dy));
        draw(canvas, &shadow_paint);
        canvas.restore();
    }
    draw(canvas, &skia_paint);
}

fn runtime_canvas_color_filter(
    filter: &crate::ui::ActivityRuntimeCanvasColorFilter,
) -> Option<skia_safe::ColorFilter> {
    skia_safe::color_filters::blend(
        android_argb_color(filter.color),
        runtime_canvas_skia_blend_mode(&filter.blend_mode),
    )
}

pub(crate) fn paint_runtime_canvas_ops_on_argb(
    (width, height): (u32, u32),
    argb: &mut [u32],
    ops: &[ActivityRuntimeCanvasOp],
) -> Option<()> {
    let info = |alpha| {
        ImageInfo::new(
            (width as i32, height as i32),
            ColorType::BGRA8888,
            alpha,
            None,
        )
    };
    let mut surface = surfaces::raster(&info(AlphaType::Premul), None, None)?;
    let canvas = surface.canvas();
    let row_bytes = width as usize * 4;
    let mut bytes: Vec<u8> = argb.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    if !canvas.write_pixels(&info(AlphaType::Unpremul), &bytes, row_bytes, (0, 0)) {
        return None;
    }
    draw_runtime_canvas_ops(canvas, ops);
    canvas.restore_to_count(1);
    if !canvas.read_pixels(&info(AlphaType::Unpremul), &mut bytes, row_bytes, (0, 0)) {
        return None;
    }
    for (pixel, chunk) in argb.iter_mut().zip(bytes.chunks_exact(4)) {
        *pixel = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Some(())
}

pub(crate) fn runtime_canvas_state<R>(
    width: i32,
    height: i32,
    ops: &[ActivityRuntimeCanvasOp],
    read: impl FnOnce(&skia_safe::Canvas) -> R,
) -> Option<R> {
    let mut surface = surfaces::null((width.max(1), height.max(1)))?;
    let bounds = Rect::from_wh(width as f32, height as f32);
    surface.canvas().clip_rect(bounds, None, None);
    draw_runtime_canvas_ops(surface.canvas(), ops);
    Some(read(surface.canvas()))
}

fn runtime_canvas_clip_op(op: &crate::ui::ActivityRuntimeCanvasClipOp) -> skia_safe::ClipOp {
    match op {
        crate::ui::ActivityRuntimeCanvasClipOp::Intersect => skia_safe::ClipOp::Intersect,
        crate::ui::ActivityRuntimeCanvasClipOp::Difference => skia_safe::ClipOp::Difference,
    }
}

fn apply_runtime_canvas_blend_mode(
    paint: &mut Paint,
    blend_mode: &crate::ui::ActivityRuntimeCanvasBlendMode,
) {
    paint.set_blend_mode(runtime_canvas_skia_blend_mode(blend_mode));
}

fn runtime_canvas_skia_blend_mode(
    blend_mode: &crate::ui::ActivityRuntimeCanvasBlendMode,
) -> skia_safe::BlendMode {
    use crate::ui::ActivityRuntimeCanvasBlendMode;

    // cite: frameworks-base BlendMode.java#CLEAR, SRC, DST, SRC_OVER, DST_OVER, SRC_IN, DST_IN, SRC_OUT, DST_OUT, SRC_ATOP, DST_ATOP, XOR, PLUS, MODULATE, SCREEN, OVERLAY, DARKEN, LIGHTEN, COLOR_DODGE, COLOR_BURN, HARD_LIGHT, SOFT_LIGHT, DIFFERENCE, EXCLUSION, MULTIPLY, HUE, SATURATION, COLOR, LUMINOSITY
    match blend_mode {
        ActivityRuntimeCanvasBlendMode::Clear => skia_safe::BlendMode::Clear,
        ActivityRuntimeCanvasBlendMode::Src => skia_safe::BlendMode::Src,
        ActivityRuntimeCanvasBlendMode::Dst => skia_safe::BlendMode::Dst,
        ActivityRuntimeCanvasBlendMode::SrcOver => skia_safe::BlendMode::SrcOver,
        ActivityRuntimeCanvasBlendMode::DstOver => skia_safe::BlendMode::DstOver,
        ActivityRuntimeCanvasBlendMode::SrcIn => skia_safe::BlendMode::SrcIn,
        ActivityRuntimeCanvasBlendMode::DstIn => skia_safe::BlendMode::DstIn,
        ActivityRuntimeCanvasBlendMode::SrcOut => skia_safe::BlendMode::SrcOut,
        ActivityRuntimeCanvasBlendMode::DstOut => skia_safe::BlendMode::DstOut,
        ActivityRuntimeCanvasBlendMode::SrcAtop => skia_safe::BlendMode::SrcATop,
        ActivityRuntimeCanvasBlendMode::DstAtop => skia_safe::BlendMode::DstATop,
        ActivityRuntimeCanvasBlendMode::Xor => skia_safe::BlendMode::Xor,
        ActivityRuntimeCanvasBlendMode::Plus => skia_safe::BlendMode::Plus,
        ActivityRuntimeCanvasBlendMode::Modulate => skia_safe::BlendMode::Modulate,
        ActivityRuntimeCanvasBlendMode::Screen => skia_safe::BlendMode::Screen,
        ActivityRuntimeCanvasBlendMode::Overlay => skia_safe::BlendMode::Overlay,
        ActivityRuntimeCanvasBlendMode::Darken => skia_safe::BlendMode::Darken,
        ActivityRuntimeCanvasBlendMode::Lighten => skia_safe::BlendMode::Lighten,
        ActivityRuntimeCanvasBlendMode::ColorDodge => skia_safe::BlendMode::ColorDodge,
        ActivityRuntimeCanvasBlendMode::ColorBurn => skia_safe::BlendMode::ColorBurn,
        ActivityRuntimeCanvasBlendMode::HardLight => skia_safe::BlendMode::HardLight,
        ActivityRuntimeCanvasBlendMode::SoftLight => skia_safe::BlendMode::SoftLight,
        ActivityRuntimeCanvasBlendMode::Difference => skia_safe::BlendMode::Difference,
        ActivityRuntimeCanvasBlendMode::Exclusion => skia_safe::BlendMode::Exclusion,
        ActivityRuntimeCanvasBlendMode::Multiply => skia_safe::BlendMode::Multiply,
        ActivityRuntimeCanvasBlendMode::Hue => skia_safe::BlendMode::Hue,
        ActivityRuntimeCanvasBlendMode::Saturation => skia_safe::BlendMode::Saturation,
        ActivityRuntimeCanvasBlendMode::Color => skia_safe::BlendMode::Color,
        ActivityRuntimeCanvasBlendMode::Luminosity => skia_safe::BlendMode::Luminosity,
    }
}

fn apply_runtime_canvas_paint_style(
    paint: &mut Paint,
    paint_style: &crate::ui::ActivityRuntimeCanvasPaintStyle,
) {
    match paint_style {
        crate::ui::ActivityRuntimeCanvasPaintStyle::Fill => {
            paint.set_style(paint::Style::Fill);
        }
        crate::ui::ActivityRuntimeCanvasPaintStyle::Stroke => {
            paint.set_style(paint::Style::Stroke);
        }
        crate::ui::ActivityRuntimeCanvasPaintStyle::FillAndStroke => {
            paint.set_style(paint::Style::StrokeAndFill);
        }
    }
}

fn apply_runtime_canvas_stroke_cap(
    paint: &mut Paint,
    stroke_cap: &crate::ui::ActivityRuntimeCanvasStrokeCap,
) {
    match stroke_cap {
        crate::ui::ActivityRuntimeCanvasStrokeCap::Butt => {
            paint.set_stroke_cap(paint::Cap::Butt);
        }
        crate::ui::ActivityRuntimeCanvasStrokeCap::Round => {
            paint.set_stroke_cap(paint::Cap::Round);
        }
        crate::ui::ActivityRuntimeCanvasStrokeCap::Square => {
            paint.set_stroke_cap(paint::Cap::Square);
        }
    }
}

pub(crate) fn runtime_canvas_path(
    ops: &[crate::ui::ActivityRuntimeCanvasPathOp],
) -> skia_safe::Path {
    let mut builder = skia_safe::PathBuilder::new();

    for op in ops {
        match op {
            crate::ui::ActivityRuntimeCanvasPathOp::MoveTo { x, y } => {
                builder.move_to(Point::new(*x, *y));
            }
            crate::ui::ActivityRuntimeCanvasPathOp::LineTo { x, y } => {
                builder.line_to(Point::new(*x, *y));
            }
            crate::ui::ActivityRuntimeCanvasPathOp::RMoveTo { dx, dy } => {
                builder.r_move_to((*dx, *dy));
            }
            crate::ui::ActivityRuntimeCanvasPathOp::RLineTo { dx, dy } => {
                builder.r_line_to((*dx, *dy));
            }
            crate::ui::ActivityRuntimeCanvasPathOp::QuadTo { x1, y1, x2, y2 } => {
                builder.quad_to(Point::new(*x1, *y1), Point::new(*x2, *y2));
            }
            crate::ui::ActivityRuntimeCanvasPathOp::CubicTo {
                x1,
                y1,
                x2,
                y2,
                x3,
                y3,
            } => {
                builder.cubic_to(
                    Point::new(*x1, *y1),
                    Point::new(*x2, *y2),
                    Point::new(*x3, *y3),
                );
            }
            crate::ui::ActivityRuntimeCanvasPathOp::RCubicTo {
                dx1,
                dy1,
                dx2,
                dy2,
                dx3,
                dy3,
            } => {
                builder.r_cubic_to((*dx1, *dy1), (*dx2, *dy2), (*dx3, *dy3));
            }
            crate::ui::ActivityRuntimeCanvasPathOp::BooleanOp { left, right, op } => {
                let left_path = runtime_canvas_path(left);
                let right_path = runtime_canvas_path(right);
                let result = left_path
                    .op(&right_path, runtime_canvas_path_boolean_op(op))
                    .expect("Skia path operation failed while rendering Android Path.op");
                builder.add_path(&result, None);
            }
            crate::ui::ActivityRuntimeCanvasPathOp::Rect {
                left,
                top,
                right,
                bottom,
                clockwise,
            } => {
                let rect = Rect::new(*left, *top, *right, *bottom);
                let direction = if *clockwise {
                    skia_safe::PathDirection::CW
                } else {
                    skia_safe::PathDirection::CCW
                };
                builder.add_rect(rect, direction, None);
            }
            crate::ui::ActivityRuntimeCanvasPathOp::RoundRect {
                left,
                top,
                right,
                bottom,
                radii,
                clockwise,
            } => {
                let rect = Rect::new(*left, *top, *right, *bottom);
                let rrect =
                    skia_safe::RRect::new_rect_radii(rect, &runtime_canvas_path_radii(radii));
                let direction = if *clockwise {
                    skia_safe::PathDirection::CW
                } else {
                    skia_safe::PathDirection::CCW
                };
                builder.add_rrect(rrect, direction, None);
            }
            crate::ui::ActivityRuntimeCanvasPathOp::Close => {
                builder.close();
            }
        }
    }

    builder.detach()
}

fn runtime_canvas_path_boolean_op(
    op: &crate::ui::ActivityRuntimeCanvasPathBooleanOp,
) -> skia_safe::PathOp {
    match op {
        crate::ui::ActivityRuntimeCanvasPathBooleanOp::Difference => skia_safe::PathOp::Difference,
        crate::ui::ActivityRuntimeCanvasPathBooleanOp::Intersect => skia_safe::PathOp::Intersect,
        crate::ui::ActivityRuntimeCanvasPathBooleanOp::Union => skia_safe::PathOp::Union,
        crate::ui::ActivityRuntimeCanvasPathBooleanOp::Xor => skia_safe::PathOp::XOR,
        crate::ui::ActivityRuntimeCanvasPathBooleanOp::ReverseDifference => {
            skia_safe::PathOp::ReverseDifference
        }
    }
}

fn runtime_canvas_path_radii(radii: &[f32]) -> [Point; 4] {
    [
        Point::new(path_radius(radii, 0), path_radius(radii, 1)),
        Point::new(path_radius(radii, 2), path_radius(radii, 3)),
        Point::new(path_radius(radii, 4), path_radius(radii, 5)),
        Point::new(path_radius(radii, 6), path_radius(radii, 7)),
    ]
}

fn path_radius(radii: &[f32], index: usize) -> f32 {
    radii.get(index).copied().unwrap_or(0.0)
}

struct RuntimeCanvasBitmap<'a> {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    source_left: f32,
    source_top: f32,
    source_right: f32,
    source_bottom: f32,
    bitmap_width: u32,
    bitmap_height: u32,
    color: u32,
    blend_mode: crate::ui::ActivityRuntimeCanvasBlendMode,
    color_filter: Option<crate::ui::ActivityRuntimeCanvasColorFilter>,
    alpha_mask: bool,
    encoded_image: Option<&'a [u8]>,
    ops: &'a [ActivityRuntimeCanvasOp],
}

fn draw_runtime_canvas_bitmap(canvas: &skia_safe::Canvas, bitmap: RuntimeCanvasBitmap<'_>) {
    let destination_width = bitmap.right - bitmap.left;
    let destination_height = bitmap.bottom - bitmap.top;
    let source_width = bitmap.source_right - bitmap.source_left;
    let source_height = bitmap.source_bottom - bitmap.source_top;
    if bitmap.bitmap_width == 0
        || bitmap.bitmap_height == 0
        || destination_width <= 0.0
        || destination_height <= 0.0
        || source_width <= 0.0
        || source_height <= 0.0
    {
        return;
    }

    let destination = Rect::new(bitmap.left, bitmap.top, bitmap.right, bitmap.bottom);
    let layer_paint = runtime_canvas_bitmap_layer_paint(&bitmap);
    let save_count = canvas.save();
    canvas.clip_rect(destination, None, Some(false));
    // cite: frameworks-base Canvas.java#Canvas
    canvas.save_layer(
        &canvas::SaveLayerRec::default()
            .bounds(&destination)
            .paint(&layer_paint),
    );
    if let Some(encoded_image) = bitmap.encoded_image {
        if let Some(image) = Image::from_encoded(Data::new_copy(encoded_image)) {
            draw_runtime_canvas_encoded_bitmap(canvas, &bitmap, image, destination);
        }
    }
    canvas.translate((bitmap.left, bitmap.top));
    canvas.scale((
        destination_width / source_width,
        destination_height / source_height,
    ));
    canvas.translate((-bitmap.source_left, -bitmap.source_top));
    draw_runtime_canvas_ops(canvas, bitmap.ops);
    canvas.restore_to_count(save_count);
}

fn draw_runtime_canvas_encoded_bitmap(
    canvas: &skia_safe::Canvas,
    bitmap: &RuntimeCanvasBitmap<'_>,
    image: Image,
    destination: Rect,
) {
    let source = Rect::new(
        bitmap.source_left,
        bitmap.source_top,
        bitmap.source_right,
        bitmap.source_bottom,
    );
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_rect(
        image,
        Some((&source, canvas::SrcRectConstraint::Strict)),
        destination,
        &paint,
    );
}

fn runtime_canvas_bitmap_layer_paint(bitmap: &RuntimeCanvasBitmap<'_>) -> Paint {
    let color = android_argb_color(bitmap.color);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    // cite: frameworks-base BaseCanvas.java#drawBitmap
    paint.set_alpha_f(color.a() as f32 / 255.0);
    apply_runtime_canvas_blend_mode(&mut paint, &bitmap.blend_mode);

    // cite: frameworks-base Bitmap.java#ALPHA_8
    let mask_filter = bitmap
        .alpha_mask
        .then(|| skia_safe::color_filters::blend(color, skia_safe::BlendMode::SrcIn))
        .flatten();
    // cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
    let paint_filter = bitmap
        .color_filter
        .as_ref()
        .and_then(runtime_canvas_color_filter);
    let color_filter = match (paint_filter, mask_filter) {
        (Some(outer), Some(inner)) => skia_safe::color_filters::compose(outer, inner),
        (Some(filter), None) | (None, Some(filter)) => Some(filter),
        (None, None) => None,
    };
    paint.set_color_filter(color_filter);

    paint
}

fn android_argb_color(color: u32) -> Color {
    Color::from_argb(
        ((color >> 24) & 0xff) as u8,
        ((color >> 16) & 0xff) as u8,
        ((color >> 8) & 0xff) as u8,
        (color & 0xff) as u8,
    )
}

fn draw_label(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    if element.width == 0 || element.height == 0 {
        return Ok(());
    }

    let frame = label_rect(element, surface_width, surface_height);
    // cite: frameworks-base TextView.java#getCompoundPaddingLeft, getCompoundPaddingRight
    let text_frame = Rect::new(
        frame.left() + element.text_padding_left as f32,
        frame.top(),
        (frame.right() - element.text_padding_right as f32).max(frame.left()),
        frame.bottom(),
    );
    let cleaned = clean_render_text(&element.text);

    draw_label_accessory(canvas, &frame, element, theme_colors);

    // cite: frameworks-base GradientDrawable.java#draw
    if let Some(background_color) = element.background_color {
        let paint = fill_paint(android_argb_color(background_color));
        let radius = element.background_corner_radius as f32;
        if radius > 0.0 {
            canvas.draw_round_rect(frame, radius, radius, &paint);
        } else {
            canvas.draw_rect(frame, &paint);
        }
    }

    if let (Some(border_color), true) = (
        element.background_border_color,
        element.background_border_width > 0,
    ) {
        let stroke_width = element.background_border_width as f32;
        let mut paint = fill_paint(android_argb_color(border_color));
        paint.set_style(paint::Style::Stroke);
        paint.set_stroke_width(stroke_width);
        let inset_frame = frame.with_inset((stroke_width / 2.0, stroke_width / 2.0));
        let radius = (element.background_corner_radius as f32 - stroke_width / 2.0).max(0.0);
        if radius > 0.0 {
            canvas.draw_round_rect(inset_frame, radius, radius, &paint);
        } else {
            canvas.draw_rect(inset_frame, &paint);
        }
    }

    // cite: frameworks-base VectorDrawable.java#draw, updateTintFilter
    // cite: frameworks-base ImageView.java#applyImageTint
    // cite: frameworks-base TextView.java#applyCompoundDrawableTint
    if let Some(image) = &element.image {
        let image_tint = match &image.content {
            ActivityImageContent::Vector(_)
            | ActivityImageContent::Layered(_)
            | ActivityImageContent::Raster(_) => image.tint_color,
            _ => element.text_color.or(theme_colors.foreground),
        };
        if cleaned.is_empty() && element.cursor.is_none() {
            draw_button_image_with_fallback_tint(canvas, &frame, image, image_tint)?;
            return Ok(());
        }
        draw_compound_label_image(canvas, &frame, image, image_tint)?;
    }

    if cleaned.is_empty() && element.cursor.is_none() {
        return Ok(());
    }

    let font_size = label_font_size(element);
    let font = ui_font(font_size, false);
    let paint = fill_paint(
        element
            .text_color
            .map(android_argb_color)
            .unwrap_or_else(|| theme_colors.foreground_color_or(LABEL_TEXT)),
    );

    if element.cursor.is_none() && element.image.is_none() {
        let source_lines = clean_render_text_lines(&element.text);
        // cite: frameworks-base TextView.java#onMeasure
        let wrap_width = text_frame.width();
        let visual_lines = wrap_render_lines(&source_lines, &font, wrap_width);
        if visual_lines.len() > 1 {
            draw_wrapped_label_lines(canvas, &text_frame, element, &visual_lines, &font, &paint);
            return Ok(());
        }
    }

    let text_width = text_width(&cleaned, &font);
    let text_x = compound_label_text_x(&text_frame, element, text_width);
    // cite: frameworks-base TextView.java#getBaseline, getVerticalOffset, setIncludeFontPadding
    // cite: frameworks-base Layout.java#getLineBaseline
    let (_, metrics) = font.metrics();
    let line_height = metrics.bottom - metrics.top;
    let baseline = frame.top() + (frame.height() - line_height).max(0.0) / 2.0 - metrics.top;

    if !cleaned.is_empty() {
        draw_text(
            canvas,
            &cleaned,
            Point::new(text_x, baseline),
            &font,
            &paint,
        );
    }
    draw_text_cursor(canvas, element, &cleaned, &font, text_x, baseline);

    Ok(())
}

fn draw_wrapped_label_lines(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    element: &ActivityTextElement,
    lines: &[String],
    font: &skia_safe::Font,
    paint: &Paint,
) {
    let (_, metrics) = font.metrics();
    let line_height = (metrics.descent - metrics.ascent + metrics.leading).max(font.size() * 1.3);
    let mut baseline = frame.top() - metrics.ascent;

    for line in lines {
        if !line.is_empty() {
            let line_width = text_width(line, font);
            let text_x = aligned_label_text_x(frame, element.alignment, line_width);
            draw_text(canvas, line, Point::new(text_x, baseline), font, paint);
        }
        baseline += line_height;
    }
}

fn draw_compound_label_image(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    image: &ActivityImage,
    fallback_tint: Option<u32>,
) -> Result<()> {
    let image_size = compound_image_size(frame);
    let image_frame = Rect::from_xywh(
        frame.left() + 8.0,
        frame.top() + (frame.height() - image_size) / 2.0,
        image_size,
        image_size,
    );

    draw_button_image_with_fallback_tint(canvas, &image_frame, image, fallback_tint)
}

fn compound_label_text_x(frame: &Rect, element: &ActivityTextElement, text_width: f32) -> f32 {
    let Some(image) = &element.image else {
        return aligned_label_text_x(frame, element.alignment, text_width);
    };

    let image_size = compound_image_size(frame);
    let padding = if image.padding_after == 0 {
        8.0
    } else {
        image.padding_after as f32
    };

    frame.left() + 8.0 + image_size + padding
}

fn compound_image_size(frame: &Rect) -> f32 {
    frame.height().min(30.0).max(1.0)
}

pub const SCROLLABLE_TEXT_FONT_SIZE: f32 = 16.0;

fn label_font_size(element: &ActivityTextElement) -> f32 {
    // cite: frameworks-base TextView.java#setRawTextSize
    if let Some(text_size) = element.text_size {
        if text_size > 0 {
            return text_size as f32;
        }
    }

    if element.kind == ActivityTextKind::Label && element.clip.is_some() {
        return SCROLLABLE_TEXT_FONT_SIZE;
    }

    // cite: frameworks-base styles_material.xml#TextAppearance.Material.Small
    15.0
}

// cite: frameworks-base Layout.java#getLineLeft, getLineRight, Alignment
fn aligned_label_text_x(frame: &Rect, alignment: ActivityTextAlignment, text_width: f32) -> f32 {
    match alignment {
        ActivityTextAlignment::Start => frame.left(),
        ActivityTextAlignment::Center => frame.left() + (frame.width() - text_width) / 2.0,
        ActivityTextAlignment::End => frame.right() - text_width,
    }
}

fn draw_text_cursor(
    canvas: &skia_safe::Canvas,
    element: &ActivityTextElement,
    text: &str,
    font: &Font,
    text_x: f32,
    baseline: f32,
) {
    let Some(cursor) = &element.cursor else {
        return;
    };
    if !cursor.visible {
        return;
    }

    let selection = cursor.selection_end.max(cursor.selection_start).max(0) as usize;
    let mut units = 0;
    let prefix = text
        .chars()
        .take_while(|character| {
            units += character.len_utf16();
            units <= selection
        })
        .collect::<String>();
    let prefix_width = text_width(&prefix, font);
    let cursor_x = text_x + prefix_width + 2.0;
    let cursor_top = baseline - font.size() * 0.78;
    let cursor_bottom = baseline + 4.0;
    let mut paint = fill_paint(TEXT_CURSOR);
    paint.set_stroke_width(2.0);

    canvas.draw_line(
        Point::new(cursor_x, cursor_top),
        Point::new(cursor_x, cursor_bottom),
        &paint,
    );
}

fn draw_button(
    canvas: &skia_safe::Canvas,
    _surface_height: u32,
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    if element.width == 0 || element.height == 0 {
        return Ok(());
    }

    let rect = element_rect(element);
    let text = clean_render_text(&element.text);
    let base_text_color = element
        .text_color
        .map(android_argb_color)
        .unwrap_or(FALLBACK_CONTROL_TEXT);
    // cite: frameworks-base colors_material.xml#disabled_alpha_material_light
    let text_color = if element.enabled {
        base_text_color
    } else {
        Color::from_argb(
            ((u16::from(base_text_color.a()) * 97) / 255) as u8,
            base_text_color.r(),
            base_text_color.g(),
            base_text_color.b(),
        )
    };

    if let Some(background_color) = element.background_color {
        let radius = if element.background_corner_radius > 0 {
            element.background_corner_radius as f32
        } else {
            8.0
        };
        let mut paint = fill_paint(android_argb_color(background_color));
        canvas.draw_round_rect(rect, radius, radius, &paint);

        if let Some(border_color) = element.background_border_color {
            let stroke_width = element.background_border_width.max(1) as f32;
            let mut border_paint = fill_paint(android_argb_color(border_color));
            border_paint.set_style(paint::Style::Stroke);
            border_paint.set_stroke_width(stroke_width);
            canvas.draw_round_rect(rect, radius, radius, &border_paint);
        } else if element.background_corner_radius == 0 {
            paint.set_style(paint::Style::Stroke);
            paint.set_stroke_width(1.0);
            paint.set_color(FALLBACK_CONTROL_STROKE);
            canvas.draw_round_rect(rect, radius, radius, &paint);
        }
    } else if should_draw_button_fallback_fill(element, &text) {
        let mut paint = fill_paint(FALLBACK_CONTROL_FILL);
        canvas.draw_round_rect(rect, 8.0, 8.0, &paint);

        paint.set_style(paint::Style::Stroke);
        paint.set_stroke_width(1.0);
        paint.set_color(FALLBACK_CONTROL_STROKE);
        canvas.draw_round_rect(rect, 8.0, 8.0, &paint);
    }

    let font = ui_font(button_font_size(element), true);
    let text_paint = fill_paint(text_color);
    // cite: frameworks-base VectorDrawable.java#draw, updateTintFilter
    // cite: frameworks-base ImageView.java#applyImageTint
    // cite: frameworks-base TextView.java#applyCompoundDrawableTint
    if let Some(image) = &element.image {
        let image_tint = match &image.content {
            ActivityImageContent::Vector(_)
            | ActivityImageContent::Layered(_)
            | ActivityImageContent::Raster(_) => image.tint_color,
            _ => element.text_color.or(theme_colors.foreground),
        };
        if text.is_empty() {
            if image.center_inside {
                draw_button_image_centered_unscaled(
                    canvas,
                    &rect,
                    image,
                    activity_image_tint_color(image, image_tint),
                )?;
            } else {
                draw_button_image_with_fallback_tint(canvas, &rect, image, image_tint)?;
            }
            return Ok(());
        }
        draw_compound_label_image(canvas, &rect, image, image_tint)?;
    }

    let text_width = text_width(&text, &font);
    let text_x = compound_button_text_x(&rect, element, text_width);
    let text_y = rect.top() + rect.height() / 2.0 + 8.0;

    draw_text(
        canvas,
        &text,
        Point::new(text_x, text_y),
        &font,
        &text_paint,
    );

    Ok(())
}

fn should_draw_button_fallback_fill(element: &ActivityTextElement, text: &str) -> bool {
    element.text_color.is_none() && !(text.is_empty() && element.image.is_some())
}

fn compound_button_text_x(frame: &Rect, element: &ActivityTextElement, text_width: f32) -> f32 {
    if element.image.is_some() {
        return compound_label_text_x(frame, element, text_width);
    }

    frame.left() + ((frame.width() - text_width) / 2.0).max(6.0)
}

fn draw_list_item(
    canvas: &skia_safe::Canvas,
    _surface_height: u32,
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Result<()> {
    if element.width == 0 || element.height == 0 {
        return Ok(());
    }

    let rect = element_rect(element);
    let (title, summary) = list_item_text(&element.text);
    if title.is_empty() {
        return Ok(());
    }

    let fill = fill_paint(themed_list_item_fill_color(element, theme_colors));
    canvas.draw_rect(rect, &fill);

    let divider = fill_paint(themed_list_item_divider_color(element, theme_colors));
    canvas.draw_line(
        Point::new(rect.left(), rect.bottom()),
        Point::new(rect.right(), rect.bottom()),
        &divider,
    );

    let title_font = ui_font(15.0, true);
    let title_paint = fill_paint(themed_list_item_primary_text_color(element, theme_colors));
    let text_x = list_item_text_left(&rect, element.image.as_ref());
    let text_right = list_item_text_right(&rect, element.accessory);
    draw_list_item_image(
        canvas,
        &rect,
        element.image.as_ref(),
        element.text_color.or(theme_colors.foreground),
    )?;

    if let Some(summary) = summary {
        let summary_font = ui_font(13.0, false);
        let summary_paint =
            fill_paint(themed_list_item_secondary_text_color(element, theme_colors));

        canvas.save();
        canvas.clip_rect(
            Rect::new(rect.left(), rect.top(), text_right, rect.bottom()),
            None,
            Some(false),
        );
        draw_text(
            canvas,
            &title,
            Point::new(text_x, rect.top() + 22.0),
            &title_font,
            &title_paint,
        );
        draw_text(
            canvas,
            &summary,
            Point::new(text_x, rect.top() + 42.0),
            &summary_font,
            &summary_paint,
        );
        canvas.restore();
    } else {
        let baseline = rect.top() + rect.height() / 2.0 + 5.0;
        canvas.save();
        canvas.clip_rect(
            Rect::new(rect.left(), rect.top(), text_right, rect.bottom()),
            None,
            Some(false),
        );
        draw_text(
            canvas,
            &title,
            Point::new(text_x, baseline),
            &title_font,
            &title_paint,
        );
        canvas.restore();
    }

    draw_list_item_accessory(canvas, &rect, element.accessory, title_paint.color());
    Ok(())
}

#[cfg(test)]
fn list_item_fill_color(element: &ActivityTextElement) -> Color {
    element
        .background_color
        .map(android_argb_color)
        .unwrap_or(LIST_ITEM_FILL)
}

fn themed_list_item_fill_color(
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Color {
    element
        .background_color
        .map(android_argb_color)
        .or_else(|| theme_colors.background_color())
        .unwrap_or(LIST_ITEM_FILL)
}

#[cfg(test)]
fn list_item_primary_text_color(element: &ActivityTextElement) -> Color {
    element
        .text_color
        .map(android_argb_color)
        .unwrap_or(LIST_ITEM_PRIMARY_TEXT)
}

fn themed_list_item_primary_text_color(
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Color {
    element
        .text_color
        .map(android_argb_color)
        .unwrap_or_else(|| theme_colors.foreground_color_or(LIST_ITEM_PRIMARY_TEXT))
}

#[cfg(test)]
fn list_item_secondary_text_color(element: &ActivityTextElement) -> Color {
    element
        .text_color
        .map(secondary_android_argb_color)
        .unwrap_or(LIST_ITEM_SECONDARY_TEXT)
}

fn themed_list_item_secondary_text_color(
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Color {
    element
        .text_color
        .map(secondary_android_argb_color)
        .unwrap_or_else(|| theme_colors.secondary_foreground_color_or(LIST_ITEM_SECONDARY_TEXT))
}

#[cfg(test)]
fn list_item_divider_color(element: &ActivityTextElement) -> Color {
    element
        .background_color
        .map(divider_android_argb_color)
        .unwrap_or(LIST_ITEM_DIVIDER)
}

fn themed_list_item_divider_color(
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) -> Color {
    element
        .background_color
        .map(divider_android_argb_color)
        .or_else(|| theme_colors.background.map(divider_android_argb_color))
        .unwrap_or(LIST_ITEM_DIVIDER)
}

fn secondary_android_argb_color(color: u32) -> Color {
    alpha_scaled_android_argb_color(color, 70)
}

fn disabled_android_argb_color(color: u32) -> Color {
    alpha_scaled_android_argb_color(color, 38)
}

fn alpha_scaled_android_argb_color(color: u32, percent: u16) -> Color {
    let alpha = ((color >> 24) & 0xff) as u16;
    let scaled_alpha = (alpha * percent / 100).max(1) as u8;

    Color::from_argb(
        scaled_alpha,
        ((color >> 16) & 0xff) as u8,
        ((color >> 8) & 0xff) as u8,
        (color & 0xff) as u8,
    )
}

fn divider_android_argb_color(color: u32) -> Color {
    let red = ((color >> 16) & 0xff) as u8;
    let green = ((color >> 8) & 0xff) as u8;
    let blue = (color & 0xff) as u8;
    let luminance = (u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114) / 1000;
    if luminance < 128 {
        return Color::from_argb(72, 255, 255, 255);
    }

    Color::from_argb(42, 0, 0, 0)
}

fn list_item_text_left(rect: &Rect, image: Option<&ActivityImage>) -> f32 {
    if image.is_some() {
        return rect.left() + 54.0;
    }

    rect.left() + 14.0
}

fn list_item_text_right(rect: &Rect, accessory: Option<ActivityTextAccessory>) -> f32 {
    match accessory {
        Some(ActivityTextAccessory::Switch { .. }) => rect.right() - 76.0,
        Some(ActivityTextAccessory::ListValue) => rect.right() - 42.0,
        Some(ActivityTextAccessory::Radio { .. } | ActivityTextAccessory::CheckBox { .. })
        | None => rect.right() - 14.0,
    }
    .max(rect.left() + 24.0)
}

fn draw_list_item_image(
    canvas: &skia_safe::Canvas,
    rect: &Rect,
    image: Option<&ActivityImage>,
    fallback_tint: Option<u32>,
) -> Result<()> {
    let Some(image) = image else {
        return Ok(());
    };

    let icon_size = 28.0_f32.min(rect.height().max(0.0));
    let icon_frame = Rect::from_xywh(
        rect.left() + 14.0,
        rect.top() + (rect.height() - icon_size) / 2.0,
        icon_size,
        icon_size,
    );

    draw_button_image_with_fallback_tint(canvas, &icon_frame, image, fallback_tint)
}

fn draw_list_item_accessory(
    canvas: &skia_safe::Canvas,
    rect: &Rect,
    accessory: Option<ActivityTextAccessory>,
    unchecked_color: Color,
) {
    match accessory {
        Some(ActivityTextAccessory::Switch { checked }) => {
            let switch_rect =
                Rect::new(rect.left(), rect.top(), rect.right() - 16.0, rect.bottom());
            draw_switch_accessory(canvas, &switch_rect, checked)
        }
        Some(ActivityTextAccessory::ListValue) => draw_chevron_accessory(canvas, rect),
        Some(
            ref mark @ (ActivityTextAccessory::Radio { checked, .. }
            | ActivityTextAccessory::CheckBox { checked, .. }),
        ) => {
            let center = Point::new(rect.right() - 28.0, rect.center_y());
            let is_exclusive = matches!(mark, ActivityTextAccessory::Radio { .. });
            draw_choice_mark(canvas, center, is_exclusive, checked, unchecked_color);
        }
        None => {}
    }
}

// cite: frameworks-base Switch.java#onDraw
// cite: frameworks-base CompoundButton.java#onDraw
fn draw_label_accessory(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    element: &ActivityTextElement,
    theme_colors: SurfaceThemeColors,
) {
    match element.accessory {
        Some(ActivityTextAccessory::Switch { checked }) => {
            let text_right = frame.right() - element.text_padding_right as f32;
            let switch_rect = Rect::new(
                frame.left(),
                frame.top(),
                text_right + SWITCH_WIDTH as f32,
                frame.bottom(),
            );
            draw_switch_accessory(canvas, &switch_rect, checked);
        }
        Some(
            ref mark @ (ActivityTextAccessory::Radio { checked, start }
            | ActivityTextAccessory::CheckBox { checked, start }),
        ) => {
            let center = Point::new(
                frame.left() + start as f32 + CHOICE_MARK_SIZE as f32 / 2.0,
                frame.center_y(),
            );
            let unchecked_color = element
                .text_color
                .map(android_argb_color)
                .unwrap_or_else(|| theme_colors.foreground_color_or(LABEL_TEXT));
            let is_exclusive = matches!(mark, ActivityTextAccessory::Radio { .. });
            draw_choice_mark(canvas, center, is_exclusive, checked, unchecked_color);
        }
        Some(ActivityTextAccessory::ListValue) | None => {}
    }
}

fn draw_choice_mark(
    canvas: &skia_safe::Canvas,
    center: Point,
    is_exclusive: bool,
    checked: bool,
    unchecked_color: Color,
) {
    let color = if checked {
        SWITCH_TRACK_ON
    } else {
        unchecked_color
    };
    let square = Rect::from_xywh(center.x - 9.0, center.y - 9.0, 18.0, 18.0);
    if is_exclusive {
        canvas.draw_circle(center, 9.0, &stroke_paint(color, 2.0));
        if checked {
            canvas.draw_circle(center, 5.0, &fill_paint(color));
        }
    } else if checked {
        canvas.draw_round_rect(square, 2.0, 2.0, &fill_paint(color));
        let tick = stroke_paint(SWITCH_THUMB, 2.0);
        let corner = Point::new(center.x - 1.5, center.y + 4.0);
        canvas.draw_line(Point::new(center.x - 5.5, center.y), corner, &tick);
        canvas.draw_line(corner, Point::new(center.x + 5.5, center.y - 4.5), &tick);
    } else {
        let outline = square.with_inset((1.0, 1.0));
        canvas.draw_round_rect(outline, 2.0, 2.0, &stroke_paint(color, 2.0));
    }
}

fn draw_switch_accessory(canvas: &skia_safe::Canvas, rect: &Rect, checked: bool) {
    let track_width = SWITCH_WIDTH as f32;
    let track_height = 24.0;
    let track = Rect::from_xywh(
        rect.right() - track_width,
        rect.top() + (rect.height() - track_height) / 2.0,
        track_width,
        track_height,
    );
    let track_paint = fill_paint(if checked {
        SWITCH_TRACK_ON
    } else {
        SWITCH_TRACK_OFF
    });

    canvas.draw_round_rect(track, track_height / 2.0, track_height / 2.0, &track_paint);

    let thumb_size = 20.0;
    let thumb_x = if checked {
        track.right() - thumb_size - 2.0
    } else {
        track.left() + 2.0
    };
    let thumb = Rect::from_xywh(
        thumb_x,
        track.top() + (track.height() - thumb_size) / 2.0,
        thumb_size,
        thumb_size,
    );
    let thumb_paint = fill_paint(SWITCH_THUMB);

    canvas.draw_round_rect(thumb, thumb_size / 2.0, thumb_size / 2.0, &thumb_paint);
}

fn draw_chevron_accessory(canvas: &skia_safe::Canvas, rect: &Rect) {
    let center_x = rect.right() - 24.0;
    let center_y = rect.top() + rect.height() / 2.0;
    let paint = stroke_paint(LIST_VALUE_CHEVRON, 1.8);

    canvas.draw_line(
        Point::new(center_x - 4.0, center_y - 7.0),
        Point::new(center_x + 3.0, center_y),
        &paint,
    );
    canvas.draw_line(
        Point::new(center_x + 3.0, center_y),
        Point::new(center_x - 4.0, center_y + 7.0),
        &paint,
    );
}

fn draw_image_content(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    source: &str,
    content: &ActivityImageContent,
    tint_color: Option<u32>,
    center_unscaled_vectors: bool,
) -> Result<()> {
    match content {
        ActivityImageContent::MissingFrameworkDrawable => {
            draw_missing_framework_drawable_image(canvas, frame, tint_color);
            Ok(())
        }
        ActivityImageContent::Raster(bytes) => {
            let skia_image = Image::from_encoded(Data::new_copy(bytes)).ok_or_else(|| {
                FenestraError::new(format!("failed to decode raster drawable image `{source}`"))
            })?;
            draw_raster_button_image(canvas, frame, skia_image, tint_color);
            Ok(())
        }
        ActivityImageContent::Vector(vector) => {
            if center_unscaled_vectors {
                draw_android_vector_drawable_centered_unscaled(canvas, frame, vector, tint_color)
            } else {
                draw_android_vector_drawable(canvas, frame, vector, tint_color)
            }
        }
        ActivityImageContent::Shape(shape) => {
            draw_android_shape_drawable(canvas, frame, shape, tint_color);
            Ok(())
        }
        // cite: frameworks-base LayerDrawable.java#draw, updateLayerBoundsInternal, resolveGravity
        ActivityImageContent::Layered(layers) => {
            for layer in layers {
                let layer_rect = drawable_layer_rect(frame, layer);
                if layer_rect.width() <= 0.0 || layer_rect.height() <= 0.0 {
                    continue;
                }
                draw_image_content(
                    canvas,
                    &layer_rect,
                    source,
                    &layer.content,
                    tint_color,
                    center_unscaled_vectors,
                )?;
            }
            Ok(())
        }
    }
}

// cite: frameworks-base LayerDrawable.java#updateLayerBoundsInternal, resolveGravity
// cite: frameworks-base Gravity.java#LEFT, RIGHT, TOP, BOTTOM, CENTER_HORIZONTAL, CENTER_VERTICAL, START, END, FILL_HORIZONTAL, FILL_VERTICAL
fn drawable_layer_rect(frame: &Rect, layer: &ResolvedDrawableLayer) -> Rect {
    const GRAVITY_TOP: i32 = 0x30;
    const GRAVITY_BOTTOM: i32 = 0x50;
    const GRAVITY_LEFT: i32 = 0x03;
    const GRAVITY_RIGHT: i32 = 0x05;
    const GRAVITY_CENTER_VERTICAL: i32 = 0x10;
    const GRAVITY_CENTER_HORIZONTAL: i32 = 0x01;
    const GRAVITY_HORIZONTAL_MASK: i32 = 0x07;
    const GRAVITY_VERTICAL_MASK: i32 = 0x70;

    let inset_left = frame.left() + layer.inset_left;
    let inset_top = frame.top() + layer.inset_top;
    let inset_right = (frame.right() - layer.inset_right).max(inset_left);
    let inset_bottom = (frame.bottom() - layer.inset_bottom).max(inset_top);
    let avail_w = inset_right - inset_left;
    let avail_h = inset_bottom - inset_top;
    let width = layer.width.map(|w| w.min(avail_w)).unwrap_or(avail_w);
    let height = layer.height.map(|h| h.min(avail_h)).unwrap_or(avail_h);

    let h_grav = layer.gravity & GRAVITY_HORIZONTAL_MASK;
    let v_grav = layer.gravity & GRAVITY_VERTICAL_MASK;

    let left = match h_grav {
        GRAVITY_CENTER_HORIZONTAL => inset_left + (avail_w - width) / 2.0,
        GRAVITY_RIGHT => inset_right - width,
        GRAVITY_LEFT | _ => inset_left,
    };
    let top = match v_grav {
        GRAVITY_CENTER_VERTICAL => inset_top + (avail_h - height) / 2.0,
        GRAVITY_BOTTOM => inset_bottom - height,
        GRAVITY_TOP | _ => inset_top,
    };
    Rect::from_xywh(left, top, width, height)
}

fn draw_button_image(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    image: &ActivityImage,
    tint_color: Option<u32>,
) -> Result<()> {
    draw_image_content(
        canvas,
        frame,
        &image.source,
        &image.content,
        tint_color,
        false,
    )
}

fn draw_button_image_with_fallback_tint(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    image: &ActivityImage,
    fallback_tint: Option<u32>,
) -> Result<()> {
    draw_button_image(
        canvas,
        frame,
        image,
        activity_image_tint_color(image, fallback_tint),
    )
}

// cite: frameworks-base ImageView.java#ScaleType
fn draw_button_image_centered_unscaled(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    image: &ActivityImage,
    tint_color: Option<u32>,
) -> Result<()> {
    draw_image_content(
        canvas,
        frame,
        &image.source,
        &image.content,
        tint_color,
        true,
    )
}

fn draw_android_vector_drawable_centered_unscaled(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    vector: &ResolvedVectorDrawable,
    tint_color: Option<u32>,
) -> Result<()> {
    let intrinsic_w = vector.intrinsic_width.unwrap_or(vector.viewport_width);
    let intrinsic_h = vector.intrinsic_height.unwrap_or(vector.viewport_height);
    let dst = centered_image_rect_capped(frame, intrinsic_w, intrinsic_h);
    let save_count = canvas.save();
    let effective_tint = tint_color.or(vector.tint_color);
    canvas.translate((dst.left(), dst.top()));
    canvas.scale((
        dst.width() / vector.viewport_width,
        dst.height() / vector.viewport_height,
    ));
    for path in &vector.paths {
        draw_android_vector_path(canvas, path, effective_tint)?;
    }
    canvas.restore_to_count(save_count);
    Ok(())
}

fn centered_image_rect_capped(frame: &Rect, image_width: f32, image_height: f32) -> Rect {
    let padding = frame.width().min(frame.height()) * 0.12;
    let max_width = (frame.width() - padding * 2.0).max(1.0);
    let max_height = (frame.height() - padding * 2.0).max(1.0);
    let scale = (max_width / image_width)
        .min(max_height / image_height)
        .min(1.0);
    let width = image_width * scale;
    let height = image_height * scale;
    let x = frame.left() + (frame.width() - width) / 2.0;
    let y = frame.top() + (frame.height() - height) / 2.0;

    Rect::from_xywh(x, y, width, height)
}

fn activity_image_tint_color(image: &ActivityImage, fallback_tint: Option<u32>) -> Option<u32> {
    image.tint_color.or(fallback_tint)
}

fn draw_raster_button_image(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    skia_image: Image,
    tint_color: Option<u32>,
) {
    let src = Rect::from_xywh(
        0.0,
        0.0,
        skia_image.width() as f32,
        skia_image.height() as f32,
    );
    let dst = centered_image_rect(frame, skia_image.width() as f32, skia_image.height() as f32);
    let mut paint = fill_paint(Color::WHITE);
    if let Some(tint) = tint_color {
        paint.set_color_filter(skia_safe::color_filters::blend(
            Color::new(tint),
            skia_safe::BlendMode::SrcIn,
        ));
    }

    canvas.draw_image_rect(
        skia_image,
        Some((&src, canvas::SrcRectConstraint::Strict)),
        dst,
        &paint,
    );
}

const MISSING_FRAMEWORK_DRAWABLE_PATH: &str = "M10.3818 1.47367C11.4397 1.17531 12.5603 1.17534 13.6182 1.47367C14.4165 1.69888 15.1182 2.14438 15.8799 2.78226C16.6255 3.40671 17.4804 4.26163 18.5713 5.35257L18.6475 5.42874C19.7384 6.5197 20.5933 7.37457 21.2178 8.12015C21.8557 8.88181 22.3011 9.5835 22.5264 10.3819C22.8247 11.4398 22.8247 12.5603 22.5264 13.6182C22.3011 14.4166 21.8557 15.1182 21.2178 15.8799C20.5933 16.6255 19.7385 17.4803 18.6475 18.5713L18.5713 18.6475C17.4803 19.7385 16.6255 20.5933 15.8799 21.2178C15.1182 21.8558 14.4166 22.3012 13.6182 22.5264C12.5602 22.8247 11.4398 22.8248 10.3818 22.5264C9.58347 22.3012 8.88178 21.8557 8.12012 21.2178C7.37454 20.5933 6.51967 19.7385 5.42871 18.6475L5.35254 18.5713C4.26159 17.4804 3.40668 16.6255 2.78223 15.8799C2.14435 15.1183 1.69885 14.4166 1.47363 13.6182C1.17531 12.5603 1.17528 11.4398 1.47363 10.3819C1.69887 9.58347 2.1443 8.88184 2.78223 8.12015C3.40671 7.37455 4.26153 6.51974 5.35254 5.42874L5.42871 5.35257C6.51971 4.26156 7.37452 3.40674 8.12012 2.78226C8.88181 2.14433 9.58344 1.6989 10.3818 1.47367ZM12 14.75C11.4477 14.75 11 15.1978 11 15.75C11 16.3023 11.4477 16.75 12 16.75C12.5523 16.75 13 16.3023 13 15.75C13 15.1977 12.5523 14.75 12 14.75ZM12 7.00003C11.4477 7.00003 11 7.44775 11 8.00003V12C11 12.5523 11.4477 13 12 13C12.5523 13 13 12.5523 13 12V8.00003C13 7.44775 12.5523 7.00003 12 7.00003Z";
const MISSING_FRAMEWORK_DRAWABLE_FALLBACK_COLOR: Color = Color::new(0xff9e_9e9e);

fn draw_missing_framework_drawable_image(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    tint_color: Option<u32>,
) {
    let Some(mut path) = Path::from_svg(MISSING_FRAMEWORK_DRAWABLE_PATH) else {
        return;
    };
    path.set_fill_type(skia_safe::PathFillType::EvenOdd);

    let dst = centered_image_rect(frame, 24.0, 24.0);
    let save_count = canvas.save();
    canvas.translate((dst.left(), dst.top()));
    canvas.scale((dst.width() / 24.0, dst.height() / 24.0));

    let color = tint_color
        .map(Color::new)
        .unwrap_or(MISSING_FRAMEWORK_DRAWABLE_FALLBACK_COLOR);
    canvas.draw_path(&path, &fill_paint(color));

    canvas.restore_to_count(save_count);
}

fn draw_android_vector_drawable(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    vector: &ResolvedVectorDrawable,
    tint_color: Option<u32>,
) -> Result<()> {
    let dst = centered_image_rect(frame, vector.viewport_width, vector.viewport_height);
    let save_count = canvas.save();
    let effective_tint = tint_color.or(vector.tint_color);

    canvas.translate((dst.left(), dst.top()));
    canvas.scale((
        dst.width() / vector.viewport_width,
        dst.height() / vector.viewport_height,
    ));

    for path in &vector.paths {
        draw_android_vector_path(canvas, path, effective_tint)?;
    }

    canvas.restore_to_count(save_count);

    Ok(())
}

fn draw_android_vector_path(
    canvas: &skia_safe::Canvas,
    vector_path: &ResolvedVectorPath,
    tint_color: Option<u32>,
) -> Result<()> {
    let path = Path::from_svg(&vector_path.data).ok_or_else(|| {
        FenestraError::new(format!(
            "failed to parse Android vector pathData `{}`",
            vector_path.data
        ))
    })?;
    let save_count = canvas.save();

    for group in &vector_path.groups {
        canvas.translate((group.translate_x, group.translate_y));
        canvas.scale((group.scale_x, group.scale_y));
    }

    let base_color = Color::new(tint_color.unwrap_or(vector_path.fill_color));
    let paint = fill_paint(color_with_alpha(base_color, vector_path.fill_alpha));
    canvas.draw_path(&path, &paint);
    canvas.restore_to_count(save_count);

    Ok(())
}

// cite: frameworks-base GradientDrawable.java#draw, RECTANGLE, OVAL, LINE, RING
fn draw_android_shape_drawable(
    canvas: &skia_safe::Canvas,
    frame: &Rect,
    shape: &ResolvedShapeDrawable,
    tint_color: Option<u32>,
) {
    let mut effective_fill = shape.solid_color;
    if let Some(tint) = tint_color {
        if ((effective_fill >> 24) & 0xff) > 0 {
            effective_fill = tint;
        }
    }
    let fill = Color::new(effective_fill);
    let draw_rrect = |rect: Rect, radii: [f32; 4], paint: &Paint| {
        if radii.iter().all(|&r| r <= 0.0) {
            canvas.draw_rect(rect, paint);
        } else if radii.iter().all(|&r| (r - radii[0]).abs() < 0.01) {
            canvas.draw_round_rect(rect, radii[0], radii[0], paint);
        } else {
            let pts = [
                skia_safe::Vector::new(radii[0], radii[0]),
                skia_safe::Vector::new(radii[1], radii[1]),
                skia_safe::Vector::new(radii[2], radii[2]),
                skia_safe::Vector::new(radii[3], radii[3]),
            ];
            let rrect = skia_safe::RRect::new_rect_radii(rect, &pts);
            canvas.draw_rrect(rrect, paint);
        }
    };
    if fill.a() > 0 {
        let paint = fill_paint(fill);
        match shape.shape {
            ResolvedShapeKind::Oval => {
                canvas.draw_oval(*frame, &paint);
            }
            ResolvedShapeKind::Rectangle { corner_radii } => {
                draw_rrect(*frame, corner_radii, &paint);
            }
            ResolvedShapeKind::Line => {}
            ResolvedShapeKind::Ring {
                inner_radius_ratio,
                thickness_ratio,
            } => {
                let min_dim = frame.width().min(frame.height());
                let thickness = if thickness_ratio > 0.0 {
                    min_dim / thickness_ratio
                } else {
                    min_dim / 9.0
                };
                let inner_r = if inner_radius_ratio > 0.0 {
                    min_dim / inner_radius_ratio
                } else {
                    min_dim / 3.0
                };
                let ring_r = inner_r + thickness / 2.0;
                let mut ring_paint = Paint::default();
                ring_paint.set_anti_alias(true);
                ring_paint.set_style(paint::Style::Stroke);
                ring_paint.set_stroke_width(thickness);
                ring_paint.set_color(fill);
                canvas.draw_circle(frame.center(), ring_r, &ring_paint);
            }
        }
    }

    if let Some(stroke_color) = shape.stroke_color {
        if shape.stroke_width > 0.0 {
            let effective_stroke = tint_color.unwrap_or(stroke_color);
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_style(paint::Style::Stroke);
            paint.set_stroke_width(shape.stroke_width);
            paint.set_color(Color::new(effective_stroke));
            let inset = shape.stroke_width / 2.0;
            let stroke_rect = frame.with_inset((inset, inset));
            match shape.shape {
                ResolvedShapeKind::Oval => {
                    canvas.draw_oval(stroke_rect, &paint);
                }
                ResolvedShapeKind::Rectangle { corner_radii } => {
                    let inset_radii = [
                        (corner_radii[0] - inset).max(0.0),
                        (corner_radii[1] - inset).max(0.0),
                        (corner_radii[2] - inset).max(0.0),
                        (corner_radii[3] - inset).max(0.0),
                    ];
                    draw_rrect(stroke_rect, inset_radii, &paint);
                }
                ResolvedShapeKind::Line => {
                    let cy = frame.center_y();
                    canvas.draw_line((frame.left(), cy), (frame.right(), cy), &paint);
                }
                ResolvedShapeKind::Ring { .. } => {
                    canvas.draw_oval(stroke_rect, &paint);
                }
            }
        }
    }
}

fn centered_image_rect(frame: &Rect, image_width: f32, image_height: f32) -> Rect {
    let padding = frame.width().min(frame.height()) * 0.12;
    let max_width = (frame.width() - padding * 2.0).max(1.0);
    let max_height = (frame.height() - padding * 2.0).max(1.0);
    let scale = (max_width / image_width).min(max_height / image_height);
    let width = image_width * scale;
    let height = image_height * scale;
    let x = frame.left() + (frame.width() - width) / 2.0;
    let y = frame.top() + (frame.height() - height) / 2.0;

    Rect::from_xywh(x, y, width, height)
}

fn color_with_alpha(color: Color, alpha: f32) -> Color {
    let alpha = alpha.clamp(0.0, 1.0);
    let channel = ((color.a() as f32) * alpha).round() as u8;

    color.with_a(channel)
}

fn label_rect(element: &ActivityTextElement, _surface_width: u32, _surface_height: u32) -> Rect {
    element_rect(element)
}

fn element_rect(element: &ActivityTextElement) -> Rect {
    Rect::from_xywh(
        element.x as f32,
        element.y as f32,
        element.width as f32,
        element.height as f32,
    )
}

fn activity_rect_to_skia_rect(rect: ActivityRect) -> Rect {
    Rect::from_xywh(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
    )
}

// cite: frameworks-base View.java#setElevation, getElevation
// cite: frameworks-base ViewOutlineProvider.java#BACKGROUND
// cite: frameworks-base ThreadedRenderer.java#setLightCenter
fn draw_elevation_shadow(
    canvas: &skia_safe::Canvas,
    surface_width: u32,
    surface_height: u32,
    frame: Rect,
    corner_radius: f32,
    elevation_px: f32,
) {
    if elevation_px <= 0.0 || frame.width() <= 0.0 || frame.height() <= 0.0 {
        return;
    }

    let mut builder = skia_safe::PathBuilder::new();
    if corner_radius > 0.0 {
        builder.add_rrect(
            RRect::new_rect_xy(frame, corner_radius, corner_radius),
            None,
            None,
        );
    } else {
        builder.add_rect(frame, None, None);
    }
    let path = builder.detach();

    // cite: frameworks-base dimens.xml#light_y, light_z, light_radius
    // cite: frameworks-base ThreadedRenderer.java#setLightCenter
    let z_ratio = surface_width.min(surface_height) as f32 / 450.0;
    let z_weighted_adjustment = (z_ratio + 2.0) / 3.0;
    let device_scale = canvas.local_to_device_as_3x3().scale_x();
    let light_pos = Point3::new(
        surface_width as f32 / 2.0 * device_scale,
        SHADOW_LIGHT_Y * device_scale,
        SHADOW_LIGHT_Z * z_weighted_adjustment * device_scale,
    );
    let z_plane_params = Point3::new(0.0, 0.0, elevation_px * device_scale);
    // cite: frameworks-base dimens.xml#ambient_shadow_alpha, spot_shadow_alpha
    let ambient_color = Color::from_argb((255.0 * SHADOW_AMBIENT_ALPHA).round() as u8, 0, 0, 0);
    let spot_color = Color::from_argb((255.0 * SHADOW_SPOT_ALPHA).round() as u8, 0, 0, 0);

    canvas.draw_shadow(
        &path,
        z_plane_params,
        light_pos,
        SHADOW_LIGHT_RADIUS * device_scale,
        ambient_color,
        spot_color,
        None,
    );
}

fn fill_paint(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(color);
    paint.set_style(paint::Style::Fill);
    paint
}

fn stroke_paint(color: Color, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(color);
    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_width(width);
    paint
}

// cite: frameworks-base TextView.java#onMeasure
// cite: frameworks-base Layout.java#getDesiredWidthWithLimit
// cite: frameworks-base BoringLayout.java#isBoring
pub fn measured_label_text_width(text: &str, text_size: f32) -> u32 {
    measured_ui_text_width(text, text_size, false)
}

// cite: frameworks-base TextView.java#onMeasure
// cite: frameworks-base styles_material.xml#Widget.Material.Button
pub fn measured_button_text_width(text: &str, text_size: f32) -> u32 {
    measured_ui_text_width(text, text_size, true)
}

fn measured_ui_text_width(text: &str, text_size: f32, strong: bool) -> u32 {
    let font = ui_font(text_size, strong);
    clean_render_text_lines(text)
        .iter()
        .map(|line| text_width(line, &font))
        .fold(0.0_f32, f32::max)
        .ceil() as u32
}

thread_local! {
    static UI_FONT_CACHE: RefCell<crate::fxhash::FxHashMap<(u32, bool), Font>> =
        RefCell::new(crate::fxhash::FxHashMap::default());
}

pub(crate) fn label_font_has_glyph(character: char) -> bool {
    has_glyph(character, &ui_font(16.0, false))
}

fn ui_font(size: f32, strong: bool) -> Font {
    let key = (size.to_bits(), strong);
    UI_FONT_CACHE.with(|cache| {
        if let Some(font) = cache.borrow().get(&key) {
            return font.clone();
        }
        let typeface = if strong {
            matched_bold_typeface()
        } else {
            matched_regular_typeface()
        };
        let mut font = typeface
            .map(|typeface| Font::new(typeface, size))
            .unwrap_or_else(Font::default);
        font.set_size(size);
        font.set_subpixel(true);
        font.set_embolden(strong && matched_bold_typeface().is_none());
        cache.borrow_mut().insert(key, font.clone());
        font
    })
}

fn matched_regular_typeface() -> Option<Typeface> {
    static TYPEFACE: OnceLock<Option<Typeface>> = OnceLock::new();
    #[cfg(target_os = "emscripten")]
    return TYPEFACE
        .get_or_init(|| {
            // cite: frameworks-base Typeface.java#preloadFontFile
            FontMgr::new().new_from_data(include_bytes!("../assets/fonts/Roboto-Regular.ttf"), None)
        })
        .clone();
    #[cfg(not(target_os = "emscripten"))]
    TYPEFACE
        .get_or_init(|| match_system_typeface(FontStyle::normal()))
        .clone()
}

fn matched_bold_typeface() -> Option<Typeface> {
    static TYPEFACE: OnceLock<Option<Typeface>> = OnceLock::new();
    #[cfg(target_os = "emscripten")]
    return TYPEFACE
        .get_or_init(|| {
            // cite: frameworks-base Typeface.java#DEFAULT_BOLD
            FontMgr::new().new_from_data(include_bytes!("../assets/fonts/Roboto-Bold.ttf"), None)
        })
        .clone();
    #[cfg(not(target_os = "emscripten"))]
    TYPEFACE
        .get_or_init(|| match_system_typeface(FontStyle::bold()))
        .clone()
}

#[cfg(not(target_os = "emscripten"))]
fn match_system_typeface(style: FontStyle) -> Option<Typeface> {
    let font_mgr = FontMgr::default();

    for family in [
        ".AppleSystemUIFont",
        "SF Pro Text",
        "Helvetica Neue",
        "Helvetica",
        "Arial",
        "DejaVu Sans",
        "Noto Sans",
    ] {
        if let Some(typeface) = font_mgr.match_family_style(family, style) {
            return Some(typeface);
        }
    }

    None
}

fn button_font_size(element: &ActivityTextElement) -> f32 {
    // cite: frameworks-base TextView.java#setRawTextSize
    if let Some(text_size) = element.text_size {
        if text_size > 0 {
            return text_size as f32;
        }
    }
    // cite: frameworks-base styles_material.xml#TextAppearance.Material.Widget.Button
    15.0
}

pub fn measure_label_text_height(text: &str, width: u32, font_size: f32) -> u32 {
    if text.trim().is_empty() || width == 0 {
        return 0;
    }

    let (_, metrics) = ui_font(font_size, false).metrics();
    let line_height = (metrics.descent - metrics.ascent + metrics.leading).max(font_size * 1.3);

    (label_line_count(text, width, font_size) as f32 * line_height).ceil() as u32
}

pub fn label_line_count(text: &str, width: u32, font_size: f32) -> usize {
    let font = ui_font(font_size, false);
    wrap_render_lines(&clean_render_text_lines(text), &font, width as f32).len()
}

fn clean_render_text_lines(text: &str) -> Vec<String> {
    text.split('\n').map(clean_render_text).collect::<Vec<_>>()
}

fn wrap_render_lines(lines: &[String], font: &skia_safe::Font, max_width: f32) -> Vec<String> {
    if max_width <= 0.0 {
        return lines.to_vec();
    }

    let mut wrapped = Vec::new();
    for line in lines {
        if line.is_empty() {
            wrapped.push(String::new());
            continue;
        }

        let mut current = String::new();
        for word in line.split(' ') {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if text_width(&candidate, font) <= max_width || current.is_empty() {
                current = candidate;
            } else {
                wrapped.push(std::mem::take(&mut current));
                current = word.to_owned();
            }
        }
        wrapped.push(current);
    }

    wrapped
}

fn clean_render_text(text: &str) -> String {
    text.chars()
        .filter(|character| !matches!(character, '\u{200e}' | '\u{200f}'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn list_item_text(text: &str) -> (String, Option<String>) {
    let lines = text
        .lines()
        .map(clean_render_text)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let title = lines.first().cloned().unwrap_or_default();
    let summary = lines.get(1).cloned();

    (title, summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface_pixel(surface: &mut skia_safe::Surface, x: i32, y: i32) -> [u8; 4] {
        let info = skia_safe::ImageInfo::new(
            (1, 1),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let mut pixel = [0u8; 4];
        assert!(surface.read_pixels(&info, &mut pixel, 4, (x, y)));
        pixel
    }

    fn encoded_single_pixel_png(color: Color) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((1, 1)).expect("surface");
        surface.canvas().clear(color);
        surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, 100)
            .expect("PNG should encode")
            .as_bytes()
            .to_vec()
    }

    fn runtime_bitmap_op_for_alpha_mask_glyph() -> ActivityRuntimeCanvasOp {
        // cite: androidx DrawCache.kt#clear, drawCachedImage
        // cite: androidx Vector.kt#draw
        ActivityRuntimeCanvasOp::Bitmap {
            left: 2.0,
            top: 2.0,
            right: 8.0,
            bottom: 8.0,
            source_left: 0.0,
            source_top: 0.0,
            source_right: 6.0,
            source_bottom: 6.0,
            bitmap_width: 6,
            bitmap_height: 6,
            color: 0xffff_ffff,
            blend_mode: crate::ui::ActivityRuntimeCanvasBlendMode::SrcOver,
            color_filter: Some(crate::ui::ActivityRuntimeCanvasColorFilter {
                color: 0xffff_0000,
                blend_mode: crate::ui::ActivityRuntimeCanvasBlendMode::SrcIn,
            }),
            alpha_mask: true,
            encoded_image: None,
            ops: vec![
                ActivityRuntimeCanvasOp::Rect {
                    left: 0.0,
                    top: 0.0,
                    right: 6.0,
                    bottom: 6.0,
                    paint: ActivityRuntimeCanvasPaint {
                        blend_mode: crate::ui::ActivityRuntimeCanvasBlendMode::Clear,
                        ..ActivityRuntimeCanvasPaint::fill(0xff00_0000)
                    },
                },
                ActivityRuntimeCanvasOp::Rect {
                    left: 2.0,
                    top: 2.0,
                    right: 4.0,
                    bottom: 4.0,
                    paint: ActivityRuntimeCanvasPaint::fill(0xffff_ffff),
                },
            ],
        }
    }

    const BLACK_THEN_WHITE_RGBA: [u8; 8] = [0, 0, 0, 255, 255, 255, 255, 255];

    #[test]
    fn rgba_image_scaled_to_other_size_is_linearly_filtered() {
        // cite: frameworks-native OutputLayerTest.cpp#needsFilteringReturnsTrueIfDisplaySizeDifferentFromSourceSize
        let mut surface = surfaces::raster_n32_premul((8, 1)).expect("surface");
        draw_rgba_image_op(
            surface.canvas(),
            0.0,
            0.0,
            8.0,
            1.0,
            2,
            1,
            &BLACK_THEN_WHITE_RGBA,
        );

        let beside_edge = surface_pixel(&mut surface, 3, 0);
        assert!(
            beside_edge[0] > 20 && beside_edge[0] < 235,
            "pixel beside the colour edge was {beside_edge:?}"
        );
    }

    #[test]
    fn rgba_image_at_device_size_of_buffer_stays_unfiltered_under_canvas_scale() {
        // cite: frameworks-native OutputLayerTest.cpp#needsFilteringReturnsFalseIfDisplaySizeSameAsSourceSize
        let mut surface = surfaces::raster_n32_premul((4, 1)).expect("surface");
        let canvas = surface.canvas();
        canvas.scale((2.0, 1.0));
        draw_rgba_image_op(canvas, 0.125, 0.0, 1.125, 1.0, 2, 1, &BLACK_THEN_WHITE_RGBA);

        assert_eq!(surface_pixel(&mut surface, 1, 0), [255, 255, 255, 255]);
    }

    #[test]
    fn bitmap_replay_clear_blend_does_not_erase_destination_pixels() {
        let mut surface = surfaces::raster_n32_premul((10, 10)).expect("surface");
        surface.canvas().clear(Color::from_argb(255, 0, 255, 0));

        let op = runtime_bitmap_op_for_alpha_mask_glyph();
        draw_runtime_canvas_ops(surface.canvas(), std::slice::from_ref(&op));

        // cite: frameworks-base Canvas.java#Canvas
        assert_eq!(surface_pixel(&mut surface, 0, 0), [0, 255, 0, 255]);
        assert_eq!(surface_pixel(&mut surface, 2, 2), [0, 255, 0, 255]);
    }

    #[test]
    fn bitmap_replay_alpha_mask_applies_src_in_color_filter_tint() {
        let mut surface = surfaces::raster_n32_premul((10, 10)).expect("surface");
        surface.canvas().clear(Color::from_argb(255, 0, 255, 0));

        let op = runtime_bitmap_op_for_alpha_mask_glyph();
        draw_runtime_canvas_ops(surface.canvas(), std::slice::from_ref(&op));

        // cite: frameworks-base Bitmap.java#ALPHA_8
        // cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
        assert_eq!(surface_pixel(&mut surface, 5, 5), [255, 0, 0, 255]);
    }

    #[test]
    fn bitmap_replay_draws_bitmapfactory_encoded_resource_pixels() {
        let mut surface = surfaces::raster_n32_premul((8, 8)).expect("surface");
        surface.canvas().clear(Color::TRANSPARENT);
        let encoded = encoded_single_pixel_png(Color::from_argb(255, 255, 0, 0));
        let op = ActivityRuntimeCanvasOp::Bitmap {
            left: 2.0,
            top: 2.0,
            right: 6.0,
            bottom: 6.0,
            source_left: 0.0,
            source_top: 0.0,
            source_right: 1.0,
            source_bottom: 1.0,
            bitmap_width: 1,
            bitmap_height: 1,
            color: 0xffff_ffff,
            blend_mode: crate::ui::ActivityRuntimeCanvasBlendMode::SrcOver,
            color_filter: None,
            alpha_mask: false,
            encoded_image: Some(encoded),
            ops: Vec::new(),
        };

        draw_runtime_canvas_ops(surface.canvas(), &[op]);

        // cite: frameworks-base BitmapFactory.java#decodeResource, decodeResourceStream
        // cite: frameworks-base BaseCanvas.java#drawBitmap
        assert_eq!(surface_pixel(&mut surface, 4, 4), [255, 0, 0, 255]);
    }

    #[test]
    fn clean_render_text_lines_preserves_explicit_breaks() {
        let lines = clean_render_text_lines("one\n  two   words \nthree");

        assert_eq!(lines, vec!["one", "two words", "three"]);
    }

    #[test]
    fn wrap_render_lines_wraps_long_lines_and_keeps_breaks() {
        let font = ui_font(16.0, false);
        let paint = fill_paint(android_argb_color(0xff00_0000));
        let source = vec![
            "the quick brown fox jumps over the lazy dog".to_owned(),
            String::new(),
            "short".to_owned(),
        ];

        let wrapped = wrap_render_lines(&source, &font, 80.0);

        assert!(wrapped.len() > 3);
        assert!(wrapped.iter().any(|line| line.is_empty()));
        assert_eq!(wrapped.last().map(String::as_str), Some("short"));
        for line in &wrapped {
            if line.contains(' ') {
                assert!(font.measure_str(line, Some(&paint)).0 <= 80.0);
            }
        }
    }

    #[test]
    fn identifies_background_only_elements() {
        let mut element = ActivityTextElement {
            text: String::new(),
            kind: ActivityTextKind::Label,
            view_id: None,
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: Some(0xff12_3456),
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 0,
            y: 0,
            width: 100,
            height: 40,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert!(is_background_only_element(&element));

        element.text = "Title".to_owned();
        assert!(!is_background_only_element(&element));
    }

    #[test]
    fn surface_background_uses_largest_projected_background_color() {
        let elements = vec![
            ActivityTextElement {
                text: String::new(),
                kind: ActivityTextKind::Label,
                view_id: None,
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: Some(0xff22_2222),
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 0,
                y: 0,
                width: 40,
                height: 40,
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
                view_id: None,
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: Some(0xff15_1b2c),
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 0,
                y: 0,
                width: 200,
                height: 200,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
        ];

        assert_eq!(
            surface_background_color(&elements),
            Some(Color::from_argb(0xff, 0x15, 0x1b, 0x2c))
        );
    }

    #[test]
    fn surface_background_does_not_use_control_background_color() {
        let elements = vec![ActivityTextElement {
            text: "OK".to_owned(),
            kind: ActivityTextKind::Button,
            view_id: Some(1),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: Some(0xff12_3456),
            alignment: ActivityTextAlignment::Center,
            editable: false,
            enabled: true,
            cursor: None,
            x: 20,
            y: 20,
            width: 80,
            height: 44,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        }];

        assert_eq!(surface_background_color(&elements), None);
    }

    #[test]
    fn list_item_colors_use_projected_element_colors() {
        let element = ActivityTextElement {
            text: "Theme\nSystem".to_owned(),
            kind: ActivityTextKind::ListItem,
            view_id: None,
            preference_key: Some("object:1".to_owned()),
            accessory: Some(ActivityTextAccessory::ListValue),
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: Some(0xffef_efef),
            background_color: Some(0xff15_1b2c),
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 0,
            y: 0,
            width: 200,
            height: 58,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert_eq!(
            list_item_fill_color(&element),
            Color::from_argb(0xff, 0x15, 0x1b, 0x2c)
        );
        assert_eq!(
            list_item_primary_text_color(&element),
            Color::from_argb(0xff, 0xef, 0xef, 0xef)
        );
        assert_eq!(
            list_item_secondary_text_color(&element),
            Color::from_argb(0xb2, 0xef, 0xef, 0xef)
        );
        assert_eq!(
            list_item_divider_color(&element),
            Color::from_argb(0x48, 0xff, 0xff, 0xff)
        );
    }

    #[test]
    fn list_item_colors_fall_back_to_projected_surface_theme() {
        let element = ActivityTextElement {
            text: "Donate".to_owned(),
            kind: ActivityTextKind::ListItem,
            view_id: Some(2131296277),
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
            x: 24,
            y: 132,
            width: 372,
            height: 48,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };
        let theme_colors = SurfaceThemeColors {
            background: Some(0xff15_1b2c),
            foreground: Some(0xffef_efef),
        };

        assert_eq!(
            themed_list_item_fill_color(&element, theme_colors),
            Color::from_argb(0xff, 0x15, 0x1b, 0x2c)
        );
        assert_eq!(
            themed_list_item_primary_text_color(&element, theme_colors),
            Color::from_argb(0xff, 0xef, 0xef, 0xef)
        );
        assert_eq!(
            themed_list_item_secondary_text_color(&element, theme_colors),
            Color::from_argb(0xb2, 0xef, 0xef, 0xef)
        );
        assert_eq!(
            themed_list_item_divider_color(&element, theme_colors),
            Color::from_argb(0x48, 0xff, 0xff, 0xff)
        );
    }

    #[test]
    fn image_only_button_does_not_draw_fallback_control_fill() {
        let element = ActivityTextElement {
            text: String::new(),
            kind: ActivityTextKind::Button,
            view_id: Some(2131296591),
            preference_key: None,
            accessory: None,
            image: Some(test_activity_image(None)),
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Center,
            editable: false,
            enabled: true,
            cursor: None,
            x: 368,
            y: 708,
            width: 44,
            height: 44,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert!(!should_draw_button_fallback_fill(&element, ""));
    }

    #[test]
    fn untinted_images_use_fallback_tint_without_overriding_explicit_tint() {
        let untinted = test_activity_image(None);
        let tinted = test_activity_image(Some(0xff12_3456));

        assert_eq!(
            activity_image_tint_color(&untinted, Some(0xffef_efef)),
            Some(0xffef_efef)
        );
        assert_eq!(
            activity_image_tint_color(&tinted, Some(0xffef_efef)),
            Some(0xff12_3456)
        );
    }

    #[test]
    fn popup_and_dialog_colors_use_projected_surface_theme() {
        let elements = vec![
            ActivityTextElement {
                text: String::new(),
                kind: ActivityTextKind::Label,
                view_id: None,
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: Some(0xff15_1b2c),
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 0,
                y: 0,
                width: 220,
                height: 220,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
            ActivityTextElement {
                text: "Settings".to_owned(),
                kind: ActivityTextKind::Label,
                view_id: Some(2),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: Some(0xffef_efef),
                background_color: None,
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 24,
                y: 160,
                width: 120,
                height: 42,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            },
        ];
        let colors = surface_theme_colors(&elements);

        assert_eq!(
            popup_fill_color(colors),
            Color::from_argb(0xff, 0x15, 0x1b, 0x2c)
        );
        assert_eq!(
            dialog_fill_color(colors),
            Color::from_argb(0xff, 0x15, 0x1b, 0x2c)
        );
        assert_eq!(
            popup_text_color(colors),
            Color::from_argb(0xff, 0xef, 0xef, 0xef)
        );
        assert_eq!(
            dialog_text_color(colors),
            Color::from_argb(0xff, 0xef, 0xef, 0xef)
        );
        assert_eq!(
            popup_divider_color(colors),
            Color::from_argb(0x48, 0xff, 0xff, 0xff)
        );
    }

    #[test]
    fn renders_png_without_softbuffer_pixels_for_activity_surface() {
        let image = render_activity_surface(
            180,
            120,
            "bootstrap",
            &[ActivityTextElement {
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
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 8,
                y: 40,
                width: 80,
                height: 44,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            &[],
            &[],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia surface should render");

        assert_eq!(image.width, 180);
        assert_eq!(image.height, 120);
        assert!(image.pixels.is_empty());
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "renderer output should be a PNG"
        );
    }

    #[test]
    fn renders_display_pixels_without_png_encoding() {
        let image = render_activity_surface_pixels_scaled(
            32,
            24,
            "x",
            &[],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            2.0,
        )
        .expect("display pixels should render");

        assert_eq!(image.width, 64);
        assert_eq!(image.height, 48);
        assert_eq!(image.pixels.len(), 64 * 48);
        assert!(image.png.is_empty());
    }

    #[test]
    fn renders_display_pixels_with_png_encoding_when_requested() {
        let image = render_activity_surface_pixels_and_png_scaled(
            32,
            24,
            "x",
            &[],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            2.0,
        )
        .expect("display pixels and PNG should render");

        assert_eq!(image.width, 64);
        assert_eq!(image.height, 48);
        assert_eq!(image.pixels.len(), 64 * 48);
        assert!(image.png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn softbuffer_00rrggbb_channel_order_converts_opaque_skia_bgra() {
        let pixels = opaque_softbuffer_pixels(&[0x33, 0x22, 0x11, 0xff], Color::BLACK);

        assert_eq!(pixels, vec![0x0011_2233]);
    }

    // cite: frameworks-base ColorUtils.java#compositeColors, compositeComponent
    #[test]
    fn color_utils_src_over_flattens_premultiplied_skia_bgra_onto_host_background() {
        let pixels = opaque_softbuffer_pixels(&[0x00, 0x00, 0x80, 0x80], BACKGROUND);

        assert_eq!(pixels, vec![0x00f9_7a7b]);
    }

    #[test]
    fn renders_activity_surface_at_device_pixel_scale() {
        let image = render_activity_surface_scaled(
            180,
            120,
            "x",
            &[],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            2.0,
        )
        .expect("hi-dpi surface should render");

        assert_eq!(image.width, 360);
        assert_eq!(image.height, 240);
    }

    #[test]
    fn screenshot_flash_shrinks_then_holds_scale() {
        assert_eq!(screenshot_flash_scale(0), 1.0);
        assert_eq!(
            screenshot_flash_scale(SCREENSHOT_FLASH_SHRINK_MS / 2),
            1.0 - (1.0 - SCREENSHOT_FLASH_MIN_SCALE) / 2.0
        );
        assert_eq!(
            screenshot_flash_scale(SCREENSHOT_FLASH_SHRINK_MS),
            SCREENSHOT_FLASH_MIN_SCALE
        );
        assert_eq!(
            screenshot_flash_scale(SCREENSHOT_FLASH_DURATION_MS),
            SCREENSHOT_FLASH_MIN_SCALE
        );
    }

    #[test]
    fn screenshot_flash_holds_then_rises_off_screen() {
        let rise_start = SCREENSHOT_FLASH_SHRINK_MS + SCREENSHOT_FLASH_HOLD_MS;
        let rise_distance = 760.0 + SCREENSHOT_FLASH_RISE_ABOVE;

        assert_eq!(screenshot_flash_rise(0, 760), 0.0);
        assert_eq!(screenshot_flash_rise(rise_start, 760), 0.0);
        let mid_rise = rise_start + SCREENSHOT_FLASH_RISE_MS / 2;
        assert!((screenshot_flash_rise(mid_rise, 760) - rise_distance / 2.0).abs() < 0.001);
        assert_eq!(
            screenshot_flash_rise(SCREENSHOT_FLASH_DURATION_MS, 760),
            rise_distance
        );
    }

    #[test]
    fn renders_screenshot_flash_over_live_softbuffer_pixels() {
        let snapshot = render_activity_surface(64, 64, "", &[], &[], &[], &[], None, None, None)
            .expect("snapshot should render");
        let background = render_activity_surface_pixels_scaled(
            64,
            64,
            "live",
            &[],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            2.0,
        )
        .expect("snapshot pixels should render");

        let flash = render_screenshot_flash_pixels_scaled(
            64,
            64,
            &background.pixels,
            &snapshot.png,
            SCREENSHOT_FLASH_DURATION_MS,
            2.0,
        )
        .expect("softbuffer flash should render");

        assert_eq!(flash.width, 128);
        assert_eq!(flash.height, 128);
        assert_eq!(flash.pixels.len(), 128 * 128);
        assert_eq!(flash.pixels, background.pixels);
        assert!(flash.png.is_empty());
    }

    #[test]
    fn screenshot_flash_rejects_a_mismatched_live_background() {
        let snapshot = render_activity_surface(64, 64, "", &[], &[], &[], &[], None, None, None)
            .expect("snapshot should render");

        let error = render_screenshot_flash_pixels_scaled(64, 64, &[], &snapshot.png, 0, 1.0)
            .expect_err("mismatched live pixels should fail");

        assert!(error
            .to_string()
            .contains("screenshot flash background pixel count mismatch"));
    }

    // cite: frameworks-base ViewGroup.java#dispatchDraw, drawChild
    #[test]
    fn a_later_view_covers_the_views_before_it() {
        let label = |text: &str, background_color| ActivityTextElement {
            text: text.to_owned(),
            kind: ActivityTextKind::Label,
            view_id: None,
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: Some(0xff00_0000),
            background_color,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 0,
            y: 0,
            width: 180,
            height: 120,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };
        let key = label("7", None);
        let panel = label("", Some(0xffee_f0ff));
        let render = |elements: &[ActivityTextElement]| {
            render_activity_surface(
                180,
                120,
                "bootstrap",
                elements,
                &[],
                &[],
                &[],
                None,
                None,
                None,
            )
            .unwrap()
            .png
        };

        let panel_alone = render(std::slice::from_ref(&panel));
        assert!(render(&[key.clone(), panel.clone()]) == panel_alone);
        assert!(render(&[panel, key]) != panel_alone);
    }

    #[test]
    fn renders_runtime_view_root_surface() {
        let image = render_activity_surface(
            180,
            120,
            "bootstrap",
            &[ActivityTextElement {
                text: "Runtime View root\nLandroidx/compose/ui/platform/ComposeView;".to_owned(),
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
                width: 180,
                height: 120,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            &[],
            &[],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia runtime root surface should render");

        assert_eq!(image.width, 180);
        assert_eq!(image.height, 120);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "runtime root renderer output should be a PNG"
        );
    }

    #[test]
    fn renders_runtime_view_root_canvas_frame() {
        let image = render_activity_surface(
            180,
            120,
            "bootstrap",
            &[ActivityTextElement {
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
                width: 180,
                height: 120,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            &[ActivityRuntimeCanvasFrame {
                x: 0,
                y: 0,
                width: 180,
                height: 120,
                ops: vec![
                    ActivityRuntimeCanvasOp::Rect {
                        left: 0.0,
                        top: 0.0,
                        right: 180.0,
                        bottom: 120.0,
                        paint: ActivityRuntimeCanvasPaint::fill(0xffff_ffff),
                    },
                    ActivityRuntimeCanvasOp::Save,
                    ActivityRuntimeCanvasOp::Translate { dx: 8.0, dy: 4.0 },
                    ActivityRuntimeCanvasOp::RoundRect {
                        left: 24.0,
                        top: 24.0,
                        right: 156.0,
                        bottom: 96.0,
                        rx: 12.0,
                        ry: 12.0,
                        paint: ActivityRuntimeCanvasPaint::fill(0xff22_66dd),
                    },
                    ActivityRuntimeCanvasOp::Text {
                        text: "Compose".to_owned(),
                        x: 42.0,
                        y: 66.0,
                        paint: ActivityRuntimeCanvasPaint::fill(0xffff_ffff),
                        text_size: 18.0,
                        align: ActivityRuntimeCanvasTextAlign::Left,
                        underline: false,
                        strike_through: false,
                    },
                    ActivityRuntimeCanvasOp::Restore,
                ],
            }],
            &[],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia runtime canvas surface should render");

        assert_eq!(image.width, 180);
        assert_eq!(image.height, 120);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "runtime canvas renderer output should be a PNG"
        );
    }

    // cite: frameworks-base Paint.java#setStrokeWidth, setShadowLayer
    // cite: frameworks-base Canvas.java#drawArc, saveLayerAlpha, drawPaint
    #[test]
    fn runtime_canvas_paints_outlines_sectors_layers_and_shadows() {
        let red = ActivityRuntimeCanvasPaint::fill(0xffff_0000);
        let outline = ActivityRuntimeCanvasPaint {
            style: crate::ui::ActivityRuntimeCanvasPaintStyle::Stroke,
            stroke_width: 6.0,
            ..red
        };
        let pixels = |ops: &[ActivityRuntimeCanvasOp], at: &[(i32, i32)]| {
            let mut surface = surfaces::raster_n32_premul((40, 40)).expect("surface");
            surface.canvas().clear(Color::WHITE);
            draw_runtime_canvas_ops(surface.canvas(), ops);
            at.iter()
                .map(|(x, y)| surface_pixel(&mut surface, *x, *y))
                .collect::<Vec<_>>()
        };
        let red_pixel = pixels(
            &[ActivityRuntimeCanvasOp::FillClip { paint: red }],
            &[(20, 20)],
        )[0];
        let white = [255; 4];

        let square = |paint| ActivityRuntimeCanvasOp::Rect {
            left: 10.0,
            top: 10.0,
            right: 30.0,
            bottom: 30.0,
            paint,
        };
        assert_eq!(
            pixels(&[square(outline)], &[(8, 20), (12, 20), (20, 20), (5, 20)]),
            [red_pixel, red_pixel, white, white]
        );

        let lower_left_quarter = ActivityRuntimeCanvasOp::Arc {
            left: 0.0,
            top: 0.0,
            right: 40.0,
            bottom: 40.0,
            start_angle: 90.0,
            sweep_angle: 90.0,
            use_center: true,
            paint: red,
        };
        assert_eq!(
            pixels(
                &[lower_left_quarter],
                &[(10, 30), (30, 30), (10, 10), (30, 10)]
            ),
            [red_pixel, white, white, white]
        );

        let half_layer = [
            ActivityRuntimeCanvasOp::SaveLayer {
                bounds: None,
                paint: ActivityRuntimeCanvasPaint::fill(0x8000_0000),
            },
            square(red),
            square(red),
            ActivityRuntimeCanvasOp::Restore,
        ];
        let blended = pixels(&half_layer, &[(20, 20)])[0];
        assert_eq!(blended, [255, 126, 126, 255]);

        let shadowed = ActivityRuntimeCanvasPaint {
            shadow: Some(crate::ui::ActivityRuntimeCanvasShadow {
                radius: 1.0,
                dx: 0.0,
                dy: 8.0,
                color: 0xff00_0000,
            }),
            ..red
        };
        let [inside, below, above] = pixels(&[square(shadowed)], &[(20, 20), (20, 34), (20, 4)])
            .try_into()
            .expect("three pixels");
        assert_eq!((inside, above), (red_pixel, white));
        assert!(below[..3].iter().all(|channel| *channel < 40), "{below:?}");
    }

    #[test]
    fn composites_every_runtime_view_root_frame_not_just_the_last() {
        fn rect_frame(left: f32, right: f32, color: u32) -> ActivityRuntimeCanvasFrame {
            ActivityRuntimeCanvasFrame {
                x: 0,
                y: 0,
                width: 40,
                height: 20,
                ops: vec![ActivityRuntimeCanvasOp::Rect {
                    left,
                    top: 0.0,
                    right,
                    bottom: 20.0,
                    paint: ActivityRuntimeCanvasPaint::fill(color),
                }],
            }
        }
        fn root_element() -> ActivityTextElement {
            ActivityTextElement {
                text: "root".to_owned(),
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
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 0,
                y: 0,
                width: 40,
                height: 20,
                parent_clip: None,
                clip: None,
            }
        }

        let content = rect_frame(0.0, 20.0, 0xffff_0000);
        let popup = rect_frame(20.0, 40.0, 0xff00_00ff);
        let render = |frames: &[ActivityRuntimeCanvasFrame]| {
            render_activity_surface(
                40,
                20,
                "x",
                &[root_element()],
                frames,
                &[],
                &[],
                None,
                None,
                None,
            )
            .expect("render should succeed")
            .png
        };

        let both = render(&[content.clone(), popup.clone()]);
        assert_ne!(both, render(std::slice::from_ref(&content)));
        assert_ne!(both, render(std::slice::from_ref(&popup)));
    }

    #[test]
    fn renders_action_bar_band() {
        let action_bar = crate::ui::ActivityActionBar {
            title: "Currency".to_owned(),
            items: vec![crate::ui::ActivityActionItem {
                item_id: 1,
                title: "More".to_owned(),
                enabled: true,
                image: None,
                overflow: true,
                check_mark: None,
            }],
            background_color: Some(0xff30_3030),
            navigation_icon: None,
            navigation_is_up: false,
            is_decor: true,
        };
        let render = |bar: Option<&crate::ui::ActivityActionBar>| {
            render_activity_surface(200, 200, "x", &[], &[], &[], &[], bar, None, None)
                .expect("render should succeed")
                .png
        };

        assert_ne!(render(Some(&action_bar)), render(None));
    }

    fn test_activity_image(tint_color: Option<u32>) -> ActivityImage {
        ActivityImage {
            source: "res/icon.xml".to_owned(),
            content: ActivityImageContent::Shape(ResolvedShapeDrawable::rectangle(0xff00_0000)),
            tint_color,
            padding_after: 0,
            center_inside: false,
        }
    }

    #[test]
    fn renders_runtime_canvas_frame_without_text_elements() {
        let image = render_activity_surface(
            180,
            120,
            "bootstrap",
            &[],
            &[ActivityRuntimeCanvasFrame {
                x: 0,
                y: 0,
                width: 180,
                height: 120,
                ops: vec![ActivityRuntimeCanvasOp::Rect {
                    left: 0.0,
                    top: 0.0,
                    right: 180.0,
                    bottom: 120.0,
                    paint: ActivityRuntimeCanvasPaint::fill(0xff22_66dd),
                }],
            }],
            &[],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia runtime canvas surface should render");

        assert_eq!(image.width, 180);
        assert_eq!(image.height, 120);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "runtime canvas renderer output should be a PNG"
        );
    }

    #[test]
    fn renders_runtime_canvas_bitmap_ops() {
        let image = render_activity_surface(
            180,
            120,
            "bootstrap",
            &[],
            &[ActivityRuntimeCanvasFrame {
                x: 0,
                y: 0,
                width: 180,
                height: 120,
                ops: vec![ActivityRuntimeCanvasOp::Bitmap {
                    left: 20.0,
                    top: 24.0,
                    right: 160.0,
                    bottom: 96.0,
                    source_left: 0.0,
                    source_top: 0.0,
                    source_right: 100.0,
                    source_bottom: 50.0,
                    bitmap_width: 100,
                    bitmap_height: 50,
                    color: 0xff00_0000,
                    blend_mode: crate::ui::ActivityRuntimeCanvasBlendMode::SrcOver,
                    color_filter: None,
                    alpha_mask: false,
                    encoded_image: None,
                    ops: vec![ActivityRuntimeCanvasOp::Rect {
                        left: 0.0,
                        top: 0.0,
                        right: 100.0,
                        bottom: 50.0,
                        paint: ActivityRuntimeCanvasPaint::fill(0xff22_66dd),
                    }],
                }],
            }],
            &[],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia runtime bitmap surface should render");

        assert_eq!(image.width, 180);
        assert_eq!(image.height, 120);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "runtime bitmap renderer output should be a PNG"
        );
    }

    #[test]
    fn renders_popup_overlay_on_activity_surface() {
        let image = render_activity_surface(
            220,
            180,
            "bootstrap",
            &[ActivityTextElement {
                text: String::new(),
                kind: ActivityTextKind::Button,
                view_id: Some(2131296591),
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
                x: 168,
                y: 8,
                width: 44,
                height: 44,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            &[],
            &[ActivityOverlay {
                anchor_view_id: Some(2131296591),
                items: vec![crate::ui::ActivityOverlayItem {
                    item_id: 2131296592,
                    text: "Settings".to_owned(),
                    enabled: true,
                    check_mark: None,
                }],
            }],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia surface should render popup overlay");

        assert_eq!(image.width, 220);
        assert_eq!(image.height, 180);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "renderer output should be a PNG"
        );
    }

    #[test]
    fn renders_dialog_overlay_on_activity_surface() {
        let image = render_activity_surface(
            240,
            240,
            "bootstrap",
            &[ActivityTextElement {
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
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 8,
                y: 40,
                width: 80,
                height: 44,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            &[],
            &[],
            &[ActivityDialogOverlay {
                title: Some("Support Us".to_owned()),
                content_layouts: vec![2131492910],
                text_elements: vec![ActivityTextElement {
                    text: "Open source calculator".to_owned(),
                    kind: ActivityTextKind::Label,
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
                    y: 40,
                    width: 160,
                    height: 32,
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                }],
                items: Vec::new(),
                item_scroll_offset: 0,
                buttons: vec![crate::ui::ActivityDialogButton {
                    text: "Close".to_owned(),
                    enabled: true,
                }],
            }],
            None,
            None,
            None,
        )
        .expect("Skia surface should render dialog overlay");

        assert_eq!(image.width, 240);
        assert_eq!(image.height, 240);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "renderer output should be a PNG"
        );
    }

    #[test]
    fn renders_list_item_switch_accessory() {
        let image = render_activity_surface(
            260,
            120,
            "bootstrap",
            &[ActivityTextElement {
                text: "Vibrate\nUse haptic feedback".to_owned(),
                kind: ActivityTextKind::ListItem,
                view_id: None,
                preference_key: Some("object:1".to_owned()),
                accessory: Some(ActivityTextAccessory::Switch { checked: true }),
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
                x: 12,
                y: 32,
                width: 236,
                height: 58,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            &[],
            &[],
            &[],
            None,
            None,
            None,
        )
        .expect("Skia surface should render switch accessory");

        assert_eq!(image.width, 260);
        assert_eq!(image.height, 120);
        assert!(
            image.png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "renderer output should be a PNG"
        );
    }

    #[test]
    fn label_text_x_honors_alignment() {
        let frame = Rect::from_xywh(10.0, 20.0, 100.0, 30.0);

        assert_eq!(
            aligned_label_text_x(&frame, ActivityTextAlignment::Start, 40.0),
            10.0
        );
        assert_eq!(
            aligned_label_text_x(&frame, ActivityTextAlignment::Center, 40.0),
            40.0
        );
        assert_eq!(
            aligned_label_text_x(&frame, ActivityTextAlignment::End, 40.0),
            70.0
        );
    }

    // cite: frameworks-base ColorUtils.java#compositeColors, compositeComponent
    #[test]
    fn opaque_softbuffer_pixels_matches_alpha_compositing() {
        let backdrop = Color::from_argb(255, 244, 246, 248);
        let bytes = [
            10u8, 20, 30, 255, 0, 128, 64, 128, 255, 255, 255, 255, 0, 0, 0, 0,
        ];
        let actual = opaque_softbuffer_pixels(&bytes, backdrop);
        let expected: Vec<u32> = bytes
            .chunks_exact(4)
            .map(|p| {
                let b = composite_premultiplied_channel(p[0], p[3], backdrop.b());
                let g = composite_premultiplied_channel(p[1], p[3], backdrop.g());
                let r = composite_premultiplied_channel(p[2], p[3], backdrop.r());
                u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
            })
            .collect();
        assert_eq!(actual, expected);

        let image = render_activity_surface_pixels_scaled(
            32,
            24,
            "hello",
            &[],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            1.0,
        )
        .expect("render pixels");
        let mut direct = vec![0u32; (image.width * image.height) as usize];
        let size = render_activity_surface_pixels_into_scaled(
            32,
            24,
            "hello",
            &[],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            1.0,
            &mut direct,
        )
        .expect("render direct");
        assert_eq!(size, (image.width, image.height));
        assert_eq!(direct, image.pixels);
    }

    // cite: frameworks-base LayerDrawable.java#draw
    // cite: frameworks-base GradientDrawable.java#draw, OVAL
    #[test]
    fn renders_layered_oval_shape_and_foreground_vector() {
        let layered = ActivityImage {
            source: "res/drawable/save_button.xml".to_owned(),
            content: ActivityImageContent::Layered(vec![
                ResolvedDrawableLayer {
                    content: ActivityImageContent::Shape(ResolvedShapeDrawable {
                        solid_color: 0xff1a_73e8,
                        shape: ResolvedShapeKind::Oval,
                        stroke_color: None,
                        stroke_width: 0.0,
                        intrinsic_width: None,
                        intrinsic_height: None,
                    }),
                    inset_left: 0.0,
                    inset_top: 0.0,
                    inset_right: 0.0,
                    inset_bottom: 0.0,
                    width: None,
                    height: None,
                    gravity: 0,
                },
                ResolvedDrawableLayer {
                    content: ActivityImageContent::Vector(ResolvedVectorDrawable {
                        viewport_width: 24.0,
                        viewport_height: 24.0,
                        intrinsic_width: Some(16.0),
                        intrinsic_height: Some(16.0),
                        tint_color: None,
                        paths: vec![ResolvedVectorPath {
                            data: "M10,10 L14,10 L14,14 L10,14 Z".to_owned(),
                            fill_color: 0xffff_ffff,
                            fill_alpha: 1.0,
                            groups: Vec::new(),
                        }],
                    }),
                    inset_left: 0.0,
                    inset_top: 0.0,
                    inset_right: 0.0,
                    inset_bottom: 0.0,
                    width: None,
                    height: None,
                    gravity: 0,
                },
            ]),
            tint_color: None,
            padding_after: 0,
            center_inside: true,
        };
        let button = ActivityTextElement {
            text: String::new(),
            kind: ActivityTextKind::Button,
            view_id: Some(1),
            preference_key: None,
            accessory: None,
            image: Some(layered),
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Center,
            editable: false,
            enabled: true,
            cursor: None,
            x: 10,
            y: 10,
            width: 48,
            height: 48,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };
        let rendered = render_activity_surface_pixels_scaled(
            68,
            68,
            "layered",
            &[button],
            &[],
            &[],
            &[],
            None,
            None,
            None,
            1.0,
        )
        .expect("layered button should render");
        let pixel_at = |x: u32, y: u32| rendered.pixels[(y * rendered.width + x) as usize];
        assert_eq!(pixel_at(34, 34), 0x00ff_ffff);
        assert_eq!(pixel_at(20, 34), 0x001a_73e8);
    }
}
