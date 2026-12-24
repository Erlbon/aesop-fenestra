use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::android::icu::{int_arg, string_arg, string_array};
use crate::framework::{methods, FrameworkCall, HandlerResult, MethodSpec};
use crate::icu::{self, CollatorSettings};

// cite: libcore Collator.java#getAvailableLocales, getStrength, setStrength, getDecomposition, setDecomposition
// cite: libcore RuleBasedCollator.java#RuleBasedCollator, getRules, compare, getCollationKey
pub(crate) const NATIVES: (&str, &[MethodSpec]) = (
    "Landroid/icu/text/RuleBasedCollator;",
    methods![
        "availableLocales" "()[Ljava/lang/String;" => |call| Ok(icu::available_collators().map(|ids| string_array(call, ids))),
        "rulesErrorOffset" "(Ljava/lang/String;)I" => rules_error_offset,
        "attribute" "(Ljava/lang/String;Ljava/lang/String;I)I" => attribute,
        "compare" "(Ljava/lang/String;Ljava/lang/String;IILjava/lang/String;Ljava/lang/String;)I" => compare,
        "sortKey" "(Ljava/lang/String;Ljava/lang/String;IILjava/lang/String;)[B" => sort_key,
        "elements" "(Ljava/lang/String;Ljava/lang/String;IILjava/lang/String;)[I" => elements,
        "maxExpansion" "(Ljava/lang/String;Ljava/lang/String;III)I" => max_expansion,
    ],
);

const NO_RULES_ERROR: i32 = -2;

fn settings<'a>(call: &FrameworkCall<'a>) -> Option<CollatorSettings<'a>> {
    Some(CollatorSettings {
        locale: string_arg(call, 0)?,
        rules: string_arg(call, 1)?,
        strength: int_arg(call, 2)?,
        decomposition: int_arg(call, 3)?,
    })
}

fn rules_error_offset(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(string_arg(call, 0)
        .and_then(icu::collation_rules_error)
        .map(|error| DexExecutionResult::Int(error.unwrap_or(NO_RULES_ERROR))))
}

fn attribute(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(locale), Some(rules), Some(attribute)) =
        (string_arg(call, 0), string_arg(call, 1), int_arg(call, 2))
    else {
        return Ok(None);
    };
    Ok(icu::collator_attribute(locale, rules, attribute).map(DexExecutionResult::Int))
}

fn compare(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(settings), Some(source), Some(target)) =
        (settings(call), string_arg(call, 4), string_arg(call, 5))
    else {
        return Ok(None);
    };
    Ok(icu::compare_strings(&settings, source, target).map(DexExecutionResult::Int))
}

fn elements(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(settings), Some(source)) = (settings(call), string_arg(call, 4)) else {
        return Ok(None);
    };
    Ok(icu::collation_elements(&settings, source).map(|pairs| {
        let values = pairs.into_iter().map(DexValue::Int).collect();
        DexExecutionResult::Value(call.alloc_filled_array("[I", values))
    }))
}

fn max_expansion(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(settings), Some(order)) = (settings(call), int_arg(call, 4)) else {
        return Ok(None);
    };
    Ok(icu::collation_max_expansion(&settings, order).map(DexExecutionResult::Int))
}

fn sort_key(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(settings), Some(source)) = (settings(call), string_arg(call, 4)) else {
        return Ok(None);
    };
    Ok(icu::collation_key(&settings, source).map(|key| {
        let bytes = key
            .into_iter()
            .map(|byte| DexValue::Int(i32::from(byte as i8)))
            .collect();
        DexExecutionResult::Value(call.alloc_filled_array("[B", bytes))
    }))
}
