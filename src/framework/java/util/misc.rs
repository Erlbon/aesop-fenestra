use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::primitives_impl as java_primitives;
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::java::util::iso_languages::ISO_LANGUAGES;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

// cite: libcore Objects.java#Objects
// cite: libcore Locale.java#Locale, ROOT, US, UK, ENGLISH, CANADA, CANADA_FRENCH, FRANCE, GERMAN
// cite: libcore BitSet.java#BitSet
// cite: libcore Formatter.java#Formatter, format, toString
// cite: libcore Currency.java#Currency
// cite: libcore NoSuchElementException.java#NoSuchElementException
// cite: libcore ConcurrentModificationException.java#ConcurrentModificationException
// cite: libcore Level.java#Level, OFF, SEVERE, WARNING, INFO, CONFIG, FINE, FINER, FINEST, ALL
// cite: libcore Logger.java#Logger, getLogger, isLoggable, log, info, warning, severe, fine, finer, finest
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/Objects;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Objects.java#equals
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                handler: objects_equals,
            },
            MethodSpec {
                name: "toString",
                proto: "(Ljava/lang/Object;)Ljava/lang/String;",
                handler: objects_to_string,
            },
            // cite: libcore Objects.java#nonNull, isNull
            MethodSpec {
                name: "nonNull",
                proto: "(Ljava/lang/Object;)Z",
                handler: objects_non_null,
            },
            MethodSpec {
                name: "isNull",
                proto: "(Ljava/lang/Object;)Z",
                handler: objects_is_null,
            },
            MethodSpec {
                name: "requireNonNull",
                proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
                handler: objects_require_non_null,
            },
            MethodSpec {
                name: "requireNonNull",
                proto: "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;",
                handler: objects_require_non_null,
            },
        ],
    },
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
            MethodSpec {
                name: "forLanguageTag",
                proto: "(Ljava/lang/String;)Ljava/util/Locale;",
                handler: locale_for_language_tag,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                handler: locale_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: locale_init_language,
            },
            // cite: libcore Locale.java#getISOLanguages, getISO3Language
            MethodSpec {
                name: "getISOLanguages",
                proto: "()[Ljava/lang/String;",
                handler: locale_get_iso_languages,
            },
            MethodSpec {
                name: "getISO3Language",
                proto: "()Ljava/lang/String;",
                handler: locale_get_iso3_language,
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
            MethodSpec {
                name: "getDisplayLanguage",
                proto: "()Ljava/lang/String;",
                handler: locale_get_display_language,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Formatter;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;", "Ljava/io/Flushable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Appendable;Ljava/util/Locale;)V",
                handler: formatter_init,
            },
            MethodSpec {
                name: "format",
                proto: "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/util/Formatter;",
                handler: formatter_format,
            },
            MethodSpec {
                name: "format",
                proto:
                    "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/util/Formatter;",
                handler: formatter_format,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: formatter_to_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/BitSet;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Currency;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/NoSuchElementException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/ConcurrentModificationException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/logging/Level;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "OFF",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_off),
            },
            StaticFieldSpec {
                name: "SEVERE",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_severe),
            },
            StaticFieldSpec {
                name: "WARNING",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_warning),
            },
            StaticFieldSpec {
                name: "INFO",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_info),
            },
            StaticFieldSpec {
                name: "CONFIG",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_config),
            },
            StaticFieldSpec {
                name: "FINE",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_fine),
            },
            StaticFieldSpec {
                name: "FINER",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_finer),
            },
            StaticFieldSpec {
                name: "FINEST",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_finest),
            },
            StaticFieldSpec {
                name: "ALL",
                type_descriptor: "Ljava/util/logging/Level;",
                value: StaticFieldValue::Dynamic(level_all),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: libcore Level.java#intValue
            MethodSpec {
                name: "intValue",
                proto: "()I",
                handler: level_int_value,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/logging/Logger;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getLogger",
                proto: "(Ljava/lang/String;)Ljava/util/logging/Logger;",
                handler: logger_get_logger,
            },
            MethodSpec {
                name: "getLogger",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/util/logging/Logger;",
                handler: logger_get_logger,
            },
            MethodSpec {
                name: "isLoggable",
                proto: "(Ljava/util/logging/Level;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "log",
                proto: "(Ljava/util/logging/Level;Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "log",
                proto: "(Ljava/util/logging/Level;Ljava/lang/String;Ljava/lang/Object;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "log",
                proto: "(Ljava/util/logging/Level;Ljava/lang/String;[Ljava/lang/Object;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "log",
                proto: "(Ljava/util/logging/Level;Ljava/lang/String;Ljava/lang/Throwable;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "info",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "warning",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "severe",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "fine",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "finer",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "finest",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            // cite: libcore Logger.java#setUseParentHandlers, setLevel, addHandler
            MethodSpec {
                name: "setUseParentHandlers",
                proto: "(Z)V",
                handler: logger_set_use_parent_handlers,
            },
            MethodSpec {
                name: "setLevel",
                proto: "(Ljava/util/logging/Level;)V",
                handler: logger_set_level,
            },
            MethodSpec {
                name: "addHandler",
                proto: "(Ljava/util/logging/Handler;)V",
                handler: logger_add_handler,
            },
        ],
    },
    // cite: libcore Handler.java#Handler
    FrameworkClassSpec {
        descriptor: "Ljava/util/logging/Handler;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_void,
        }],
    },
];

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

// cite: libcore Objects.java#equals
fn objects_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 2 {
        return Ok(None);
    }
    let left = &invocation.arguments[0];
    let right = &invocation.arguments[1];
    if left == right {
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    if matches!(left, DexValue::Null) || matches!(right, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    if let Some(class_descriptor) = call.value_class_descriptor(left).map(str::to_owned) {
        let equals_method = crate::dex::DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "equals".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "ZL".to_owned(),
                return_type: "Z".to_owned(),
                parameters: vec!["Ljava/lang/Object;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&class_descriptor, &equals_method)?
        {
            let result = call.vm().execute_method(
                None,
                &resolved,
                Some(&[left.clone(), right.clone()]),
                call.depth() + 1,
            )?;
            return match result {
                DexExecutionResult::Int(v) => Ok(Some(DexExecutionResult::Int(i32::from(v != 0)))),
                DexExecutionResult::Throw(ex) => Ok(Some(DexExecutionResult::Throw(ex))),
                DexExecutionResult::Parked(execution) => {
                    call.vm().discard_parked_execution(&execution);
                    Ok(None)
                }
                _ => Ok(None),
            };
        }
        if class_descriptor != "Ljava/lang/Object;" {
            let eq_inv = crate::dex_interpreter::DexInvocation {
                kind: crate::dex_interpreter::DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: smallvec::smallvec![left.clone(), right.clone()],
            };
            if let Some(result) = call
                .vm()
                .invoke_builtin_method(&equals_method, Some(&eq_inv))
            {
                return Ok(Some(result));
            }
        }
    }
    let equal = call
        .vm()
        .runtime_values_equal(left, right, call.depth() + 1, false)?;
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

// cite: libcore Objects.java#toString
fn objects_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 1 {
        return Ok(None);
    }
    let value = call
        .vm()
        .string_value_of_object(&invocation.arguments[0], call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(value),
    ))))
}

fn objects_non_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .map(|value| DexExecutionResult::Int(i32::from(!matches!(value, DexValue::Null)))))
}

fn objects_is_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .map(|value| DexExecutionResult::Int(i32::from(matches!(value, DexValue::Null)))))
}

fn objects_require_non_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::objects_require_non_null(invocation).map(DexExecutionResult::Value))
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
    Ok(receiver_locale_subtags(call).map(|(_, _, region)| locale_string(region)))
}

fn locale_get_language(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale_subtags(call).map(|(language, _, _)| locale_string(language)))
}

fn locale_get_display_language(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from("English"),
    ))))
}

fn level_off(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:OFF",
    )))
}

// cite: libcore Level.java#intValue
fn level_int_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Reference(reference)) = call.arg(0) else {
        return Ok(None);
    };
    let value = match reference.strip_prefix("Ljava/util/logging/Level;:") {
        Some("OFF") => i32::MAX,
        Some("SEVERE") => 1000,
        Some("WARNING") => 900,
        Some("INFO") => 800,
        Some("CONFIG") => 700,
        Some("FINE") => 500,
        Some("FINER") => 400,
        Some("FINEST") => 300,
        Some("ALL") => i32::MIN,
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Int(value)))
}
fn level_severe(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:SEVERE",
    )))
}
fn level_warning(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:WARNING",
    )))
}
fn level_info(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:INFO",
    )))
}
fn level_config(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:CONFIG",
    )))
}
fn level_fine(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:FINE",
    )))
}
fn level_finer(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:FINER",
    )))
}
fn level_finest(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:FINEST",
    )))
}
fn level_all(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/logging/Level;:ALL",
    )))
}

fn logger_get_logger(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let logger = call.alloc_object("Ljava/util/logging/Logger;");
    Ok(Some(DexExecutionResult::Value(logger)))
}

fn logger_field(name: &str, type_descriptor: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Ljava/util/logging/Logger;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn logger_set_use_parent_handlers(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(flag)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        receiver,
        &logger_field("useParentHandlers", "Z"),
        DexValue::Int(i32::from(*flag != 0)),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn logger_set_level(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, level]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        receiver,
        &logger_field("levelObject", "Ljava/util/logging/Level;"),
        level.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn logger_add_handler(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, handler]) = call.args() else {
        return Ok(None);
    };
    if matches!(handler, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let handlers_field = logger_field("handlers", "Ljava/util/List;");
    let handlers = match call.read_field(receiver, &handlers_field) {
        Some(list) if !matches!(list, DexValue::Null) => list,
        _ => {
            let list = call.alloc_object("Ljava/util/ArrayList;");
            call.collections_mut()
                .list_entries
                .insert_value(&list, Vec::new());
            call.write_field(receiver, &handlers_field, list.clone());
            list
        }
    };
    let key = call.value_identity_key(&handlers);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .push(handler.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: libcore Locale.java#ROOT, US, UK, ENGLISH, CANADA, CANADA_FRENCH, FRANCE, GERMAN, toLanguageTag
fn receiver_locale_subtags(call: &FrameworkCall<'_>) -> Option<(String, String, String)> {
    let receiver = call.arg(0)?;
    let tag = match receiver {
        DexValue::Reference(reference) => reference.strip_prefix("Ljava/util/Locale;:")?.to_owned(),
        _ => match call.read_field(receiver, &locale_tag_field())? {
            DexValue::String(tag) => tag.to_string(),
            _ => return None,
        },
    };
    locale_subtags(&tag)
}

fn locale_tag_field() -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Ljava/util/Locale;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "tag".to_owned(),
    }
}

// cite: libcore Locale.java#Locale
fn locale_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [receiver, DexValue::String(language), DexValue::String(country), DexValue::String(_)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let tag = DexValue::String(std::rc::Rc::from(format!("{language}-{country}")));
    let receiver = receiver.clone();
    call.write_field(&receiver, &locale_tag_field(), tag);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Locale.java#Locale
fn locale_init_language(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, language @ DexValue::String(_)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, language) = (receiver.clone(), language.clone());
    call.write_field(&receiver, &locale_tag_field(), language);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Locale.java#getISOLanguages, convertOldISOCodes
fn locale_get_iso_languages(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let languages = ISO_LANGUAGES
        .iter()
        .filter(|(language, _)| !matches!(*language, "iw" | "in" | "ji"))
        .map(|(language, _)| DexValue::String(std::rc::Rc::from(*language)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .allocate_filled_array("[Ljava/lang/String;".to_owned(), languages),
    )))
}

// cite: libcore Locale.java#getISO3Language
fn locale_get_iso3_language(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((language, _, _)) = receiver_locale_subtags(call) else {
        return Ok(None);
    };
    if language.is_empty() || language.len() == 3 {
        return Ok(Some(locale_string(language)));
    }
    Ok(ISO_LANGUAGES
        .iter()
        .find(|(two_letters, _)| *two_letters == language)
        .map(|(_, three_letters)| locale_string((*three_letters).to_owned())))
}

fn locale_subtags(tag: &str) -> Option<(String, String, String)> {
    let tag = match tag {
        "ROOT" => "",
        "default" | "US" => "en-US",
        "UK" => "en-GB",
        "ENGLISH" => "en",
        "CANADA" => "en-CA",
        "CANADA_FRENCH" => "fr-CA",
        "FRANCE" => "fr-FR",
        "GERMAN" => "de",
        tag => tag,
    };
    let mut parts = tag.split(['-', '_']);
    let language = parts.next().unwrap_or("").to_ascii_lowercase();
    let mut script = String::new();
    let mut region = String::new();
    for part in parts {
        if part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_alphabetic()) {
            script = part[..1].to_ascii_uppercase() + &part[1..].to_ascii_lowercase();
        } else if part.len() == 2 || part.len() == 3 {
            region = part.to_ascii_uppercase();
            break;
        } else {
            return None;
        }
    }
    Some((language, script, region))
}

fn locale_string(text: String) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(text)))
}

fn locale_get_script(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(receiver_locale_subtags(call).map(|(_, script, _)| locale_string(script)))
}

fn locale_to_language_tag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(
        receiver_locale_subtags(call).map(|(language, script, region)| {
            let mut tag = if language.is_empty() {
                "und".to_owned()
            } else {
                language
            };
            for subtag in [script, region] {
                if !subtag.is_empty() {
                    tag.push('-');
                    tag.push_str(&subtag);
                }
            }
            locale_string(tag)
        }),
    )
}

fn formatter_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_formatter(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn formatter_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .formatter_format(invocation)
        .map(DexExecutionResult::Value))
}

fn formatter_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .formatter_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}
