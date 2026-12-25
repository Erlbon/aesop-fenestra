use crate::framework::reachability::{holds, holds_nothing, Pass};
use std::collections::HashMap;
use std::rc::Rc;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

pub(crate) struct TextState {
    pub(crate) string_values: ObjectMap<String>,
    pub(crate) string_builder_values: ObjectMap<String>,
    pub(crate) spannable_spans: HashMap<String, Vec<SpannableSpanState>>,
    pub(crate) regex_patterns: HashMap<String, RegexPatternState>,
    pub(crate) regex_matchers: HashMap<String, RegexMatcherState>,
    pub(crate) number_symbols: ObjectMap<NumberSymbols>,
    pub(crate) number_formats: ObjectMap<NumberFormatState>,
    pub(crate) default_time_zone: Option<DexValue>,
    pub(crate) html_converters: HashMap<String, HtmlConverterState>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HtmlConverterState {
    pub(crate) builder: DexValue,
    pub(crate) tag_handler: DexValue,
    pub(crate) reader: DexValue,
    pub(crate) flags: i32,
    pub(crate) newline_margins: Vec<usize>,
}

impl TextState {
    pub(crate) fn new() -> Self {
        Self {
            string_values: ObjectMap::default(),
            string_builder_values: ObjectMap::default(),
            spannable_spans: HashMap::new(),
            regex_patterns: HashMap::new(),
            regex_matchers: HashMap::new(),
            number_symbols: ObjectMap::default(),
            number_formats: ObjectMap::default(),
            default_time_zone: None,
            html_converters: HashMap::new(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct NumberSymbols {
    pub(crate) locale: DexValue,
    pub(crate) currency: Option<DexValue>,
    pub(crate) values: Vec<String>,
}

pub(crate) struct NumberFormatState {
    pub(crate) format: crate::icu::NumberFormat,
    pub(crate) symbols: NumberSymbols,
    pub(crate) parses_big_decimals: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpannableSpanState {
    pub(crate) value: DexValue,
    pub(crate) start: i32,
    pub(crate) end: i32,
    pub(crate) flags: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegexPatternState {
    pub(crate) source: Rc<str>,
    pub(crate) translated: Rc<str>,
    pub(crate) flags: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegexSearch {
    Find,
    LookingAt,
    Matches,
    Exhausted,
}

#[derive(Debug, Clone)]
pub(crate) struct RegexMatcherState {
    pub(crate) pattern_object: DexValue,
    pub(crate) pattern: Rc<str>,
    pub(crate) input: Rc<str>,
    pub(crate) region: (usize, usize),
    pub(crate) anchoring_bounds: bool,
    pub(crate) transparent_bounds: bool,
    pub(crate) last_groups: Vec<Option<RegexMatchRange>>,
    pub(crate) last_search: Option<(usize, RegexSearch)>,
    pub(crate) next_search: Option<usize>,
    pub(crate) append_position: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RegexMatchRange {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

holds_nothing!(crate::icu::NumberFormat);
holds!(HtmlConverterState { builder, tag_handler, reader; flags, newline_margins });
holds!(SpannableSpanState { value; start, end, flags });
holds!(RegexPatternState { source, translated; flags });
holds!(RegexMatcherState {
    pattern_object, pattern, input;
    region, anchoring_bounds, transparent_bounds, last_groups, last_search, next_search,
    append_position,
});
holds!(NumberSymbols { locale, currency; values });
holds!(NumberFormatState { format, symbols; parses_big_decimals });

impl TextState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            string_values,
            string_builder_values,
            spannable_spans,
            regex_patterns,
            regex_matchers,
            number_symbols,
            number_formats,
            default_time_zone,
            html_converters,
        } = self;
        pass.owned_plain_objects(string_values);
        pass.owned_plain_objects(string_builder_values);
        pass.owned(spannable_spans);
        pass.owned(regex_patterns);
        pass.owned(regex_matchers);
        pass.owned_objects(number_symbols);
        pass.owned_objects(number_formats);
        pass.roots(default_time_zone);
        pass.owned(html_converters);
    }
}
