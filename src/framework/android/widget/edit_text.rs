use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base EditText.java#EditText
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/widget/EditText;",
    superclass: Some("Landroid/widget/TextView;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base EditText.java#EditText
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;Landroid/util/AttributeSet;II)V",
            handler: noop_void,
        },
        // cite: frameworks-base EditText.java#getFreezesText
        MethodSpec {
            name: "getFreezesText",
            proto: "()Z",
            handler: get_freezes_text,
        },
        // cite: frameworks-base EditText.java#getText
        MethodSpec {
            name: "getText",
            proto: "()Landroid/text/Editable;",
            handler: get_text,
        },
        // cite: frameworks-base EditText.java#setSelection
        MethodSpec {
            name: "setSelection",
            proto: "(I)V",
            handler: set_selection,
        },
        // cite: frameworks-base EditText.java#setSelection
        MethodSpec {
            name: "setSelection",
            proto: "(II)V",
            handler: set_selection,
        },
    ],
}];

fn get_freezes_text(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base EditText.java#getText
fn get_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(receiver) = invocation.arguments.first().cloned() else {
        return Ok(None);
    };
    let Some(raw) = call.vm().read_text_view_text(invocation) else {
        return Ok(None);
    };
    if call.value_class_descriptor(&raw) == Some("Landroid/text/SpannableStringBuilder;") {
        return Ok(Some(DexExecutionResult::Value(raw)));
    }
    let text = call.char_sequence_text(&raw).unwrap_or_default();
    let editable = call
        .vm()
        .allocate_object("Landroid/text/SpannableStringBuilder;".to_owned());
    let key = call.value_identity_key(&editable);
    call.text_mut().string_values.insert(key, text);
    let _ = call.vm().write_stored_instance_field(
        &receiver,
        &crate::framework::android::view::impls::helpers::text_view_text_field(),
        editable.clone(),
    );
    Ok(Some(DexExecutionResult::Value(editable)))
}

fn set_selection(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_text_view_selection_from_invocation(invocation)
        .map(|()| DexExecutionResult::Void))
}
