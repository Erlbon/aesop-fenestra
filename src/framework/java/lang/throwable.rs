use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

pub(crate) const THROWABLE_INIT_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: throwable_init_message,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        handler: throwable_init_message_and_cause,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Throwable;)V",
        handler: throwable_init_cause,
    },
];

const THROWABLE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: throwable_init_message,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        handler: throwable_init_message_and_cause,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Throwable;)V",
        handler: throwable_init_cause,
    },
    MethodSpec {
        name: "getMessage",
        proto: "()Ljava/lang/String;",
        handler: throwable_get_message,
    },
    MethodSpec {
        name: "getLocalizedMessage",
        proto: "()Ljava/lang/String;",
        handler: throwable_get_localized_message,
    },
    MethodSpec {
        name: "getCause",
        proto: "()Ljava/lang/Throwable;",
        handler: throwable_get_cause,
    },
    MethodSpec {
        name: "printStackTrace",
        proto: "()V",
        handler: throwable_print_stack_trace,
    },
    MethodSpec {
        name: "initCause",
        proto: "(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
        handler: throwable_set_cause,
    },
    MethodSpec {
        name: "addSuppressed",
        proto: "(Ljava/lang/Throwable;)V",
        handler: throwable_add_suppressed,
    },
    MethodSpec {
        name: "getSuppressed",
        proto: "()[Ljava/lang/Throwable;",
        handler: throwable_get_suppressed,
    },
    MethodSpec {
        name: "getStackTrace",
        proto: "()[Ljava/lang/StackTraceElement;",
        handler: throwable_get_stack_trace,
    },
    MethodSpec {
        name: "setStackTrace",
        proto: "([Ljava/lang/StackTraceElement;)V",
        handler: void_noop,
    },
];

// cite: libcore Throwable.java#Throwable
// cite: libcore Exception.java#Exception
// cite: libcore RuntimeException.java#RuntimeException
// cite: libcore Error.java#Error
// cite: libcore IllegalArgumentException.java#IllegalArgumentException
// cite: libcore NumberFormatException.java#NumberFormatException
// cite: libcore IllegalStateException.java#IllegalStateException
// cite: libcore NullPointerException.java#NullPointerException
// cite: libcore UnsupportedOperationException.java#UnsupportedOperationException
// cite: libcore IndexOutOfBoundsException.java#IndexOutOfBoundsException
// cite: libcore ArrayIndexOutOfBoundsException.java#ArrayIndexOutOfBoundsException
// cite: libcore LinkageError.java#LinkageError
// cite: libcore UnsatisfiedLinkError.java#UnsatisfiedLinkError
// cite: libcore ClassCastException.java#ClassCastException
// cite: libcore SecurityException.java#SecurityException
// cite: libcore ReflectiveOperationException.java#ReflectiveOperationException
// cite: libcore InstantiationException.java#InstantiationException
// cite: libcore NoSuchFieldException.java#NoSuchFieldException
// cite: libcore IllegalAccessException.java#IllegalAccessException
// cite: libcore ClassNotFoundException.java#ClassNotFoundException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Throwable;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Exception;",
        superclass: Some("Ljava/lang/Throwable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/RuntimeException;",
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Error;",
        superclass: Some("Ljava/lang/Throwable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/LinkageError;",
        superclass: Some("Ljava/lang/Error;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/UnsatisfiedLinkError;",
        superclass: Some("Ljava/lang/LinkageError;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/IllegalArgumentException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/NumberFormatException;",
        superclass: Some("Ljava/lang/IllegalArgumentException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/IllegalStateException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/NullPointerException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/UnsupportedOperationException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/IndexOutOfBoundsException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ArrayIndexOutOfBoundsException;",
        superclass: Some("Ljava/lang/IndexOutOfBoundsException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ClassCastException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/SecurityException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ReflectiveOperationException;",
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/NoSuchFieldException;",
        superclass: Some("Ljava/lang/ReflectiveOperationException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore InvocationTargetException.java#InvocationTargetException, getTargetException, getCause
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/InvocationTargetException;",
        superclass: Some("Ljava/lang/ReflectiveOperationException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore UndeclaredThrowableException.java#UndeclaredThrowableException, getUndeclaredThrowable, getCause
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/UndeclaredThrowableException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/InstantiationException;",
        superclass: Some("Ljava/lang/ReflectiveOperationException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/IllegalAccessException;",
        superclass: Some("Ljava/lang/ReflectiveOperationException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ClassNotFoundException;",
        superclass: Some("Ljava/lang/ReflectiveOperationException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn throwable_init_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_throwable_message(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn throwable_init_message_and_cause(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call
            .vm()
            .initialize_throwable_message_and_cause(invocation)
            .is_none()
        {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn throwable_init_cause(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_throwable_cause(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn throwable_get_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Throwable.java#getMessage
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let field = crate::dex::DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };
    let value = call
        .read_field(receiver, &field)
        .unwrap_or(crate::dex_interpreter::DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn throwable_get_localized_message(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Throwable.java#getLocalizedMessage
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let message = call.vm().dispatch_object_value_method(
        &receiver,
        "getMessage",
        crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
        Vec::new(),
        "Throwable.getLocalizedMessage",
        call.depth() + 1,
    )?;
    Ok(Some(DexExecutionResult::Value(message)))
}

fn throwable_get_cause(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Throwable.java#getCause
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let value = call
        .read_field(
            receiver,
            &crate::framework::java::lang::core_impl::throwable_cause_field(),
        )
        .unwrap_or(crate::dex_interpreter::DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn throwable_print_stack_trace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().throwable_print_stack_trace(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn throwable_set_cause(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .throwable_init_cause(invocation)
        .map(DexExecutionResult::Value))
}

fn throwable_add_suppressed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().throwable_add_suppressed(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn throwable_get_suppressed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .throwable_get_suppressed(invocation)
        .map(DexExecutionResult::Value))
}

fn throwable_get_stack_trace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Throwable.java#getStackTrace
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .allocate_filled_array("[Ljava/lang/StackTraceElement;".to_owned(), Vec::new()),
    )))
}
