use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::primitives_impl as java_primitives;
use crate::framework::java::net::errors;
use crate::framework::javax::net::ssl::values::field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ENUM, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

// cite: libcore Locale.java#Locale, ROOT, US, UK, ENGLISH, CANADA, CANADA_FRENCH, FRANCE, GERMAN
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/Locale;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "ROOT",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_root),
            },
            StaticFieldSpec {
                name: "US",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_us),
            },
            StaticFieldSpec {
                name: "UK",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_uk),
            },
            StaticFieldSpec {
                name: "ENGLISH",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_english),
            },
            StaticFieldSpec {
                name: "CANADA",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_canada),
            },
            StaticFieldSpec {
                name: "CANADA_FRENCH",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_canada_french),
            },
            StaticFieldSpec {
                name: "FRANCE",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_france),
            },
            StaticFieldSpec {
                name: "GERMAN",
                type_descriptor: "Ljava/util/Locale;",
                value: StaticFieldValue::Dynamic(locale_german),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getDefault",
                proto: "()Ljava/util/Locale;",
                handler: locale_get_default,
            },
            // cite: libcore Locale.java#getDefault, getInstance, getVariant, hasExtensions, getUnicodeLocaleType, equals, hashCode, toString
            MethodSpec {
                name: "getDefault",
                proto: "(Ljava/util/Locale$Category;)Ljava/util/Locale;",
                handler: locale_get_category_default,
            },
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/util/Locale;",
                handler: locale_get_instance,
            },
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Lsun/util/locale/LocaleExtensions;)Ljava/util/Locale;",
                handler: locale_get_script_instance,
            },
            MethodSpec {
                name: "getVariant",
                proto: "()Ljava/lang/String;",
                handler: locale_get_variant,
            },
            MethodSpec {
                name: "hasExtensions",
                proto: "()Z",
                handler: locale_has_extensions,
            },
            MethodSpec {
                name: "getUnicodeLocaleType",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: locale_get_unicode_locale_type,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: locale_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: locale_hash_code,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: locale_to_string,
            },
            MethodSpec {
                name: "forLanguageTag",
                proto: "(Ljava/lang/String;)Ljava/util/Locale;",
                handler: locale_for_language_tag,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: locale_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Ljava/lang/String;)V",
                handler: locale_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                handler: locale_init,
            },
            MethodSpec {
                name: "getCountry",
                proto: "()Ljava/lang/String;",
                handler: locale_get_country,
            },
            // cite: libcore Locale.java#getLanguage
            MethodSpec {
                name: "getLanguage",
                proto: "()Ljava/lang/String;",
                handler: locale_get_language,
            },
            // cite: libcore Locale.java#getScript, toLanguageTag
            MethodSpec {
                name: "getScript",
                proto: "()Ljava/lang/String;",
                handler: locale_get_script,
            },
            MethodSpec {
                name: "toLanguageTag",
                proto: "()Ljava/lang/String;",
                handler: locale_to_language_tag,
            },
            // cite: libcore Locale.java#getBaseLocale
            MethodSpec {
                name: "getBaseLocale",
                proto: "()Lsun/util/locale/BaseLocale;",
                handler: locale_get_base_locale,
            },
            MethodSpec {
                name: "getDisplayLanguage",
                proto: "()Ljava/lang/String;",
                handler: locale_get_display_language,
            },
        ],
    },
    // cite: libcore Locale.java#Category, DISPLAY, FORMAT
    FrameworkClassSpec {
        descriptor: "Ljava/util/Locale$Category;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["DISPLAY", "FORMAT"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

// cite: libcore Locale.java#Builder, setLanguage, setScript, setRegion, setVariant, build
// cite: libcore LanguageTag.java#isLanguage, isScript, isVariant
pub(crate) const BUILDER_CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/util/Locale$Builder;",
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
            proto: "()V",
            handler: |_| Ok(Some(DexExecutionResult::Void)),
        },
        MethodSpec {
            name: "setLanguage",
            proto: "(Ljava/lang/String;)Ljava/util/Locale$Builder;",
            handler: |call| {
                set_builder_part(call, "language", |text| {
                    (2..=8).contains(&text.len()) && is_alphabetic(text)
                })
            },
        },
        MethodSpec {
            name: "setScript",
            proto: "(Ljava/lang/String;)Ljava/util/Locale$Builder;",
            handler: |call| {
                set_builder_part(call, "script", |text| {
                    text.len() == 4 && is_alphabetic(text)
                })
            },
        },
        MethodSpec {
            name: "setRegion",
            proto: "(Ljava/lang/String;)Ljava/util/Locale$Builder;",
            handler: |call| set_builder_part(call, "country", is_region),
        },
        MethodSpec {
            name: "setVariant",
            proto: "(Ljava/lang/String;)Ljava/util/Locale$Builder;",
            handler: |call| {
                set_builder_part(call, "variant", |text| {
                    text.split(['-', '_']).all(is_variant)
                })
            },
        },
        MethodSpec {
            name: "build",
            proto: "()Ljava/util/Locale;",
            handler: locale_builder_build,
        },
    ],
}];

fn is_alphabetic(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_alphabetic())
}

// cite: libcore LanguageTag.java#isRegion
pub(crate) fn is_region(text: &str) -> bool {
    (text.len() == 2 && is_alphabetic(text))
        || (text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_variant(text: &str) -> bool {
    (5..=8).contains(&text.len()) || (text.len() == 4 && text.as_bytes()[0].is_ascii_digit())
}

fn set_builder_part(
    call: &FrameworkCall<'_>,
    name: &str,
    is_well_formed: fn(&str) -> bool,
) -> Result<Option<DexExecutionResult>> {
    let Some([builder, value]) = call.args() else {
        return Ok(None);
    };
    let text = call.vm().string_text(value).unwrap_or_default();
    if !text.is_empty() && !is_well_formed(&text) {
        return Ok(Some(errors::throw(
            call,
            "Ljava/util/IllformedLocaleException;",
            &format!("Ill-formed {name}: {text}"),
        )));
    }
    let text = DexValue::String(text.into());
    call.write_field(builder, &locale_text_field(name), text);
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn locale_builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0) else {
        return Ok(None);
    };
    let [language, script, country, variant] =
        ["language", "script", "country", "variant"].map(|name| {
            call.read_field(builder, &locale_text_field(name))
                .and_then(|text| call.vm().string_text(&text))
                .unwrap_or_default()
        });
    let locale = call.alloc_object("Ljava/util/Locale;");
    let parts = [language, script, country, variant].map(|part| DexValue::String(part.into()));
    let [language, script, country, variant] = &parts;
    Ok(Some(store_locale(
        call,
        &locale,
        [language, script, country, variant],
    )))
}

fn locale_root(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:ROOT",
    )))
}
fn locale_us(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:US",
    )))
}
fn locale_uk(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:UK",
    )))
}
fn locale_english(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:ENGLISH",
    )))
}
fn locale_canada(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:CANADA",
    )))
}
fn locale_canada_french(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:CANADA_FRENCH",
    )))
}
fn locale_france(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:FRANCE",
    )))
}
fn locale_german(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:GERMAN",
    )))
}

fn locale_get_default(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from("Ljava/util/Locale;:default"),
    ))))
}

fn locale_for_language_tag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::locale_for_language_tag(invocation).map(DexExecutionResult::Value))
}

fn locale_get_country(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call).map(|locale| locale_string(locale.region)))
}

fn locale_get_language(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call).map(|locale| locale_string(locale.language)))
}

fn locale_get_display_language(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from("English"),
    ))))
}

#[derive(PartialEq, Eq)]
struct LocaleParts {
    language: String,
    script: String,
    region: String,
    variant: String,
    extensions: String,
}

impl LocaleParts {
    // cite: libcore BaseLocale.java#getInstance, BaseLocale
    // cite: libcore Locale.java#getCompatibilityExtensions
    fn new(language: &str, script: &str, region: &str, variant: &str) -> Self {
        let language = match language.to_ascii_lowercase().as_str() {
            "he" => "iw".to_owned(),
            "yi" => "ji".to_owned(),
            "id" => "in".to_owned(),
            language => language.to_owned(),
        };
        let mut script = script.to_ascii_lowercase();
        if let Some(first) = script.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let region = region.to_ascii_uppercase();
        let extensions = match (language.as_str(), script.as_str(), region.as_str(), variant) {
            ("ja", "", "JP", "JP") => "u-ca-japanese",
            ("th", "", "TH", "TH") => "u-nu-thai",
            _ => "",
        };
        Self {
            extensions: extensions.to_owned(),
            language,
            script,
            region,
            variant: variant.to_owned(),
        }
    }

    // cite: libcore LanguageTag.java#parseLanguage, parseExtlangs, parseScript, parseRegion, parseVariants, parseExtensions
    fn from_tag(tag: &str) -> Self {
        let mut parts = tag.split(['-', '_']).peekable();
        let mut language = parts
            .next_if(|part| (2..=8).contains(&part.len()) && is_alphabetic(part))
            .filter(|part| *part != "und")
            .unwrap_or("");
        if let Some(extended) = parts.next_if(|part| part.len() == 3 && is_alphabetic(part)) {
            language = extended;
        }
        if language.is_empty() {
            parts.next_if_eq(&"");
        }
        let script = parts
            .next_if(|part| part.len() == 4 && is_alphabetic(part))
            .unwrap_or("");
        let region = parts.next_if(|part| is_region(part)).unwrap_or("");
        let variants: Vec<&str> =
            std::iter::from_fn(|| parts.next_if(|part| is_variant(part))).collect();
        let mut locale = Self::new(language, script, region, &variants.join("_"));
        if parts.peek().is_some_and(|part| part.len() == 1) {
            locale.extensions = parts.collect::<Vec<_>>().join("-").to_ascii_lowercase();
        }
        locale
    }

    // cite: libcore UnicodeLocaleExtension.java#getUnicodeLocaleType
    fn unicode_type(&self, key: &str) -> Option<String> {
        let keywords = self.extensions.strip_prefix("u-")?;
        let mut parts = keywords
            .split('-')
            .take_while(|part| part.len() != 1)
            .skip_while(|part| *part != key);
        parts.next()?;
        let types: Vec<&str> = parts.take_while(|part| part.len() != 2).collect();
        Some(types.join("-"))
    }

    // cite: libcore BaseLocale.java#hashCode
    fn hash_code(&self) -> i32 {
        let base = [&self.language, &self.script, &self.region, &self.variant]
            .iter()
            .fold(0i32, |hash, text| {
                hash.wrapping_mul(31).wrapping_add(text_hash(text))
            });
        base ^ text_hash(&self.extensions)
    }

    // cite: libcore Locale.java#toString
    fn text(&self) -> String {
        let mut text = self.language.clone();
        let named = !self.language.is_empty() || !self.region.is_empty();
        let more = [&self.variant, &self.script, &self.extensions]
            .iter()
            .any(|part| !part.is_empty());
        if !self.region.is_empty() || (named && more) {
            text.push('_');
            text.push_str(&self.region);
        }
        if !named {
            return text;
        }
        if !self.variant.is_empty() {
            text.push('_');
            text.push_str(&self.variant);
        }
        if !self.script.is_empty() {
            text.push_str("_#");
            text.push_str(&self.script);
        }
        if !self.extensions.is_empty() {
            text.push_str(if self.script.is_empty() { "_#" } else { "_" });
            text.push_str(&self.extensions);
        }
        text
    }
}

fn text_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

fn locale_text_field(name: &str) -> crate::dex::DexFieldId {
    field("Ljava/util/Locale;", name, "Ljava/lang/String;")
}

// cite: libcore Locale.java#ROOT, US, UK, ENGLISH, CANADA, CANADA_FRENCH, FRANCE, GERMAN
fn locale_parts(call: &FrameworkCall<'_>, locale: &DexValue) -> Option<LocaleParts> {
    let DexValue::Reference(reference) = locale else {
        let [language, script, region, variant] =
            ["language", "script", "country", "variant"].map(|name| {
                call.read_field(locale, &locale_text_field(name))
                    .and_then(|text| call.vm().string_text(&text))
            });
        return Some(LocaleParts::new(&language?, &script?, &region?, &variant?));
    };
    Some(LocaleParts::from_tag(
        match reference.strip_prefix("Ljava/util/Locale;:")? {
            "ROOT" => "",
            "default" | "US" => "en-US",
            "UK" => "en-GB",
            "ENGLISH" => "en",
            "CANADA" => "en-CA",
            "CANADA_FRENCH" => "fr-CA",
            "FRANCE" => "fr-FR",
            "GERMAN" => "de",
            tag => tag,
        },
    ))
}

fn receiver_locale(call: &FrameworkCall<'_>) -> Option<LocaleParts> {
    locale_parts(call, call.arg(0)?)
}

pub(crate) fn locale_subtags(
    call: &FrameworkCall<'_>,
    locale: &DexValue,
) -> Option<(String, String, String)> {
    locale_parts(call, locale).map(|locale| (locale.language, locale.script, locale.region))
}

fn store_locale(
    call: &FrameworkCall<'_>,
    locale: &DexValue,
    [language, script, country, variant]: [&DexValue; 4],
) -> DexExecutionResult {
    let fields = [
        ("language", language),
        ("script", script),
        ("country", country),
        ("variant", variant),
    ];
    if fields
        .iter()
        .any(|(_, text)| call.vm().string_text(text).is_none())
    {
        return DexExecutionResult::Throw(call.alloc_object("Ljava/lang/NullPointerException;"));
    }
    for (name, text) in fields {
        call.write_field(locale, &locale_text_field(name), text.clone());
    }
    DexExecutionResult::Value(locale.clone())
}

// cite: libcore Locale.java#Locale
fn locale_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, language, rest @ ..]) = call.args() else {
        return Ok(None);
    };
    let empty = DexValue::String(std::rc::Rc::from(""));
    let country = rest.first().unwrap_or(&empty);
    let variant = rest.get(1).unwrap_or(&empty);
    Ok(Some(
        match store_locale(call, receiver, [language, &empty, country, variant]) {
            DexExecutionResult::Value(_) => DexExecutionResult::Void,
            thrown => thrown,
        },
    ))
}

// cite: libcore Locale.java#getInstance
fn locale_get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([language, country, variant]) = call.args() else {
        return Ok(None);
    };
    let script = DexValue::String(std::rc::Rc::from(""));
    let locale = call.alloc_object("Ljava/util/Locale;");
    Ok(Some(store_locale(
        call,
        &locale,
        [language, &script, country, variant],
    )))
}

// cite: libcore Locale.java#getInstance
fn locale_get_script_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([language, script, country, variant, DexValue::Null | DexValue::Int(0)]) = call.args()
    else {
        return Ok(None);
    };
    let locale = call.alloc_object("Ljava/util/Locale;");
    Ok(Some(store_locale(
        call,
        &locale,
        [language, script, country, variant],
    )))
}

// cite: libcore Locale.java#getDefault
fn locale_get_category_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if matches!(call.arg(0), Some(DexValue::Null | DexValue::Int(0))) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    locale_get_default(call)
}

fn locale_get_base_locale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(locale) = receiver_locale(call) else {
        return Ok(None);
    };
    let text = |part: String| DexValue::String(part.into());
    let base_locale = call.vm().call_java_static(
        "Lsun/util/locale/BaseLocale;",
        "getInstance",
        &["Ljava/lang/String;"; 4],
        "Lsun/util/locale/BaseLocale;",
        &[
            text(locale.language),
            text(locale.script),
            text(locale.region),
            text(locale.variant),
        ],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(base_locale)))
}

fn locale_get_variant(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call).map(|locale| locale_string(locale.variant)))
}

fn locale_has_extensions(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call)
        .map(|locale| DexExecutionResult::Int(i32::from(!locale.extensions.is_empty()))))
}

// cite: libcore Locale.java#getUnicodeLocaleType, isUnicodeExtensionKey
fn locale_get_unicode_locale_type(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, key]) = call.args() else {
        return Ok(None);
    };
    let Some(key) = call.vm().string_text(key) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    if key.len() != 2 || !key.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            &format!("Ill-formed Unicode locale key: {key}"),
        )));
    }
    Ok(receiver_locale(call).map(|locale| {
        locale
            .unicode_type(&key.to_ascii_lowercase())
            .map_or(DexExecutionResult::Value(DexValue::Null), locale_string)
    }))
}

// cite: libcore Locale.java#equals
fn locale_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    let equal = call.value_class_descriptor(other) == Some("Ljava/util/Locale;")
        && locale_parts(call, receiver) == locale_parts(call, other);
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

// cite: libcore Locale.java#hashCode
fn locale_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call).map(|locale| DexExecutionResult::Int(locale.hash_code())))
}

// cite: libcore Locale.java#toString
fn locale_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call).map(|locale| locale_string(locale.text())))
}

fn locale_string(text: String) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(text)))
}

fn locale_get_script(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale(call).map(|locale| locale_string(locale.script)))
}

// cite: libcore Locale.java#toLanguageTag
// cite: libcore LanguageTag.java#parseLocale
fn locale_to_language_tag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(locale) = receiver_locale(call) else {
        return Ok(None);
    };
    if !locale.variant.is_empty() || !locale.extensions.is_empty() {
        return Ok(None);
    }
    let mut tag = match locale.language.as_str() {
        "" => "und",
        "iw" => "he",
        "ji" => "yi",
        "in" => "id",
        language => language,
    }
    .to_owned();
    for subtag in [locale.script, locale.region] {
        if !subtag.is_empty() {
            tag.push('-');
            tag.push_str(&subtag);
        }
    }
    Ok(Some(locale_string(tag)))
}
