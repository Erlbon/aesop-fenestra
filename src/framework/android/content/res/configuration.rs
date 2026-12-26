use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base Configuration.java#Configuration
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/content/res/Configuration;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;", "Ljava/lang/Comparable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[
        // cite: frameworks-base Configuration.java#fontScale, setToDefaults
        InstanceFieldSpec {
            name: "fontScale",
            type_descriptor: "F",
            default: default_font_scale,
            writable: true,
        },
    ],
    methods: &[
        // cite: frameworks-base Configuration.java#Configuration
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init_default,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/res/Configuration;)V",
            handler: copy_from,
        },
        // cite: frameworks-base Configuration.java#setTo
        MethodSpec {
            name: "setTo",
            proto: "(Landroid/content/res/Configuration;)V",
            handler: set_to,
        },
        // cite: frameworks-base Configuration.java#updateFrom
        MethodSpec {
            name: "updateFrom",
            proto: "(Landroid/content/res/Configuration;)I",
            handler: update_from,
        },
        // cite: frameworks-base Configuration.java#equals
        MethodSpec {
            name: "equals",
            proto: "(Landroid/content/res/Configuration;)Z",
            handler: equals,
        },
        MethodSpec {
            name: "equals",
            proto: "(Ljava/lang/Object;)Z",
            handler: equals,
        },
        // cite: frameworks-base Configuration.java#getLocales
        MethodSpec {
            name: "getLocales",
            proto: "()Landroid/os/LocaleList;",
            handler: get_locales,
        },
        // cite: frameworks-base Configuration.java#getLayoutDirection
        MethodSpec {
            name: "getLayoutDirection",
            proto: "()I",
            handler: return_zero,
        },
    ],
}];

fn default_font_scale(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Float(1.0))
}

fn init_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().configuration_init_default(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn copy_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().configuration_copy_from(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .configuration_copy_from(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    let equal = call.value_class_descriptor(other) == Some("Landroid/content/res/Configuration;")
        && call.vm().configurations_are_equal(receiver, other);
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

fn update_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .configuration_update_from(invocation)
        .map(DexExecutionResult::Int))
}

fn get_locales(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/os/LocaleList;.bootstrap"),
    ))))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}
