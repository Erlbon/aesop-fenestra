use crate::framework::android::graphics::color_filter::{
    porter_duff_color_filter_color_field, porter_duff_color_filter_mode_field,
};
mod metrics;
mod padding;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base Drawable.java#Drawable, Callback
// cite: frameworks-base BitmapDrawable.java#BitmapDrawable
// cite: frameworks-base ColorDrawable.java#ColorDrawable
// cite: frameworks-base GradientDrawable.java#GradientDrawable
// cite: frameworks-base InsetDrawable.java#InsetDrawable
// cite: frameworks-base LayerDrawable.java#LayerDrawable
// cite: frameworks-base RippleDrawable.java#RippleDrawable
// cite: frameworks-base StateListDrawable.java#StateListDrawable
// cite: frameworks-base VectorDrawable.java#VectorDrawable
// cite: frameworks-base AnimatedVectorDrawable.java#AnimatedVectorDrawable
// cite: frameworks-base AnimatedStateListDrawable.java#AnimatedStateListDrawable
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/Drawable$Callback;",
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
        descriptor: "Landroid/graphics/drawable/Drawable;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Drawable.java#setBounds
            MethodSpec {
                name: "setBounds",
                proto: "(Landroid/graphics/Rect;)V",
                handler: drawable_set_bounds,
            },
            // cite: frameworks-base Drawable.java#setHotspot
            MethodSpec {
                name: "setHotspot",
                proto: "(FF)V",
                handler: drawable_set_hotspot,
            },
            // cite: frameworks-base Drawable.java#setState, getState
            MethodSpec {
                name: "setState",
                proto: "([I)Z",
                handler: drawable_set_state,
            },
            MethodSpec {
                name: "getState",
                proto: "()[I",
                handler: drawable_get_state,
            },
            // cite: frameworks-base Drawable.java#invalidateSelf
            MethodSpec {
                name: "invalidateSelf",
                proto: "()V",
                handler: drawable_invalidate_self,
            },
            // cite: frameworks-base Drawable.java#clearColorFilter, setColorFilter, mutate
            MethodSpec {
                name: "clearColorFilter",
                proto: "()V",
                handler: drawable_clear_color_filter,
            },
            // cite: frameworks-base Drawable.java#setColorFilter
            MethodSpec {
                name: "setColorFilter",
                proto: "(ILandroid/graphics/PorterDuff$Mode;)V",
                handler: drawable_set_color_filter_mode,
            },
            MethodSpec {
                name: "setColorFilter",
                proto: "(Landroid/graphics/ColorFilter;)V",
                handler: drawable_set_color_filter,
            },
            MethodSpec {
                name: "mutate",
                proto: "()Landroid/graphics/drawable/Drawable;",
                handler: drawable_mutate,
            },
            // cite: frameworks-base Drawable.java#setTintList, setTintMode
            MethodSpec {
                name: "setTintList",
                proto: "(Landroid/content/res/ColorStateList;)V",
                handler: drawable_set_tint_list,
            },
            // cite: frameworks-base Drawable.java#setTint
            MethodSpec {
                name: "setTint",
                proto: "(I)V",
                handler: drawable_set_tint,
            },
            MethodSpec {
                name: "setTintMode",
                proto: "(Landroid/graphics/PorterDuff$Mode;)V",
                handler: drawable_set_tint_mode,
            },
            // cite: frameworks-base Drawable.java#setVisible
            MethodSpec {
                name: "setVisible",
                proto: "(ZZ)Z",
                handler: drawable_set_visible,
            },
            // cite: frameworks-base Drawable.java#getPadding
            MethodSpec {
                name: "getPadding",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: padding::drawable_get_padding,
            },
            // cite: frameworks-base Drawable.java#isStateful, getIntrinsicWidth, getIntrinsicHeight, getOpticalInsets
            MethodSpec {
                name: "isStateful",
                proto: "()Z",
                handler: metrics::is_stateful,
            },
            MethodSpec {
                name: "getIntrinsicWidth",
                proto: "()I",
                handler: metrics::get_intrinsic_width,
            },
            MethodSpec {
                name: "getIntrinsicHeight",
                proto: "()I",
                handler: metrics::get_intrinsic_height,
            },
            MethodSpec {
                name: "getOpticalInsets",
                proto: "()Landroid/graphics/Insets;",
                handler: metrics::get_optical_insets,
            },
            // cite: frameworks-base Drawable.java#setCallback, getCallback
            MethodSpec {
                name: "setCallback",
                proto: "(Landroid/graphics/drawable/Drawable$Callback;)V",
                handler: drawable_set_callback,
            },
            MethodSpec {
                name: "getCallback",
                proto: "()Landroid/graphics/drawable/Drawable$Callback;",
                handler: drawable_get_callback,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/Drawable$ConstantState;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Drawable.java#ConstantState
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: constant_state_init,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/BitmapDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base BitmapDrawable.java#getBitmap
            MethodSpec {
                name: "getBitmap",
                proto: "()Landroid/graphics/Bitmap;",
                handler: bitmap_drawable_get_bitmap,
            },
            // cite: frameworks-base NinePatchDrawable.java#getPadding
            MethodSpec {
                name: "getPadding",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: padding::bitmap_drawable_get_padding,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/ColorDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ColorDrawable.java#ColorDrawable
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: color_drawable_init,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/LayerDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &["Landroid/graphics/drawable/Drawable$Callback;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base LayerDrawable.java#LayerDrawable, getPadding
            MethodSpec {
                name: "<init>",
                proto: "([Landroid/graphics/drawable/Drawable;)V",
                handler: metrics::layer_drawable_init,
            },
            MethodSpec {
                name: "getPadding",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: padding::layer_drawable_get_padding,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/RippleDrawable;",
        superclass: Some("Landroid/graphics/drawable/LayerDrawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base RippleDrawable.java#RippleDrawable
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/res/ColorStateList;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;)V",
                handler: ripple_drawable_init,
            },
            // cite: frameworks-base RippleDrawable.java#getRadius
            MethodSpec {
                name: "getRadius",
                proto: "()I",
                handler: ripple_drawable_get_radius,
            },
            // cite: frameworks-base RippleDrawable.java#setRadius
            MethodSpec {
                name: "setRadius",
                proto: "(I)V",
                handler: ripple_drawable_set_radius,
            },
            // cite: frameworks-base RippleDrawable.java#setColor
            MethodSpec {
                name: "setColor",
                proto: "(Landroid/content/res/ColorStateList;)V",
                handler: ripple_drawable_set_color,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/VectorDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/AnimatedVectorDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base GradientDrawable.java#Orientation
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/GradientDrawable$Orientation;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "TOP_BOTTOM",
            "TR_BL",
            "RIGHT_LEFT",
            "BR_TL",
            "BOTTOM_TOP",
            "BL_TR",
            "LEFT_RIGHT",
            "TL_BR",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/GradientDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base GradientDrawable.java#GradientDrawable, mOrientation, mGradientColors
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/drawable/GradientDrawable$Orientation;[I)V",
                handler: gradient_drawable_init,
            },
            // cite: frameworks-base GradientDrawable.java#setGradientType, mGradient
            MethodSpec {
                name: "setGradientType",
                proto: "(I)V",
                handler: gradient_drawable_set_type,
            },
            // cite: frameworks-base GradientDrawable.java#getPadding
            MethodSpec {
                name: "getPadding",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: padding::gradient_drawable_get_padding,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/StateListDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base DrawableContainer.java#getPadding
            MethodSpec {
                name: "getPadding",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: padding::state_list_drawable_get_padding,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/AnimatedStateListDrawable;",
        superclass: Some("Landroid/graphics/drawable/StateListDrawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/drawable/InsetDrawable;",
        superclass: Some("Landroid/graphics/drawable/Drawable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base InsetDrawable.java#InsetDrawable
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/drawable/Drawable;I)V",
                handler: inset_drawable_init_int,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/drawable/Drawable;IIII)V",
                handler: inset_drawable_init_ints,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/drawable/Drawable;F)V",
                handler: inset_drawable_init_float,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/drawable/Drawable;FFFF)V",
                handler: inset_drawable_init_floats,
            },
            // cite: frameworks-base DrawableWrapper.java#getDrawable
            MethodSpec {
                name: "getDrawable",
                proto: "()Landroid/graphics/drawable/Drawable;",
                handler: inset_drawable_get_drawable,
            },
            // cite: frameworks-base InsetDrawable.java#getPadding
            MethodSpec {
                name: "getPadding",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: padding::inset_drawable_get_padding,
            },
        ],
    },
];

fn gradient_drawable_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([drawable, orientation, colors]) = call.args() else {
        return Ok(None);
    };
    for (name, type_descriptor, value) in [
        (
            "mOrientation",
            "Landroid/graphics/drawable/GradientDrawable$Orientation;",
            orientation,
        ),
        ("mGradientColors", "[I", colors),
    ] {
        call.write_field(
            drawable,
            &DexFieldId {
                class_descriptor: "Landroid/graphics/drawable/GradientDrawable;".to_owned(),
                name: name.to_owned(),
                type_descriptor: type_descriptor.to_owned(),
            },
            value.clone(),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

fn gradient_drawable_set_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([drawable, gradient_type @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        drawable,
        &DexFieldId {
            class_descriptor: "Landroid/graphics/drawable/GradientDrawable;".to_owned(),
            name: "mGradient".to_owned(),
            type_descriptor: "I".to_owned(),
        },
        gradient_type.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn inset_drawable_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/InsetDrawable;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

// cite: frameworks-base InsetDrawable.java#InsetDrawable
fn inset_drawable_init_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, drawable, DexValue::Int(inset)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let drawable = drawable.clone();
    let inset = *inset;
    store_inset_drawable_ints(call, &receiver, drawable, inset, inset, inset, inset);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base InsetDrawable.java#InsetDrawable
fn inset_drawable_init_ints(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [receiver, drawable, DexValue::Int(left), DexValue::Int(top), DexValue::Int(right), DexValue::Int(bottom)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let drawable = drawable.clone();
    store_inset_drawable_ints(call, &receiver, drawable, *left, *top, *right, *bottom);
    Ok(Some(DexExecutionResult::Void))
}

fn store_inset_drawable_ints(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    drawable: DexValue,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    call.write_field(
        receiver,
        &inset_drawable_field("mDrawable", "Landroid/graphics/drawable/Drawable;"),
        drawable,
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetLeft", "I"),
        DexValue::Int(left),
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetTop", "I"),
        DexValue::Int(top),
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetRight", "I"),
        DexValue::Int(right),
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetBottom", "I"),
        DexValue::Int(bottom),
    );
}

// cite: frameworks-base InsetDrawable.java#InsetDrawable
fn inset_drawable_init_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, drawable, inset]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let drawable = drawable.clone();
    let inset = match inset {
        DexValue::Float(v) => *v,
        DexValue::Int(bits) => f32::from_bits(*bits as u32),
        _ => return Ok(None),
    };
    store_inset_drawable_floats(call, &receiver, drawable, inset, inset, inset, inset);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base InsetDrawable.java#InsetDrawable
fn inset_drawable_init_floats(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, drawable, left, top, right, bottom]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let drawable = drawable.clone();
    let decode = |v: &DexValue| match v {
        DexValue::Float(f) => Some(*f),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    };
    let (Some(l), Some(t), Some(r), Some(b)) =
        (decode(left), decode(top), decode(right), decode(bottom))
    else {
        return Ok(None);
    };
    store_inset_drawable_floats(call, &receiver, drawable, l, t, r, b);
    Ok(Some(DexExecutionResult::Void))
}

fn store_inset_drawable_floats(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    drawable: DexValue,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) {
    call.write_field(
        receiver,
        &inset_drawable_field("mDrawable", "Landroid/graphics/drawable/Drawable;"),
        drawable,
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetLeftFraction", "F"),
        DexValue::Float(left),
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetTopFraction", "F"),
        DexValue::Float(top),
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetRightFraction", "F"),
        DexValue::Float(right),
    );
    call.write_field(
        receiver,
        &inset_drawable_field("mInsetBottomFraction", "F"),
        DexValue::Float(bottom),
    );
}

// cite: frameworks-base DrawableWrapper.java#getDrawable
fn inset_drawable_get_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let value = call
        .read_field(
            receiver,
            &inset_drawable_field("mDrawable", "Landroid/graphics/drawable/Drawable;"),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn color_drawable_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/ColorDrawable;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "color".to_owned(),
    }
}

fn ripple_drawable_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        type_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        name: "color".to_owned(),
    }
}

fn ripple_drawable_content_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        type_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "content".to_owned(),
    }
}

fn ripple_drawable_mask_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        type_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "mask".to_owned(),
    }
}

fn ripple_drawable_radius_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "radius".to_owned(),
    }
}

fn is_nullable_object_like(call: &FrameworkCall<'_>, value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0)) || call.value_is_object_like(value)
}

fn drawable_set_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_set_bounds_from_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn drawable_set_hotspot(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_set_hotspot(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn drawable_set_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_set_state(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base Drawable.java#getState
fn drawable_get_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_get_state(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Drawable.java#invalidateSelf
fn drawable_invalidate_self(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn drawable_color_filter_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        type_descriptor: "Landroid/graphics/ColorFilter;".to_owned(),
        name: "mColorFilter".to_owned(),
    }
}

// cite: frameworks-base Drawable.java#setColorFilter
fn drawable_set_color_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, filter]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) || !is_nullable_object_like(call, filter) {
        return Ok(None);
    }
    let stored = match filter {
        DexValue::Int(0) | DexValue::Null => DexValue::Null,
        other => other.clone(),
    };
    if !call.write_field(receiver, &drawable_color_filter_field(), stored) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Drawable.java#setColorFilter
fn drawable_set_color_filter_mode(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(color), mode]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let (receiver, color, mode) = (receiver.clone(), *color, mode.clone());
    let filter = call.alloc_object("Landroid/graphics/PorterDuffColorFilter;");
    call.write_field(
        &filter,
        &porter_duff_color_filter_color_field(),
        DexValue::Int(color),
    );
    call.write_field(&filter, &porter_duff_color_filter_mode_field(), mode);
    Ok(call
        .write_field(&receiver, &drawable_color_filter_field(), filter)
        .then_some(DexExecutionResult::Void))
}

// cite: frameworks-base Drawable.java#mutate
fn drawable_mutate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base Drawable.java#clearColorFilter
fn drawable_clear_color_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(&receiver, &drawable_color_filter_field(), DexValue::Null);
    if let Some(desc) = call.value_class_descriptor(&receiver).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "setColorFilter".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/graphics/ColorFilter;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let result = call.vm().execute_method(
                None,
                &resolved,
                Some(&[receiver, DexValue::Null]),
                call.depth() + 1,
            )?;
            return Ok(Some(result));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Drawable.java#ConstantState
fn constant_state_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn drawable_tint_list_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        type_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        name: "mTintList".to_owned(),
    }
}

fn layer_drawables_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/LayerDrawable;".to_owned(),
        type_descriptor: "[Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "mChildren".to_owned(),
    }
}

fn drawable_tint_mode_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        type_descriptor: "Landroid/graphics/PorterDuff$Mode;".to_owned(),
        name: "mTintMode".to_owned(),
    }
}

// cite: frameworks-base Drawable.java#setTintList
fn drawable_set_tint_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, tint]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) || !is_nullable_object_like(call, tint) {
        return Ok(None);
    }
    let stored = match tint {
        DexValue::Int(0) | DexValue::Null => DexValue::Null,
        other => other.clone(),
    };
    if !call.write_field(receiver, &drawable_tint_list_field(), stored) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Drawable.java#setTint
fn drawable_set_tint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    let tint = call.vm().color_state_list_of(*color);
    let parameters = ["Landroid/content/res/ColorStateList;".to_owned()].to_vec();
    let overridden = call.vm().execute_optional_view_void_method(
        receiver,
        "setTintList",
        parameters,
        vec![receiver.clone(), tint.clone()],
        call.depth() + 1,
    )?;
    if !overridden {
        call.write_field(receiver, &drawable_tint_list_field(), tint);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Drawable.java#setTintMode
fn drawable_set_tint_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, mode]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) || !is_nullable_object_like(call, mode) {
        return Ok(None);
    }
    let stored = match mode {
        DexValue::Int(0) | DexValue::Null => DexValue::Null,
        other => other.clone(),
    };
    if !call.write_field(receiver, &drawable_tint_mode_field(), stored) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn drawable_set_visible(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_set_visible(invocation)
        .map(DexExecutionResult::Int))
}

fn drawable_callback_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        type_descriptor: "Landroid/graphics/drawable/Drawable$Callback;".to_owned(),
        name: "mCallback".to_owned(),
    }
}

// cite: frameworks-base Drawable.java#setCallback
fn drawable_set_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, callback]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) || !is_nullable_object_like(call, callback) {
        return Ok(None);
    }
    let stored = match callback {
        DexValue::Int(0) | DexValue::Null => DexValue::Null,
        other => other.clone(),
    };
    if !call.write_field(receiver, &drawable_callback_field(), stored) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Drawable.java#getCallback
fn drawable_get_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let value = call
        .read_field(receiver, &drawable_callback_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn bitmap_drawable_get_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .bitmap_drawable_get_bitmap(invocation)
        .map(DexExecutionResult::Value))
}

fn color_drawable_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(color) = args[1] else {
        return Ok(None);
    };
    if !call.write_field(
        &args[0],
        &color_drawable_color_field(),
        DexValue::Int(color),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn ripple_drawable_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4
        || !call.value_is_object_like(&args[0])
        || !is_nullable_object_like(call, &args[1])
        || !is_nullable_object_like(call, &args[2])
        || !is_nullable_object_like(call, &args[3])
    {
        return Ok(None);
    }
    if !call.write_field(&args[0], &ripple_drawable_color_field(), args[1].clone())
        || !call.write_field(&args[0], &ripple_drawable_content_field(), args[2].clone())
        || !call.write_field(&args[0], &ripple_drawable_mask_field(), args[3].clone())
        || !call.write_field(&args[0], &ripple_drawable_radius_field(), DexValue::Int(-1))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn ripple_drawable_get_radius(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let value = match call.read_field(&args[0], &ripple_drawable_radius_field()) {
        Some(DexValue::Int(radius)) => radius,
        Some(_) => return Ok(None),
        None => -1,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn ripple_drawable_set_radius(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(radius) = args[1] else {
        return Ok(None);
    };
    if !call.write_field(
        &args[0],
        &ripple_drawable_radius_field(),
        DexValue::Int(radius),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn ripple_drawable_set_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !is_nullable_object_like(call, &args[1])
    {
        return Ok(None);
    }
    if !call.write_field(&args[0], &ripple_drawable_color_field(), args[1].clone()) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}
