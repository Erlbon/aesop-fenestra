use unicode_normalization::UnicodeNormalization;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
};

// cite: libcore Normalizer.java#Normalizer, Form, normalize, isNormalized
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/text/Normalizer;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "normalize",
                proto: "(Ljava/lang/CharSequence;Ljava/text/Normalizer$Form;)Ljava/lang/String;",
                handler: normalizer_normalize,
            },
            MethodSpec {
                name: "isNormalized",
                proto: "(Ljava/lang/CharSequence;Ljava/text/Normalizer$Form;)Z",
                handler: normalizer_is_normalized,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/text/Normalizer$Form;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["NFD", "NFC", "NFKD", "NFKC"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

// cite: libcore Normalizer.java#normalize
fn text_and_normalized(call: &mut FrameworkCall<'_>) -> Option<(String, String)> {
    let invocation = call.invocation()?;
    if invocation.arguments.len() != 2 {
        return None;
    }
    let form = call.vm().enum_name_value(&invocation.arguments[1])?;
    let text = call.char_sequence_text(&invocation.arguments[0])?;
    let normalized = match form.as_str() {
        "NFD" => text.nfd().collect(),
        "NFC" => text.nfc().collect(),
        "NFKD" => text.nfkd().collect(),
        "NFKC" => text.nfkc().collect(),
        _ => return None,
    };
    Some((text, normalized))
}

fn normalizer_normalize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(text_and_normalized(call).map(|(_, normalized)| {
        DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(normalized)))
    }))
}

// cite: libcore Normalizer.java#isNormalized
fn normalizer_is_normalized(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(text_and_normalized(call)
        .map(|(text, normalized)| DexExecutionResult::Int(i32::from(text == normalized))))
}
