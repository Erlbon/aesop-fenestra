use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec};

type Handler = fn(&mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>>;

const fn method(name: &'static str, proto: &'static str, handler: Handler) -> MethodSpec {
    MethodSpec {
        name,
        proto,
        handler,
    }
}

// cite: frameworks-base AndroidPrintStream.java#AndroidPrintStream
// cite: frameworks-base LoggingPrintStream.java#checkError, close, flush, format, printf, print, println, append, write
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Lcom/android/internal/os/AndroidPrintStream;",
    superclass: Some("Ljava/io/PrintStream;"),
    interfaces: &[],
    modifiers: 0,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        method("checkError", "()Z", no_error),
        method("close", "()V", drop_text),
        method("flush", "()V", drop_text),
        method("write", "(I)V", drop_text),
        method("write", "([B)V", drop_text),
        method("write", "([BII)V", drop_text),
        method("print", "([C)V", drop_text),
        method("print", "(C)V", drop_text),
        method("print", "(D)V", drop_text),
        method("print", "(F)V", drop_text),
        method("print", "(I)V", drop_text),
        method("print", "(J)V", drop_text),
        method("print", "(Ljava/lang/Object;)V", drop_text),
        method("print", "(Ljava/lang/String;)V", drop_text),
        method("print", "(Z)V", drop_text),
        method("println", "()V", drop_text),
        method("println", "([C)V", drop_text),
        method("println", "(C)V", drop_text),
        method("println", "(D)V", drop_text),
        method("println", "(F)V", drop_text),
        method("println", "(I)V", drop_text),
        method("println", "(J)V", drop_text),
        method("println", "(Ljava/lang/Object;)V", drop_text),
        method("println", "(Ljava/lang/String;)V", drop_text),
        method("println", "(Z)V", drop_text),
        method(
            "format",
            "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;",
            this_stream,
        ),
        method(
            "format",
            "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;",
            this_stream,
        ),
        method(
            "printf",
            "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;",
            this_stream,
        ),
        method(
            "printf",
            "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;",
            this_stream,
        ),
        method("append", "(C)Ljava/io/PrintStream;", this_stream),
        method(
            "append",
            "(Ljava/lang/CharSequence;)Ljava/io/PrintStream;",
            this_stream,
        ),
        method(
            "append",
            "(Ljava/lang/CharSequence;II)Ljava/io/PrintStream;",
            this_stream,
        ),
    ],
}];

fn drop_text(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn no_error(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn this_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).cloned().map(DexExecutionResult::Value))
}
