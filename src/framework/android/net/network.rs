use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

use super::host_state::{interface_of, NETWORK};

// cite: frameworks-base Network.java#toString, netId
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: NETWORK,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: to_string,
    }],
}];

fn to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(interface_index) = interface_of(call.vm(), receiver) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        interface_index.to_string().as_str(),
    )))))
}
