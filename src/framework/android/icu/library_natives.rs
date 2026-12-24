use super::*;
use crate::framework::MethodSpec;

// cite: libcore ICU.java#getCldrVersion, getIcuVersion, getUnicodeVersion, getAvailableLocalesNative, getISO3Country, getISO3Language, getScript, getISOLanguagesNative, getISOCountriesNative, getDefaultLocale
pub(crate) const NATIVES: (&str, &[MethodSpec]) = (
    "Llibcore/icu/ICU;",
    methods![
        "getCldrVersion" "()Ljava/lang/String;" => |_| Ok(icu::cldr_version().map(text)),
        "getIcuVersion" "()Ljava/lang/String;" => |_| Ok(icu::icu_version().map(text)),
        "getUnicodeVersion" "()Ljava/lang/String;" => |_| Ok(icu::unicode_version().map(text)),
        "getAvailableLocalesNative" "()[Ljava/lang/String;" => |call| Ok(icu::available_locales().map(|locales| string_array(call, locales))),
        "getISO3Country" "(Ljava/lang/String;)Ljava/lang/String;" => |call| Ok(string_arg(call, 0).and_then(icu::iso3_country).map(text)),
        "getISO3Language" "(Ljava/lang/String;)Ljava/lang/String;" => |call| Ok(string_arg(call, 0).and_then(icu::iso3_language).map(text)),
        "getScript" "(Ljava/lang/String;)Ljava/lang/String;" => script,
        "getISOLanguagesNative" "()[Ljava/lang/String;" => |call| Ok(icu::iso_languages().map(|languages| string_array(call, languages))),
        "getISOCountriesNative" "()[Ljava/lang/String;" => |call| Ok(icu::iso_countries().map(|countries| string_array(call, countries))),
        "getDefaultLocale" "()Ljava/lang/String;" => default_locale,
    ],
);

fn script(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(string_arg(call, 0).map(|locale| {
        let script = locale.split(['-', '_']).skip(1).find(|part| {
            part.len() == 4 && part.bytes().all(|letter| letter.is_ascii_alphabetic())
        });
        text(script.unwrap_or_default().to_owned())
    }))
}

fn default_locale(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (vm, depth) = (call.vm(), call.depth());
    let locale = "Ljava/util/Locale;";
    let default = vm.call_java_static(locale, "getDefault", &[], locale, &[], depth)?;
    let tag = "toLanguageTag";
    vm.call_java_method(&default, tag, &[], "Ljava/lang/String;", &[], depth)
        .map(|tag| Some(DexExecutionResult::Value(tag)))
}
