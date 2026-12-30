use crate::framework::reachability::{holds, Holds, Pass};
use std::collections::{HashMap, HashSet};

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

pub(crate) struct GraphicsState {
    pub(crate) matrix_values: ObjectMap<AndroidMatrixState>,
    pub(crate) path_ops: ObjectMap<Vec<PathOp>>,
    pub(crate) bitmap_encoded_images: HashMap<String, Vec<u8>>,
    pub(crate) bitmap_pixels: HashMap<String, DecodedBitmapPixels>,
    pub(crate) bitmap_canvas_owners: crate::fxhash::FxHashMap<String, String>,
    pub(crate) canvas_draw_ops: ObjectMap<Vec<CanvasDrawOp>>,
    pub(crate) active_canvas_key: Option<String>,
    pub(crate) render_node_draw_ops: ObjectMap<Vec<CanvasDrawOp>>,
    pub(crate) render_node_generations: ObjectMap<u64>,
    pub(crate) view_render_nodes: HashMap<String, DexValue>,
    pub(crate) view_render_node_dirty: HashSet<String>,
    pub(crate) view_render_node_generations: HashMap<String, u64>,
    pub(crate) root_render_nodes: HashMap<String, DexValue>,
    pub(crate) root_render_node_generations: HashMap<String, u64>,
    pub(crate) runtime_canvas_frames: Vec<RuntimeCanvasFrame>,
}

impl GraphicsState {
    pub(crate) fn new() -> Self {
        Self {
            matrix_values: ObjectMap::default(),
            path_ops: ObjectMap::default(),
            bitmap_encoded_images: HashMap::new(),
            bitmap_pixels: HashMap::new(),
            bitmap_canvas_owners: crate::fxhash::FxHashMap::default(),
            canvas_draw_ops: ObjectMap::default(),
            active_canvas_key: None,
            render_node_draw_ops: ObjectMap::default(),
            render_node_generations: ObjectMap::default(),
            view_render_nodes: HashMap::new(),
            view_render_node_dirty: HashSet::new(),
            view_render_node_generations: HashMap::new(),
            root_render_nodes: HashMap::new(),
            root_render_node_generations: HashMap::new(),
            runtime_canvas_frames: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecodedBitmapPixels {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) argb: Vec<u32>,
    pub(crate) painted: Option<(String, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AndroidMatrixState {
    pub(crate) values: [f32; 9],
}

impl AndroidMatrixState {
    pub(crate) fn identity() -> Self {
        Self {
            values: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeCanvasFrame {
    pub(crate) root_view_key: String,
    pub(crate) class_descriptor: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) canvas_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CanvasDrawOp {
    Save,
    SaveLayer {
        bounds: Option<[f32; 4]>,
        paint: DexValue,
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
        op: DexValue,
    },
    ClipPath {
        ops: Vec<PathOp>,
        op: DexValue,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        paint: DexValue,
    },
    Rect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        paint: DexValue,
    },
    Circle {
        cx: f32,
        cy: f32,
        radius: f32,
        paint: DexValue,
    },
    Arc {
        oval: [f32; 4],
        start_angle: f32,
        sweep_angle: f32,
        use_center: bool,
        paint: DexValue,
    },
    Points {
        points: Vec<(f32, f32)>,
        paint: DexValue,
    },
    FillClip {
        paint: DexValue,
    },
    RoundRect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        rx: f32,
        ry: f32,
        paint: DexValue,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        paint: DexValue,
    },
    TextLayout {
        text: String,
        paint: DexValue,
        layout: DexValue,
    },
    Path {
        ops: Vec<PathOp>,
        paint: DexValue,
    },
    Bitmap {
        bitmap: DexValue,
        source: Option<[f32; 4]>,
        destination: [f32; 4],
        paint: DexValue,
    },
    RenderNode {
        render_node: DexValue,
    },
}

pub(crate) use crate::ui::{
    ActivityRuntimeCanvasPathBooleanOp as PathBooleanOp, ActivityRuntimeCanvasPathOp as PathOp,
};

holds!(RuntimeCanvasFrame { root_view_key, canvas_key; class_descriptor, x, y, width, height });

impl Holds for CanvasDrawOp {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::Save | Self::Restore => {}
            Self::Translate { dx: _, dy: _ }
            | Self::Scale { sx: _, sy: _ }
            | Self::Rotate { degrees: _ }
            | Self::ConcatMatrix { values: _ } => {}
            Self::ClipRect { op, .. } | Self::ClipPath { op, .. } => op.held(numbers),
            Self::SaveLayer { paint, .. }
            | Self::Line { paint, .. }
            | Self::Rect { paint, .. }
            | Self::Circle { paint, .. }
            | Self::Arc { paint, .. }
            | Self::Points { paint, .. }
            | Self::FillClip { paint }
            | Self::RoundRect { paint, .. }
            | Self::Text { paint, .. }
            | Self::Path { paint, .. } => paint.held(numbers),
            Self::TextLayout {
                text: _,
                paint,
                layout,
            } => {
                paint.held(numbers);
                layout.held(numbers);
            }
            Self::Bitmap {
                bitmap,
                source: _,
                destination: _,
                paint,
            } => {
                bitmap.held(numbers);
                paint.held(numbers);
            }
            Self::RenderNode { render_node } => render_node.held(numbers),
        }
    }
}

impl GraphicsState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            matrix_values,
            path_ops,
            bitmap_encoded_images,
            bitmap_pixels,
            bitmap_canvas_owners,
            canvas_draw_ops,
            active_canvas_key,
            render_node_draw_ops,
            render_node_generations,
            view_render_nodes,
            view_render_node_dirty,
            view_render_node_generations,
            root_render_nodes,
            root_render_node_generations,
            runtime_canvas_frames,
        } = self;
        pass.owned_plain_objects(matrix_values);
        pass.owned_plain_objects(path_ops);
        pass.owned_plain(bitmap_encoded_images);
        pass.owned_plain(bitmap_pixels);
        pass.owned(bitmap_canvas_owners);
        pass.owned_objects(canvas_draw_ops);
        pass.roots(active_canvas_key);
        pass.owned_objects(render_node_draw_ops);
        pass.owned_plain_objects(render_node_generations);
        pass.owned(view_render_nodes);
        pass.owned_keys(view_render_node_dirty);
        pass.owned_plain(view_render_node_generations);
        pass.owned(root_render_nodes);
        pass.owned_plain(root_render_node_generations);
        pass.roots(runtime_canvas_frames);
    }
}
