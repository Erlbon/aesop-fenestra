use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_PUBLIC,
};

const HANDLER: &str = "Ljava/util/logging/Handler;";

// cite: libcore LogManager.java#readConfiguration
pub(crate) const LOGGING_PROPERTIES_NAME: &str = "java/util/logging/logging.properties";
pub(crate) const LOGGING_PROPERTIES: &[u8] =
    b"handlers=com.android.internal.logging.AndroidHandler\n.level=INFO\n";

// cite: frameworks-base AndroidHandler.java#AndroidHandler, publish, close, flush
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Lcom/android/internal/logging/AndroidHandler;",
    superclass: Some(HANDLER),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init,
        },
        MethodSpec {
            name: "publish",
            proto: "(Ljava/util/logging/LogRecord;)V",
            handler: drop_record,
        },
        MethodSpec {
            name: "flush",
            proto: "()V",
            handler: drop_record,
        },
        MethodSpec {
            name: "close",
            proto: "()V",
            handler: drop_record,
        },
    ],
}];

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    call.vm()
        .construct_java_object(HANDLER, receiver, &[], &[], call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn drop_record(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
