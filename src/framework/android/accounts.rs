use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const ACCOUNT_MANAGER: &str = "Landroid/accounts/AccountManager;";

// cite: frameworks-base AccountManager.java#get
// The prefix has no account store, and no real account is ever created.
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: ACCOUNT_MANAGER,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[MethodSpec {
        name: "get",
        proto: "(Landroid/content/Context;)Landroid/accounts/AccountManager;",
        handler: get,
    }],
}];

fn get(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{ACCOUNT_MANAGER}:account")),
    ))))
}
