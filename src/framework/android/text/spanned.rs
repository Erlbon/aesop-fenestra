use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::prelude::{map_identity_key, value_class_descriptor};
use crate::framework::state::SpannableSpanState;
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base GetChars.java#GetChars
// cite: frameworks-base Spanned.java#Spanned, getSpans, getSpanStart, getSpanEnd, getSpanFlags, nextSpanTransition
// cite: frameworks-base Spannable.java#Spannable, setSpan
// cite: frameworks-base Editable.java#Editable
// cite: frameworks-base ParcelableSpan.java#ParcelableSpan
pub(crate) const SPANNED_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: spanned_length,
    },
    MethodSpec {
        name: "charAt",
        proto: "(I)C",
        handler: spanned_char_at,
    },
    MethodSpec {
        name: "subSequence",
        proto: "(II)Ljava/lang/CharSequence;",
        handler: spanned_sub_sequence,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: spanned_to_string,
    },
    MethodSpec {
        name: "getSpans",
        proto: "(IILjava/lang/Class;)[Ljava/lang/Object;",
        handler: spanned_get_spans,
    },
    MethodSpec {
        name: "getSpanStart",
        proto: "(Ljava/lang/Object;)I",
        handler: spanned_get_span_start,
    },
    MethodSpec {
        name: "getSpanEnd",
        proto: "(Ljava/lang/Object;)I",
        handler: spanned_get_span_end,
    },
    MethodSpec {
        name: "getSpanFlags",
        proto: "(Ljava/lang/Object;)I",
        handler: spanned_get_span_flags,
    },
    MethodSpec {
        name: "nextSpanTransition",
        proto: "(IILjava/lang/Class;)I",
        handler: spanned_next_span_transition,
    },
];

pub(crate) const SPANNABLE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: spanned_length,
    },
    MethodSpec {
        name: "charAt",
        proto: "(I)C",
        handler: spanned_char_at,
    },
    MethodSpec {
        name: "subSequence",
        proto: "(II)Ljava/lang/CharSequence;",
        handler: spanned_sub_sequence,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: spanned_to_string,
    },
    MethodSpec {
        name: "getSpans",
        proto: "(IILjava/lang/Class;)[Ljava/lang/Object;",
        handler: spanned_get_spans,
    },
    MethodSpec {
        name: "getSpanStart",
        proto: "(Ljava/lang/Object;)I",
        handler: spanned_get_span_start,
    },
    MethodSpec {
        name: "getSpanEnd",
        proto: "(Ljava/lang/Object;)I",
        handler: spanned_get_span_end,
    },
    MethodSpec {
        name: "getSpanFlags",
        proto: "(Ljava/lang/Object;)I",
        handler: spanned_get_span_flags,
    },
    MethodSpec {
        name: "nextSpanTransition",
        proto: "(IILjava/lang/Class;)I",
        handler: spanned_next_span_transition,
    },
    MethodSpec {
        name: "setSpan",
        proto: "(Ljava/lang/Object;III)V",
        handler: spannable_set_span,
    },
];

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/text/GetChars;",
        superclass: None,
        interfaces: &["Ljava/lang/CharSequence;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/Spanned;",
        superclass: None,
        interfaces: &["Ljava/lang/CharSequence;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SPANNED_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/Spannable;",
        superclass: None,
        interfaces: &["Landroid/text/Spanned;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SPANNABLE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/Editable;",
        superclass: None,
        interfaces: &[
            "Ljava/lang/CharSequence;",
            "Landroid/text/GetChars;",
            "Landroid/text/Spannable;",
            "Ljava/lang/Appendable;",
        ],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: super::spannable_string::EDITABLE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/ParcelableSpan;",
        superclass: None,
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

// cite: frameworks-base Spannable.java#setSpan
pub(crate) fn spannable_set_span(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 5
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let DexValue::Int(start) = args[2] else {
        return Ok(None);
    };
    let DexValue::Int(end) = args[3] else {
        return Ok(None);
    };
    let DexValue::Int(flags) = args[4] else {
        return Ok(None);
    };
    let Some(text) = call.char_sequence_text(&args[0]) else {
        return Ok(None);
    };
    let Ok(length) = i32::try_from(text.encode_utf16().count()) else {
        return Ok(None);
    };
    if start < 0 || end < start || end > length {
        return Ok(None);
    }

    let key = call.value_identity_key(&args[0]);
    call.text_mut()
        .spannable_spans
        .entry(key)
        .or_default()
        .push(SpannableSpanState {
            value: args[1].clone(),
            start,
            end,
            flags,
        });

    Ok(Some(DexExecutionResult::Void))
}

fn span_matches_type(vm: &dyn FrameworkVm, span: &DexValue, target: Option<&str>) -> bool {
    let Some(target) = target.filter(|target| *target != "Ljava/lang/Object;") else {
        return true;
    };
    value_class_descriptor(span).is_some_and(|span| vm.descriptor_matches_type(span, target))
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base SpannableStringInternal.java#getSpans
    /// The spans of `text` that overlap `start..end` and are a `target`; `None` takes every span.
    pub(crate) fn spans_overlapping(
        &self,
        text: &DexValue,
        start: i32,
        end: i32,
        target: Option<&str>,
    ) -> Vec<DexValue> {
        let spans = self
            .framework()
            .text
            .borrow()
            .spannable_spans
            .get(&map_identity_key(text))
            .cloned()
            .unwrap_or_default();
        spans
            .into_iter()
            .filter(|span| span.start <= end && span.end >= start)
            .filter(|span| {
                span.start == span.end || start == end || (span.start != end && span.end != start)
            })
            .map(|span| span.value)
            .filter(|span| span_matches_type(self, span, target))
            .collect()
    }
}

pub(crate) fn spanned_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let text = call.char_sequence_text(receiver).unwrap_or_default();
    Ok(Some(DexExecutionResult::Int(
        text.encode_utf16().count() as i32
    )))
}

pub(crate) fn spanned_char_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(index) = args[1] else {
        return Ok(None);
    };
    let text = call.char_sequence_text(&args[0]).unwrap_or_default();
    let ch = usize::try_from(index)
        .ok()
        .and_then(|idx| text.encode_utf16().nth(idx))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(i32::from(ch))))
}

pub(crate) fn spanned_sub_sequence(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 {
        return Ok(None);
    }
    let (DexValue::Int(start), DexValue::Int(end)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let text = call.char_sequence_text(&args[0]).unwrap_or_default();
    let units: Vec<u16> = text.encode_utf16().collect();
    let s = usize::try_from((*start).max(0))
        .unwrap_or(0)
        .min(units.len());
    let e = usize::try_from((*end).max(0))
        .unwrap_or(s)
        .clamp(s, units.len());
    let slice = String::from_utf16_lossy(&units[s..e]);
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(slice),
    ))))
}

pub(crate) fn spanned_to_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let text = call.char_sequence_text(receiver).unwrap_or_default();
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(text),
    ))))
}

// cite: frameworks-base SpannableStringInternal.java#getSpans
pub(crate) fn spanned_get_spans(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 {
        return Ok(None);
    }
    let (DexValue::Int(query_start), DexValue::Int(query_end)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let target = class_reference_descriptor_from_value(&args[3]);
    let matched = call
        .vm()
        .spans_overlapping(&args[0], *query_start, *query_end, target);
    let array_desc = target
        .map(|desc| format!("[{desc}"))
        .unwrap_or_else(|| "[Ljava/lang/Object;".to_owned());
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array(&array_desc, matched),
    )))
}

pub(crate) fn spanned_get_span_start(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    let target = call.value_identity_key(&args[1]);
    let start = call
        .text()
        .spannable_spans
        .get(&key)
        .and_then(|spans| {
            spans
                .iter()
                .rev()
                .find(|span| call.value_identity_key(&span.value) == target)
                .map(|span| span.start)
        })
        .unwrap_or(-1);
    Ok(Some(DexExecutionResult::Int(start)))
}

pub(crate) fn spanned_get_span_end(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    let target = call.value_identity_key(&args[1]);
    let end = call
        .text()
        .spannable_spans
        .get(&key)
        .and_then(|spans| {
            spans
                .iter()
                .rev()
                .find(|span| call.value_identity_key(&span.value) == target)
                .map(|span| span.end)
        })
        .unwrap_or(-1);
    Ok(Some(DexExecutionResult::Int(end)))
}

pub(crate) fn spanned_get_span_flags(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    let target = call.value_identity_key(&args[1]);
    let flags = call
        .text()
        .spannable_spans
        .get(&key)
        .and_then(|spans| {
            spans
                .iter()
                .rev()
                .find(|span| call.value_identity_key(&span.value) == target)
                .map(|span| span.flags)
        })
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(flags)))
}

// cite: frameworks-base SpannableStringInternal.java#nextSpanTransition
pub(crate) fn spanned_next_span_transition(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 {
        return Ok(None);
    }
    let (DexValue::Int(start), DexValue::Int(limit)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let start = *start;
    let limit = *limit;
    let key = call.value_identity_key(&args[0]);
    let spans = call
        .text()
        .spannable_spans
        .get(&key)
        .cloned()
        .unwrap_or_default();
    let target = class_reference_descriptor_from_value(&args[3]);
    let mut next = limit;
    for span in spans {
        if !span_matches_type(call.vm(), &span.value, target) {
            continue;
        }
        if span.start > start && span.start < next {
            next = span.start;
        }
        if span.end > start && span.end < next {
            next = span.end;
        }
    }
    Ok(Some(DexExecutionResult::Int(next)))
}
