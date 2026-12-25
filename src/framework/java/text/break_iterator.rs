use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: libcore BreakIterator.java#BreakIterator
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/text/BreakIterator;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/lang/Cloneable;"],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "getLineInstance",
            proto: "(Ljava/util/Locale;)Ljava/text/BreakIterator;",
            handler: break_iterator_get_line_instance,
        },
        MethodSpec {
            name: "setText",
            proto: "(Ljava/text/CharacterIterator;)V",
            handler: break_iterator_set_text,
        },
        MethodSpec {
            name: "next",
            proto: "()I",
            handler: break_iterator_next,
        },
    ],
}];

fn break_iterator_get_line_instance(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .break_iterator_get_line_instance(invocation)
        .map(DexExecutionResult::Value))
}

fn break_iterator_set_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .break_iterator_set_character_iterator_text(invocation)
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn break_iterator_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .break_iterator_next(invocation)
        .map(DexExecutionResult::Int))
}
