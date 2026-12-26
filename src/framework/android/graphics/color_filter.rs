use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ENUM, ACC_FINAL,
    ACC_PUBLIC,
};

const PORTER_DUFF_MODES: &[&str] = &[
    "CLEAR", "SRC", "DST", "SRC_OVER", "DST_OVER", "SRC_IN", "DST_IN", "SRC_OUT", "DST_OUT",
    "SRC_ATOP", "DST_ATOP", "XOR", "DARKEN", "LIGHTEN", "MULTIPLY", "SCREEN", "ADD", "OVERLAY",
];

// cite: frameworks-base ColorFilter.java#ColorFilter
// cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
// cite: frameworks-base PorterDuffColorFilter.java#PorterDuffColorFilter
// cite: frameworks-base Xfermode.java#Xfermode
// cite: frameworks-base PorterDuff.java#Mode
// cite: frameworks-base PorterDuffXfermode.java#PorterDuffXfermode
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/ColorFilter;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/BlendModeColorFilter;",
        superclass: Some("Landroid/graphics/ColorFilter;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
            MethodSpec {
                name: "<init>",
                proto: "(ILandroid/graphics/BlendMode;)V",
                handler: blend_mode_init,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/PorterDuffColorFilter;",
        superclass: Some("Landroid/graphics/ColorFilter;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PorterDuffColorFilter.java#PorterDuffColorFilter, getColor, getMode, equals, hashCode
            MethodSpec {
                name: "<init>",
                proto: "(ILandroid/graphics/PorterDuff$Mode;)V",
                handler: porter_duff_color_filter_init,
            },
            MethodSpec {
                name: "getColor",
                proto: "()I",
                handler: porter_duff_color_filter_get_color,
            },
            MethodSpec {
                name: "getMode",
                proto: "()Landroid/graphics/PorterDuff$Mode;",
                handler: porter_duff_color_filter_get_mode,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: porter_duff_color_filter_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: porter_duff_color_filter_hash_code,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Xfermode;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Xfermode.java#Xfermode
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: xfermode_init,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/PorterDuff$Mode;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: PORTER_DUFF_MODES,
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PorterDuff.java#Mode
            MethodSpec {
                name: "values",
                proto: "()[Landroid/graphics/PorterDuff$Mode;",
                handler: porter_duff_mode_values,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/PorterDuffXfermode;",
        superclass: Some("Landroid/graphics/Xfermode;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PorterDuffXfermode.java#PorterDuffXfermode
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/PorterDuff$Mode;)V",
                handler: porter_duff_xfermode_init,
            },
        ],
    },
];

fn blend_mode_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .blend_mode_color_filter_init(invocation)
        .map(|()| DexExecutionResult::Void))
}

pub(crate) fn porter_duff_color_filter_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/PorterDuffColorFilter;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mColor".to_owned(),
    }
}

pub(crate) fn porter_duff_color_filter_mode_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/PorterDuffColorFilter;".to_owned(),
        type_descriptor: "Landroid/graphics/PorterDuff$Mode;".to_owned(),
        name: "mMode".to_owned(),
    }
}

// cite: frameworks-base PorterDuffColorFilter.java#PorterDuffColorFilter
fn porter_duff_color_filter_init(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(color), mode]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let color = *color;
    let mode = mode.clone();
    call.write_field(
        &receiver,
        &porter_duff_color_filter_color_field(),
        DexValue::Int(color),
    );
    call.write_field(&receiver, &porter_duff_color_filter_mode_field(), mode);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PorterDuffColorFilter.java#equals
fn porter_duff_color_filter_equals(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    if receiver == other {
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    if matches!(other, DexValue::Null)
        || call.value_class_descriptor(other) != Some("Landroid/graphics/PorterDuffColorFilter;")
    {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let c1 = call.read_field(receiver, &porter_duff_color_filter_color_field());
    let c2 = call.read_field(other, &porter_duff_color_filter_color_field());
    let m1 = call.read_field(receiver, &porter_duff_color_filter_mode_field());
    let m2 = call.read_field(other, &porter_duff_color_filter_mode_field());
    Ok(Some(DexExecutionResult::Int(i32::from(
        c1 == c2 && m1 == m2,
    ))))
}

// cite: frameworks-base PorterDuffColorFilter.java#hashCode
fn porter_duff_color_filter_hash_code(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let color = match call.read_field(receiver, &porter_duff_color_filter_color_field()) {
        Some(DexValue::Int(c)) => c,
        _ => 0,
    };
    let mode_hash = match call.read_field(receiver, &porter_duff_color_filter_mode_field()) {
        Some(DexValue::Reference(r)) => {
            let name = r.rsplit('.').next().unwrap_or(r.as_ref());
            PORTER_DUFF_MODES
                .iter()
                .position(|&m| m == name)
                .map_or(0, |i| i as i32 + 1)
        }
        _ => 0,
    };
    let hash = 31i32.wrapping_mul(mode_hash).wrapping_add(color);
    Ok(Some(DexExecutionResult::Int(hash)))
}

// cite: frameworks-base PorterDuffColorFilter.java#getColor
fn porter_duff_color_filter_get_color(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let color = match call.read_field(&receiver, &porter_duff_color_filter_color_field()) {
        Some(DexValue::Int(c)) => c,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(color)))
}

// cite: frameworks-base PorterDuffColorFilter.java#getMode
fn porter_duff_color_filter_get_mode(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let mode = call
        .read_field(&receiver, &porter_duff_color_filter_mode_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(mode)))
}

// cite: frameworks-base Xfermode.java#Xfermode
fn xfermode_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PorterDuff.java#Mode
fn porter_duff_mode_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let elements = PORTER_DUFF_MODES
        .iter()
        .map(|name| {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/graphics/PorterDuff$Mode;.{name}"
            )))
        })
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .allocate_filled_array("[Landroid/graphics/PorterDuff$Mode;".to_owned(), elements),
    )))
}

// cite: frameworks-base PorterDuffXfermode.java#PorterDuffXfermode
fn porter_duff_xfermode_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, mode]) = call.args() else {
        return Ok(None);
    };
    if matches!(mode, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let receiver = receiver.clone();
    let mode = mode.clone();
    call.write_field(&receiver, &porter_duff_xfermode_mode_field(), mode);
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn porter_duff_xfermode_mode_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/PorterDuffXfermode;".to_owned(),
        name: "mode".to_owned(),
        type_descriptor: "Landroid/graphics/PorterDuff$Mode;".to_owned(),
    }
}

// cite: frameworks-base BlendMode.java#fromValue
// cite: frameworks-base PorterDuff.java#Mode
pub(crate) fn blend_mode_of_porter_duff(mode: &DexValue) -> DexValue {
    let DexValue::Reference(reference) = mode else {
        return mode.clone();
    };
    let Some(name) = reference.strip_prefix("Landroid/graphics/PorterDuff$Mode;.") else {
        return mode.clone();
    };
    let name = match name {
        "MULTIPLY" => "MODULATE",
        "ADD" => "PLUS",
        name => name,
    };
    DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/BlendMode;.{name}"
    )))
}
