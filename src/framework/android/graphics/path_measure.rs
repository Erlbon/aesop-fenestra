use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::PathOp;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base PathMeasure.java#PathMeasure, setPath, getLength, getSegment, isClosed, nextContour
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/PathMeasure;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init_empty,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/graphics/Path;Z)V",
            handler: set_path,
        },
        MethodSpec {
            name: "setPath",
            proto: "(Landroid/graphics/Path;Z)V",
            handler: set_path,
        },
        MethodSpec {
            name: "getLength",
            proto: "()F",
            handler: get_length,
        },
        MethodSpec {
            name: "getSegment",
            proto: "(FFLandroid/graphics/Path;Z)Z",
            handler: get_segment,
        },
        MethodSpec {
            name: "isClosed",
            proto: "()Z",
            handler: return_false,
        },
        MethodSpec {
            name: "nextContour",
            proto: "()Z",
            handler: return_false,
        },
    ],
}];

fn path_measure_path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/PathMeasure;".to_owned(),
        type_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "mPath".to_owned(),
    }
}

fn init_empty(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_false(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn set_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 {
        return Ok(None);
    }
    call.write_field(&args[0], &path_measure_path_field(), args[1].clone());
    Ok(Some(DexExecutionResult::Void))
}

fn path_segments(ops: &[PathOp]) -> Vec<((f32, f32), (f32, f32))> {
    let mut segments = Vec::new();
    let mut cur = (0.0f32, 0.0f32);
    let mut contour_start = (0.0f32, 0.0f32);
    for op in ops {
        match *op {
            PathOp::MoveTo { x, y } => {
                cur = (x, y);
                contour_start = (x, y);
            }
            PathOp::LineTo { x, y } => {
                segments.push((cur, (x, y)));
                cur = (x, y);
            }
            PathOp::RMoveTo { dx, dy } => {
                cur = (cur.0 + dx, cur.1 + dy);
                contour_start = cur;
            }
            PathOp::RLineTo { dx, dy } => {
                let next = (cur.0 + dx, cur.1 + dy);
                segments.push((cur, next));
                cur = next;
            }
            PathOp::QuadTo { x2, y2, .. } => {
                segments.push((cur, (x2, y2)));
                cur = (x2, y2);
            }
            PathOp::CubicTo { x3, y3, .. } => {
                segments.push((cur, (x3, y3)));
                cur = (x3, y3);
            }
            PathOp::Close => {
                if cur != contour_start {
                    segments.push((cur, contour_start));
                    cur = contour_start;
                }
            }
            _ => {}
        }
    }
    segments
}

fn segment_len(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    (dx * dx + dy * dy).sqrt()
}

fn get_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(path) = call.read_field(receiver, &path_measure_path_field()) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Float(0.0))));
    };
    let ops = call
        .graphics()
        .path_ops
        .get_value(&path)
        .cloned()
        .unwrap_or_default();
    let total: f32 = path_segments(&ops)
        .into_iter()
        .map(|(a, b)| segment_len(a, b))
        .sum();
    Ok(Some(DexExecutionResult::Value(DexValue::Float(total))))
}

fn decode_float_arg(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(v) => Some(*v),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

fn get_segment(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 5 {
        return Ok(None);
    }
    let Some(start_d) = decode_float_arg(&args[1]) else {
        return Ok(None);
    };
    let Some(stop_d) = decode_float_arg(&args[2]) else {
        return Ok(None);
    };
    let DexValue::Int(start_with_move_to) = args[4] else {
        return Ok(None);
    };
    let Some(path) = call.read_field(&args[0], &path_measure_path_field()) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let ops = call
        .graphics()
        .path_ops
        .get_value(&path)
        .cloned()
        .unwrap_or_default();
    let segments = path_segments(&ops);
    let total: f32 = segments.iter().map(|&(a, b)| segment_len(a, b)).sum();
    let s = start_d.max(0.0);
    let e = stop_d.min(total);
    if s >= e || total <= 0.0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let mut emitted = Vec::new();
    let mut acc = 0.0f32;
    let mut started = false;
    for (a, b) in segments {
        let len = segment_len(a, b);
        if len <= 0.0 {
            continue;
        }
        let seg_start = acc;
        let seg_end = acc + len;
        acc = seg_end;
        if seg_end <= s || seg_start >= e {
            continue;
        }
        let t0 = ((s - seg_start) / len).clamp(0.0, 1.0);
        let t1 = ((e - seg_start) / len).clamp(0.0, 1.0);
        let p0 = (a.0 + (b.0 - a.0) * t0, a.1 + (b.1 - a.1) * t0);
        let p1 = (a.0 + (b.0 - a.0) * t1, a.1 + (b.1 - a.1) * t1);
        if !started {
            if start_with_move_to != 0 {
                emitted.push(PathOp::MoveTo { x: p0.0, y: p0.1 });
            } else {
                emitted.push(PathOp::LineTo { x: p0.0, y: p0.1 });
            }
            started = true;
        }
        emitted.push(PathOp::LineTo { x: p1.0, y: p1.1 });
    }
    if emitted.is_empty() {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let dst_key = call.value_identity_key(&args[3]);
    call.graphics_mut()
        .path_ops
        .entry(dst_key)
        .or_default()
        .extend(emitted);
    Ok(Some(DexExecutionResult::Int(1)))
}
