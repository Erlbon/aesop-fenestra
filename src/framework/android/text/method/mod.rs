use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base MovementMethod.java#MovementMethod
// cite: frameworks-base BaseMovementMethod.java#BaseMovementMethod
// cite: frameworks-base ScrollingMovementMethod.java#ScrollingMovementMethod, getInstance
// cite: frameworks-base LinkMovementMethod.java#LinkMovementMethod, getInstance
// cite: frameworks-base ArrowKeyMovementMethod.java#ArrowKeyMovementMethod, getInstance
// cite: frameworks-base NumberKeyListener.java#NumberKeyListener
// cite: frameworks-base BaseKeyListener.java#BaseKeyListener
// cite: frameworks-base MetaKeyKeyListener.java#MetaKeyKeyListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/MovementMethod;",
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
        descriptor: "Landroid/text/method/BaseMovementMethod;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/text/method/MovementMethod;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/ScrollingMovementMethod;",
        superclass: Some("Landroid/text/method/BaseMovementMethod;"),
        interfaces: &["Landroid/text/method/MovementMethod;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getInstance",
            proto: "()Landroid/text/method/MovementMethod;",
            handler: get_instance,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/LinkMovementMethod;",
        superclass: Some("Landroid/text/method/ScrollingMovementMethod;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getInstance",
            proto: "()Landroid/text/method/MovementMethod;",
            handler: get_instance,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/ArrowKeyMovementMethod;",
        superclass: Some("Landroid/text/method/BaseMovementMethod;"),
        interfaces: &["Landroid/text/method/MovementMethod;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getInstance",
            proto: "()Landroid/text/method/MovementMethod;",
            handler: get_instance,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/MetaKeyKeyListener;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/BaseKeyListener;",
        superclass: Some("Landroid/text/method/MetaKeyKeyListener;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/method/NumberKeyListener;",
        superclass: Some("Landroid/text/method/BaseKeyListener;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_void,
        }],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{}.instance", call.method().class_descriptor)),
    ))))
}
