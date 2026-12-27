use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::map_identity_key;
use crate::framework::state::SurfaceHolderState;
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base SurfaceView.java#SurfaceView, getHolder, setSurfaceLifecycle, SURFACE_LIFECYCLE_FOLLOWS_ATTACHMENT, setZOrderOnTop, setZOrderMediaOverlay
// cite: frameworks-base SurfaceHolder.java#SurfaceHolder, Callback, Callback2, addCallback, removeCallback, setFormat, getSurface
// cite: frameworks-base Surface.java#Surface, isValid, release
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/SurfaceView;",
        superclass: Some("Landroid/view/View;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;II)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "getHolder",
                proto: "()Landroid/view/SurfaceHolder;",
                handler: get_holder,
            },
            MethodSpec {
                name: "setSurfaceLifecycle",
                proto: "(I)V",
                handler: set_surface_lifecycle,
            },
            MethodSpec {
                name: "setZOrderOnTop",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setZOrderMediaOverlay",
                proto: "(Z)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/SurfaceHolder;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "addCallback",
                proto: "(Landroid/view/SurfaceHolder$Callback;)V",
                handler: add_callback,
            },
            MethodSpec {
                name: "removeCallback",
                proto: "(Landroid/view/SurfaceHolder$Callback;)V",
                handler: remove_callback,
            },
            MethodSpec {
                name: "setFormat",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setFixedSize",
                proto: "(II)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setSizeFromLayout",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setType",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setKeepScreenOn",
                proto: "(Z)V",
                handler: noop_void,
            },
            // cite: frameworks-base SurfaceView.java#getSurfaceFrame, mSurfaceFrame
            MethodSpec {
                name: "getSurfaceFrame",
                proto: "()Landroid/graphics/Rect;",
                handler: get_surface_frame,
            },
            MethodSpec {
                name: "getSurface",
                proto: "()Landroid/view/Surface;",
                handler: get_surface,
            },
            // cite: frameworks-base SurfaceView.java#lockCanvas, lockHardwareCanvas, internalLockCanvas, unlockCanvasAndPost
            MethodSpec {
                name: "lockCanvas",
                proto: "()Landroid/graphics/Canvas;",
                handler: lock_canvas,
            },
            MethodSpec {
                name: "lockCanvas",
                proto: "(Landroid/graphics/Rect;)Landroid/graphics/Canvas;",
                handler: lock_canvas,
            },
            MethodSpec {
                name: "lockHardwareCanvas",
                proto: "()Landroid/graphics/Canvas;",
                handler: lock_canvas,
            },
            MethodSpec {
                name: "unlockCanvasAndPost",
                proto: "(Landroid/graphics/Canvas;)V",
                handler: unlock_canvas_and_post,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/SurfaceHolder$Callback;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/SurfaceHolder$Callback2;",
        superclass: None,
        interfaces: &["Landroid/view/SurfaceHolder$Callback;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/Surface;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Surface.java#Surface, nativeCreateFromSurfaceTexture
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/SurfaceTexture;)V",
                handler: surface_from_texture,
            },
            MethodSpec {
                name: "isValid",
                proto: "()Z",
                handler: return_true,
            },
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base Surface.java#setFrameRate
            MethodSpec {
                name: "setFrameRate",
                proto: "(FI)V",
                handler: noop_void,
            },
        ],
    },
];

fn surface_from_texture(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if matches!(call.arg(1), Some(DexValue::Null | DexValue::Int(0))) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Void))
}

const HOLDER_PREFIX: &str = "Landroid/view/SurfaceHolder;:";
const SURFACE_PREFIX: &str = "Landroid/view/Surface;:";

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_true(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn get_holder(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let key = call
        .arg(0)
        .map(|v| call.value_identity_key(v))
        .unwrap_or_default();
    if let Some(view) = call.arg(0).cloned() {
        with_holder(call, key.clone(), view, |_| {});
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{HOLDER_PREFIX}{key}")),
    ))))
}

fn with_holder(
    call: &mut FrameworkCall<'_>,
    key: String,
    view: DexValue,
    change: impl FnOnce(&mut SurfaceHolderState),
) {
    let mut gles = call.vm().framework().gles.borrow_mut();
    change(
        gles.surface_holders
            .entry(key)
            .or_insert_with(|| SurfaceHolderState::new(view)),
    );
}

fn holder_key(value: Option<&DexValue>) -> Option<&str> {
    match value {
        Some(DexValue::Reference(holder)) => holder.strip_prefix(HOLDER_PREFIX),
        _ => None,
    }
}

fn add_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(key), Some(callback)) = (holder_key(call.arg(0)), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let key = key.to_owned();
    let mut gles = call.vm().framework().gles.borrow_mut();
    let Some(holder) = gles.surface_holders.get_mut(&key) else {
        return Ok(None);
    };
    if callback != DexValue::Null && holder.callbacks.iter().all(|(known, _)| *known != callback) {
        holder.callbacks.push((callback, None));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn remove_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(key), Some(callback)) = (holder_key(call.arg(0)), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let key = key.to_owned();
    let mut gles = call.vm().framework().gles.borrow_mut();
    let Some(holder) = gles.surface_holders.get_mut(&key) else {
        return Ok(None);
    };
    holder.callbacks.retain(|(known, _)| *known != callback);
    Ok(Some(DexExecutionResult::Void))
}

fn set_surface_lifecycle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(view), Some(DexValue::Int(strategy))) = (call.arg(0).cloned(), call.arg(1).cloned())
    else {
        return Ok(None);
    };
    let key = call.value_identity_key(&view);
    with_holder(call, key, view, |holder| {
        holder.follows_attachment = strategy == 2;
    });
    Ok(Some(DexExecutionResult::Void))
}

fn get_surface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let key = call
        .arg(0)
        .map(|v| call.value_identity_key(v))
        .unwrap_or_default();
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{SURFACE_PREFIX}{key}")),
    ))))
}

pub(crate) enum SurfaceTarget {
    View(String),
    Texture,
}

pub(crate) fn surface_target(vm: &dyn FrameworkVm, surface: &DexValue) -> Option<SurfaceTarget> {
    match surface {
        DexValue::Object(_) if vm.value_matches_type(surface, "Landroid/view/Surface;") => {
            Some(SurfaceTarget::Texture)
        }
        _ => view_key_of_surface(vm, surface).map(SurfaceTarget::View),
    }
}

fn view_key_of_surface(vm: &dyn FrameworkVm, surface: &DexValue) -> Option<String> {
    let DexValue::Reference(reference) = surface else {
        return None;
    };
    let holder = reference.strip_prefix(SURFACE_PREFIX)?;
    let gles = vm.framework().gles.borrow();
    gles.surface_holders
        .keys()
        .find(|key| {
            let known = DexValue::Reference(Rc::from(format!("{HOLDER_PREFIX}{key}")));
            map_identity_key(&known) == holder
        })
        .cloned()
}

// cite: frameworks-base Surface.java#lockCanvas
fn lock_canvas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = holder_key(call.arg(0)).map(str::to_owned) else {
        return Ok(None);
    };
    let dirty = call.arg(1).cloned();
    let can_lock = call
        .vm()
        .framework()
        .gles
        .borrow()
        .surface_holders
        .get(&key)
        .is_some_and(|holder| holder.locked_canvas.is_none());
    let size = call.vm().surface_size(&key).filter(|_| can_lock);
    let Some((width, height)) = size else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    if let Some(dirty) = dirty.filter(|dirty| call.value_is_object_like(dirty)) {
        write_rect(call, &dirty, width as i32, height as i32);
    }
    let canvas = call.alloc_object("Landroid/graphics/Canvas;");
    for (name, length) in [("width", width), ("height", height)] {
        call.write_field(
            &canvas,
            &surface_canvas_size_field(name),
            DexValue::Int(length as i32),
        );
    }
    let mut gles = call.vm().framework().gles.borrow_mut();
    if let Some(holder) = gles.surface_holders.get_mut(&key) {
        holder.locked_canvas = Some(canvas.clone());
    }
    Ok(Some(DexExecutionResult::Value(canvas)))
}

// cite: frameworks-base Surface.java#unlockCanvasAndPost, unlockSwCanvasAndPost
fn unlock_canvas_and_post(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(key), Some(canvas)) = (holder_key(call.arg(0)), call.arg(1)) else {
        return Ok(None);
    };
    let framework = call.vm().framework();
    let mut gles = framework.gles.borrow_mut();
    let Some(holder) = gles.surface_holders.get_mut(key) else {
        return Ok(None);
    };
    if holder.locked_canvas.as_ref() != Some(canvas) {
        let exception = if holder.locked_canvas.is_some() {
            "Ljava/lang/IllegalArgumentException;"
        } else {
            "Ljava/lang/IllegalStateException;"
        };
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object(exception),
        )));
    }
    let replaced = std::mem::replace(&mut holder.posted_canvas, holder.locked_canvas.take());
    holder.has_new_picture = true;
    if let Some(replaced) = replaced {
        framework
            .graphics
            .borrow_mut()
            .canvas_draw_ops
            .remove_value(&replaced);
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn surface_canvas_size_field(name: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Landroid/view/Surface$CompatibleCanvas;".to_owned(),
        name: name.to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn write_rect(call: &FrameworkCall<'_>, rect: &DexValue, right: i32, bottom: i32) {
    for (name, value) in [
        ("left", 0),
        ("top", 0),
        ("right", right),
        ("bottom", bottom),
    ] {
        let field = crate::dex::DexFieldId {
            class_descriptor: "Landroid/graphics/Rect;".to_owned(),
            name: name.to_owned(),
            type_descriptor: "I".to_owned(),
        };
        call.write_field(rect, &field, DexValue::Int(value));
    }
}

fn get_surface_frame(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = holder_key(call.arg(0)) else {
        return Ok(None);
    };
    let Some(view) = call
        .vm()
        .framework()
        .gles
        .borrow()
        .surface_holders
        .get(key)
        .map(|holder| holder.view.clone())
    else {
        return Ok(None);
    };
    let bound = |name| call.vm().read_view_bound(&view, name);
    let (width, height) = (
        bound("right") - bound("left"),
        bound("bottom") - bound("top"),
    );
    let rect = call.alloc_object("Landroid/graphics/Rect;");
    write_rect(call, &rect, width, height);
    Ok(Some(DexExecutionResult::Value(rect)))
}
