use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use regex_automata::hybrid::dfa::DFA;
use regex_automata::meta::Regex as SpanRegex;
use regex_automata::{Anchored, Input, MatchKind};

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::{utf16_units_before_byte, utf16_units_to_byte_index};
use crate::framework::java::net::errors;
use crate::framework::java::text::impls::{cached_regex, regex_replacement, string_regex_split};
use crate::framework::java_calls::{export, guest, GuestFlow};
use crate::framework::state::{RegexMatchRange, RegexMatcherState, RegexPatternState, RegexSearch};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, HandlerResult, MethodSpec, ACC_ABSTRACT, ACC_FINAL,
    ACC_INTERFACE, ACC_PUBLIC,
};
use crate::icu;

const MATCHER: &str = "Ljava/util/regex/Matcher;";
const IMMUTABLE_MATCH_RESULT: &str = "Ljava/util/regex/Matcher$ImmutableMatchResult;";
const INDEX_OUT_OF_BOUNDS_EXCEPTION: &str = "Ljava/lang/IndexOutOfBoundsException;";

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
            // cite: libcore Pattern.java#matches, split, flags
            MethodSpec {
                name: "matches",
                proto: "(Ljava/lang/String;Ljava/lang/CharSequence;)Z",
                handler: pattern_matches,
            },
            MethodSpec {
                name: "split",
                proto: "(Ljava/lang/CharSequence;)[Ljava/lang/String;",
                handler: pattern_split,
            },
            MethodSpec {
                name: "split",
                proto: "(Ljava/lang/CharSequence;I)[Ljava/lang/String;",
                handler: pattern_split,
            },
            MethodSpec {
                name: "flags",
                proto: "()I",
                handler: |call| {
                    let state = call.arg(0).and_then(|pattern| pattern_state(call, pattern));
                    Ok(state.map(|state| DexExecutionResult::Int(state.flags)))
                },
            },
            // cite: libcore Pattern.java#pattern
            MethodSpec {
                name: "pattern",
                proto: "()Ljava/lang/String;",
                handler: pattern_source,
            },
        ],
    },
    // cite: libcore Matcher.java#ImmutableMatchResult
    FrameworkClassSpec {
        descriptor: IMMUTABLE_MATCH_RESULT,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/regex/MatchResult;"],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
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
            // cite: libcore Matcher.java#usePattern, reset, toMatchResult, hitEnd, requireEnd
            MethodSpec {
                name: "usePattern",
                proto: "(Ljava/util/regex/Pattern;)Ljava/util/regex/Matcher;",
                handler: matcher_use_pattern,
            },
            MethodSpec {
                name: "reset",
                proto: "(Ljava/lang/CharSequence;)Ljava/util/regex/Matcher;",
                handler: matcher_reset,
            },
            MethodSpec {
                name: "toMatchResult",
                proto: "()Ljava/util/regex/MatchResult;",
                handler: matcher_to_match_result,
            },
            MethodSpec {
                name: "hitEnd",
                proto: "()Z",
                handler: matcher_hit_end,
            },
            MethodSpec {
                name: "requireEnd",
                proto: "()Z",
                handler: matcher_require_end,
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
            // cite: libcore Matcher.java#appendReplacement, appendTail, replaceFirst, quoteReplacement
            MethodSpec {
                name: "appendReplacement",
                proto: "(Ljava/lang/StringBuffer;Ljava/lang/String;)Ljava/util/regex/Matcher;",
                handler: matcher_append_replacement,
            },
            MethodSpec {
                name: "appendReplacement",
                proto: "(Ljava/lang/StringBuilder;Ljava/lang/String;)Ljava/util/regex/Matcher;",
                handler: matcher_append_replacement,
            },
            MethodSpec {
                name: "appendTail",
                proto: "(Ljava/lang/StringBuffer;)Ljava/lang/StringBuffer;",
                handler: matcher_append_tail,
            },
            MethodSpec {
                name: "appendTail",
                proto: "(Ljava/lang/StringBuilder;)Ljava/lang/StringBuilder;",
                handler: matcher_append_tail,
            },
            MethodSpec {
                name: "replaceFirst",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: matcher_replace_first,
            },
            MethodSpec {
                name: "quoteReplacement",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: matcher_quote_replacement,
            },
            // cite: libcore Matcher.java#reset, groupCount, regionStart, regionEnd, hasTransparentBounds, hasAnchoringBounds
            MethodSpec {
                name: "reset",
                proto: "()Ljava/util/regex/Matcher;",
                handler: matcher_reset_input,
            },
            MethodSpec {
                name: "groupCount",
                proto: "()I",
                handler: matcher_group_count,
            },
            MethodSpec {
                name: "regionStart",
                proto: "()I",
                handler: matcher_region_start,
            },
            MethodSpec {
                name: "regionEnd",
                proto: "()I",
                handler: matcher_region_end,
            },
            MethodSpec {
                name: "hasTransparentBounds",
                proto: "()Z",
                handler: matcher_has_transparent_bounds,
            },
            MethodSpec {
                name: "hasAnchoringBounds",
                proto: "()Z",
                handler: matcher_has_anchoring_bounds,
            },
            // cite: libcore Matcher.java#group, start, end
            MethodSpec {
                name: "group",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: matcher_group,
            },
            MethodSpec {
                name: "start",
                proto: "(Ljava/lang/String;)I",
                handler: matcher_start,
            },
            MethodSpec {
                name: "end",
                proto: "(Ljava/lang/String;)I",
                handler: matcher_end,
            },
        ],
    },
];

// cite: libcore PatternSyntaxException.java#PatternSyntaxException
pub(crate) fn refused_pattern(
    call: &FrameworkCall<'_>,
    pattern: &DexValue,
    flags: i32,
) -> HandlerResult {
    const SEEN_BY_ICU: i32 = 0x01 | 0x02 | 0x04 | 0x08 | 0x20;
    let Some(text) = call.vm().string_text(pattern) else {
        return Ok(None);
    };
    let (description, index) = match icu::pattern_error(&text, flags & SEEN_BY_ICU) {
        Some(error) => (error.description, error.index),
        None if icu::is_available() => return Ok(None),
        None => ("Syntax error in regexp pattern", -1),
    };
    let exception = call.vm().new_java_object(
        "Ljava/util/regex/PatternSyntaxException;",
        &["Ljava/lang/String;", "Ljava/lang/String;", "I"],
        &[
            DexValue::String(description.into()),
            pattern.clone(),
            DexValue::Int(index),
        ],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Throw(exception)))
}

fn pattern_compile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(invocation), Some(pattern)) = (call.invocation(), call.arg(0)) else {
        return Ok(None);
    };
    match call.vm().regex_pattern_compile(invocation) {
        Some(compiled) => Ok(Some(DexExecutionResult::Value(compiled))),
        None => refused_pattern(call, pattern, 0),
    }
}

fn pattern_compile_with_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(invocation), Some([pattern, DexValue::Int(flags)])) =
        (call.invocation(), call.args())
    else {
        return Ok(None);
    };
    match call.vm().regex_pattern_compile_with_flags(invocation) {
        Some(compiled) => Ok(Some(DexExecutionResult::Value(compiled))),
        None => refused_pattern(call, pattern, *flags),
    }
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

fn pattern_state(call: &FrameworkCall<'_>, pattern: &DexValue) -> Option<RegexPatternState> {
    let key = call.value_identity_key(pattern);
    call.text().regex_patterns.get(&key).cloned()
}

// cite: libcore Pattern.java#pattern
fn pattern_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|pattern| pattern_state(call, pattern))
        .map(|state| DexExecutionResult::Value(DexValue::String(state.source))))
}

fn pattern_matches(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const PATTERN: &str = "Ljava/util/regex/Pattern;";
    let Some([regex, input]) = call.args() else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let (regex, input) = (std::slice::from_ref(regex), std::slice::from_ref(input));
    let types = ["Ljava/lang/String;"];
    let pattern = vm.call_java_static(PATTERN, "compile", &types, PATTERN, regex, depth)?;
    let types = ["Ljava/lang/CharSequence;"];
    let matcher = export!(vm.try_java_method(&pattern, "matcher", &types, MATCHER, input, depth));
    vm.call_java_method(&matcher, "matches", &[], "Z", &[], depth)
        .map(|answer| Some(DexExecutionResult::Value(answer)))
}

fn pattern_split(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([pattern, input, limit @ ..]) = call.args() else {
        return Ok(None);
    };
    let limit = match limit {
        [DexValue::Int(limit)] => *limit,
        _ => 0,
    };
    let Some(state) = pattern_state(call, pattern) else {
        return Ok(None);
    };
    if is_null(input) {
        return Ok(Some(null_input(call)));
    }
    let input = call.vm().string_value_of_object(input, call.depth())?;
    let parts = string_regex_split(&input, &state.translated, limit).map(|parts| {
        let parts = parts
            .iter()
            .map(|part| DexValue::String(part.as_str().into()));
        call.vm()
            .allocate_filled_array("[Ljava/lang/String;".to_owned(), parts.collect())
    });
    Ok(parts.map(DexExecutionResult::Value))
}

// cite: libcore Pattern.java#matcher
fn pattern_matcher(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([pattern, input]) = call.args() else {
        return Ok(None);
    };
    let Some(state) = pattern_state(call, pattern) else {
        return Ok(None);
    };
    if is_null(input) {
        return Ok(Some(null_input(call)));
    }
    let input = call.vm().string_value_of_object(input, call.depth())?;
    let matcher = call.alloc_object("Ljava/util/regex/Matcher;");
    let key = call.value_identity_key(&matcher);
    call.text_mut().regex_matchers.insert(
        key,
        RegexMatcherState {
            pattern_object: pattern.clone(),
            pattern: state.translated,
            region: (0, input.len()),
            input: Rc::from(input),
            anchoring_bounds: true,
            transparent_bounds: false,
            last_groups: Vec::new(),
            last_search: None,
            next_search: Some(0),
            append_position: 0,
        },
    );
    Ok(Some(DexExecutionResult::Value(matcher)))
}

// cite: libcore Matcher.java#reset
fn null_input(call: &FrameworkCall<'_>) -> DexExecutionResult {
    errors::throw(call, errors::ILLEGAL_ARGUMENT_EXCEPTION, "input == null")
}

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

fn with_matcher<T>(
    call: &FrameworkCall<'_>,
    action: impl FnOnce(&mut RegexMatcherState) -> T,
) -> Option<T> {
    let key = call.value_identity_key(call.arg(0)?);
    call.text_mut().regex_matchers.get_mut(&key).map(action)
}

fn change_matcher(
    call: &FrameworkCall<'_>,
    action: impl FnOnce(&mut RegexMatcherState),
) -> Option<DexExecutionResult> {
    with_matcher(call, action)?;
    call.arg(0).cloned().map(DexExecutionResult::Value)
}

thread_local! {
    static SPAN_REGEXES: RefCell<HashMap<(Rc<str>, bool), Option<Rc<SpanRegex>>>> =
        RefCell::new(HashMap::new());
    static END_AUTOMATA: RefCell<HashMap<Rc<str>, Option<Rc<DFA>>>> = RefCell::new(HashMap::new());
}

fn has_possessive_quantifier(pattern: &str) -> bool {
    let mut previous = None;
    let mut escaped = false;
    for current in pattern.chars() {
        if current == '+' && matches!(previous, Some('+' | '*' | '?' | '}')) {
            return true;
        }
        previous = (!escaped).then_some(current);
        escaped = !escaped && current == '\\';
    }
    false
}

fn looks_past_its_end(pattern: &str) -> bool {
    ["$", "\\b", "\\B", "\\z", "\\Z", "(?=", "(?!"]
        .iter()
        .any(|assertion| pattern.contains(assertion))
}

fn span_regex(pattern: &Rc<str>, whole: bool) -> Option<Rc<SpanRegex>> {
    if has_possessive_quantifier(pattern) {
        return None;
    }
    let kind = if whole {
        MatchKind::All
    } else {
        MatchKind::LeftmostFirst
    };
    SPAN_REGEXES.with(|cache| {
        cache
            .borrow_mut()
            .entry((Rc::clone(pattern), whole))
            .or_insert_with(|| {
                SpanRegex::builder()
                    .configure(SpanRegex::config().match_kind(kind))
                    .build(pattern)
                    .ok()
                    .map(Rc::new)
            })
            .clone()
    })
}

fn end_automaton(pattern: &Rc<str>) -> Option<Rc<DFA>> {
    if has_possessive_quantifier(pattern) {
        return None;
    }
    END_AUTOMATA.with(|cache| {
        cache
            .borrow_mut()
            .entry(Rc::clone(pattern))
            .or_insert_with(|| {
                DFA::builder()
                    .configure(
                        DFA::config()
                            .unicode_word_boundary(true)
                            .skip_cache_capacity_check(true),
                    )
                    .build(pattern)
                    .ok()
                    .map(Rc::new)
            })
            .clone()
    })
}

fn search_input<'h>(haystack: &'h str, span: &Range<usize>, search: RegexSearch) -> Input<'h> {
    let anchored = match search {
        RegexSearch::Find | RegexSearch::Exhausted => Anchored::No,
        RegexSearch::LookingAt | RegexSearch::Matches => Anchored::Yes,
    };
    Input::new(haystack).span(span.clone()).anchored(anchored)
}

fn matched_groups(
    pattern: &Rc<str>,
    haystack: &str,
    span: Range<usize>,
    search: RegexSearch,
) -> Option<Vec<Option<RegexMatchRange>>> {
    let whole = search == RegexSearch::Matches;
    if let Some(regex) = span_regex(pattern, whole) {
        let mut captures = regex.create_captures();
        regex.search_captures(&search_input(haystack, &span, search), &mut captures);
        let matched = captures
            .get_match()
            .is_some_and(|found| !whole || found.end() == span.end);
        return Some(if matched {
            captures
                .iter()
                .map(|group| {
                    group.map(|group| RegexMatchRange {
                        start: group.start,
                        end: group.end,
                    })
                })
                .collect()
        } else {
            Vec::new()
        });
    }
    if span.end != haystack.len() && looks_past_its_end(pattern) {
        return None;
    }
    let regex = match search {
        RegexSearch::Find | RegexSearch::Exhausted => cached_regex(pattern),
        RegexSearch::LookingAt => cached_regex(&format!("\\G(?:{pattern})")),
        RegexSearch::Matches => cached_regex(&format!("\\G(?:{pattern})\\z")),
    }?;
    let captures = regex
        .captures_from_pos(&haystack[..span.end], span.start)
        .ok()?;
    Some(captures.map_or_else(Vec::new, |captures| {
        captures
            .iter()
            .map(|group| {
                group.map(|group| RegexMatchRange {
                    start: group.start(),
                    end: group.end(),
                })
            })
            .collect()
    }))
}

// cite: libcore Matcher.java#hitEnd, requireEnd
fn end_dependence(dfa: &DFA, input: &Input<'_>) -> Option<(bool, bool)> {
    let mut cache = dfa.create_cache();
    let mut state = dfa.start_state_forward(&mut cache, input).ok()?;
    for &byte in &input.haystack()[input.get_range()] {
        state = dfa.next_state(&mut cache, state, byte).ok()?;
        if state.is_quit() {
            return None;
        }
        if state.is_dead() {
            return Some((false, false));
        }
    }
    let clears = cache.clear_count();
    let at_text_end = input.end() == input.haystack().len();
    let matches_at_end = at_text_end && dfa.next_eoi_state(&mut cache, state).ok()?.is_match();
    let bytes: Vec<u8> = dfa
        .byte_classes()
        .representatives(..)
        .filter_map(|unit| unit.as_u8())
        .collect();
    let mut continues = false;
    let mut depends_on_end = false;
    for &byte in &bytes {
        let next = dfa.next_state(&mut cache, state, byte).ok()?;
        if next.is_quit() {
            continue;
        }
        depends_on_end |= at_text_end && next.is_match() != matches_at_end;
        continues = continues
            || if next.is_match() {
                bytes.iter().any(|&byte| {
                    dfa.next_state(&mut cache, next, byte)
                        .is_ok_and(|after| !after.is_dead())
                })
            } else {
                !next.is_dead()
            };
    }
    (cache.clear_count() == clears).then_some((
        continues || depends_on_end,
        matches_at_end && depends_on_end,
    ))
}

impl RegexMatcherState {
    fn restart(&mut self) {
        self.last_groups.clear();
        self.last_search = None;
        self.next_search = Some(self.region.0);
    }

    // cite: libcore Matcher.java#useAnchoringBounds, useTransparentBounds
    fn haystack(&self) -> Option<(&str, usize)> {
        let (from, to) = self.region;
        let whole_input = from == 0 && to == self.input.len();
        match (self.anchoring_bounds, self.transparent_bounds) {
            _ if whole_input => Some((&self.input, 0)),
            (true, false) => Some((&self.input[from..to], from)),
            (false, true) => Some((&self.input, 0)),
            _ => None,
        }
    }

    // cite: libcore Matcher.java#find, lookingAt, matches
    fn search(&mut self, start: usize, search: RegexSearch) -> Option<bool> {
        let (haystack, offset) = self.haystack()?;
        let span = start - offset..self.region.1 - offset;
        let mut groups = matched_groups(&self.pattern, haystack, span, search)?;
        for group in groups.iter_mut().flatten() {
            group.start += offset;
            group.end += offset;
        }
        self.last_search = Some((start, search));
        self.next_search = match groups.first().copied().flatten() {
            Some(found) if found.end > found.start => Some(found.end),
            Some(found) => self.input[found.end..self.region.1]
                .chars()
                .next()
                .map(|skipped| found.end + skipped.len_utf8()),
            None if search == RegexSearch::Find => None,
            None => Some(self.region.0),
        };
        self.last_groups = groups;
        Some(!self.last_groups.is_empty())
    }

    fn find_next(&mut self) -> Option<bool> {
        let Some(start) = self.next_search else {
            self.last_groups.clear();
            self.last_search = Some((self.region.1, RegexSearch::Exhausted));
            return Some(false);
        };
        self.search(start, RegexSearch::Find)
    }

    // cite: libcore Matcher.java#hitEnd, requireEnd
    fn end_dependence(&self) -> Option<(bool, bool)> {
        match self.last_search {
            None => Some((false, false)),
            Some((_, RegexSearch::Exhausted)) => Some((true, false)),
            Some((_, RegexSearch::Matches)) => None,
            Some((start, search)) => {
                let (haystack, offset) = self.haystack()?;
                let span = start - offset..self.region.1 - offset;
                end_dependence(
                    &*end_automaton(&self.pattern)?,
                    &search_input(haystack, &span, search),
                )
            }
        }
    }
}

fn boolean_result(value: Option<bool>) -> Option<DexExecutionResult> {
    value.map(|value| DexExecutionResult::Int(i32::from(value)))
}

fn matcher_find(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(boolean_result(
        with_matcher(call, RegexMatcherState::find_next).flatten(),
    ))
}

// cite: libcore Matcher.java#find
fn matcher_find_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(&DexValue::Int(start)) = call.arg(1) else {
        return Ok(None);
    };
    let found = with_matcher(call, |state| {
        let Some(start) = utf16_units_to_byte_index(&state.input, start) else {
            return Some(None);
        };
        state.region = (0, state.input.len());
        state.append_position = 0;
        state.restart();
        state.search(start, RegexSearch::Find).map(Some)
    });
    Ok(match found.flatten() {
        Some(None) => Some(errors::throw(
            call,
            INDEX_OUT_OF_BOUNDS_EXCEPTION,
            "Illegal start index",
        )),
        found => boolean_result(found.flatten()),
    })
}

fn matcher_looking_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let found = with_matcher(call, |state| {
        state.search(state.region.0, RegexSearch::LookingAt)
    });
    Ok(boolean_result(found.flatten()))
}

fn matcher_matches(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let found = with_matcher(call, |state| {
        state.search(state.region.0, RegexSearch::Matches)
    });
    Ok(boolean_result(found.flatten()))
}

fn matcher_pattern(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(with_matcher(call, |state| state.pattern_object.clone()).map(DexExecutionResult::Value))
}

// cite: libcore Matcher.java#usePattern
fn matcher_use_pattern(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(pattern) = call.arg(1) else {
        return Ok(None);
    };
    if is_null(pattern) {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "Pattern cannot be null",
        )));
    }
    let Some(state) = pattern_state(call, pattern) else {
        return Ok(None);
    };
    Ok(change_matcher(call, |matcher| {
        matcher.pattern_object = pattern.clone();
        matcher.pattern = state.translated;
        matcher.restart();
    }))
}

// cite: libcore Matcher.java#reset
fn matcher_reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(input) = call.arg(1) else {
        return Ok(None);
    };
    if is_null(input) {
        return Ok(Some(null_input(call)));
    }
    let input = call.vm().string_value_of_object(input, call.depth())?;
    Ok(change_matcher(call, |state| {
        state.region = (0, input.len());
        state.input = Rc::from(input);
        state.append_position = 0;
        state.restart();
    }))
}

fn matcher_reset_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(change_matcher(call, |state| {
        state.region = (0, state.input.len());
        state.append_position = 0;
        state.restart();
    }))
}

fn matcher_group_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let pattern = with_matcher(call, |state| Rc::clone(&state.pattern));
    Ok(pattern
        .and_then(|pattern| cached_regex(&pattern))
        .map(|regex| DexExecutionResult::Int(regex.captures_len() as i32 - 1)))
}

fn matcher_region_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let start = with_matcher(call, |state| {
        utf16_units_before_byte(&state.input, state.region.0)
    });
    Ok(start.flatten().map(DexExecutionResult::Int))
}

fn matcher_region_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let end = with_matcher(call, |state| {
        utf16_units_before_byte(&state.input, state.region.1)
    });
    Ok(end.flatten().map(DexExecutionResult::Int))
}

fn matcher_has_transparent_bounds(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(boolean_result(with_matcher(call, |state| {
        state.transparent_bounds
    })))
}

fn matcher_has_anchoring_bounds(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(boolean_result(with_matcher(call, |state| {
        state.anchoring_bounds
    })))
}

// cite: libcore Matcher.java#region
fn matcher_region(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(&[_, DexValue::Int(start), DexValue::Int(end)]) = call.args() else {
        return Ok(None);
    };
    let accepted = with_matcher(call, |state| {
        let from = utf16_units_to_byte_index(&state.input, start);
        let to = utf16_units_to_byte_index(&state.input, end);
        let (Some(from), Some(to)) = (from, to) else {
            return false;
        };
        if from > to {
            return false;
        }
        state.region = (from, to);
        state.restart();
        true
    });
    Ok(match accepted {
        Some(true) => call.arg(0).cloned().map(DexExecutionResult::Value),
        Some(false) => Some(DexExecutionResult::Throw(
            call.alloc_object(INDEX_OUT_OF_BOUNDS_EXCEPTION),
        )),
        None => None,
    })
}

fn matcher_use_anchoring_bounds(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(&DexValue::Int(enabled)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(change_matcher(call, |state| {
        state.anchoring_bounds = enabled != 0;
    }))
}

fn matcher_use_transparent_bounds(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(&DexValue::Int(enabled)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(change_matcher(call, |state| {
        state.transparent_bounds = enabled != 0;
    }))
}

fn matcher_hit_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let dependence = with_matcher(call, |state| state.end_dependence());
    Ok(boolean_result(
        dependence.flatten().map(|(hit_end, _)| hit_end),
    ))
}

fn matcher_require_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let dependence = with_matcher(call, |state| state.end_dependence());
    Ok(boolean_result(
        dependence.flatten().map(|(_, require_end)| require_end),
    ))
}

// cite: libcore Matcher.java#toMatchResult, ImmutableMatchResult
fn matcher_to_match_result(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(state) = with_matcher(call, |state| state.clone()) else {
        return Ok(None);
    };
    if state.last_groups.is_empty() {
        return Ok(Some(no_match(call)));
    }
    let result = call.alloc_object(IMMUTABLE_MATCH_RESULT);
    let key = call.value_identity_key(&result);
    call.text_mut().regex_matchers.insert(key, state);
    Ok(Some(DexExecutionResult::Value(result)))
}

// cite: libcore Matcher.java#ensureMatch
fn no_match(call: &FrameworkCall<'_>) -> DexExecutionResult {
    errors::throw(
        call,
        "Ljava/lang/IllegalStateException;",
        "No successful match so far",
    )
}

fn matched_group(
    call: &FrameworkCall<'_>,
    answer: impl FnOnce(&str, Option<RegexMatchRange>) -> DexExecutionResult,
) -> Result<Option<DexExecutionResult>> {
    let Some(state) = with_matcher(call, |state| state.clone()) else {
        return Ok(None);
    };
    let group = match call.arg(1) {
        Some(&DexValue::Int(group)) => group,
        None => 0,
        Some(DexValue::String(name)) => {
            if state.last_groups.is_empty() {
                return Ok(Some(no_match(call)));
            }
            let Some(regex) = cached_regex(&state.pattern) else {
                return Ok(None);
            };
            match regex
                .capture_names()
                .position(|candidate| candidate == Some(&**name))
            {
                Some(group) => group as i32,
                None => {
                    return Ok(Some(errors::throw(
                        call,
                        errors::ILLEGAL_ARGUMENT_EXCEPTION,
                        &format!("No capturing group in the pattern with the name {name}"),
                    )))
                }
            }
        }
        Some(_) => return Ok(None),
    };
    if state.last_groups.is_empty() {
        return Ok(Some(no_match(call)));
    }
    let range = usize::try_from(group)
        .ok()
        .and_then(|group| state.last_groups.get(group));
    Ok(Some(match range {
        Some(range) => answer(&state.input, *range),
        None => errors::throw(
            call,
            INDEX_OUT_OF_BOUNDS_EXCEPTION,
            &format!("No group {group}"),
        ),
    }))
}

fn matcher_group(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    matched_group(call, |input, range| {
        DexExecutionResult::Value(range.map_or(DexValue::Null, |range| {
            DexValue::String(Rc::from(&input[range.start..range.end]))
        }))
    })
}

fn unit_index(input: &str, byte: Option<usize>) -> DexExecutionResult {
    let index = byte.and_then(|byte| utf16_units_before_byte(input, byte));
    DexExecutionResult::Int(index.unwrap_or(-1))
}

fn matcher_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    matched_group(call, |input, range| {
        unit_index(input, range.map(|range| range.start))
    })
}

fn matcher_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    matched_group(call, |input, range| {
        unit_index(input, range.map(|range| range.end))
    })
}

fn matcher_replace_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(replacement)) = call.arg(1) else {
        return Ok(None);
    };
    let replaced = with_matcher(call, |state| {
        state.region = (0, state.input.len());
        state.restart();
        let regex = cached_regex(&state.pattern)?;
        let replacement = regex_replacement(replacement)?;
        let replaced = regex
            .replace_all(&state.input, replacement.as_str())
            .to_string();
        state.next_search = None;
        state.find_next();
        Some(replaced)
    });
    Ok(replaced
        .flatten()
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn matcher_answer(call: &FrameworkCall<'_>, name: &str) -> Result<GuestFlow<i32>> {
    let (vm, depth) = (call.vm(), call.depth());
    let Some(matcher) = call.arg(0) else {
        return Ok(Ok(0));
    };
    Ok(Ok(
        match guest!(vm.try_java_method(matcher, name, &[], "I", &[], depth)) {
            DexValue::Int(answer) => answer,
            _ => 0,
        },
    ))
}

// cite: libcore Matcher.java#appendEvaluated, group
fn evaluated_replacement(
    call: &FrameworkCall<'_>,
    matcher: &DexValue,
    replacement: &str,
) -> Result<GuestFlow<String>> {
    let (vm, depth) = (call.vm(), call.depth());
    let wrong = |message: &str| {
        Ok(Err(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            message,
        )))
    };
    let group_count = guest!(matcher_answer(call, "groupCount"));
    let mut result = String::new();
    let mut characters = replacement.chars().peekable();
    while let Some(character) = characters.next() {
        let (types, group) = match character {
            '\\' => {
                let Some(literal) = characters.next() else {
                    return wrong("character to be escaped is missing");
                };
                result.push(literal);
                continue;
            }
            '$' if characters.next_if_eq(&'{').is_some() => {
                let name: String =
                    std::iter::from_fn(|| characters.next_if(char::is_ascii_alphanumeric))
                        .collect();
                if name.is_empty() || characters.next() != Some('}') {
                    return wrong("named capturing group is missing trailing '}'");
                }
                (["Ljava/lang/String;"], DexValue::String(name.into()))
            }
            '$' => {
                let Some(mut group) = characters.next().and_then(|digit| digit.to_digit(10)) else {
                    return wrong("Illegal group reference");
                };
                while let Some(longer) = characters
                    .peek()
                    .and_then(|digit| digit.to_digit(10))
                    .map(|digit| group * 10 + digit)
                    .filter(|longer| *longer <= group_count as u32)
                {
                    group = longer;
                    characters.next();
                }
                (["I"], DexValue::Int(group as i32))
            }
            literal => {
                result.push(literal);
                continue;
            }
        };
        let text = "Ljava/lang/String;";
        let found = guest!(vm.try_java_method(matcher, "group", &types, text, &[group], depth));
        result.push_str(&vm.string_text(&found).unwrap_or_default());
    }
    Ok(Ok(result))
}

// cite: libcore Matcher.java#appendReplacement, appendTail
fn unappended_input(
    call: &FrameworkCall<'_>,
    matcher: &DexValue,
    until: Option<i32>,
    next: Option<i32>,
) -> Option<String> {
    let mut state = call.text_mut();
    let matcher = state
        .regex_matchers
        .get_mut(&call.value_identity_key(matcher))?;
    let input: Vec<u16> = matcher.input.encode_utf16().collect();
    let until = until.map_or(input.len(), |until| until as usize);
    let text = String::from_utf16_lossy(input.get(matcher.append_position..until)?);
    if let Some(next) = next {
        matcher.append_position = next as usize;
    }
    Some(text)
}

fn matcher_append_replacement(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([matcher, builder, replacement]) = call.args() else {
        return Ok(None);
    };
    let Some(replacement) = call.vm().string_text(replacement) else {
        return Ok(None);
    };
    let start = export!(matcher_answer(call, "start"));
    let end = export!(matcher_answer(call, "end"));
    let replacement = export!(evaluated_replacement(call, matcher, &replacement));
    let Some(before) = unappended_input(call, matcher, Some(start), Some(end)) else {
        return Ok(None);
    };
    let appended = call
        .vm()
        .append_string_builder_text(builder.clone(), &(before + &replacement));
    Ok(appended.map(|_| DexExecutionResult::Value(matcher.clone())))
}

fn matcher_append_tail(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([matcher, builder]) = call.args() else {
        return Ok(None);
    };
    Ok(unappended_input(call, matcher, None, None)
        .and_then(|rest| call.vm().append_string_builder_text(builder.clone(), &rest))
        .map(DexExecutionResult::Value))
}

// cite: libcore Matcher.java#replaceFirst
fn matcher_replace_first(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([matcher, replacement]) = call.args() else {
        return Ok(None);
    };
    let Some(replacement) = call.vm().string_text(replacement) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    vm.call_java_method(matcher, "reset", &[], MATCHER, &[], depth)?;
    let mut result = String::new();
    if vm.call_java_method(matcher, "find", &[], "Z", &[], depth)? != DexValue::Int(0) {
        let start = export!(matcher_answer(call, "start"));
        let end = export!(matcher_answer(call, "end"));
        let replacement = export!(evaluated_replacement(call, matcher, &replacement));
        let Some(before) = unappended_input(call, matcher, Some(start), Some(end)) else {
            return Ok(None);
        };
        result = before + &replacement;
    }
    Ok(unappended_input(call, matcher, None, None)
        .map(|rest| DexExecutionResult::Value(DexValue::String((result + &rest).into()))))
}

// cite: libcore Matcher.java#quoteReplacement
fn matcher_quote_replacement(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let text = call.arg(0).and_then(|text| call.vm().string_text(text));
    Ok(text.map(|text| {
        let quoted = text.replace('\\', "\\\\").replace('$', "\\$");
        DexExecutionResult::Value(DexValue::String(quoted.into()))
    }))
}
