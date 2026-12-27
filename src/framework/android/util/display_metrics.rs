use crate::dex_interpreter::DexValue;
use crate::framework::{FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, ACC_PUBLIC};

pub(crate) const BOOTSTRAP_DISPLAY_DENSITY: f32 = 1.0;
pub(crate) const BOOTSTRAP_DISPLAY_DENSITY_DPI: i32 = 160;

// cite: frameworks-base DisplayMetrics.java#DisplayMetrics, setToDefaults
// cite: frameworks-base ResourcesManager.java#getDisplayMetrics
// cite: frameworks-base DisplayInfo.java#getAppMetrics, getMetricsWithSize
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/DisplayMetrics;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[
        InstanceFieldSpec {
            name: "density",
            type_descriptor: "F",
            default: default_density,
            writable: true,
        },
        InstanceFieldSpec {
            name: "scaledDensity",
            type_descriptor: "F",
            default: default_density,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatDensity",
            type_descriptor: "F",
            default: default_density,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatScaledDensity",
            type_descriptor: "F",
            default: default_density,
            writable: true,
        },
        InstanceFieldSpec {
            name: "xdpi",
            type_descriptor: "F",
            default: default_dpi_float,
            writable: true,
        },
        InstanceFieldSpec {
            name: "ydpi",
            type_descriptor: "F",
            default: default_dpi_float,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatXdpi",
            type_descriptor: "F",
            default: default_dpi_float,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatYdpi",
            type_descriptor: "F",
            default: default_dpi_float,
            writable: true,
        },
        InstanceFieldSpec {
            name: "densityDpi",
            type_descriptor: "I",
            default: default_dpi_int,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatDensityDpi",
            type_descriptor: "I",
            default: default_dpi_int,
            writable: true,
        },
        InstanceFieldSpec {
            name: "widthPixels",
            type_descriptor: "I",
            default: default_width_pixels,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatWidthPixels",
            type_descriptor: "I",
            default: default_width_pixels,
            writable: true,
        },
        InstanceFieldSpec {
            name: "heightPixels",
            type_descriptor: "I",
            default: default_height_pixels,
            writable: true,
        },
        InstanceFieldSpec {
            name: "noncompatHeightPixels",
            type_descriptor: "I",
            default: default_height_pixels,
            writable: true,
        },
    ],
    methods: &[],
}];

fn is_system_metrics(object: &DexValue) -> bool {
    matches!(
        object,
        DexValue::Reference(reference)
            if reference.as_ref() == "Landroid/util/DisplayMetrics;.bootstrap"
    )
}

fn default_density(_ctx: &FrameworkFieldContext<'_>, object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Float(if is_system_metrics(object) {
        BOOTSTRAP_DISPLAY_DENSITY
    } else {
        0.0
    }))
}

fn default_dpi_float(_ctx: &FrameworkFieldContext<'_>, object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Float(if is_system_metrics(object) {
        BOOTSTRAP_DISPLAY_DENSITY_DPI as f32
    } else {
        0.0
    }))
}

fn default_dpi_int(_ctx: &FrameworkFieldContext<'_>, object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(if is_system_metrics(object) {
        BOOTSTRAP_DISPLAY_DENSITY_DPI
    } else {
        0
    }))
}

fn default_width_pixels(ctx: &FrameworkFieldContext<'_>, object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(if is_system_metrics(object) {
        ctx.display_size().width_i32()
    } else {
        0
    }))
}

fn default_height_pixels(ctx: &FrameworkFieldContext<'_>, object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(if is_system_metrics(object) {
        ctx.display_size().height_i32()
    } else {
        0
    }))
}
