use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::{descriptor_to_java_name, dex_proto};
use crate::framework::java::lang::core_impl::throwable_detail_message_field;
use crate::framework::java::lang::floating_decimal::{java_double_to_string, java_float_to_string};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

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

pub(crate) const MESSAGE_INIT_METHODS: &[MethodSpec] = THROWABLE_INIT_METHODS.split_at(2).0;

const DEFAULT_INIT_METHODS: &[MethodSpec] = THROWABLE_INIT_METHODS.split_at(1).0;

const INDEX_INIT_METHODS: &[MethodSpec] = &[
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
        proto: "(I)V",
        handler: index_exception_init,
    },
];

const ASSERTION_ERROR_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Object;)V",
        handler: assertion_error_init_object,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Z)V",
        handler: assertion_error_init_primitive,
    },
    MethodSpec {
        name: "<init>",
        proto: "(C)V",
        handler: assertion_error_init_primitive,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: assertion_error_init_primitive,
    },
    MethodSpec {
        name: "<init>",
        proto: "(J)V",
        handler: assertion_error_init_primitive,
    },
    MethodSpec {
        name: "<init>",
        proto: "(F)V",
        handler: assertion_error_init_primitive,
    },
    MethodSpec {
        name: "<init>",
        proto: "(D)V",
        handler: assertion_error_init_primitive,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        handler: throwable_init_message_and_cause,
    },
];

const EXCEPTION_IN_INITIALIZER_ERROR_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Throwable;)V",
        handler: throwable_init_target,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: throwable_init_message,
    },
    MethodSpec {
        name: "getException",
        proto: "()Ljava/lang/Throwable;",
        handler: throwable_get_cause,
    },
    MethodSpec {
        name: "getCause",
        proto: "()Ljava/lang/Throwable;",
        handler: throwable_get_cause,
    },
];

const INVOCATION_TARGET_EXCEPTION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Throwable;)V",
        handler: throwable_init_target,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Throwable;Ljava/lang/String;)V",
        handler: throwable_init_target_and_message,
    },
    MethodSpec {
        name: "getTargetException",
        proto: "()Ljava/lang/Throwable;",
        handler: throwable_get_cause,
    },
    MethodSpec {
        name: "getCause",
        proto: "()Ljava/lang/Throwable;",
        handler: throwable_get_cause,
    },
];

const STACK_TRACE_ELEMENT_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)V",
        handler: stack_trace_element_init,
    },
    MethodSpec {
        name: "getClassName",
        proto: "()Ljava/lang/String;",
        handler: stack_trace_element_get_class_name,
    },
    MethodSpec {
        name: "getMethodName",
        proto: "()Ljava/lang/String;",
        handler: stack_trace_element_get_method_name,
    },
    MethodSpec {
        name: "getFileName",
        proto: "()Ljava/lang/String;",
        handler: stack_trace_element_get_file_name,
    },
    MethodSpec {
        name: "getLineNumber",
        proto: "()I",
        handler: stack_trace_element_get_line_number,
    },
];

const THROWABLE_METHODS: &[MethodSpec] = &[
    // cite: libcore Throwable.java#toString, printStackTrace
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: throwable_to_string,
    },
    MethodSpec {
        name: "printStackTrace",
        proto: "(Ljava/io/PrintWriter;)V",
        handler: throwable_print_stack_trace_to_writer,
    },
    MethodSpec {
        name: "printStackTrace",
        proto: "(Ljava/io/PrintStream;)V",
        handler: throwable_print_stack_trace_to_writer,
    },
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

pub(crate) const fn throwable_class(
    descriptor: &'static str,
    superclass: &'static str,
    methods: &'static [MethodSpec],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods,
    }
}

const EXCEPTION: &str = "Ljava/lang/Exception;";
const RUNTIME_EXCEPTION: &str = "Ljava/lang/RuntimeException;";
const ERROR: &str = "Ljava/lang/Error;";
const LINKAGE_ERROR: &str = "Ljava/lang/LinkageError;";
const VIRTUAL_MACHINE_ERROR: &str = "Ljava/lang/VirtualMachineError;";
const INCOMPATIBLE_CLASS_CHANGE_ERROR: &str = "Ljava/lang/IncompatibleClassChangeError;";

// cite: libcore ArithmeticException.java#ArithmeticException
// cite: libcore ArrayStoreException.java#ArrayStoreException
// cite: libcore AssertionError.java#AssertionError
// cite: libcore CloneNotSupportedException.java#CloneNotSupportedException
// cite: libcore ExceptionInInitializerError.java#ExceptionInInitializerError, getException, getCause
// cite: libcore IllegalAccessError.java#IllegalAccessError
// cite: libcore IllegalMonitorStateException.java#IllegalMonitorStateException
// cite: libcore IllegalThreadStateException.java#IllegalThreadStateException
// cite: libcore IncompatibleClassChangeError.java#IncompatibleClassChangeError
// cite: libcore InternalError.java#InternalError
// cite: libcore InterruptedException.java#InterruptedException
// cite: libcore NegativeArraySizeException.java#NegativeArraySizeException
// cite: libcore NoSuchFieldError.java#NoSuchFieldError
// cite: libcore NoSuchMethodException.java#NoSuchMethodException
// cite: libcore OutOfMemoryError.java#OutOfMemoryError
// cite: libcore StringIndexOutOfBoundsException.java#StringIndexOutOfBoundsException
// cite: libcore ThreadDeath.java#ThreadDeath
// cite: libcore VirtualMachineError.java#VirtualMachineError
// cite: libcore StackTraceElement.java#StackTraceElement, getClassName, getMethodName, getFileName, getLineNumber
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
        methods: INDEX_INIT_METHODS,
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
        methods: INVOCATION_TARGET_EXCEPTION_METHODS,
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
    throwable_class(
        "Ljava/lang/ArithmeticException;",
        RUNTIME_EXCEPTION,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/ArrayStoreException;",
        RUNTIME_EXCEPTION,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class("Ljava/lang/AssertionError;", ERROR, ASSERTION_ERROR_METHODS),
    throwable_class(
        "Ljava/lang/CloneNotSupportedException;",
        EXCEPTION,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/ExceptionInInitializerError;",
        LINKAGE_ERROR,
        EXCEPTION_IN_INITIALIZER_ERROR_METHODS,
    ),
    throwable_class(
        INCOMPATIBLE_CLASS_CHANGE_ERROR,
        LINKAGE_ERROR,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/IllegalAccessError;",
        INCOMPATIBLE_CLASS_CHANGE_ERROR,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/NoSuchFieldError;",
        INCOMPATIBLE_CLASS_CHANGE_ERROR,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/IllegalMonitorStateException;",
        RUNTIME_EXCEPTION,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/IllegalThreadStateException;",
        "Ljava/lang/IllegalArgumentException;",
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(VIRTUAL_MACHINE_ERROR, ERROR, THROWABLE_INIT_METHODS),
    throwable_class(
        "Ljava/lang/InternalError;",
        VIRTUAL_MACHINE_ERROR,
        THROWABLE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/OutOfMemoryError;",
        VIRTUAL_MACHINE_ERROR,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/InterruptedException;",
        EXCEPTION,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/NegativeArraySizeException;",
        RUNTIME_EXCEPTION,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/NoSuchMethodException;",
        "Ljava/lang/ReflectiveOperationException;",
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/StringIndexOutOfBoundsException;",
        "Ljava/lang/IndexOutOfBoundsException;",
        INDEX_INIT_METHODS,
    ),
    throwable_class("Ljava/lang/ThreadDeath;", ERROR, DEFAULT_INIT_METHODS),
    // cite: libcore NoClassDefFoundError.java#NoClassDefFoundError
    // cite: libcore UnknownError.java#UnknownError
    throwable_class(
        "Ljava/lang/NoClassDefFoundError;",
        LINKAGE_ERROR,
        MESSAGE_INIT_METHODS,
    ),
    throwable_class(
        "Ljava/lang/UnknownError;",
        VIRTUAL_MACHINE_ERROR,
        MESSAGE_INIT_METHODS,
    ),
    FrameworkClassSpec {
        descriptor: "Ljava/lang/StackTraceElement;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STACK_TRACE_ELEMENT_METHODS,
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn throwable_init_message(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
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

pub(crate) fn throwable_init_target(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_throwable_cause(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Throwable.java#Throwable
fn throwable_init_cause(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, cause]) = call.args() else {
        return Ok(None);
    };
    if call.value_is_object_like(cause) {
        let message = call.vm().string_value_of_object(cause, call.depth() + 1)?;
        write_detail_message(call, receiver, &message);
    }
    throwable_init_target(call)
}

fn write_detail_message(call: &FrameworkCall<'_>, receiver: &DexValue, message: &str) {
    call.write_field(
        receiver,
        &throwable_detail_message_field(),
        DexValue::String(message.into()),
    );
}

// cite: libcore InvocationTargetException.java#InvocationTargetException
fn throwable_init_target_and_message(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, target, message]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &throwable_detail_message_field(), message.clone());
    call.write_field(
        receiver,
        &crate::framework::java::lang::core_impl::throwable_cause_field(),
        target.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ArrayIndexOutOfBoundsException.java#ArrayIndexOutOfBoundsException
// cite: libcore StringIndexOutOfBoundsException.java#StringIndexOutOfBoundsException
fn index_exception_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let kind = if call.method().class_descriptor == "Ljava/lang/StringIndexOutOfBoundsException;" {
        "String"
    } else {
        "Array"
    };
    write_detail_message(
        call,
        receiver,
        &format!("{kind} index out of range: {index}"),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore AssertionError.java#AssertionError
fn assertion_error_init_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, detail]) = call.args() else {
        return Ok(None);
    };
    let message = call.vm().string_value_of_object(detail, call.depth() + 1)?;
    write_detail_message(call, receiver, &message);
    if call.value_is_object_like(detail)
        && call
            .vm()
            .value_matches_type(detail, "Ljava/lang/Throwable;")
    {
        return throwable_init_target(call);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore AssertionError.java#AssertionError
fn assertion_error_init_primitive(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, detail, ..]) = call.args() else {
        return Ok(None);
    };
    let message = match (call.method().proto.parameters[0].as_str(), detail) {
        ("Z", DexValue::Int(value)) => (*value != 0).to_string(),
        ("C", DexValue::Int(value)) => match String::from_utf16(&[*value as u16]) {
            Ok(text) => text,
            Err(_) => return Ok(None),
        },
        ("I", DexValue::Int(value)) => value.to_string(),
        ("J", DexValue::Long(value)) => value.to_string(),
        ("F", DexValue::Float(value)) => java_float_to_string(*value),
        ("F", DexValue::Int(bits)) => java_float_to_string(f32::from_bits(*bits as u32)),
        ("D", DexValue::Long(bits)) => java_double_to_string(f64::from_bits(*bits as u64)),
        _ => return Ok(None),
    };
    write_detail_message(call, receiver, &message);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Throwable.java#toString
fn throwable_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call
        .value_class_descriptor(receiver)
        .and_then(descriptor_to_java_name)
    else {
        return Ok(None);
    };
    let message = call.vm().dispatch_object_value_method(
        receiver,
        "getLocalizedMessage",
        dex_proto("Ljava/lang/String;", &[]),
        Vec::new(),
        "Throwable.toString",
        call.depth() + 1,
    )?;
    let text = match call.vm().string_text(&message) {
        Some(message) => format!("{name}: {message}"),
        None => name,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        text.into(),
    ))))
}

// cite: libcore Throwable.java#printStackTrace
fn throwable_print_stack_trace_to_writer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, writer]) = call.args() else {
        return Ok(None);
    };
    for line in stack_trace_lines(call, receiver)? {
        call.vm().dispatch_object_value_method(
            writer,
            "println",
            dex_proto("V", &["Ljava/lang/Object;"]),
            vec![DexValue::String(line.into())],
            "Throwable.printStackTrace",
            call.depth() + 1,
        )?;
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn stack_trace_lines(
    call: &FrameworkCall<'_>,
    throwable: &DexValue,
) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    collect_stack_trace_lines(call, throwable, "", "", &mut Vec::new(), &mut lines)?;
    Ok(lines)
}

// cite: libcore Throwable.java#printStackTrace, printEnclosedStackTrace, CAUSE_CAPTION, SUPPRESSED_CAPTION
fn collect_stack_trace_lines(
    call: &FrameworkCall<'_>,
    throwable: &DexValue,
    prefix: &str,
    caption: &str,
    seen: &mut Vec<String>,
    lines: &mut Vec<String>,
) -> Result<()> {
    let vm = call.vm();
    let depth = call.depth() + 1;
    let text = vm.string_value_of_object(throwable, depth)?;
    let key = call.value_identity_key(throwable);
    if seen.contains(&key) {
        lines.push(format!("{prefix}{caption}[CIRCULAR REFERENCE: {text}]"));
        return Ok(());
    }
    seen.push(key);
    lines.push(format!("{prefix}{caption}{text}"));
    let read = |name: &str, return_type: &str| {
        vm.dispatch_object_value_method(
            throwable,
            name,
            dex_proto(return_type, &[]),
            Vec::new(),
            "Throwable.printStackTrace",
            depth,
        )
    };
    let suppressed = read("getSuppressed", "[Ljava/lang/Throwable;")?;
    for entry in vm.array_to_vec(&suppressed).unwrap_or_default() {
        let prefix = format!("{prefix}\t");
        collect_stack_trace_lines(call, &entry, &prefix, "Suppressed: ", seen, lines)?;
    }
    let cause = read("getCause", "Ljava/lang/Throwable;")?;
    if call.value_is_object_like(&cause) {
        collect_stack_trace_lines(call, &cause, prefix, "Caused by: ", seen, lines)?;
    }
    Ok(())
}

fn stack_trace_element_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/StackTraceElement;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

// cite: libcore StackTraceElement.java#StackTraceElement
fn stack_trace_element_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, class_name, method_name, file_name, line_number]) = call.args() else {
        return Ok(None);
    };
    for (name, value) in [
        ("declaringClass", class_name),
        ("methodName", method_name),
        ("fileName", file_name),
    ] {
        call.write_field(
            receiver,
            &stack_trace_element_field(name, "Ljava/lang/String;"),
            value.clone(),
        );
    }
    call.write_field(
        receiver,
        &stack_trace_element_field("lineNumber", "I"),
        line_number.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn read_stack_trace_element(
    call: &FrameworkCall<'_>,
    name: &str,
    type_descriptor: &str,
) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|receiver| {
            call.read_field(receiver, &stack_trace_element_field(name, type_descriptor))
        })
        .map(DexExecutionResult::Value))
}

fn stack_trace_element_get_class_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    read_stack_trace_element(call, "declaringClass", "Ljava/lang/String;")
}

fn stack_trace_element_get_method_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    read_stack_trace_element(call, "methodName", "Ljava/lang/String;")
}

fn stack_trace_element_get_file_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    read_stack_trace_element(call, "fileName", "Ljava/lang/String;")
}

fn stack_trace_element_get_line_number(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match read_stack_trace_element(call, "lineNumber", "I")? {
        Some(DexExecutionResult::Value(DexValue::Int(line))) => Some(DexExecutionResult::Int(line)),
        _ => None,
    })
}

pub(crate) fn throwable_get_message(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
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

pub(crate) fn throwable_get_cause(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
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
