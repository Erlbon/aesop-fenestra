use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};
use crate::icu;

// cite: frameworks-base LocaleList.java#LocaleList
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/os/LocaleList;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base LocaleList.java#LocaleList
        MethodSpec {
            name: "<init>",
            proto: "([Ljava/util/Locale;)V",
            handler: noop_void,
        },
        // cite: frameworks-base LocaleList.java#getDefault
        MethodSpec {
            name: "getDefault",
            proto: "()Landroid/os/LocaleList;",
            handler: get_default,
        },
        // cite: frameworks-base LocaleList.java#forLanguageTags
        MethodSpec {
            name: "forLanguageTags",
            proto: "(Ljava/lang/String;)Landroid/os/LocaleList;",
            handler: for_language_tags,
        },
        // cite: frameworks-base LocaleList.java#toLanguageTags
        MethodSpec {
            name: "toLanguageTags",
            proto: "()Ljava/lang/String;",
            handler: to_language_tags,
        },
        // cite: frameworks-base LocaleList.java#isEmpty
        MethodSpec {
            name: "isEmpty",
            proto: "()Z",
            handler: is_empty,
        },
        // cite: frameworks-base LocaleList.java#size
        MethodSpec {
            name: "size",
            proto: "()I",
            handler: size,
        },
        // cite: frameworks-base LocaleList.java#get
        MethodSpec {
            name: "get",
            proto: "(I)Ljava/util/Locale;",
            handler: get_locale,
        },
        // cite: frameworks-base LocaleList.java#matchesLanguageAndScript
        MethodSpec {
            name: "matchesLanguageAndScript",
            proto: "(Ljava/util/Locale;Ljava/util/Locale;)Z",
            handler: matches_language_and_script,
        },
    ],
}];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn locales_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/LocaleList;".to_owned(),
        type_descriptor: "[Ljava/util/Locale;".to_owned(),
        name: "mLocales".to_owned(),
    }
}

fn parsed_locales(call: &FrameworkCall<'_>) -> Option<Vec<DexValue>> {
    let array = call.read_field(call.arg(0)?, &locales_field())?;
    call.vm().array_to_vec(&array)
}

// cite: frameworks-base LocaleList.java#isEmpty
fn is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let empty = parsed_locales(call).is_some_and(|locales| locales.is_empty());
    Ok(Some(DexExecutionResult::Int(i32::from(empty))))
}

// cite: frameworks-base LocaleList.java#size
fn size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let size = parsed_locales(call).map_or(1, |locales| locales.len());
    Ok(Some(DexExecutionResult::Int(size as i32)))
}

// cite: frameworks-base LocaleList.java#forLanguageTags
fn for_language_tags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(tags) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    let locales = tags
        .split(',')
        .filter(|tag| !tag.is_empty())
        .map(|tag| call.vm().locale_for_tag(tag, call.depth()))
        .collect::<Result<Vec<_>>>()?;
    let list = call.alloc_object("Landroid/os/LocaleList;");
    let array = call.alloc_filled_array("[Ljava/util/Locale;", locales);
    call.write_field(&list, &locales_field(), array);
    Ok(Some(DexExecutionResult::Value(list)))
}

// cite: frameworks-base LocaleList.java#getLikelyScript
fn likely_script((language, script, region): &(String, String, String)) -> String {
    if !script.is_empty() {
        return script.clone();
    }
    let id = [language.as_str(), region].join("_");
    icu::add_likely_subtags(id.trim_end_matches('_'))
        .map(|likely| icu::script_of(&likely).to_owned())
        .unwrap_or_default()
}

// cite: frameworks-base LocaleList.java#isPseudoLocale, STRING_EN_XA, STRING_AR_XB
fn is_pseudo_locale((language, script, region): &(String, String, String)) -> bool {
    script.is_empty()
        && matches!(
            (language.as_str(), region.as_str()),
            ("en", "XA") | ("ar", "XB")
        )
}

// cite: frameworks-base LocaleList.java#matchesLanguageAndScript
fn matches_language_and_script(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([supported, desired]) = call.args() else {
        return Ok(None);
    };
    let supported = call.vm().locale_subtags(supported, call.depth())?;
    let desired = call.vm().locale_subtags(desired, call.depth())?;
    let matches = if supported == desired {
        true
    } else if supported.0 != desired.0 || is_pseudo_locale(&supported) || is_pseudo_locale(&desired)
    {
        false
    } else {
        let script = likely_script(&supported);
        if script.is_empty() {
            supported.2.is_empty() || supported.2 == desired.2
        } else {
            script == likely_script(&desired)
        }
    };
    Ok(Some(DexExecutionResult::Int(i32::from(matches))))
}

fn get_default(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(default_locale_list())))
}

pub(crate) fn default_locale_list() -> DexValue {
    DexValue::Reference(Rc::from("Landroid/os/LocaleList;.bootstrap"))
}

pub(crate) fn first_locale(call: &FrameworkCall<'_>, list: &DexValue) -> Result<Option<DexValue>> {
    match call.read_field(list, &locales_field()) {
        Some(locales) => Ok(call.vm().array_get(&locales, 0)),
        None => call.vm().default_locale(call.depth()).map(Some),
    }
}

fn to_language_tags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let locales = match parsed_locales(call) {
        Some(locales) => locales,
        None => vec![call.vm().default_locale(call.depth())?],
    };
    let tags = locales
        .iter()
        .map(|locale| {
            let tag = call.vm().call_java_method(
                locale,
                "toLanguageTag",
                &[],
                "Ljava/lang/String;",
                &[],
                call.depth(),
            )?;
            Ok(call.vm().string_text(&tag).unwrap_or_default())
        })
        .collect::<Result<Vec<_>>>()?
        .join(",");
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        tags,
    )))))
}

fn get_locale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let [_, DexValue::Int(index)] = args else {
        return Ok(None);
    };
    let index = *index;
    if let Some(locales) = parsed_locales(call) {
        return Ok(locales
            .get(index as usize)
            .cloned()
            .map(DexExecutionResult::Value));
    }
    if index != 0 {
        return Ok(None);
    }
    call.vm()
        .default_locale(call.depth())
        .map(|locale| Some(DexExecutionResult::Value(locale)))
}
