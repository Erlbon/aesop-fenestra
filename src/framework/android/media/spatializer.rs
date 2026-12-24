use super::noop_void;
use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base Spatializer.java#SPATIALIZER_IMMERSIVE_LEVEL_NONE
const IMMERSIVE_LEVEL_NONE: i32 = 0;

// cite: frameworks-base Spatializer.java#Spatializer
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/media/Spatializer;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Spatializer.java#getImmersiveAudioLevel
        MethodSpec {
            name: "getImmersiveAudioLevel",
            proto: "()I",
            handler: immersive_audio_level,
        },
        // cite: frameworks-base Spatializer.java#isAvailable, isEnabled
        MethodSpec {
            name: "isAvailable",
            proto: "()Z",
            handler: return_false,
        },
        MethodSpec {
            name: "isEnabled",
            proto: "()Z",
            handler: return_false,
        },
        // cite: frameworks-base Spatializer.java#addOnSpatializerStateChangedListener, removeOnSpatializerStateChangedListener
        MethodSpec {
            name: "addOnSpatializerStateChangedListener",
            proto: "(Ljava/util/concurrent/Executor;Landroid/media/Spatializer$OnSpatializerStateChangedListener;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "removeOnSpatializerStateChangedListener",
            proto: "(Landroid/media/Spatializer$OnSpatializerStateChangedListener;)V",
            handler: noop_void,
        },
    ],
}];

fn immersive_audio_level(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(IMMERSIVE_LEVEL_NONE)))
}

fn return_false(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}
