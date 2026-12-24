use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base Pair.java#Pair, first, second
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/Pair;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/Object;Ljava/lang/Object;)V",
            handler: pair_init,
        },
        // cite: frameworks-base Pair.java#create
        MethodSpec {
            name: "create",
            proto: "(Ljava/lang/Object;Ljava/lang/Object;)Landroid/util/Pair;",
            handler: pair_create,
        },
    ],
}];

fn pair_create(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([first, second]) = call.args() else {
        return Ok(None);
    };
    let pair = call.alloc_object("Landroid/util/Pair;");
    write_members(call, &pair, first, second);
    Ok(Some(DexExecutionResult::Value(pair)))
}

fn pair_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, first, second]) = call.args() else {
        return Ok(None);
    };
    write_members(call, receiver, first, second);
    Ok(Some(DexExecutionResult::Void))
}

fn write_members(
    call: &mut FrameworkCall<'_>,
    pair: &DexValue,
    first: &DexValue,
    second: &DexValue,
) {
    for (name, value) in [("first", first), ("second", second)] {
        call.write_field(
            pair,
            &DexFieldId {
                class_descriptor: "Landroid/util/Pair;".to_owned(),
                type_descriptor: "Ljava/lang/Object;".to_owned(),
                name: name.to_owned(),
            },
            value.clone(),
        );
    }
}
