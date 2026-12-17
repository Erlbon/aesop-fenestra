use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

// cite: libcore MatchResult.java#MatchResult
// cite: libcore Pattern.java#Pattern
// cite: libcore Matcher.java#Matcher
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/regex/MatchResult;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore MatchResult.java#group, start, end
            MethodSpec {
                name: "group",
                proto: "()Ljava/lang/String;",
                handler: matcher_group,
            },
            MethodSpec {
                name: "group",
                proto: "(I)Ljava/lang/String;",
                handler: matcher_group,
            },
            MethodSpec {
                name: "start",
                proto: "()I",
                handler: matcher_start,
            },
            MethodSpec {
                name: "start",
                proto: "(I)I",
                handler: matcher_start,
            },
            MethodSpec {
                name: "end",
                proto: "()I",
                handler: matcher_end,
            },
            MethodSpec {
                name: "end",
                proto: "(I)I",
                handler: matcher_end,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/regex/Pattern;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Pattern.java#compile
            MethodSpec {
                name: "compile",
                proto: "(Ljava/lang/String;)Ljava/util/regex/Pattern;",
                handler: pattern_compile,
            },
            MethodSpec {
                name: "compile",
                proto: "(Ljava/lang/String;I)Ljava/util/regex/Pattern;",
                handler: pattern_compile_with_flags,
            },
            // cite: libcore Pattern.java#quote
            MethodSpec {
                name: "quote",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: pattern_quote,
            },
            // cite: libcore Pattern.java#matcher
            MethodSpec {
                name: "matcher",
                proto: "(Ljava/lang/CharSequence;)Ljava/util/regex/Matcher;",
                handler: pattern_matcher,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/regex/Matcher;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/regex/MatchResult;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Matcher.java#find, pattern, matches, group, start, end, replaceAll
            MethodSpec {
                name: "find",
                proto: "()Z",
                handler: matcher_find,
            },
            MethodSpec {
                name: "find",
                proto: "(I)Z",
                handler: matcher_find_from,
            },
            MethodSpec {
                name: "pattern",
                proto: "()Ljava/util/regex/Pattern;",
                handler: matcher_pattern,
            },
            // cite: libcore Matcher.java#region, lookingAt, useAnchoringBounds, useTransparentBounds
            MethodSpec {
                name: "region",
                proto: "(II)Ljava/util/regex/Matcher;",
                handler: matcher_region,
            },
            MethodSpec {
                name: "lookingAt",
                proto: "()Z",
                handler: matcher_looking_at,
            },
            MethodSpec {
                name: "useAnchoringBounds",
                proto: "(Z)Ljava/util/regex/Matcher;",
                handler: matcher_use_anchoring_bounds,
            },
            MethodSpec {
                name: "useTransparentBounds",
                proto: "(Z)Ljava/util/regex/Matcher;",
                handler: matcher_use_transparent_bounds,
            },
            MethodSpec {
                name: "matches",
                proto: "()Z",
                handler: matcher_matches,
            },
            MethodSpec {
                name: "group",
                proto: "()Ljava/lang/String;",
                handler: matcher_group,
            },
            MethodSpec {
                name: "group",
                proto: "(I)Ljava/lang/String;",
                handler: matcher_group,
            },
            MethodSpec {
                name: "start",
                proto: "()I",
                handler: matcher_start,
            },
            MethodSpec {
                name: "start",
                proto: "(I)I",
                handler: matcher_start,
            },
            MethodSpec {
                name: "end",
                proto: "()I",
                handler: matcher_end,
            },
            MethodSpec {
                name: "end",
                proto: "(I)I",
                handler: matcher_end,
            },
            MethodSpec {
                name: "replaceAll",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: matcher_replace_all,
            },
        ],
    },
];

fn pattern_compile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_pattern_compile(invocation)
        .map(DexExecutionResult::Value))
}

fn pattern_compile_with_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_pattern_compile_with_flags(invocation)
        .map(DexExecutionResult::Value))
}

fn pattern_quote(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(value)) = call.arg(0) else {
        return Ok(None);
    };
    let quoted = if value.contains("\\E") {
        let mut quoted = String::with_capacity(value.len() * 2);
        quoted.push_str("\\Q");
        let mut rest: &str = value.as_ref();
        while let Some(index) = rest.find("\\E") {
            quoted.push_str(&rest[..index]);
            quoted.push_str("\\E\\\\E\\Q");
            rest = &rest[index + 2..];
        }
        quoted.push_str(rest);
        quoted.push_str("\\E");
        quoted
    } else {
        format!("\\Q{value}\\E")
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        quoted,
    )))))
}

fn pattern_matcher(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_pattern_matcher(invocation)
        .map(DexExecutionResult::Value))
}

fn matcher_find(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_find(invocation)
        .map(DexExecutionResult::Int))
}

fn matcher_find_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_find_from(invocation)
        .map(DexExecutionResult::Int))
}

fn matcher_pattern(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_pattern(invocation)
        .map(DexExecutionResult::Value))
}

fn matcher_region(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_region(invocation)
        .map(DexExecutionResult::Value))
}

fn matcher_looking_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_looking_at(invocation)
        .map(DexExecutionResult::Int))
}

fn matcher_use_anchoring_bounds(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_set_bounds(invocation, true)
        .map(DexExecutionResult::Value))
}

fn matcher_use_transparent_bounds(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_set_bounds(invocation, false)
        .map(DexExecutionResult::Value))
}

fn matcher_matches(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_matches(invocation)
        .map(DexExecutionResult::Int))
}

fn matcher_group(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_group(invocation)
        .map(DexExecutionResult::Value))
}

fn matcher_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_start(invocation)
        .map(DexExecutionResult::Int))
}

fn matcher_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_end(invocation)
        .map(DexExecutionResult::Int))
}

fn matcher_replace_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .regex_matcher_replace_all(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}
