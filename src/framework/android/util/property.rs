use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_PUBLIC,
};

// cite: frameworks-base Property.java#Property, getName, getType
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/Property;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: Some(FrameworkNewInstanceKind::Abstract),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/Class;Ljava/lang/String;)V",
            handler: init,
        },
        MethodSpec {
            name: "getName",
            proto: "()Ljava/lang/String;",
            handler: get_name,
        },
        MethodSpec {
            name: "getType",
            proto: "()Ljava/lang/Class;",
            handler: get_type,
        },
    ],
}];

fn property_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/util/Property;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn name_field() -> DexFieldId {
    property_field("mName", "Ljava/lang/String;")
}

fn type_field() -> DexFieldId {
    property_field("mType", "Ljava/lang/Class;")
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value_type, name]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &type_field(), value_type.clone());
    call.write_field(receiver, &name_field(), name.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get(call, &name_field())
}

fn get_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get(call, &type_field())
}

fn get(call: &FrameworkCall<'_>, field: &DexFieldId) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let value = call.read_field(receiver, field).unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}
