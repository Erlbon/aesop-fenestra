use crate::dex::DexProto;
use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::helpers::value_class_descriptor;
use crate::framework::java::lang::core_impl::throwable_cause_field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

const OBJECT: &str = "Ljava/lang/Object;";
const PRIVILEGED_ACTION: &str = "Ljava/security/PrivilegedAction;";
const PRIVILEGED_EXCEPTION_ACTION: &str = "Ljava/security/PrivilegedExceptionAction;";
const PRIVILEGED_ACTION_EXCEPTION: &str = "Ljava/security/PrivilegedActionException;";

// cite: libcore AccessController.java#doPrivileged
// cite: libcore PrivilegedAction.java#run
// cite: libcore PrivilegedExceptionAction.java#run
// cite: libcore PrivilegedActionException.java#PrivilegedActionException, getException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: PRIVILEGED_ACTION,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: PRIVILEGED_EXCEPTION_ACTION,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: PRIVILEGED_ACTION_EXCEPTION,
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getException",
                proto: "()Ljava/lang/Exception;",
                handler: get_exception,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Exception;)V",
                handler: init_exception,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/security/AccessController;",
        superclass: Some(OBJECT),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "doPrivileged",
                proto: "(Ljava/security/PrivilegedAction;)Ljava/lang/Object;",
                handler: do_privileged,
            },
            MethodSpec {
                name: "doPrivileged",
                proto: "(Ljava/security/PrivilegedExceptionAction;)Ljava/lang/Object;",
                handler: do_privileged_exception,
            },
        ],
    },
];

fn run(call: &FrameworkCall<'_>, action: &DexValue) -> Result<DexExecutionResult> {
    call.vm().dispatch_object_method(
        action,
        "run",
        DexProto {
            shorty: "L".to_owned(),
            return_type: OBJECT.to_owned(),
            parameters: Vec::new(),
        },
        Vec::new(),
        "AccessController.doPrivileged",
        call.depth(),
    )
}

// cite: libcore AccessController.java#doPrivileged
fn do_privileged(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(action) = call.arg(0) else {
        return Ok(None);
    };
    run(call, action).map(Some)
}

// cite: libcore AccessController.java#doPrivileged
// cite: libcore PrivilegedActionException.java#PrivilegedActionException
fn do_privileged_exception(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(action) = call.arg(0) else {
        return Ok(None);
    };
    let result = run(call, action)?;
    let DexExecutionResult::Throw(exception) = &result else {
        return Ok(Some(result));
    };
    let is_exception = value_class_descriptor(exception).is_some_and(|class| {
        call.vm()
            .descriptor_matches_type(class, "Ljava/lang/Exception;")
    });
    if !is_exception {
        return Ok(Some(result));
    }
    let wrapper = call
        .vm()
        .allocate_generated_exception(DexGeneratedException {
            class_descriptor: PRIVILEGED_ACTION_EXCEPTION.to_owned(),
            detail_message: None,
        });
    call.vm()
        .write_stored_instance_field(&wrapper, &throwable_cause_field(), exception.clone());
    Ok(Some(DexExecutionResult::Throw(wrapper)))
}

// cite: libcore PrivilegedActionException.java#PrivilegedActionException
fn init_exception(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(wrapper), Some(exception)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    call.write_field(wrapper, &throwable_cause_field(), exception.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore PrivilegedActionException.java#getException
fn get_exception(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(wrapper) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(wrapper, &throwable_cause_field())
        .map(DexExecutionResult::Value))
}
