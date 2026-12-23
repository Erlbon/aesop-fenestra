use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::primitives_impl as java_primitives;
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::java::net::errors;
use crate::framework::javax::net::ssl::values::field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_ENUM, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

// cite: libcore Objects.java#Objects
// cite: libcore Locale.java#Locale, ROOT, US, UK, ENGLISH, CANADA, CANADA_FRENCH, FRANCE, GERMAN
// cite: libcore BitSet.java#BitSet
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
        let alphabetic = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphabetic());
        let mut parts = tag.split(['-', '_']).peekable();
        let mut language = parts
            .next_if(|part| (2..=8).contains(&part.len()) && alphabetic(part))
            .filter(|part| *part != "und")
            .unwrap_or("");
        if let Some(extended) = parts.next_if(|part| part.len() == 3 && alphabetic(part)) {
            language = extended;
        }
        if language.is_empty() {
            parts.next_if_eq(&"");
        }
        let script = parts
            .next_if(|part| part.len() == 4 && alphabetic(part))
            .unwrap_or("");
        let region = parts
            .next_if(|part| {
                (part.len() == 2 && alphabetic(part))
                    || (part.len() == 3 && part.bytes().all(|byte| byte.is_ascii_digit()))
            })
            .unwrap_or("");
        let variants: Vec<&str> = std::iter::from_fn(|| {
            parts.next_if(|part| {
                (5..=8).contains(&part.len())
                    || (part.len() == 4 && part.as_bytes()[0].is_ascii_digit())
            })
        })
        .collect();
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

pub(crate) fn receiver_locale_subtags(
    call: &FrameworkCall<'_>,
) -> Option<(String, String, String)> {
    receiver_locale(call).map(|locale| (locale.language, locale.script, locale.region))
}

// cite: libcore DecimalFormatSymbols.java#initialize
pub(crate) fn locale_writes_numbers_in_english(
    call: &FrameworkCall<'_>,
    locale: &DexValue,
) -> bool {
    locale_parts(call, locale).is_some_and(|locale| {
        locale.extensions.is_empty()
            && (locale.language.is_empty()
                || (locale.language == "en"
                    && locale.variant.is_empty()
                    && !matches!(
                        locale.region.as_str(),
                        "AT" | "BE" | "CH" | "DE" | "DK" | "FI" | "NL" | "SE" | "SI" | "ZA"
                    )))
    })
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
    let Some([receiver, language, country, variant]) = call.args() else {
        return Ok(None);
    };
    let script = DexValue::String(std::rc::Rc::from(""));
    Ok(Some(
        match store_locale(call, receiver, [language, &script, country, variant]) {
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
