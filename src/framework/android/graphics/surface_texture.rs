use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base SurfaceTexture.java#SurfaceTexture, setOnFrameAvailableListener, release
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/SurfaceTexture;",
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
            proto: "(I)V",
            handler: accepted,
        },
        MethodSpec {
            name: "setOnFrameAvailableListener",
            proto: "(Landroid/graphics/SurfaceTexture$OnFrameAvailableListener;)V",
            handler: accepted,
        },
        MethodSpec {
            name: "release",
            proto: "()V",
            handler: accepted,
        },
    ],
}];

fn accepted(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
