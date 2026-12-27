use crate::trace;

use super::geometry::*;
use super::surface::*;
use super::window::*;

pub fn trace_activity_surface_bounds(
    label: &str,
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
) {
    if !trace::enabled("bounds") {
        return;
    }

    for line in activity_surface_bound_lines(label, width, height, surface) {
        trace::event("bounds", line);
    }
}

pub fn trace_activity_surface_runtime_canvas_ops(label: &str, surface: &ActivitySurfaceState) {
    if !trace::enabled("render.ops") {
        return;
    }

    for (frame_index, frame) in surface.runtime_canvas_frames.iter().enumerate() {
        let prefix = format!(
            "{label} frame #{frame_index} {}x{} ops={}",
            frame.width,
            frame.height,
            frame.ops.len()
        );
        trace::event("render.ops", prefix);
        trace_activity_runtime_canvas_ops(label, frame_index, &frame.ops, 0);
    }
}

fn trace_activity_runtime_canvas_ops(
    label: &str,
    frame_index: usize,
    ops: &[ActivityRuntimeCanvasOp],
    depth: usize,
) {
    for (op_index, op) in ops.iter().enumerate() {
        trace::event(
            "render.ops",
            format!(
                "{label} frame #{frame_index} op #{op_index}: {}{}",
                "  ".repeat(depth),
                activity_runtime_canvas_op_line(op),
            ),
        );

        match op {
            ActivityRuntimeCanvasOp::Bitmap { ops, .. }
            | ActivityRuntimeCanvasOp::RenderNode { ops, .. } => {
                trace_activity_runtime_canvas_ops(label, frame_index, ops, depth + 1);
            }
            ActivityRuntimeCanvasOp::Save
            | ActivityRuntimeCanvasOp::SaveLayer { .. }
            | ActivityRuntimeCanvasOp::Restore
            | ActivityRuntimeCanvasOp::Translate { .. }
            | ActivityRuntimeCanvasOp::Scale { .. }
            | ActivityRuntimeCanvasOp::Rotate { .. }
            | ActivityRuntimeCanvasOp::ConcatMatrix { .. }
            | ActivityRuntimeCanvasOp::ClipRect { .. }
            | ActivityRuntimeCanvasOp::ClipPath { .. }
            | ActivityRuntimeCanvasOp::Line { .. }
            | ActivityRuntimeCanvasOp::Rect { .. }
            | ActivityRuntimeCanvasOp::Circle { .. }
            | ActivityRuntimeCanvasOp::Arc { .. }
            | ActivityRuntimeCanvasOp::Points { .. }
            | ActivityRuntimeCanvasOp::FillClip { .. }
            | ActivityRuntimeCanvasOp::RoundRect { .. }
            | ActivityRuntimeCanvasOp::Path { .. }
            | ActivityRuntimeCanvasOp::Text { .. }
            | ActivityRuntimeCanvasOp::RgbaImage { .. }
            | ActivityRuntimeCanvasOp::Video { .. }
            | ActivityRuntimeCanvasOp::DirectGpuTexture { .. } => {}
        }
    }
}

fn activity_runtime_canvas_op_line(op: &ActivityRuntimeCanvasOp) -> String {
    match op {
        ActivityRuntimeCanvasOp::Save => "save".to_owned(),
        ActivityRuntimeCanvasOp::SaveLayer { bounds, paint } => {
            format!("save_layer bounds={bounds:?} {paint:x?}")
        }
        ActivityRuntimeCanvasOp::Restore => "restore".to_owned(),
        ActivityRuntimeCanvasOp::Translate { dx, dy } => {
            format!("translate dx={dx:.2} dy={dy:.2}")
        }
        ActivityRuntimeCanvasOp::Scale { sx, sy } => format!("scale sx={sx:.2} sy={sy:.2}"),
        ActivityRuntimeCanvasOp::Rotate { degrees } => format!("rotate degrees={degrees:.2}"),
        ActivityRuntimeCanvasOp::ConcatMatrix { values } => format!("concat matrix={values:?}"),
        ActivityRuntimeCanvasOp::ClipRect {
            left,
            top,
            right,
            bottom,
            op,
        } => format!(
            "clip_rect left={left:.2} top={top:.2} right={right:.2} bottom={bottom:.2} op={op:?}"
        ),
        ActivityRuntimeCanvasOp::ClipPath { ops, op } => {
            format!("clip_path op={op:?} path_ops={}", ops.len())
        }
        ActivityRuntimeCanvasOp::Line {
            x1,
            y1,
            x2,
            y2,
            paint,
        } => format!(
            "line {x1:.2},{y1:.2}->{x2:.2},{y2:.2} {paint:x?}"
        ),
        ActivityRuntimeCanvasOp::Rect {
            left,
            top,
            right,
            bottom,
            paint,
        } => format!(
            "rect left={left:.2} top={top:.2} right={right:.2} bottom={bottom:.2} {paint:x?}"
        ),
        ActivityRuntimeCanvasOp::Circle {
            cx,
            cy,
            radius,
            paint,
        } => format!(
            "circle cx={cx:.2} cy={cy:.2} r={radius:.2} {paint:x?}"
        ),
        ActivityRuntimeCanvasOp::Arc {
            left,
            top,
            right,
            bottom,
            start_angle,
            sweep_angle,
            use_center,
            paint,
        } => format!(
            "arc left={left:.2} top={top:.2} right={right:.2} bottom={bottom:.2} start={start_angle:.2} sweep={sweep_angle:.2} use_center={use_center} {paint:x?}"
        ),
        ActivityRuntimeCanvasOp::Points { points, paint } => {
            format!("points {points:?} {paint:x?}")
        }
        ActivityRuntimeCanvasOp::FillClip { paint } => format!("fill_clip {paint:x?}"),
        ActivityRuntimeCanvasOp::RoundRect {
            left,
            top,
            right,
            bottom,
            rx,
            ry,
            paint,
        } => format!(
            "round_rect left={left:.2} top={top:.2} right={right:.2} bottom={bottom:.2} rx={rx:.2} ry={ry:.2} {paint:x?}"
        ),
        ActivityRuntimeCanvasOp::Path {
            ops,
            paint,
        } => format!(
            "path {paint:x?} path_ops={}",
            ops.len()
        ),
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
            format!("text {text:?} x={x:.2} y={y:.2} size={text_size:.2} align={align:?} underline={underline} strike={strike_through} {paint:x?}")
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
        } => format!(
            "bitmap dst={left:.2},{top:.2},{right:.2},{bottom:.2} src={source_left:.2},{source_top:.2},{source_right:.2},{source_bottom:.2} size={}x{} color=0x{color:08x} blend={blend_mode:?} color_filter={} alpha_mask={alpha_mask} encoded_bytes={} nested_ops={}",
            bitmap_width,
            bitmap_height,
            color_filter
                .map(|filter| format!("0x{:08x}/{:?}", filter.color, filter.blend_mode))
                .unwrap_or_else(|| "none".to_owned()),
            encoded_image.as_ref().map(Vec::len).unwrap_or(0),
            ops.len()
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
        } => format!(
            "render_node bounds={left:.2},{top:.2},{right:.2},{bottom:.2} alpha={alpha:.2} scale={scale_x:.2},{scale_y:.2} clip_to_bounds={clip_to_bounds} nested_ops={}",
            ops.len()
        ),
        ActivityRuntimeCanvasOp::RgbaImage {
            left,
            top,
            right,
            bottom,
            width,
            height,
            ..
        } => format!(
            "rgba_image dst={left:.2},{top:.2},{right:.2},{bottom:.2} size={width}x{height}"
        ),
        ActivityRuntimeCanvasOp::Video {
            left,
            top,
            right,
            bottom,
            ..
        } => format!("video dst={left:.2},{top:.2},{right:.2},{bottom:.2}"),
        ActivityRuntimeCanvasOp::DirectGpuTexture {
            left,
            top,
            right,
            bottom,
            width,
            height,
            generation,
        } => format!(
            "direct_gpu_texture dst={left:.2},{top:.2},{right:.2},{bottom:.2} size={width}x{height} gen={generation}"
        ),
    }
}

pub(crate) fn activity_surface_bound_lines(
    label: &str,
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!(
        "{label} surface frame={}x{}+0+0 elements={} canvasFrames={} overlays={} dialogs={}",
        width,
        height,
        surface.text_elements.len(),
        surface.runtime_canvas_frames.len(),
        surface.overlays.len(),
        surface.dialogs.len()
    ));

    for (index, element) in surface.text_elements.iter().enumerate() {
        lines.push(format!(
            "{label} element #{index} kind={:?}{}{} text={} frame={}{}{}{}{}{}",
            element.kind,
            display_optional_i32(" id", element.view_id),
            display_optional_string(" preference", element.preference_key.as_deref()),
            display_quoted_text(&element.text),
            display_text_element_screen_frame(element),
            display_optional_rect(" clip", element.clip),
            display_optional_u32_hex(" textColor", element.text_color),
            display_optional_u32_hex(" backgroundColor", element.background_color),
            display_activity_image(element.image.as_ref()),
            display_text_cursor(element.cursor.as_ref())
        ));
    }

    for (overlay_index, overlay) in surface.overlays.iter().enumerate() {
        let frame = activity_overlay_frame(width, height, &surface.text_elements, overlay);
        lines.push(format!(
            "{label} overlay #{overlay_index}{} frame={} items={}",
            display_optional_i32(" anchor", overlay.anchor_view_id),
            display_activity_rect_screen_frame(frame),
            overlay.items.len()
        ));

        for item_frame in
            activity_overlay_item_frames(width, height, &surface.text_elements, overlay)
        {
            lines.push(format!(
                "{label} overlay #{overlay_index} item id={} enabled={} text={} frame={}",
                item_frame.item.item_id,
                item_frame.item.enabled,
                display_quoted_text(&item_frame.item.text),
                display_activity_rect_screen_frame(item_frame.frame)
            ));
        }
    }

    for (dialog_index, dialog) in surface.dialogs.iter().enumerate() {
        let frame = activity_dialog_frame(width, height, dialog);
        let content = activity_dialog_content_rect(width, height, dialog);
        lines.push(format!(
            "{label} dialog #{dialog_index} title={} frame={} content={} elements={} items={} buttons={}",
            dialog
                .title
                .as_deref()
                .map(display_quoted_text)
                .unwrap_or_else(|| "none".to_owned()),
            display_activity_rect_screen_frame(frame),
            display_activity_rect_screen_frame(content),
            dialog.text_elements.len(),
            dialog.items.len(),
            dialog.buttons.len()
        ));

        for (element_index, element) in dialog.text_elements.iter().enumerate() {
            let absolute = offset_dialog_element(element, content.x, content.y);
            lines.push(format!(
                "{label} dialog #{dialog_index} element #{element_index} kind={:?}{} text={} frame={} local={}{}{}{}",
                element.kind,
                display_optional_i32(" id", element.view_id),
                display_quoted_text(&element.text),
                display_text_element_screen_frame(&absolute),
                display_text_element_local_frame(element),
                display_optional_u32_hex(" textColor", element.text_color),
                display_optional_u32_hex(" backgroundColor", element.background_color),
                display_activity_image(element.image.as_ref())
            ));
        }

        for item_frame in activity_dialog_item_frames(width, height, dialog_index, dialog) {
            lines.push(format!(
                "{label} dialog #{dialog_index} item #{} enabled={} selected={} text={} frame={}",
                item_frame.item_index,
                item_frame.item.enabled,
                item_frame.item.selected,
                display_quoted_text(&item_frame.item.text),
                display_activity_rect_screen_frame(item_frame.frame)
            ));
        }

        for button_frame in activity_dialog_button_frames(width, height, dialog_index, dialog) {
            lines.push(format!(
                "{label} dialog #{dialog_index} button #{} enabled={} text={} frame={}",
                button_frame.button_index,
                button_frame.button.enabled,
                display_quoted_text(&button_frame.button.text),
                display_activity_rect_screen_frame(button_frame.frame)
            ));
        }
    }

    for (layer_index, layer) in surface.window_layers.iter().enumerate() {
        if layer.kind == ActivityWindowLayerKind::Activity {
            continue;
        }
        let toast_info = match &layer.content {
            ActivityWindowLayerContent::Toast { text } => {
                format!(" text={}", display_quoted_text(text))
            }
            ActivityWindowLayerContent::RuntimeCanvasFrame { frame_index } => {
                format!(" canvasFrame={frame_index}")
            }
            ActivityWindowLayerContent::None => String::new(),
        };
        let dim_info = layer
            .dim_amount
            .map(|d| format!(" dim={d:.2}"))
            .unwrap_or_default();
        lines.push(format!(
            "{label} window #{layer_index} id={} kind={:?} frame={} alpha={:.2} focusable={} touchable={} modal={}{}{}",
            layer.window_id,
            layer.kind,
            display_activity_rect_screen_frame(layer.frame),
            layer.alpha,
            layer.focusable,
            layer.touchable,
            layer.modal,
            dim_info,
            toast_info
        ));
    }

    lines
}

pub fn activity_surface_ui_dump(
    width: u32,
    height: u32,
    package: &str,
    surface: &ActivitySurfaceState,
) -> String {
    let root = build_activity_surface_dump_tree(width, height, surface);
    let mut output = String::from(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n<hierarchy rotation=\"0\">\n",
    );
    write_ui_dump_node(&mut output, &root, 0, 0, package, 1);
    output.push_str("</hierarchy>\n");
    output
}

pub(crate) fn build_activity_surface_dump_tree(
    width: u32,
    height: u32,
    surface: &ActivitySurfaceState,
) -> UiDumpNode {
    let names = &surface.resource_id_names;
    let mut root = UiDumpNode::new("android.widget.FrameLayout", 0, 0, width, height);

    if let Some((dialog_index, dialog)) = surface.dialogs.iter().enumerate().last() {
        root.children
            .push(dialog_dump_node(width, height, dialog_index, dialog, names));
        return root;
    }

    if let Some(overlay) = surface.overlays.last() {
        root.children.push(overlay_dump_node(
            width,
            height,
            &surface.text_elements,
            overlay,
            names,
        ));
        return root;
    }

    if let Some(action_bar) = &surface.action_bar {
        root.children
            .push(action_bar_dump_node(width, action_bar, names));
    }

    for element in &surface.text_elements {
        root.children.push(text_element_dump_node(element, names));
    }

    for frame in &surface.runtime_canvas_frames {
        collect_runtime_canvas_text_dump_nodes(frame, width, height, &mut root.children);
    }

    for layer in &surface.window_layers {
        if let ActivityWindowLayerContent::Toast { text } = &layer.content {
            if !text.is_empty() {
                let pill = toast_pill_frame(width, height, layer.frame, text);
                let mut node = UiDumpNode::new(
                    "android.widget.TextView",
                    pill.x,
                    pill.y,
                    pill.x.saturating_add(pill.width),
                    pill.y.saturating_add(pill.height),
                );
                node.text = text.clone();
                root.children.push(node);
            }
        }
    }

    root
}

#[derive(Clone, Copy)]
struct CanvasDumpTransform {
    m: [f32; 9],
    clip: Option<[f32; 4]>,
}

impl CanvasDumpTransform {
    fn translate_origin(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            m: [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0],
            clip: Some([0.0, 0.0, width, height]),
        }
    }

    fn concat(&self, rhs: [f32; 9]) -> Self {
        let a = self.m;
        let b = rhs;
        let mut out = [0.0f32; 9];
        for r in 0..3 {
            for c in 0..3 {
                out[r * 3 + c] =
                    a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
            }
        }
        Self {
            m: out,
            clip: self.clip,
        }
    }

    fn translate(&self, dx: f32, dy: f32) -> Self {
        self.concat([1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0])
    }

    fn scale(&self, sx: f32, sy: f32) -> Self {
        self.concat([sx, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 1.0])
    }

    fn rotate(&self, degrees: f32) -> Self {
        let rad = degrees.to_radians();
        let (s, c) = rad.sin_cos();
        self.concat([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0])
    }

    fn map_point(&self, x: f32, y: f32) -> (f32, f32) {
        let m = self.m;
        let w = m[6] * x + m[7] * y + m[8];
        let inv_w = if w.abs() > 1e-6 { 1.0 / w } else { 1.0 };
        (
            (m[0] * x + m[1] * y + m[2]) * inv_w,
            (m[3] * x + m[4] * y + m[5]) * inv_w,
        )
    }

    fn map_rect(&self, left: f32, top: f32, right: f32, bottom: f32) -> [f32; 4] {
        let corners = [
            self.map_point(left, top),
            self.map_point(right, top),
            self.map_point(left, bottom),
            self.map_point(right, bottom),
        ];
        let min_x = corners.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let min_y = corners.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_x = corners
            .iter()
            .map(|p| p.0)
            .fold(f32::NEG_INFINITY, f32::max);
        let max_y = corners
            .iter()
            .map(|p| p.1)
            .fold(f32::NEG_INFINITY, f32::max);
        [min_x, min_y, max_x, max_y]
    }

    fn intersect_clip(&mut self, left: f32, top: f32, right: f32, bottom: f32) {
        let mapped = self.map_rect(left, top, right, bottom);
        self.clip = Some(match self.clip {
            Some(existing) => [
                existing[0].max(mapped[0]),
                existing[1].max(mapped[1]),
                existing[2].min(mapped[2]),
                existing[3].min(mapped[3]),
            ],
            None => mapped,
        });
    }
}

fn collect_runtime_canvas_text_dump_nodes(
    frame: &ActivityRuntimeCanvasFrame,
    surface_width: u32,
    surface_height: u32,
    out: &mut Vec<UiDumpNode>,
) {
    let mut stack = vec![CanvasDumpTransform::translate_origin(
        frame.x as f32,
        frame.y as f32,
        surface_width as f32,
        surface_height as f32,
    )];
    walk_runtime_canvas_ops_for_text(&frame.ops, &mut stack, surface_width, surface_height, out);
}

fn walk_runtime_canvas_ops_for_text(
    ops: &[ActivityRuntimeCanvasOp],
    stack: &mut Vec<CanvasDumpTransform>,
    surface_width: u32,
    surface_height: u32,
    out: &mut Vec<UiDumpNode>,
) {
    for op in ops {
        match op {
            ActivityRuntimeCanvasOp::Save => {
                if let Some(&top) = stack.last() {
                    stack.push(top);
                }
            }
            ActivityRuntimeCanvasOp::Restore => {
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            ActivityRuntimeCanvasOp::Translate { dx, dy } => {
                if let Some(top) = stack.last_mut() {
                    *top = top.translate(*dx, *dy);
                }
            }
            ActivityRuntimeCanvasOp::Scale { sx, sy } => {
                if let Some(top) = stack.last_mut() {
                    *top = top.scale(*sx, *sy);
                }
            }
            ActivityRuntimeCanvasOp::Rotate { degrees } => {
                if let Some(top) = stack.last_mut() {
                    *top = top.rotate(*degrees);
                }
            }
            ActivityRuntimeCanvasOp::ConcatMatrix { values } => {
                if let Some(top) = stack.last_mut() {
                    *top = top.concat(*values);
                }
            }
            ActivityRuntimeCanvasOp::ClipRect {
                left,
                top,
                right,
                bottom,
                op: ActivityRuntimeCanvasClipOp::Intersect,
            } => {
                if let Some(state) = stack.last_mut() {
                    state.intersect_clip(*left, *top, *right, *bottom);
                }
            }
            ActivityRuntimeCanvasOp::RenderNode {
                left,
                top,
                right,
                bottom,
                scale_x,
                scale_y,
                clip_to_bounds,
                ops,
                ..
            } => {
                let save_depth = stack.len();
                if let Some(&current) = stack.last() {
                    let mut next = current.translate(*left, *top);
                    let w = (right - left).max(0.0);
                    let h = (bottom - top).max(0.0);
                    if *clip_to_bounds && w > 0.0 && h > 0.0 {
                        next.intersect_clip(0.0, 0.0, w, h);
                    }
                    if *scale_x != 1.0 || *scale_y != 1.0 {
                        next = next.scale(*scale_x, *scale_y);
                    }
                    stack.push(next);
                    walk_runtime_canvas_ops_for_text(
                        ops,
                        stack,
                        surface_width,
                        surface_height,
                        out,
                    );
                    stack.truncate(save_depth);
                }
            }
            ActivityRuntimeCanvasOp::Bitmap {
                left,
                top,
                right,
                bottom,
                bitmap_width,
                bitmap_height,
                ops,
                ..
            } if !ops.is_empty() => {
                let save_depth = stack.len();
                if let Some(&current) = stack.last() {
                    let mut next = current.translate(*left, *top);
                    let bw = (*bitmap_width).max(1) as f32;
                    let bh = (*bitmap_height).max(1) as f32;
                    let sx = (right - left) / bw;
                    let sy = (bottom - top) / bh;
                    if (sx - 1.0).abs() > 1e-4 || (sy - 1.0).abs() > 1e-4 {
                        next = next.scale(sx, sy);
                    }
                    stack.push(next);
                    walk_runtime_canvas_ops_for_text(
                        ops,
                        stack,
                        surface_width,
                        surface_height,
                        out,
                    );
                    stack.truncate(save_depth);
                }
            }
            ActivityRuntimeCanvasOp::Text {
                text,
                x,
                y,
                text_size,
                ..
            } if !text.is_empty() => {
                let Some(state) = stack.last() else {
                    continue;
                };
                let size = (*text_size).max(1.0);
                let est_w = (text.chars().count().max(1) as f32) * size * 0.55;
                let rect = state.map_rect(*x, *y - size * 0.85, *x + est_w, *y + size * 0.25);
                if let Some(clip) = state.clip {
                    if rect[2] <= clip[0]
                        || rect[0] >= clip[2]
                        || rect[3] <= clip[1]
                        || rect[1] >= clip[3]
                    {
                        continue;
                    }
                }
                let left = rect[0].clamp(0.0, surface_width as f32) as u32;
                let top = rect[1].clamp(0.0, surface_height as f32) as u32;
                let right = rect[2].clamp(left as f32, surface_width as f32) as u32;
                let bottom = rect[3].clamp(top as f32, surface_height as f32) as u32;
                if right <= left || bottom <= top {
                    continue;
                }
                let mut node = UiDumpNode::new("android.widget.TextView", left, top, right, bottom);
                node.text = text.clone();
                out.push(node);
            }
            _ => {}
        }
    }
}

pub struct UiDumpNode {
    pub(crate) text: String,
    pub(crate) resource_id: String,
    pub(crate) class_name: &'static str,
    pub(crate) content_desc: String,
    pub(crate) checkable: bool,
    pub(crate) checked: bool,
    pub(crate) clickable: bool,
    pub(crate) enabled: bool,
    pub(crate) focusable: bool,
    pub(crate) focused: bool,
    pub(crate) scrollable: bool,
    pub(crate) long_clickable: bool,
    pub(crate) password: bool,
    pub(crate) selected: bool,
    pub(crate) left: u32,
    pub(crate) top: u32,
    pub(crate) right: u32,
    pub(crate) bottom: u32,
    pub(crate) children: Vec<UiDumpNode>,
}

impl UiDumpNode {
    fn new(class_name: &'static str, left: u32, top: u32, right: u32, bottom: u32) -> Self {
        Self {
            text: String::new(),
            resource_id: String::new(),
            class_name,
            content_desc: String::new(),
            checkable: false,
            checked: false,
            clickable: false,
            enabled: true,
            focusable: false,
            focused: false,
            scrollable: false,
            long_clickable: false,
            password: false,
            selected: false,
            left,
            top,
            right,
            bottom,
            children: Vec::new(),
        }
    }
}

fn write_ui_dump_node(
    output: &mut String,
    node: &UiDumpNode,
    index: usize,
    drawing_order: usize,
    package: &str,
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    output.push_str(&format!(
        "{indent}<node index=\"{index}\" text=\"{}\" resource-id=\"{}\" class=\"{}\" package=\"{}\" content-desc=\"{}\" checkable=\"{}\" checked=\"{}\" clickable=\"{}\" enabled=\"{}\" focusable=\"{}\" focused=\"{}\" scrollable=\"{}\" long-clickable=\"{}\" password=\"{}\" selected=\"{}\" bounds=\"[{},{}][{},{}]\" drawing-order=\"{drawing_order}\" hint=\"\"",
        xml_escape(&node.text),
        xml_escape(&node.resource_id),
        node.class_name,
        xml_escape(package),
        xml_escape(&node.content_desc),
        node.checkable,
        node.checked,
        node.clickable,
        node.enabled,
        node.focusable,
        node.focused,
        node.scrollable,
        node.long_clickable,
        node.password,
        node.selected,
        node.left,
        node.top,
        node.right,
        node.bottom,
    ));

    if node.children.is_empty() {
        output.push_str("/>\n");
        return;
    }

    output.push_str(">\n");
    for (child_index, child) in node.children.iter().enumerate() {
        write_ui_dump_node(
            output,
            child,
            child_index,
            child_index + 1,
            package,
            depth + 1,
        );
    }
    output.push_str(&format!("{indent}</node>\n"));
}

fn xml_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn dump_resource_id_name(
    names: &std::collections::BTreeMap<i32, String>,
    view_id: Option<i32>,
) -> String {
    let Some(view_id) = view_id else {
        return String::new();
    };
    if view_id == ANDROID_R_ID_HOME {
        return "android:id/home".to_owned();
    }
    names
        .get(&view_id)
        .cloned()
        .unwrap_or_else(|| format!("0x{:08x}", view_id as u32))
}

fn text_element_dump_node(
    element: &ActivityTextElement,
    names: &std::collections::BTreeMap<i32, String>,
) -> UiDumpNode {
    let top = text_element_screen_top(element);
    let class_name = if element.editable {
        "android.widget.EditText"
    } else {
        match element.kind {
            ActivityTextKind::Button => {
                if element.text.is_empty() && element.image.is_some() {
                    "android.widget.ImageButton"
                } else {
                    "android.widget.Button"
                }
            }
            ActivityTextKind::ListItem => "android.widget.TextView",
            ActivityTextKind::RuntimeViewRoot => "android.view.View",
            ActivityTextKind::Surface => "android.view.SurfaceView",
            ActivityTextKind::Label => {
                if element.text.is_empty() && element.image.is_some() {
                    "android.widget.ImageView"
                } else if element.text.is_empty() {
                    "android.view.View"
                } else {
                    "android.widget.TextView"
                }
            }
        }
    };

    let mut node = UiDumpNode::new(
        class_name,
        element.x.max(0).unsigned_abs(),
        top,
        element
            .x
            .saturating_add_unsigned(element.width)
            .max(0)
            .unsigned_abs(),
        element
            .y
            .saturating_add_unsigned(element.height)
            .max(0)
            .unsigned_abs(),
    );
    // cite: frameworks-base View.java#getBoundsOnScreen
    if let Some(clip) = element.parent_clip {
        node.left = node.left.max(clip.x);
        node.top = node.top.max(clip.y);
        node.right = node.right.min(clip.x.saturating_add(clip.width));
        node.bottom = node.bottom.min(clip.y.saturating_add(clip.height));
    }
    node.text = element.text.clone();
    node.resource_id = dump_resource_id_name(names, element.view_id);
    node.enabled = element.enabled;
    node.clickable = element.enabled
        && (element.editable
            || element.preference_key.is_some()
            || text_element_view_click_target(element).is_some());
    node.focusable = node.clickable;
    node.focused = element.cursor.is_some();
    node.scrollable = element.clip.is_some();
    if let Some(
        ActivityTextAccessory::Switch { checked }
        | ActivityTextAccessory::Radio { checked, .. }
        | ActivityTextAccessory::CheckBox { checked, .. },
    ) = element.accessory
    {
        node.checkable = true;
        node.checked = checked;
    }
    node
}

fn action_bar_dump_node(
    width: u32,
    action_bar: &ActivityActionBar,
    names: &std::collections::BTreeMap<i32, String>,
) -> UiDumpNode {
    let layout = activity_action_bar_layout(width, action_bar);
    let mut bar = UiDumpNode::new("android.view.ViewGroup", 0, 0, width, ACTION_BAR_HEIGHT);

    if let Some(rect) = layout.home_rect {
        let mut home = UiDumpNode::new(
            "android.widget.ImageButton",
            rect.x,
            rect.y,
            rect.x.saturating_add(rect.width),
            rect.y.saturating_add(rect.height),
        );
        home.resource_id = dump_resource_id_name(names, Some(ANDROID_R_ID_HOME));
        home.clickable = true;
        home.focusable = true;
        bar.children.push(home);
    }

    if let Some(rect) = layout.overflow_rect {
        let mut overflow = UiDumpNode::new(
            "android.widget.ImageButton",
            rect.x,
            rect.y,
            rect.x.saturating_add(rect.width),
            rect.y.saturating_add(rect.height),
        );
        overflow.resource_id = dump_resource_id_name(names, Some(ACTION_BAR_OVERFLOW_TOGGLE_ID));
        overflow.clickable = true;
        overflow.focusable = true;
        bar.children.push(overflow);
    }

    for slot in &layout.action_items {
        let item = &action_bar.items[slot.item_index];
        let mut action = UiDumpNode::new(
            "android.widget.ImageButton",
            slot.rect.x,
            slot.rect.y,
            slot.rect.x.saturating_add(slot.rect.width),
            slot.rect.y.saturating_add(slot.rect.height),
        );
        action.resource_id = dump_resource_id_name(names, Some(item.item_id));
        action.content_desc = item.title.clone();
        action.clickable = true;
        action.focusable = true;
        action.enabled = item.enabled;
        bar.children.push(action);
    }

    let mut title = UiDumpNode::new(
        "android.widget.TextView",
        layout.title_left,
        0,
        layout.title_right,
        ACTION_BAR_HEIGHT,
    );
    title.text = action_bar.title.clone();
    bar.children.insert(0, title);
    bar
}

fn overlay_dump_node(
    width: u32,
    height: u32,
    text_elements: &[ActivityTextElement],
    overlay: &ActivityOverlay,
    names: &std::collections::BTreeMap<i32, String>,
) -> UiDumpNode {
    let frames = activity_overlay_item_frames(width, height, text_elements, overlay);
    let mut list = UiDumpNode::new("android.widget.ListView", 0, 0, 0, 0);

    for item_frame in &frames {
        let top = item_frame.frame.y;
        let mut item = UiDumpNode::new(
            "android.widget.TextView",
            item_frame.frame.x,
            top,
            item_frame.frame.x.saturating_add(item_frame.frame.width),
            top.saturating_add(item_frame.frame.height),
        );
        item.text = item_frame.item.text.clone();
        item.resource_id = dump_resource_id_name(names, Some(item_frame.item.item_id));
        item.enabled = item_frame.item.enabled;
        item.clickable = item_frame.item.enabled;
        item.focusable = item_frame.item.enabled;
        if let Some(mark) = item_frame.item.check_mark {
            item.checkable = true;
            item.checked = mark.checked;
        }
        list.children.push(item);
    }

    if let (Some(first), Some(last)) = (list.children.first(), list.children.last()) {
        list.left = first.left;
        list.top = first.top;
        list.right = first.right.max(last.right);
        list.bottom = last.bottom;
    }
    list
}

fn dialog_dump_node(
    width: u32,
    height: u32,
    dialog_index: usize,
    dialog: &ActivityDialogOverlay,
    names: &std::collections::BTreeMap<i32, String>,
) -> UiDumpNode {
    let frame = activity_dialog_frame(width, height, dialog);
    let content = activity_dialog_content_rect(width, height, dialog);
    let top = frame.y;
    let mut node = UiDumpNode::new(
        "android.widget.FrameLayout",
        frame.x,
        top,
        frame.x.saturating_add(frame.width),
        top.saturating_add(frame.height),
    );

    for element in &dialog.text_elements {
        let offset = offset_dialog_element(element, content.x, content.y);
        node.children.push(text_element_dump_node(&offset, names));
    }

    for item_frame in activity_dialog_item_frames(width, height, dialog_index, dialog) {
        let item_top = item_frame.frame.y;
        let mut item = UiDumpNode::new(
            "android.widget.TextView",
            item_frame.frame.x,
            item_top,
            item_frame.frame.x.saturating_add(item_frame.frame.width),
            item_top.saturating_add(item_frame.frame.height),
        );
        item.text = item_frame.item.text.clone();
        item.enabled = item_frame.item.enabled;
        item.clickable = item_frame.item.enabled;
        item.focusable = item_frame.item.enabled;
        item.selected = item_frame.item.selected;
        node.children.push(item);
    }

    for button_frame in activity_dialog_button_frames(width, height, dialog_index, dialog) {
        let button_top = button_frame.frame.y;
        let mut button = UiDumpNode::new(
            "android.widget.Button",
            button_frame.frame.x,
            button_top,
            button_frame
                .frame
                .x
                .saturating_add(button_frame.frame.width),
            button_top.saturating_add(button_frame.frame.height),
        );
        button.text = button_frame.button.text.clone();
        button.enabled = button_frame.button.enabled;
        button.clickable = button_frame.button.enabled;
        button.focusable = button_frame.button.enabled;
        node.children.push(button);
    }

    node
}

fn display_text_element_screen_frame(element: &ActivityTextElement) -> String {
    let top = text_element_screen_top(element);
    format!("{}x{}+{}+{}", element.width, element.height, element.x, top)
}

fn display_text_element_local_frame(element: &ActivityTextElement) -> String {
    format!(
        "{}x{}+{}+{}",
        element.width, element.height, element.x, element.y
    )
}

fn display_activity_rect_screen_frame(rect: ActivityRect) -> String {
    format!("{}x{}+{}+{}", rect.width, rect.height, rect.x, rect.y)
}

fn display_optional_rect(prefix: &str, rect: Option<ActivityRect>) -> String {
    rect.map(|rect| format!("{prefix}={}", display_activity_rect_screen_frame(rect)))
        .unwrap_or_default()
}

fn text_element_screen_top(element: &ActivityTextElement) -> u32 {
    u32::try_from(element.y.max(0)).unwrap_or(0)
}

fn display_optional_i32(prefix: &str, value: Option<i32>) -> String {
    value
        .map(|value| format!("{prefix}={value}"))
        .unwrap_or_default()
}

fn display_optional_string(prefix: &str, value: Option<&str>) -> String {
    value
        .map(|value| format!("{prefix}={value:?}"))
        .unwrap_or_default()
}

fn display_optional_u32_hex(prefix: &str, value: Option<u32>) -> String {
    value
        .map(|value| format!("{prefix}=0x{value:08x}"))
        .unwrap_or_default()
}

fn display_activity_image(image: Option<&ActivityImage>) -> String {
    let Some(image) = image else {
        return String::new();
    };

    let content = match &image.content {
        ActivityImageContent::Raster(bytes) => format!("bytes={}", bytes.len()),
        ActivityImageContent::Vector(vector) => format!(
            "vector={}x{} paths={}",
            vector.viewport_width,
            vector.viewport_height,
            vector.paths.len()
        ),
        ActivityImageContent::Shape(shape) => format!("shape=0x{:08x}", shape.solid_color),
        ActivityImageContent::Layered(layers) => format!("layered={}", layers.len()),
        ActivityImageContent::MissingFrameworkDrawable => "missing-framework".to_owned(),
    };
    let tint = display_optional_u32_hex(" tint", image.tint_color);
    format!(
        " image={:?} {}{} paddingAfter={}",
        image.source, content, tint, image.padding_after
    )
}

fn display_text_cursor(cursor: Option<&ActivityTextCursor>) -> String {
    cursor
        .map(|cursor| {
            format!(
                " cursor={}..{} visible={}",
                cursor.selection_start, cursor.selection_end, cursor.visible
            )
        })
        .unwrap_or_default()
}

fn display_quoted_text(text: &str) -> String {
    let mut value = text.replace('\n', "\\n");
    if value.chars().count() > 80 {
        value = value.chars().take(77).collect::<String>();
        value.push_str("...");
    }

    format!("{value:?}")
}
