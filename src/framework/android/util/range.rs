use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::primitives_impl::boxed_double_reference_value;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Range.java#Range, getUpper, clamp
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/Range;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/Comparable;Ljava/lang/Comparable;)V",
            handler: range_init,
        },
        MethodSpec {
            name: "getUpper",
            proto: "()Ljava/lang/Comparable;",
            handler: get_upper,
        },
        MethodSpec {
            name: "clamp",
            proto: "(Ljava/lang/Comparable;)Ljava/lang/Comparable;",
            handler: clamp,
        },
    ],
}];

fn bound_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/util/Range;".to_owned(),
        name: name.to_owned(),
        type_descriptor: "Ljava/lang/Comparable;".to_owned(),
    }
}

fn double_of(value: &DexValue) -> Option<f64> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    boxed_double_reference_value(reference).map(|bits| f64::from_bits(bits as u64))
}

fn range_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([range, lower, upper]) = call.args() else {
        return Ok(None);
    };
    let (Some(low), Some(high)) = (double_of(lower), double_of(upper)) else {
        return Ok(None);
    };
    if low.total_cmp(&high).is_gt() {
        let exception = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(exception)));
    }
    call.write_field(range, &bound_field("mLower"), lower.clone());
    call.write_field(range, &bound_field("mUpper"), upper.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn get_upper(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([range]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .read_field(range, &bound_field("mUpper"))
        .map(DexExecutionResult::Value))
}

fn clamp(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([range, value]) = call.args() else {
        return Ok(None);
    };
    let (Some(lower), Some(upper)) = (
        call.read_field(range, &bound_field("mLower")),
        call.read_field(range, &bound_field("mUpper")),
    ) else {
        return Ok(None);
    };
    let (Some(number), Some(low), Some(high)) =
        (double_of(value), double_of(&lower), double_of(&upper))
    else {
        return Ok(None);
    };
    let clamped = if number.total_cmp(&low).is_lt() {
        lower
    } else if number.total_cmp(&high).is_gt() {
        upper
    } else {
        value.clone()
    };
    Ok(Some(DexExecutionResult::Value(clamped)))
}
