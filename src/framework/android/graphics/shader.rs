use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ENUM, ACC_FINAL,
    ACC_PUBLIC,
};

// cite: frameworks-base Shader.java#Shader, TileMode
// cite: frameworks-base LinearGradient.java#LinearGradient
// cite: frameworks-base RadialGradient.java#RadialGradient
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Shader;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Shader.java#Shader
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base Shader.java#setLocalMatrix
            MethodSpec {
                name: "setLocalMatrix",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Shader$TileMode;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["CLAMP", "REPEAT", "MIRROR", "DECAL"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/LinearGradient;",
        superclass: Some("Landroid/graphics/Shader;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base LinearGradient.java#LinearGradient
            MethodSpec {
                name: "<init>",
                proto: "(FFFF[I[FLandroid/graphics/Shader$TileMode;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(FFFF[J[FLandroid/graphics/Shader$TileMode;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(FFFFIILandroid/graphics/Shader$TileMode;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/RadialGradient;",
        superclass: Some("Landroid/graphics/Shader;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base RadialGradient.java#RadialGradient
            MethodSpec {
                name: "<init>",
                proto: "(FFF[I[FLandroid/graphics/Shader$TileMode;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(FFFIILandroid/graphics/Shader$TileMode;)V",
                handler: noop_void,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
