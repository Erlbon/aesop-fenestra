use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::content::res::impls::bitmap_drawable_bitmap_field;
use crate::framework::android::view::impls::helpers::image_view_drawable_field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base ImageView.java#ImageView, ScaleType
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/ImageView;",
        superclass: Some("Landroid/view/View;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ImageView.java#ImageView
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
            // cite: frameworks-base ImageView.java#setAdjustViewBounds
            MethodSpec {
                name: "setAdjustViewBounds",
                proto: "(Z)V",
                handler: set_adjust_view_bounds,
            },
            // cite: frameworks-base ImageView.java#setMaxWidth
            MethodSpec {
                name: "setMaxWidth",
                proto: "(I)V",
                handler: set_max_width,
            },
            // cite: frameworks-base ImageView.java#setMaxHeight
            MethodSpec {
                name: "setMaxHeight",
                proto: "(I)V",
                handler: set_max_height,
            },
            // cite: frameworks-base ImageView.java#setScaleType
            MethodSpec {
                name: "setScaleType",
                proto: "(Landroid/widget/ImageView$ScaleType;)V",
                handler: set_scale_type,
            },
            // cite: frameworks-base ImageView.java#setVisibility
            MethodSpec {
                name: "setVisibility",
                proto: "(I)V",
                handler: set_visibility,
            },
            // cite: frameworks-base ImageView.java#setImageResource
            MethodSpec {
                name: "setImageResource",
                proto: "(I)V",
                handler: set_image_resource,
            },
            // cite: frameworks-base ImageView.java#setImageDrawable
            MethodSpec {
                name: "setImageDrawable",
                proto: "(Landroid/graphics/drawable/Drawable;)V",
                handler: set_image_drawable,
            },
            // cite: frameworks-base ImageView.java#setImageBitmap, mRecycleableBitmapDrawable
            MethodSpec {
                name: "setImageBitmap",
                proto: "(Landroid/graphics/Bitmap;)V",
                handler: set_image_bitmap,
            },
            // cite: frameworks-base ImageView.java#getDrawable
            MethodSpec {
                name: "getDrawable",
                proto: "()Landroid/graphics/drawable/Drawable;",
                handler: get_drawable,
            },
            // cite: frameworks-base ImageView.java#setImageTintList
            MethodSpec {
                name: "setImageTintList",
                proto: "(Landroid/content/res/ColorStateList;)V",
                handler: set_image_tint_list,
            },
            // cite: frameworks-base ImageView.java#getImageTintList
            MethodSpec {
                name: "getImageTintList",
                proto: "()Landroid/content/res/ColorStateList;",
                handler: get_image_tint_list,
            },
            // cite: frameworks-base ImageView.java#setImageTintMode
            MethodSpec {
                name: "setImageTintMode",
                proto: "(Landroid/graphics/PorterDuff$Mode;)V",
                handler: set_image_tint_mode,
            },
            // cite: frameworks-base ImageView.java#getImageTintMode
            MethodSpec {
                name: "getImageTintMode",
                proto: "()Landroid/graphics/PorterDuff$Mode;",
                handler: get_image_tint_mode,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/ImageView$ScaleType;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "MATRIX",
            "FIT_XY",
            "FIT_START",
            "FIT_CENTER",
            "FIT_END",
            "CENTER",
            "CENTER_CROP",
            "CENTER_INSIDE",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn adjust_view_bounds_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ImageView;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "adjustViewBounds".to_owned(),
    }
}

fn max_width_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ImageView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "maxWidth".to_owned(),
    }
}

fn max_height_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ImageView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "maxHeight".to_owned(),
    }
}

fn scale_type_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ImageView;".to_owned(),
        type_descriptor: "Landroid/widget/ImageView$ScaleType;".to_owned(),
        name: "scaleType".to_owned(),
    }
}

fn set_adjust_view_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(value) = args[1] else {
        return Ok(None);
    };
    call.write_field(&args[0], &adjust_view_bounds_field(), DexValue::Int(value));
    Ok(Some(DexExecutionResult::Void))
}

fn set_max_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(value) = args[1] else {
        return Ok(None);
    };
    call.write_field(&args[0], &max_width_field(), DexValue::Int(value));
    Ok(Some(DexExecutionResult::Void))
}

fn set_max_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(value) = args[1] else {
        return Ok(None);
    };
    call.write_field(&args[0], &max_height_field(), DexValue::Int(value));
    Ok(Some(DexExecutionResult::Void))
}

fn set_scale_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let field = scale_type_field();
    let changed = call.read_field(&args[0], &field) != Some(args[1].clone());
    call.write_field(&args[0], &field, args[1].clone());
    if changed {
        call.view_mut().request_layout_traversal();
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_visibility(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_visibility(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_image_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_image_view_resource(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_image_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_image_view_drawable(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base ImageView.java#setImageBitmap
// cite: frameworks-base BitmapDrawable.java#BitmapDrawable
fn set_image_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view, DexValue::Null | DexValue::Int(0)]) = call.args() else {
        return Ok(None);
    };
    let drawable = call.alloc_object("Landroid/graphics/drawable/BitmapDrawable;");
    call.write_field(&drawable, &bitmap_drawable_bitmap_field(), DexValue::Null);
    call.write_field(view, &image_view_drawable_field(), drawable);
    Ok(Some(DexExecutionResult::Void))
}

fn get_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_image_view_drawable(invocation)
        .map(DexExecutionResult::Value))
}

fn set_image_tint_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_image_view_tint_list(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_image_tint_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_image_view_tint_list(invocation)
        .map(DexExecutionResult::Value))
}

fn set_image_tint_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_image_view_tint_mode(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_image_tint_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_image_view_tint_mode(invocation)
        .map(DexExecutionResult::Value))
}
