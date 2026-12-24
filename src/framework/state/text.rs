use crate::framework::reachability::{holds, Pass};
use std::collections::HashMap;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

pub(crate) struct TextState {
    pub(crate) string_values: ObjectMap<String>,
    pub(crate) string_builder_values: ObjectMap<String>,
    pub(crate) formatter_outputs: ObjectMap<DexValue>,
    pub(crate) string_writer_values: HashMap<String, String>,
    pub(crate) string_reader_values: HashMap<String, StringReaderState>,
    pub(crate) spannable_spans: HashMap<String, Vec<SpannableSpanState>>,
    pub(crate) regex_patterns: HashMap<String, String>,
    pub(crate) regex_matchers: HashMap<String, RegexMatcherState>,
    pub(crate) number_format_values: HashMap<String, NumberFormatState>,
    pub(crate) big_decimal_values: HashMap<String, String>,
    pub(crate) big_integer_values: HashMap<String, String>,
    pub(crate) math_context_values: HashMap<String, MathContextRuntimeValue>,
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
            formatter_outputs: ObjectMap::default(),
            string_writer_values: HashMap::new(),
            string_reader_values: HashMap::new(),
            spannable_spans: HashMap::new(),
            regex_patterns: HashMap::new(),
            regex_matchers: HashMap::new(),
            number_format_values: HashMap::new(),
            big_decimal_values: HashMap::new(),
            big_integer_values: HashMap::new(),
            math_context_values: HashMap::new(),
            html_converters: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NumberFormatState {
    pub(crate) minimum_fraction_digits: u32,
    pub(crate) maximum_fraction_digits: u32,
    pub(crate) grouping_used: bool,
}

impl Default for NumberFormatState {
    fn default() -> Self {
        Self {
            minimum_fraction_digits: 0,
            maximum_fraction_digits: 3,
            grouping_used: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StringReaderState {
    pub(crate) units: Vec<u16>,
    pub(crate) position: usize,
    pub(crate) closed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpannableSpanState {
    pub(crate) value: DexValue,
    pub(crate) start: i32,
    pub(crate) end: i32,
    pub(crate) flags: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegexMatcherState {
    pub(crate) pattern: String,
    pub(crate) input: String,
    pub(crate) search_start: usize,
    pub(crate) last_groups: Vec<Option<RegexMatchRange>>,
    pub(crate) region: Option<(usize, usize)>,
    pub(crate) anchoring_bounds: bool,
    pub(crate) transparent_bounds: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RegexMatchRange {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MathContextRuntimeValue {
    pub(crate) precision: i32,
    pub(crate) rounding_mode: String,
}

holds!(HtmlConverterState { builder, tag_handler, reader; flags, newline_margins });
holds!(SpannableSpanState { value; start, end, flags });
holds!(RegexMatcherState {
    pattern;
    input, search_start, last_groups, region, anchoring_bounds, transparent_bounds,
});

impl TextState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            string_values,
            string_builder_values,
            formatter_outputs,
            string_writer_values,
            string_reader_values,
            spannable_spans,
            regex_patterns,
            regex_matchers,
            number_format_values,
            big_decimal_values,
            big_integer_values,
            math_context_values,
            html_converters,
        } = self;
        pass.owned_plain_objects(string_values);
        pass.owned_plain_objects(string_builder_values);
        pass.owned_objects(formatter_outputs);
        pass.owned_plain(string_writer_values);
        pass.owned_plain(string_reader_values);
        pass.owned(spannable_spans);
        pass.owned_plain(regex_patterns);
        pass.owned(regex_matchers);
        pass.owned_plain(number_format_values);
        pass.owned_plain(big_decimal_values);
        pass.owned_plain(big_integer_values);
        pass.owned_plain(math_context_values);
        pass.owned(html_converters);
    }
}
