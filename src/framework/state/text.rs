use std::collections::HashMap;
use std::rc::Rc;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

pub(crate) struct TextState {
    pub(crate) string_values: ObjectMap<String>,
    pub(crate) string_builder_values: ObjectMap<String>,
    pub(crate) string_writer_values: HashMap<String, String>,
    pub(crate) string_reader_values: HashMap<String, StringReaderState>,
    pub(crate) spannable_spans: HashMap<String, Vec<SpannableSpanState>>,
    pub(crate) regex_patterns: HashMap<String, RegexPatternState>,
    pub(crate) regex_matchers: HashMap<String, RegexMatcherState>,
    pub(crate) number_format_values: HashMap<String, NumberFormatState>,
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
            string_writer_values: HashMap::new(),
            string_reader_values: HashMap::new(),
            spannable_spans: HashMap::new(),
            regex_patterns: HashMap::new(),
            regex_matchers: HashMap::new(),
            number_format_values: HashMap::new(),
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
pub(crate) struct RegexPatternState {
    pub(crate) source: Rc<str>,
    pub(crate) translated: Rc<str>,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RegexMatchRange {
    pub(crate) start: usize,
    pub(crate) end: usize,
}
