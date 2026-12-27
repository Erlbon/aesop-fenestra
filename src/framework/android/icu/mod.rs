mod zone_rules;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::throwable::throwable_class;
use crate::framework::java::net::errors;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, InstanceFieldSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
};
use crate::icu::{self, NamePart};

const OBJECT: Option<&str> = Some("Ljava/lang/Object;");
const DATE_FORMAT_SYMBOLS: &str = "Landroid/icu/text/DateFormatSymbols;";
const EXTENDED_SYMBOLS: &str = "Lcom/android/icu/text/ExtendedDateFormatSymbols;";
const EXTENDED_CALENDAR: &str = "Lcom/android/icu/util/ExtendedCalendar;";
const EXTENDED_TIME_ZONE: &str = "Lcom/android/icu/util/ExtendedTimeZone;";
const TIME_ZONE_NAMES: &str = "Landroid/icu/text/TimeZoneNames;";
const LOCALE_DISPLAY_NAMES: &str = "Landroid/icu/text/LocaleDisplayNames;";
const PATTERN_GENERATOR: &str = "Landroid/icu/text/DateTimePatternGenerator;";
const CALENDAR: &str = "Landroid/icu/util/Calendar;";
const WEEK_DATA: &str = "Landroid/icu/util/Calendar$WeekData;";
const ULOCALE: &str = "Landroid/icu/util/ULocale;";
const ULOCALE_BUILDER: &str = "Landroid/icu/util/ULocale$Builder;";
const TIME_ZONE_FORMAT: &str = "Landroid/icu/text/TimeZoneFormat;";
const EXTENDED_ZONE_NAMES: &str = "Lcom/android/icu/text/ExtendedTimeZoneNames;";
const ZONE_NAME_MATCH: &str = "Lcom/android/icu/text/ExtendedTimeZoneNames$Match;";
const STANDALONE: i32 = 1;
const JANUARY_FIRST_2000: i64 = 946_728_000_000;
const JULY_FIRST_2000: i64 = 962_452_800_000;
const JANUARY_FIRST_1_BC: i64 = -62_150_000_000_000;
const QUARTER_MILLIS: i64 = 7_889_400_000;

macro_rules! class {
    ($descriptor:expr, $modifiers:expr, $methods:expr) => {
        class!($descriptor, OBJECT, $modifiers, &[], &[], $methods)
    };
    ($descriptor:expr, $superclass:expr, $modifiers:expr, $constants:expr, $fields:expr, $methods:expr) => {
        FrameworkClassSpec {
            descriptor: $descriptor,
            superclass: $superclass,
            interfaces: &[],
            modifiers: ACC_PUBLIC | $modifiers,
            new_instance: None,
            enum_constants: $constants,
            static_fields: $fields,
            instance_fields: &[],
            methods: $methods,
        }
    };
}

pub(crate) mod currency;
pub(crate) mod library_natives;
pub(crate) mod numbers;

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: libcore CalendarDataUtility.java#getDateFormatSymbols
    class!(
        ULOCALE,
        ACC_FINAL,
        methods![
            "forLocale" "(Ljava/util/Locale;)Landroid/icu/util/ULocale;" => |call| from_locale(call, ULOCALE),
            "setKeywordValue" "(Ljava/lang/String;Ljava/lang/String;)Landroid/icu/util/ULocale;" => ulocale_set_keyword,
            "<init>" "(Ljava/lang/String;)V" => ulocale_init,
            "addLikelySubtags" "(Landroid/icu/util/ULocale;)Landroid/icu/util/ULocale;" => ulocale_add_likely_subtags,
            "getCountry" "()Ljava/lang/String;" => ulocale_country,
            "getScript" "()Ljava/lang/String;" => |call| Ok(id_of(call, 0).map(|id| text(icu::script_of(&id).to_owned()))),
            "getName" "()Ljava/lang/String;" => |call| Ok(id_of(call, 0).map(text)),
            "toLocale" "()Ljava/util/Locale;" => ulocale_to_locale,
            "toLegacyType" "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;" => ulocale_legacy_type,
        ]
    ),
    // cite: libcore ICU.java#getCurrencyCode
    class!(
        ULOCALE_BUILDER,
        ACC_FINAL,
        methods![
            "<init>" "()V" => |_| Ok(Some(DexExecutionResult::Void)),
            "setRegion" "(Ljava/lang/String;)Landroid/icu/util/ULocale$Builder;" => ulocale_builder_set_region,
            "build" "()Landroid/icu/util/ULocale;" => |call| from_ulocale(call, ULOCALE),
        ]
    ),
    throwable_class(
        "Landroid/icu/util/IllformedLocaleException;",
        "Ljava/lang/RuntimeException;",
        &[],
    ),
    // cite: libcore ICU.java#setDefaultLocale
    // cite: libcore Locale.java#getDisplayLanguage, getDisplayScript, getDisplayCountry, getDisplayVariant
    class!(
        "Lcom/android/icu/util/LocaleNative;",
        0,
        methods![
            "setDefault" "(Ljava/lang/String;)V" => |_| Ok(Some(DexExecutionResult::Void)),
            "getDisplayLanguage" "(Ljava/util/Locale;Ljava/util/Locale;)Ljava/lang/String;" => |call| display_name(call, NamePart::Language),
            "getDisplayScript" "(Ljava/util/Locale;Ljava/util/Locale;)Ljava/lang/String;" => |call| display_name(call, NamePart::Script),
            "getDisplayCountry" "(Ljava/util/Locale;Ljava/util/Locale;)Ljava/lang/String;" => |call| display_name(call, NamePart::Country),
            "getDisplayVariant" "(Ljava/util/Locale;Ljava/util/Locale;)Ljava/lang/String;" => |call| display_name(call, NamePart::Variant),
        ]
    ),
    // cite: libcore ICU.java#getGMTZeroFormatString
    class!(
        TIME_ZONE_FORMAT,
        0,
        methods![
            "getInstance" "(Ljava/util/Locale;)Landroid/icu/text/TimeZoneFormat;" => |call| from_locale(call, TIME_ZONE_FORMAT),
            "getGMTZeroFormat" "()Ljava/lang/String;" => zone_format_gmt_zero,
        ]
    ),
    // cite: libcore CalendarDataUtility.java#getNames
    // cite: libcore DateTimeTextProvider.java#createStore
    class!(
        DATE_FORMAT_SYMBOLS,
        0,
        methods![
            "<init>" "(Landroid/icu/util/ULocale;)V" => symbols_init,
            "<init>" "(Ljava/lang/Class;Ljava/util/Locale;)V" => symbols_init_for_locale,
            "getMonths" "(II)[Ljava/lang/String;" => |call| symbols_by_width(call, [&[2, 1, 8], &[11, 10, 12]]),
            "getWeekdays" "(II)[Ljava/lang/String;" => |call| symbols_by_width(call, [&[4, 3, 9, 20], &[14, 13, 15, 21]]),
            "getQuarters" "(II)[Ljava/lang/String;" => |call| symbols_by_width(call, [&[17, 16], &[19, 18]]),
            "getEras" "()[Ljava/lang/String;" => |call| symbols_of_kind(call, 0),
            "getEraNames" "()[Ljava/lang/String;" => |call| symbols_of_kind(call, 7),
            "getAmPmStrings" "()[Ljava/lang/String;" => |call| symbols_of_kind(call, 5),
            "getNarrowEras" "()[Ljava/lang/String;" => symbols_narrow_eras,
        ]
    ),
    // cite: libcore DateTimeTextProvider.java#createStore
    class!(
        EXTENDED_SYMBOLS,
        ACC_FINAL,
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;)Lcom/android/icu/text/ExtendedDateFormatSymbols;" => |call| from_ulocale(call, EXTENDED_SYMBOLS),
            "getDateFormatSymbols" "()Landroid/icu/text/DateFormatSymbols;" => |call| from_ulocale(call, DATE_FORMAT_SYMBOLS),
            "getNarrowQuarters" "(I)[Ljava/lang/String;" => symbols_narrow_quarters,
        ]
    ),
    // cite: libcore ICU.java#getExtendedCalendar
    class!(
        EXTENDED_CALENDAR,
        ACC_FINAL,
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;)Lcom/android/icu/util/ExtendedCalendar;" => |call| from_ulocale(call, EXTENDED_CALENDAR),
            "getDateTimePattern" "(II)Ljava/lang/String;" => calendar_date_time_pattern,
        ]
    ),
    // cite: libcore ChronoField.java#getDisplayName
    // cite: libcore ICU.java#getBestDateTimePattern
    class!(
        PATTERN_GENERATOR,
        0,
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;)Landroid/icu/text/DateTimePatternGenerator;" => |call| from_ulocale(call, PATTERN_GENERATOR),
            "getInstance" "(Ljava/util/Locale;)Landroid/icu/text/DateTimePatternGenerator;" => |call| from_locale(call, PATTERN_GENERATOR),
            "getAppendItemName" "(I)Ljava/lang/String;" => generator_append_item_name,
            "getBestPattern" "(Ljava/lang/String;)Ljava/lang/String;" => generator_best_pattern,
        ]
    ),
    // cite: libcore DateTimeFormatterBuilder.java#getChronologyName
    class!(
        LOCALE_DISPLAY_NAMES,
        ACC_ABSTRACT,
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;)Landroid/icu/text/LocaleDisplayNames;" => |call| from_ulocale(call, LOCALE_DISPLAY_NAMES),
            "keyValueDisplayName" "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;" => display_names_key_value,
        ]
    ),
    // cite: libcore WeekFields.java#of
    class!(
        CALENDAR,
        ACC_ABSTRACT,
        methods![
            "getInstance" "(Ljava/util/Locale;)Landroid/icu/util/Calendar;" => |call| from_locale(call, CALENDAR),
            "getWeekData" "()Landroid/icu/util/Calendar$WeekData;" => calendar_week_data,
            "getFirstDayOfWeek" "()I" => |call| Ok(week_data(call).map(|(first_day, _)| DexExecutionResult::Int(first_day))),
            "getMinimalDaysInFirstWeek" "()I" => |call| Ok(week_data(call).map(|(_, minimal_days)| DexExecutionResult::Int(minimal_days))),
        ]
    ),
    FrameworkClassSpec {
        descriptor: WEEK_DATA,
        superclass: OBJECT,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            week_data_field("firstDayOfWeek"),
            week_data_field("minimalDaysInFirstWeek"),
        ],
        methods: &[],
    },
    // cite: libcore IcuZoneRulesProvider.java#provideZoneIds, provideVersions, create
    // cite: libcore ZoneName.java#getSystemCanonicalID
    class!(
        "Landroid/icu/util/TimeZone;",
        OBJECT,
        ACC_ABSTRACT,
        &[],
        &[StaticFieldSpec {
            name: "UNKNOWN_ZONE_ID",
            type_descriptor: "Ljava/lang/String;",
            value: StaticFieldValue::Str("Etc/Unknown"),
        }],
        methods![
            "getAvailableIDs" "(Landroid/icu/util/TimeZone$SystemTimeZoneType;Ljava/lang/String;Ljava/lang/Integer;)Ljava/util/Set;" => zone_available_ids,
            "getTZDataVersion" "()Ljava/lang/String;" => |_| Ok(icu::zone_data_version().map(text)),
            "getCanonicalID" "(Ljava/lang/String;)Ljava/lang/String;" => zone_canonical_id,
            "getCanonicalID" "(Ljava/lang/String;[Z)Ljava/lang/String;" => zone_canonical_id,
        ]
    ),
    class!(
        "Landroid/icu/util/TimeZone$SystemTimeZoneType;",
        Some("Ljava/lang/Enum;"),
        ACC_FINAL | ACC_ENUM,
        &["ANY", "CANONICAL", "CANONICAL_LOCATION"],
        &[],
        &[]
    ),
    // cite: libcore IcuZoneRulesProvider.java#generateZoneRules
    class!(
        EXTENDED_TIME_ZONE,
        ACC_FINAL,
        methods![
            "getInstance" "(Ljava/lang/String;)Lcom/android/icu/util/ExtendedTimeZone;" => extended_zone_instance,
            "createZoneRules" "()Ljava/time/zone/ZoneRules;" => extended_zone_rules,
        ]
    ),
    // cite: libcore ZoneName.java#toZid
    // cite: libcore TimeZoneNames.java#getDisplayNames
    class!(
        TIME_ZONE_NAMES,
        ACC_ABSTRACT,
        methods![
            "getInstance" "(Ljava/util/Locale;)Landroid/icu/text/TimeZoneNames;" => |call| from_locale(call, TIME_ZONE_NAMES),
            "getDisplayName" "(Ljava/lang/String;Landroid/icu/text/TimeZoneNames$NameType;J)Ljava/lang/String;" => zone_names_display_name,
        ]
    ),
    // cite: libcore SimpleDateFormat.java#subParseZoneStringFromICU, getExtendedTimeZoneNames
    class!(
        EXTENDED_ZONE_NAMES,
        ACC_FINAL,
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;)Lcom/android/icu/text/ExtendedTimeZoneNames;" => |call| from_ulocale(call, EXTENDED_ZONE_NAMES),
            "getTimeZoneNames" "()Landroid/icu/text/TimeZoneNames;" => |call| from_ulocale(call, TIME_ZONE_NAMES),
            "matchName" "(Ljava/lang/CharSequence;ILjava/lang/String;)Lcom/android/icu/text/ExtendedTimeZoneNames$Match;" => zone_names_match,
        ]
    ),
    // cite: libcore TimeZoneNames.java#create
    class!(
        "Lcom/android/icu/text/TimeZoneNamesNative;",
        ACC_FINAL,
        methods![
            "getFilledZoneStrings" "(Ljava/util/Locale;[Ljava/lang/String;)[[Ljava/lang/String;" => filled_zone_strings,
        ]
    ),
    class!(
        "Landroid/icu/text/TimeZoneNames$NameType;",
        Some("Ljava/lang/Enum;"),
        ACC_FINAL | ACC_ENUM,
        &[
            "LONG_GENERIC",
            "LONG_STANDARD",
            "LONG_DAYLIGHT",
            "SHORT_GENERIC",
            "SHORT_STANDARD",
            "SHORT_DAYLIGHT",
            "EXEMPLAR_LOCATION",
        ],
        &[],
        &[]
    ),
];

fn text(value: String) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::String(value.into()))
}

pub(crate) fn string_arg<'a>(call: &FrameworkCall<'a>, index: usize) -> Option<&'a str> {
    match call.arg(index)? {
        DexValue::String(value) => Some(value),
        _ => None,
    }
}

pub(crate) fn int_arg(call: &FrameworkCall<'_>, index: usize) -> Option<i32> {
    match call.arg(index)? {
        DexValue::Int(value) => Some(*value),
        _ => None,
    }
}

pub(crate) fn string_array(call: &FrameworkCall<'_>, values: Vec<String>) -> DexExecutionResult {
    let values = values
        .into_iter()
        .map(|value| DexValue::String(value.into()))
        .collect();
    DexExecutionResult::Value(call.alloc_filled_array("[Ljava/lang/String;", values))
}

fn id_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: ULOCALE.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "localeID".to_owned(),
    }
}

fn new_with_id(call: &FrameworkCall<'_>, class_descriptor: &str, id: &str) -> DexExecutionResult {
    let object = call.alloc_object(class_descriptor);
    call.write_field(&object, &id_field(), DexValue::String(id.into()));
    DexExecutionResult::Value(object)
}

fn id_of(call: &FrameworkCall<'_>, index: usize) -> Option<String> {
    match call.read_field(call.arg(index)?, &id_field())? {
        DexValue::String(id) => Some(id.to_string()),
        _ => None,
    }
}

fn locale_id(call: &FrameworkCall<'_>, index: usize) -> Result<Option<String>> {
    call.arg(index)
        .map(|locale| locale_id_of(call, locale))
        .transpose()
}

fn locale_id_of(call: &FrameworkCall<'_>, locale: &DexValue) -> Result<String> {
    let (language, script, region) = call.vm().locale_subtags(locale, call.depth())?;
    let mut id = language;
    for part in [script, region] {
        if !part.is_empty() {
            id.push('_');
            id.push_str(&part);
        }
    }
    Ok(id)
}

fn from_locale(call: &FrameworkCall<'_>, class_descriptor: &str) -> HandlerResult {
    Ok(locale_id(call, 0)?.map(|id| new_with_id(call, class_descriptor, &id)))
}

fn from_ulocale(call: &FrameworkCall<'_>, class_descriptor: &str) -> HandlerResult {
    Ok(id_of(call, 0).map(|id| new_with_id(call, class_descriptor, &id)))
}

fn with_keyword(id: &str, key: &str, value: &str) -> String {
    let (base, keywords) = id.split_once('@').unwrap_or((id, ""));
    let mut keywords: Vec<String> = keywords
        .split(';')
        .filter(|keyword| !keyword.is_empty() && keyword.split('=').next() != Some(key))
        .map(str::to_owned)
        .collect();
    keywords.push(format!("{key}={value}"));
    keywords.sort();
    format!("{base}@{}", keywords.join(";"))
}

fn ulocale_set_keyword(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(id), Some(key), Some(value)) =
        (id_of(call, 0), string_arg(call, 1), string_arg(call, 2))
    else {
        return Ok(None);
    };
    Ok(Some(new_with_id(
        call,
        ULOCALE,
        &with_keyword(&id, key, value),
    )))
}

fn ulocale_init(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(receiver), Some(id)) = (call.arg(0), string_arg(call, 1)) else {
        return Ok(None);
    };
    let id = id.replace('-', "_");
    call.write_field(receiver, &id_field(), DexValue::String(id.into()));
    Ok(Some(DexExecutionResult::Void))
}

fn ulocale_to_locale(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(id) = id_of(call, 0) else {
        return Ok(None);
    };
    call.vm()
        .call_java_static(
            "Llibcore/icu/ICU;",
            "localeFromIcuLocaleId",
            &["Ljava/lang/String;"],
            "Ljava/util/Locale;",
            &[DexValue::String(id.into())],
            call.depth(),
        )
        .map(|locale| Some(DexExecutionResult::Value(locale)))
}

fn ulocale_legacy_type(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(keyword), Some(value)) = (string_arg(call, 0), string_arg(call, 1)) else {
        return Ok(None);
    };
    Ok(Some(
        icu::legacy_type(keyword, value).map_or(DexExecutionResult::Value(DexValue::Null), text),
    ))
}

fn display_name(call: &mut FrameworkCall<'_>, part: NamePart) -> HandlerResult {
    let (Some(target), Some(shown)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let (language, script, country) = call.vm().locale_subtags(target, call.depth())?;
    let variant = call.vm().call_java_method(
        target,
        "getVariant",
        &[],
        "Ljava/lang/String;",
        &[],
        call.depth(),
    )?;
    let variant = call.vm().string_text(&variant).unwrap_or_default();
    let mut parts = vec![language];
    if !script.is_empty() {
        parts.push(script);
    }
    if !country.is_empty() || !variant.is_empty() {
        parts.push(country);
    }
    if !variant.is_empty() {
        parts.push(variant);
    }
    let shown = locale_id_of(call, shown)?;
    Ok(icu::display_name(part, &parts.join("_"), &shown).map(text))
}

// cite: libcore LanguageTag.java#isRegion
fn is_region(text: &str) -> bool {
    let alphabetic = |text: &str| text.bytes().all(|byte| byte.is_ascii_alphabetic());
    (text.len() == 2 && alphabetic(text))
        || (text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_digit()))
}

fn ulocale_builder_set_region(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(builder), Some(region)) = (call.arg(0), string_arg(call, 1)) else {
        return Ok(None);
    };
    if !is_region(region) {
        return Ok(Some(errors::throw(
            call,
            "Landroid/icu/util/IllformedLocaleException;",
            &format!("Ill-formed region: {region}"),
        )));
    }
    let id = format!("_{}", region.to_ascii_uppercase());
    call.write_field(builder, &id_field(), DexValue::String(id.into()));
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn ulocale_add_likely_subtags(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(id_of(call, 0)
        .and_then(|id| icu::add_likely_subtags(&id))
        .map(|id| new_with_id(call, ULOCALE, &id)))
}

fn ulocale_country(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(id) = id_of(call, 0) else {
        return Ok(None);
    };
    let base = id.split('@').next().unwrap_or_default();
    let country = base
        .split('_')
        .skip(1)
        .find(|part| part.len() == 2 || part.len() == 3)
        .unwrap_or_default();
    Ok(Some(text(country.to_owned())))
}

fn symbols_init(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(receiver), Some(id)) = (call.arg(0), id_of(call, 1)) else {
        return Ok(None);
    };
    call.write_field(receiver, &id_field(), DexValue::String(id.into()));
    Ok(Some(DexExecutionResult::Void))
}

fn symbols_init_for_locale(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(receiver), Some(id)) = (call.arg(0), locale_id(call, 2)?) else {
        return Ok(None);
    };
    call.write_field(receiver, &id_field(), DexValue::String(id.into()));
    Ok(Some(DexExecutionResult::Void))
}

fn symbols_of_kind(call: &FrameworkCall<'_>, kind: i32) -> HandlerResult {
    Ok(id_of(call, 0)
        .and_then(|id| icu::date_symbols(&id, kind))
        .map(|symbols| string_array(call, symbols)))
}

fn symbols_by_width(call: &FrameworkCall<'_>, kinds: [&[i32]; 2]) -> HandlerResult {
    let (Some(context), Some(width)) = (int_arg(call, 1), int_arg(call, 2)) else {
        return Ok(None);
    };
    match kinds[usize::from(context == STANDALONE)].get(width as usize) {
        Some(&kind) => symbols_of_kind(call, kind),
        None => Ok(None),
    }
}

fn formatted(call: &FrameworkCall<'_>, pattern: &str, times: &[i64]) -> Option<DexExecutionResult> {
    let id = id_of(call, 0)?;
    let texts = times
        .iter()
        .map(|&time| icu::format_date(&id, "GMT", pattern, time))
        .collect::<Option<Vec<_>>>()?;
    Some(string_array(call, texts))
}

fn symbols_narrow_eras(call: &mut FrameworkCall<'_>) -> HandlerResult {
    if id_of(call, 0).is_some_and(|id| id.contains("calendar=") && !id.contains("calendar=greg")) {
        return Ok(None);
    }
    Ok(formatted(
        call,
        "GGGGG",
        &[JANUARY_FIRST_1_BC, JANUARY_FIRST_2000],
    ))
}

fn symbols_narrow_quarters(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let pattern = if int_arg(call, 1) == Some(STANDALONE) {
        "qqqqq"
    } else {
        "QQQQQ"
    };
    let quarters = [0, 1, 2, 3].map(|quarter| JANUARY_FIRST_2000 + quarter * QUARTER_MILLIS);
    Ok(formatted(call, pattern, &quarters))
}

fn calendar_date_time_pattern(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(id), Some(date_style), Some(time_style)) =
        (id_of(call, 0), int_arg(call, 1), int_arg(call, 2))
    else {
        return Ok(None);
    };
    Ok(icu::date_time_pattern(&id, date_style, time_style).map(text))
}

fn zone_format_gmt_zero(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(id_of(call, 0)
        .and_then(|id| icu::format_date(&id, "GMT", "OOOO", JANUARY_FIRST_2000))
        .map(text))
}

fn generator_best_pattern(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(id), Some(skeleton)) = (id_of(call, 0), string_arg(call, 1)) else {
        return Ok(None);
    };
    Ok(icu::best_date_time_pattern(&id, skeleton).map(text))
}

fn generator_append_item_name(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(id), Some(field)) = (id_of(call, 0), int_arg(call, 1)) else {
        return Ok(None);
    };
    Ok(icu::field_name(&id, field).map(text))
}

fn display_names_key_value(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(id), Some(key), Some(value)) =
        (id_of(call, 0), string_arg(call, 1), string_arg(call, 2))
    else {
        return Ok(None);
    };
    Ok(icu::key_value_display_name(&id, key, value).map(text))
}

fn week_data(call: &FrameworkCall<'_>) -> Option<(i32, i32)> {
    icu::week_data(&id_of(call, 0)?)
}

const fn week_data_field(name: &'static str) -> InstanceFieldSpec {
    InstanceFieldSpec {
        name,
        type_descriptor: "I",
        default: |_, _| Some(DexValue::Int(0)),
        writable: false,
    }
}

fn calendar_week_data(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some((first_day, minimal_days)) = week_data(call) else {
        return Ok(None);
    };
    let data = call.alloc_object(WEEK_DATA);
    for (name, value) in [
        ("firstDayOfWeek", first_day),
        ("minimalDaysInFirstWeek", minimal_days),
    ] {
        let field = DexFieldId {
            class_descriptor: WEEK_DATA.to_owned(),
            type_descriptor: "I".to_owned(),
            name: name.to_owned(),
        };
        call.write_field(&data, &field, DexValue::Int(value));
    }
    Ok(Some(DexExecutionResult::Value(data)))
}

fn zone_available_ids(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let any = call
        .arg(0)
        .and_then(|kind| call.vm().enum_name_value(kind))
        .is_some_and(|kind| kind == "ANY");
    let unfiltered = [1, 2]
        .iter()
        .all(|&index| matches!(call.arg(index), Some(DexValue::Null | DexValue::Int(0))));
    let Some(ids) = icu::zone_ids().filter(|_| any && unfiltered) else {
        return Ok(None);
    };
    let ids = ids
        .into_iter()
        .map(|id| DexValue::String(id.into()))
        .collect();
    let list = call.vm().call_java_static(
        "Ljava/util/Arrays;",
        "asList",
        &["[Ljava/lang/Object;"],
        "Ljava/util/List;",
        &[call.alloc_filled_array("[Ljava/lang/String;", ids)],
        call.depth(),
    )?;
    let set = call.vm().new_java_object(
        "Ljava/util/HashSet;",
        &["Ljava/util/Collection;"],
        &[list],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(set)))
}

fn zone_canonical_id(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(id) = string_arg(call, 0) else {
        return Ok(None);
    };
    let canonical = icu::canonical_zone_id(id);
    if let Some(flags) = call.arg(1) {
        let is_system = canonical.as_ref().is_some_and(|(_, is_system)| *is_system);
        call.vm()
            .array_set(flags, 0, DexValue::Int(is_system.into()));
    }
    Ok(Some(canonical.map_or(
        DexExecutionResult::Value(DexValue::Null),
        |(id, _)| text(id),
    )))
}

fn extended_zone_instance(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(string_arg(call, 0).map(|id| new_with_id(call, EXTENDED_TIME_ZONE, id)))
}

fn extended_zone_rules(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(id) = id_of(call, 0) else {
        return Ok(None);
    };
    Ok(zone_rules::create(call.vm(), &id, call.depth())?.map(DexExecutionResult::Value))
}

fn zone_names_display_name(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(locale), Some(kind)) = (
        id_of(call, 0),
        call.arg(2).and_then(|kind| call.vm().enum_name_value(kind)),
    ) else {
        return Ok(None);
    };
    let Some(zone_id) = string_arg(call, 1) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let name = match kind.as_str() {
        "LONG_STANDARD" => icu::zone_display_name(zone_id, 0, &locale),
        "SHORT_STANDARD" => icu::zone_display_name(zone_id, 1, &locale),
        "LONG_DAYLIGHT" => icu::zone_display_name(zone_id, 2, &locale),
        "SHORT_DAYLIGHT" => icu::zone_display_name(zone_id, 3, &locale),
        "LONG_GENERIC" => icu::format_date(&locale, zone_id, "vvvv", JULY_FIRST_2000),
        "SHORT_GENERIC" => icu::format_date(&locale, zone_id, "v", JULY_FIRST_2000),
        _ => return Ok(None),
    };
    let no_name = || icu::is_available().then_some(DexExecutionResult::Value(DexValue::Null));
    Ok(name.map(text).or_else(no_name))
}

// cite: libcore SimpleDateFormat.java#subParseZoneStringFromICU
fn zone_names_match(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, source, DexValue::Int(start), DexValue::String(current)]) = call.args() else {
        return Ok(None);
    };
    let (Some(locale), Some(source)) = (id_of(call, 0), call.char_sequence_text(source)) else {
        return Ok(None);
    };
    if !icu::is_available() {
        return Ok(None);
    }
    let units: Vec<u16> = source.encode_utf16().collect();
    let rest = String::from_utf16_lossy(&units[*start as usize..]);
    let matched_name = |zone_id: &str| {
        (0..4)
            .filter_map(|kind| Some((icu::zone_display_name(zone_id, kind, &locale)?, kind)))
            .filter(|(name, _)| {
                rest.get(..name.len())
                    .is_some_and(|text| text.to_lowercase() == name.to_lowercase())
            })
            .max_by_key(|(name, kind)| (name.len(), -kind))
            .map(|(name, kind)| (name.encode_utf16().count(), kind >= 2))
    };
    let found = matched_name(current)
        .map(|found| (current.to_string(), found))
        .or_else(|| {
            let zone_id = icu::zone_named_at_start(&locale, &rest)?;
            let found = matched_name(&zone_id)?;
            Some((zone_id, found))
        });
    let Some((zone_id, (length, is_daylight))) = found else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    call.vm()
        .new_java_object(
            ZONE_NAME_MATCH,
            &["I", "Ljava/lang/String;", "Z"],
            &[
                DexValue::Int(length as i32),
                DexValue::String(zone_id.into()),
                DexValue::Int(is_daylight.into()),
            ],
            call.depth(),
        )
        .map(|found| Some(DexExecutionResult::Value(found)))
}

fn filled_zone_strings(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(locale), Some(zone_ids)) = (
        locale_id(call, 0)?,
        call.arg(1).and_then(|ids| call.vm().array_to_vec(ids)),
    ) else {
        return Ok(None);
    };
    if !icu::is_available() {
        return Ok(None);
    }
    let rows = zone_ids
        .into_iter()
        .map(|id| {
            let names = call.vm().string_text(&id).map(|id| {
                [0, 1, 2, 3].map(|kind| {
                    icu::zone_display_name(&id, kind, &locale)
                        .map_or(DexValue::Null, |name| DexValue::String(name.into()))
                })
            });
            let row = [id].into_iter().chain(names.into_iter().flatten());
            call.alloc_filled_array("[Ljava/lang/String;", row.collect())
        })
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[[Ljava/lang/String;", rows),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_icu_gives_norwegian_months_and_week_rules() {
        let months = icu::date_symbols("nb_NO", 1).unwrap();
        assert_eq!(
            (months[0].as_str(), months[9].as_str()),
            ("januar", "oktober")
        );
        assert_eq!(icu::week_data("nb_NO"), Some((2, 4)));
        assert_eq!(icu::week_data("en_US"), Some((1, 1)));
    }
}
