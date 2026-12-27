use super::window::ActivityWindowLayer;

#[derive(Debug, Clone, PartialEq)]
pub struct ActivitySurfaceState {
    pub message: String,
    pub text_elements: Vec<ActivityTextElement>,
    pub runtime_canvas_frames: Vec<ActivityRuntimeCanvasFrame>,
    pub overlays: Vec<ActivityOverlay>,
    pub dialogs: Vec<ActivityDialogOverlay>,
    pub window_layers: Vec<ActivityWindowLayer>,
    pub action_bar: Option<ActivityActionBar>,
    pub floating_panel: Option<ActivityRect>,
    pub window_background: Option<u32>,
    pub resource_id_names: std::sync::Arc<std::collections::BTreeMap<i32, String>>,
}

#[cfg(windows)]
pub(crate) struct PlacedVideo {
    pub(crate) video: std::sync::Arc<crate::media::ShownVideo>,
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

#[cfg(windows)]
impl ActivitySurfaceState {
    // cite: frameworks-base SurfaceView.java#clearSurfaceViewPort
    pub(crate) fn cut_out_videos(&self) -> Option<(Self, Vec<PlacedVideo>)> {
        let is_video =
            |op: &ActivityRuntimeCanvasOp| matches!(op, ActivityRuntimeCanvasOp::Video { .. });
        if !self
            .runtime_canvas_frames
            .iter()
            .any(|frame| frame.ops.iter().any(is_video))
        {
            return None;
        }
        let mut cut_out = self.clone();
        let mut videos = Vec::new();
        for frame in &mut cut_out.runtime_canvas_frames {
            for op in &mut frame.ops {
                let ActivityRuntimeCanvasOp::Video {
                    left,
                    top,
                    right,
                    bottom,
                    video,
                } = op
                else {
                    continue;
                };
                videos.push(PlacedVideo {
                    video: video.clone(),
                    left: frame.x as f32 + *left,
                    top: frame.y as f32 + *top,
                    width: *right - *left,
                    height: *bottom - *top,
                });
                *op = ActivityRuntimeCanvasOp::Rect {
                    left: *left,
                    top: *top,
                    right: *right,
                    bottom: *bottom,
                    paint: ActivityRuntimeCanvasPaint {
                        blend_mode: ActivityRuntimeCanvasBlendMode::Clear,
                        ..ActivityRuntimeCanvasPaint::fill(0)
                    },
                };
            }
        }
        Some((cut_out, videos))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityActionBar {
    pub title: String,
    pub items: Vec<ActivityActionItem>,
    pub background_color: Option<u32>,
    pub navigation_icon: Option<ActivityImage>,
    pub navigation_is_up: bool,
    pub is_decor: bool,
}

pub const ANDROID_R_ID_HOME: i32 = 0x0102_002c;

pub const ACTION_BAR_OVERFLOW_TOGGLE_ID: i32 = 0x6fff_fffe;
pub const OPTIONS_PANEL_ID: i32 = 0x6fff_fffd;

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityActionItem {
    pub item_id: i32,
    pub title: String,
    pub enabled: bool,
    pub image: Option<ActivityImage>,
    pub overflow: bool,
    pub check_mark: Option<ActivityMenuCheckMark>,
}

pub const ACTION_BAR_HEIGHT: u32 = 56;

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityRuntimeCanvasFrame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub ops: Vec<ActivityRuntimeCanvasOp>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActivityRuntimeCanvasPathOp {
    MoveTo {
        x: f32,
        y: f32,
    },
    LineTo {
        x: f32,
        y: f32,
    },
    RMoveTo {
        dx: f32,
        dy: f32,
    },
    RLineTo {
        dx: f32,
        dy: f32,
    },
    QuadTo {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    CubicTo {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x3: f32,
        y3: f32,
    },
    RCubicTo {
        dx1: f32,
        dy1: f32,
        dx2: f32,
        dy2: f32,
        dx3: f32,
        dy3: f32,
    },
    BooleanOp {
        left: Vec<ActivityRuntimeCanvasPathOp>,
        right: Vec<ActivityRuntimeCanvasPathOp>,
        op: ActivityRuntimeCanvasPathBooleanOp,
    },
    Rect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        clockwise: bool,
    },
    RoundRect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        radii: Vec<f32>,
        clockwise: bool,
    },
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasPathBooleanOp {
    Difference,
    Intersect,
    Union,
    Xor,
    ReverseDifference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasClipOp {
    Intersect,
    Difference,
}

// cite: frameworks-base BlendMode.java#CLEAR, SRC, DST, SRC_OVER, DST_OVER, SRC_IN, DST_IN, SRC_OUT, DST_OUT, SRC_ATOP, DST_ATOP, XOR, PLUS, MODULATE, SCREEN, OVERLAY, DARKEN, LIGHTEN, COLOR_DODGE, COLOR_BURN, HARD_LIGHT, SOFT_LIGHT, DIFFERENCE, EXCLUSION, MULTIPLY, HUE, SATURATION, COLOR, LUMINOSITY
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasBlendMode {
    Clear,
    Src,
    Dst,
    SrcOver,
    DstOver,
    SrcIn,
    DstIn,
    SrcOut,
    DstOut,
    SrcAtop,
    DstAtop,
    Xor,
    Plus,
    Modulate,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Multiply,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

// cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityRuntimeCanvasColorFilter {
    pub color: u32,
    pub blend_mode: ActivityRuntimeCanvasBlendMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasPaintStyle {
    Fill,
    Stroke,
    FillAndStroke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasStrokeCap {
    Butt,
    Round,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasStrokeJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityRuntimeCanvasTextAlign {
    Left,
    Center,
    Right,
}

// cite: frameworks-base Paint.java#setShadowLayer
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActivityRuntimeCanvasShadow {
    pub radius: f32,
    pub dx: f32,
    pub dy: f32,
    pub color: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActivityRuntimeCanvasPaint {
    pub color: u32,
    pub blend_mode: ActivityRuntimeCanvasBlendMode,
    pub style: ActivityRuntimeCanvasPaintStyle,
    pub stroke_width: f32,
    pub stroke_cap: ActivityRuntimeCanvasStrokeCap,
    pub stroke_join: ActivityRuntimeCanvasStrokeJoin,
    pub stroke_miter: f32,
    pub color_filter: Option<ActivityRuntimeCanvasColorFilter>,
    pub shadow: Option<ActivityRuntimeCanvasShadow>,
}

impl ActivityRuntimeCanvasPaint {
    pub fn fill(color: u32) -> Self {
        Self {
            color,
            blend_mode: ActivityRuntimeCanvasBlendMode::SrcOver,
            style: ActivityRuntimeCanvasPaintStyle::Fill,
            stroke_width: 0.0,
            stroke_cap: ActivityRuntimeCanvasStrokeCap::Butt,
            stroke_join: ActivityRuntimeCanvasStrokeJoin::Miter,
            stroke_miter: 4.0,
            color_filter: None,
            shadow: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActivityRuntimeCanvasOp {
    Save,
    SaveLayer {
        bounds: Option<[f32; 4]>,
        paint: ActivityRuntimeCanvasPaint,
    },
    Restore,
    Translate {
        dx: f32,
        dy: f32,
    },
    Scale {
        sx: f32,
        sy: f32,
    },
    Rotate {
        degrees: f32,
    },
    ConcatMatrix {
        values: [f32; 9],
    },
    ClipRect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        op: ActivityRuntimeCanvasClipOp,
    },
    ClipPath {
        ops: Vec<ActivityRuntimeCanvasPathOp>,
        op: ActivityRuntimeCanvasClipOp,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        paint: ActivityRuntimeCanvasPaint,
    },
    Rect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        paint: ActivityRuntimeCanvasPaint,
    },
    Circle {
        cx: f32,
        cy: f32,
        radius: f32,
        paint: ActivityRuntimeCanvasPaint,
    },
    Arc {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        start_angle: f32,
        sweep_angle: f32,
        use_center: bool,
        paint: ActivityRuntimeCanvasPaint,
    },
    Points {
        points: Vec<(f32, f32)>,
        paint: ActivityRuntimeCanvasPaint,
    },
    FillClip {
        paint: ActivityRuntimeCanvasPaint,
    },
    RoundRect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        rx: f32,
        ry: f32,
        paint: ActivityRuntimeCanvasPaint,
    },
    Path {
        ops: Vec<ActivityRuntimeCanvasPathOp>,
        paint: ActivityRuntimeCanvasPaint,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        paint: ActivityRuntimeCanvasPaint,
        text_size: f32,
        align: ActivityRuntimeCanvasTextAlign,
        underline: bool,
        strike_through: bool,
    },
    Bitmap {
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
        blend_mode: ActivityRuntimeCanvasBlendMode,
        color_filter: Option<ActivityRuntimeCanvasColorFilter>,
        alpha_mask: bool,
        encoded_image: Option<Vec<u8>>,
        ops: Vec<ActivityRuntimeCanvasOp>,
    },
    RenderNode {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        alpha: f32,
        scale_x: f32,
        scale_y: f32,
        clip_to_bounds: bool,
        ops: Vec<ActivityRuntimeCanvasOp>,
    },
    RgbaImage {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        width: u32,
        height: u32,
        rgba: std::sync::Arc<[u8]>,
    },
    Video {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        video: std::sync::Arc<crate::media::ShownVideo>,
    },
    DirectGpuTexture {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        width: u32,
        height: u32,
        generation: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityTextElement {
    pub text: String,
    pub kind: ActivityTextKind,
    pub view_id: Option<i32>,
    pub preference_key: Option<String>,
    pub accessory: Option<ActivityTextAccessory>,
    pub image: Option<ActivityImage>,
    pub text_size: Option<u32>,
    pub text_padding_left: u32,
    pub text_padding_right: u32,
    pub text_color: Option<u32>,
    pub background_color: Option<u32>,
    pub background_corner_radius: u32,
    pub background_border_color: Option<u32>,
    pub background_border_width: u32,
    pub elevation_px: u32,
    pub alignment: ActivityTextAlignment,
    pub editable: bool,
    pub enabled: bool,
    pub cursor: Option<ActivityTextCursor>,
    pub x: u32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub clip: Option<ActivityRect>,
    pub parent_clip: Option<ActivityRect>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityTextCursor {
    pub selection_start: i32,
    pub selection_end: i32,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActivityImageContent {
    Raster(std::sync::Arc<[u8]>),
    Vector(ResolvedVectorDrawable),
    Shape(ResolvedShapeDrawable),
    Layered(Vec<ResolvedDrawableLayer>),
    MissingFrameworkDrawable,
}

// cite: frameworks-base LayerDrawable.java#ChildDrawable, draw
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDrawableLayer {
    pub content: ActivityImageContent,
    pub inset_left: f32,
    pub inset_top: f32,
    pub inset_right: f32,
    pub inset_bottom: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub gravity: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedVectorDrawable {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub intrinsic_width: Option<f32>,
    pub intrinsic_height: Option<f32>,
    pub tint_color: Option<u32>,
    pub paths: Vec<ResolvedVectorPath>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedVectorPath {
    pub data: String,
    pub fill_color: u32,
    pub fill_alpha: f32,
    pub groups: Vec<ResolvedVectorGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedVectorGroup {
    pub scale_x: f32,
    pub scale_y: f32,
    pub translate_x: f32,
    pub translate_y: f32,
}

// cite: frameworks-base GradientDrawable.java#RECTANGLE, OVAL, LINE, RING
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedShapeKind {
    Rectangle {
        corner_radii: [f32; 4],
    },
    Oval,
    Line,
    Ring {
        inner_radius_ratio: f32,
        thickness_ratio: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedShapeDrawable {
    pub solid_color: u32,
    pub shape: ResolvedShapeKind,
    pub stroke_color: Option<u32>,
    pub stroke_width: f32,
    pub intrinsic_width: Option<f32>,
    pub intrinsic_height: Option<f32>,
}

impl ResolvedShapeDrawable {
    pub const fn rectangle(solid_color: u32) -> Self {
        Self {
            solid_color,
            shape: ResolvedShapeKind::Rectangle {
                corner_radii: [0.0; 4],
            },
            stroke_color: None,
            stroke_width: 0.0,
            intrinsic_width: None,
            intrinsic_height: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityImage {
    pub source: String,
    pub content: ActivityImageContent,
    pub tint_color: Option<u32>,
    pub padding_after: u32,
    pub center_inside: bool,
}

pub const MISSING_FRAMEWORK_DRAWABLE_SOURCE: &str = "aesopfenestra:missing-framework-drawable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityOverlay {
    pub anchor_view_id: Option<i32>,
    pub items: Vec<ActivityOverlayItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityOverlayItem {
    pub item_id: i32,
    pub text: String,
    pub enabled: bool,
    pub check_mark: Option<ActivityMenuCheckMark>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityMenuCheckMark {
    pub is_exclusive: bool,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityOverlayItemFrame {
    pub item: ActivityOverlayItem,
    pub frame: ActivityRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityDialogOverlay {
    pub title: Option<String>,
    pub content_layouts: Vec<i32>,
    pub text_elements: Vec<ActivityTextElement>,
    pub items: Vec<ActivityDialogItem>,
    pub item_scroll_offset: usize,
    pub buttons: Vec<ActivityDialogButton>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityDialogItem {
    pub text: String,
    pub enabled: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityDialogItemFrame {
    pub dialog_index: usize,
    pub item_index: usize,
    pub item: ActivityDialogItem,
    pub frame: ActivityRect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityDialogButton {
    pub text: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityDialogButtonFrame {
    pub dialog_index: usize,
    pub button_index: usize,
    pub button: ActivityDialogButton,
    pub frame: ActivityRect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityTextKind {
    Label,
    Button,
    ListItem,
    RuntimeViewRoot,
    Surface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityTextAccessory {
    Switch { checked: bool },
    Radio { checked: bool, start: u32 },
    CheckBox { checked: bool, start: u32 },
    ListValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityTextAlignment {
    Start,
    Center,
    End,
}

impl ActivityTextElement {
    pub(crate) fn contains_host_point(&self, x: u32, y: u32) -> bool {
        let element_left = i64::from(self.x);
        let element_bottom = i64::from(self.y).saturating_add(i64::from(self.height));
        let point_x = i64::from(x);
        let point_y = i64::from(y);

        if point_x < element_left
            || point_x >= element_left.saturating_add(i64::from(self.width))
            || point_y < i64::from(self.y)
            || point_y >= element_bottom
        {
            return false;
        }

        [self.clip, self.parent_clip]
            .into_iter()
            .flatten()
            .all(|clip| clip.contains_host_point(x, y))
    }
}

impl ActivityRect {
    pub fn contains_host_point(&self, x: u32, y: u32) -> bool {
        x >= self.x
            && x < self.x.saturating_add(self.width)
            && y >= self.y
            && y < self.y.saturating_add(self.height)
    }
}

pub(crate) fn text_element_view_click_target(element: &ActivityTextElement) -> Option<i32> {
    // cite: frameworks-base View.java#onTouchEvent, isEnabled
    if !element.enabled {
        return None;
    }

    if element.kind == ActivityTextKind::ListItem && element.preference_key.is_some() {
        return None;
    }

    if is_background_only_text_element(element) {
        return None;
    }

    element.view_id
}

pub(crate) fn is_background_only_text_element(element: &ActivityTextElement) -> bool {
    element.kind == ActivityTextKind::Label
        && element.background_color.is_some()
        && element.text.is_empty()
        && element.image.is_none()
        && element.accessory.is_none()
        && element.cursor.is_none()
}
