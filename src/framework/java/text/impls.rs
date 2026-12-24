use crate::framework::prelude::*;

// cite: libcore Pattern.java#compile
thread_local! {
    static REGEX_CACHE: std::cell::RefCell<std::collections::HashMap<String, Option<std::rc::Rc<fancy_regex::Regex>>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn cached_regex(pattern: &str) -> Option<std::rc::Rc<fancy_regex::Regex>> {
    REGEX_CACHE.with(|cache| {
        if let Some(entry) = cache.borrow().get(pattern) {
            return entry.clone();
        }
        let compiled = fancy_regex::Regex::new(pattern).ok().map(std::rc::Rc::new);
        cache
            .borrow_mut()
            .insert(pattern.to_owned(), compiled.clone());
        compiled
    })
}

// cite: libcore Matcher.java#appendExpandedReplacement
fn regex_replacement(java: &str) -> Option<String> {
    let mut result = String::with_capacity(java.len());
    let mut chars = java.chars().peekable();
    while let Some(current) = chars.next() {
        match current {
            '\\' => match chars.next()? {
                '$' => result.push_str("$$"),
                literal => result.push(literal),
            },
            '$' => {
                let named = chars.next_if_eq(&'{').is_some();
                let mut group = String::new();
                while let Some(next) = chars
                    .next_if(|next| next.is_ascii_digit() || (named && next.is_ascii_alphabetic()))
                {
                    group.push(next);
                }
                if group.is_empty() || (named && chars.next() != Some('}')) {
                    return None;
                }
                result.push_str("${");
                result.push_str(&group);
                result.push('}');
            }
            literal => result.push(literal),
        }
    }
    Some(result)
}

// cite: libcore String.java#replaceAll
pub(crate) fn regex_replace_all(text: &str, pattern: &str, replacement: &str) -> Option<String> {
    let regex = cached_regex(&translate_java_regex_quoting(pattern))?;
    let replacement = regex_replacement(replacement)?;
    Some(regex.replace_all(text, replacement.as_str()).to_string())
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn break_iterator_get_line_instance(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let iterator = self.allocate_object("Ljava/text/BreakIterator;".to_owned());
        self.write_stored_instance_field(
            &iterator,
            &break_iterator_string_field("kind"),
            DexValue::String(std::rc::Rc::from("line")),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &iterator,
            &break_iterator_object_field("locale", "Ljava/util/Locale;"),
            invocation.arguments[0].clone(),
        )
        .then_some(())?;

        Some(iterator)
    }

    pub(crate) fn break_iterator_set_character_iterator_text(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &break_iterator_object_field("text", "Ljava/text/CharacterIterator;"),
            invocation.arguments[1].clone(),
        )
        .then_some(())?;

        let boundaries = self.character_iterator_line_boundaries(&invocation.arguments[1])?;
        let boundary_array = self.allocate_filled_array(
            "[I".to_owned(),
            boundaries.into_iter().map(DexValue::Int).collect(),
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &break_iterator_object_field("boundaries", "[I"),
            boundary_array,
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &break_iterator_int_field("boundaryIndex"),
            DexValue::Int(0),
        )
        .then_some(())
    }

    pub(crate) fn break_iterator_next(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let boundary_array = self.read_stored_instance_field(
            &invocation.arguments[0],
            &break_iterator_object_field("boundaries", "[I"),
        )?;
        let boundary_index = match self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &break_iterator_int_field("boundaryIndex"),
            )
            .unwrap_or(DexValue::Int(0))
        {
            DexValue::Int(value) => value,
            _ => return None,
        };
        let next_index = boundary_index.checked_add(1)?;
        let Some(DexValue::Int(boundary)) = self.array_get(&boundary_array, next_index as usize)
        else {
            return Some(-1);
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &break_iterator_int_field("boundaryIndex"),
            DexValue::Int(next_index),
        )
        .then_some(boundary)
    }

    fn character_iterator_line_boundaries(&self, iterator: &DexValue) -> Option<Vec<i32>> {
        let begin = self.character_iterator_int_method(iterator, "getBeginIndex")?;
        let end = self.character_iterator_int_method(iterator, "getEndIndex")?;
        if begin > end {
            return None;
        }

        let mut boundaries = vec![begin];
        let mut index = begin;
        while index < end {
            let unit = self.character_iterator_set_index(iterator, index)?;
            if is_line_break_opportunity(unit)
                && unit != '\r' as i32
                && !boundary_already_added(&boundaries, index + 1)
            {
                boundaries.push(index + 1);
            }

            if unit == '\r' as i32 {
                let next_index = index + 1;
                let boundary = if next_index < end
                    && self.character_iterator_set_index(iterator, next_index)? == '\n' as i32
                {
                    index + 2
                } else {
                    index + 1
                };
                if !boundary_already_added(&boundaries, boundary) {
                    boundaries.push(boundary);
                }
            }

            index += 1;
        }

        if !boundary_already_added(&boundaries, end) {
            boundaries.push(end);
        }

        Some(boundaries)
    }

    fn character_iterator_int_method(&self, iterator: &DexValue, method_name: &str) -> Option<i32> {
        let class_descriptor = value_class_descriptor(iterator)?;
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        let resolved = self
            .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)
            .ok()??;
        let result = self
            .execute_method(None, &resolved, Some(&[iterator.clone()]), 0)
            .ok()?;

        match result {
            DexExecutionResult::Int(value) => Some(value),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                None
            }
            _ => None,
        }
    }

    fn character_iterator_set_index(&self, iterator: &DexValue, index: i32) -> Option<i32> {
        let class_descriptor = value_class_descriptor(iterator)?;
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "setIndex".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "CI".to_owned(),
                return_type: "C".to_owned(),
                parameters: vec!["I".to_owned()],
            },
        };
        let resolved = self
            .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)
            .ok()??;
        let result = self
            .execute_method(
                None,
                &resolved,
                Some(&[iterator.clone(), DexValue::Int(index)]),
                0,
            )
            .ok()?;

        match result {
            DexExecutionResult::Int(value) => Some(value),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                None
            }
            _ => None,
        }
    }

    pub(crate) fn regex_pattern_compile(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let DexValue::String(pattern) = &invocation.arguments[0] else {
            return None;
        };

        let effective_pattern = translate_java_regex_quoting(pattern);
        cached_regex(&effective_pattern)?;

        let pattern_object = self.allocate_object("Ljava/util/regex/Pattern;".to_owned());
        let pattern_key = map_identity_key(&pattern_object);

        self.framework()
            .text
            .borrow_mut()
            .regex_patterns
            .insert(pattern_key, effective_pattern);

        Some(pattern_object)
    }

    // cite: libcore Pattern.java#compile, CASE_INSENSITIVE, COMMENTS, MULTILINE, LITERAL, DOTALL, UNICODE_CASE
    pub(crate) fn regex_pattern_compile_with_flags(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::String(pattern) = &invocation.arguments[0] else {
            return None;
        };
        let DexValue::Int(flags) = invocation.arguments[1] else {
            return None;
        };

        const CASE_INSENSITIVE: i32 = 0x02;
        const COMMENTS: i32 = 0x04;
        const MULTILINE: i32 = 0x08;
        const LITERAL: i32 = 0x10;
        const DOTALL: i32 = 0x20;
        const UNICODE_CASE: i32 = 0x40;
        if flags & !(CASE_INSENSITIVE | COMMENTS | MULTILINE | LITERAL | DOTALL | UNICODE_CASE) != 0
        {
            return None;
        }

        let mut inline_flags = String::new();
        if flags & CASE_INSENSITIVE != 0 {
            inline_flags.push('i');
        }
        if flags & COMMENTS != 0 {
            inline_flags.push('x');
        }
        if flags & MULTILINE != 0 {
            inline_flags.push('m');
        }
        if flags & DOTALL != 0 {
            inline_flags.push('s');
        }

        let mut effective_pattern = if flags & LITERAL != 0 {
            regex::escape(pattern)
        } else {
            translate_java_regex_quoting(pattern)
        };
        if !inline_flags.is_empty() {
            effective_pattern = format!("(?{inline_flags}){effective_pattern}");
        }

        cached_regex(&effective_pattern)?;

        let pattern_object = self.allocate_object("Ljava/util/regex/Pattern;".to_owned());
        let pattern_key = map_identity_key(&pattern_object);

        self.framework()
            .text
            .borrow_mut()
            .regex_patterns
            .insert(pattern_key, effective_pattern);

        Some(pattern_object)
    }

    pub(crate) fn regex_pattern_matcher(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let pattern_key = map_identity_key(&invocation.arguments[0]);
        let pattern = self
            .framework()
            .text
            .borrow()
            .regex_patterns
            .get(&pattern_key)?
            .clone();
        let input = self.char_sequence_text(&invocation.arguments[1])?;
        let matcher = self.allocate_object("Ljava/util/regex/Matcher;".to_owned());
        let matcher_key = map_identity_key(&matcher);

        self.framework().text.borrow_mut().regex_matchers.insert(
            matcher_key,
            RegexMatcherState {
                pattern,
                input,
                search_start: 0,
                last_groups: Vec::new(),
                region: None,
                anchoring_bounds: true,
                transparent_bounds: false,
            },
        );

        Some(matcher)
    }

    // cite: libcore Matcher.java#region, lookingAt, useAnchoringBounds, useTransparentBounds
    pub(crate) fn regex_matcher_region(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let [matcher, DexValue::Int(start), DexValue::Int(end)] = invocation.arguments.as_slice()
        else {
            return None;
        };
        let matcher_key = map_identity_key(matcher);
        let mut runtime = self.framework().text.borrow_mut();
        let state = runtime.regex_matchers.get_mut(&matcher_key)?;
        let length = utf16_units_before_byte(&state.input, state.input.len())?;
        if *start < 0 || *start > *end || *end > length {
            return None;
        }
        let from = utf16_units_to_byte_index(&state.input, *start)?;
        let to = utf16_units_to_byte_index(&state.input, *end)?;
        state.region = Some((from, to));
        state.search_start = from;
        state.last_groups.clear();
        Some(matcher.clone())
    }

    pub(crate) fn regex_matcher_looking_at(&self, invocation: &DexInvocation) -> Option<i32> {
        let matcher_key = regex_matcher_key(invocation)?;
        let (pattern, input, region, anchoring, transparent) = {
            let runtime = self.framework().text.borrow();
            let state = runtime.regex_matchers.get(&matcher_key)?;
            (
                state.pattern.clone(),
                state.input.clone(),
                state.region,
                state.anchoring_bounds,
                state.transparent_bounds,
            )
        };
        let (from, to) = region.unwrap_or((0, input.len()));
        let (found, offset) = match (anchoring, transparent) {
            (true, false) => {
                let regex = cached_regex(&format!("^(?:{pattern})"))?;
                (regex.captures(&input[from..to]).ok()?, from)
            }
            (false, true) if to == input.len() => {
                let regex = cached_regex(&pattern)?;
                let captures = regex
                    .captures_from_pos(&input, from)
                    .ok()?
                    .filter(|captures| captures.get(0).is_some_and(|m| m.start() == from));
                (captures, 0)
            }
            _ => return None,
        };
        let Some(captures) = found else {
            self.write_regex_matcher_no_match(&matcher_key, from)?;
            return Some(0);
        };
        let groups = regex_capture_groups(&captures)
            .into_iter()
            .map(|range| {
                range.map(|range| RegexMatchRange {
                    start: range.start + offset,
                    end: range.end + offset,
                })
            })
            .collect();
        let end = captures.get(0)?.end() + offset;
        self.write_regex_matcher_match(&matcher_key, end, groups)?;
        Some(1)
    }

    pub(crate) fn regex_matcher_set_bounds(
        &self,
        invocation: &DexInvocation,
        anchoring: bool,
    ) -> Option<DexValue> {
        let [matcher, DexValue::Int(enabled)] = invocation.arguments.as_slice() else {
            return None;
        };
        let mut runtime = self.framework().text.borrow_mut();
        let state = runtime.regex_matchers.get_mut(&map_identity_key(matcher))?;
        if anchoring {
            state.anchoring_bounds = *enabled != 0;
        } else {
            state.transparent_bounds = *enabled != 0;
        }
        Some(matcher.clone())
    }

    pub(crate) fn regex_matcher_find(&self, invocation: &DexInvocation) -> Option<i32> {
        let matcher_key = regex_matcher_key(invocation)?;
        let (pattern, input, search_start) = self.regex_matcher_search_snapshot(&matcher_key)?;
        self.regex_matcher_find_at_byte_index(&matcher_key, &pattern, &input, search_start)
    }

    pub(crate) fn regex_matcher_find_from(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let matcher_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::Int(start) = invocation.arguments[1] else {
            return None;
        };
        let (pattern, input, _search_start) = self.regex_matcher_search_snapshot(&matcher_key)?;
        let search_start = utf16_units_to_byte_index(&input, start)?;

        self.regex_matcher_find_at_byte_index(&matcher_key, &pattern, &input, search_start)
    }

    pub(crate) fn regex_matcher_pattern(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let matcher_key = map_identity_key(&invocation.arguments[0]);
        let pattern = self
            .framework()
            .text
            .borrow()
            .regex_matchers
            .get(&matcher_key)?
            .pattern
            .clone();
        let pattern_object = self.allocate_object("Ljava/util/regex/Pattern;".to_owned());
        let pattern_key = map_identity_key(&pattern_object);

        self.framework()
            .text
            .borrow_mut()
            .regex_patterns
            .insert(pattern_key, pattern);

        Some(pattern_object)
    }

    fn regex_matcher_find_at_byte_index(
        &self,
        matcher_key: &str,
        pattern: &str,
        input: &str,
        search_start: usize,
    ) -> Option<i32> {
        let regex = cached_regex(&pattern)?;
        let captures = regex.captures_from_pos(&input, search_start).ok()?;

        let Some(captures) = captures else {
            self.write_regex_matcher_no_match(&matcher_key, input.len())?;
            return Some(0);
        };
        let full_match = captures.get(0)?;
        let groups = regex_capture_groups(&captures);
        let next_search_start = next_regex_search_start(&input, full_match.end());

        self.write_regex_matcher_match(&matcher_key, next_search_start, groups)?;

        Some(1)
    }

    // cite: libcore Matcher.java#matches
    pub(crate) fn regex_matcher_matches(&self, invocation: &DexInvocation) -> Option<i32> {
        let matcher_key = regex_matcher_key(invocation)?;
        let (pattern, input, _search_start) = self.regex_matcher_search_snapshot(&matcher_key)?;
        let anchored_pattern = format!("^(?:{pattern})$");
        let regex = cached_regex(&anchored_pattern)?;
        let captures = regex.captures(&input).ok()?;

        let Some(captures) = captures else {
            self.write_regex_matcher_no_match(&matcher_key, 0)?;
            return Some(0);
        };

        let groups = regex_capture_groups(&captures);
        self.write_regex_matcher_match(&matcher_key, input.len(), groups)?;

        Some(1)
    }

    pub(crate) fn regex_matcher_group(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let (matcher_key, group_index) = regex_matcher_group_key(invocation)?;
        let runtime = self.framework().text.borrow();
        let state = runtime.regex_matchers.get(&matcher_key)?;
        let range = state.last_groups.get(group_index)?.as_ref()?;
        let value = state.input.get(range.start..range.end)?;

        Some(DexValue::String(std::rc::Rc::from(value.to_owned())))
    }

    pub(crate) fn regex_matcher_start(&self, invocation: &DexInvocation) -> Option<i32> {
        let (matcher_key, group_index) = regex_matcher_group_key(invocation)?;
        let runtime = self.framework().text.borrow();
        let state = runtime.regex_matchers.get(&matcher_key)?;
        let range = state.last_groups.get(group_index)?.as_ref()?;

        utf16_units_before_byte(&state.input, range.start)
    }

    pub(crate) fn regex_matcher_end(&self, invocation: &DexInvocation) -> Option<i32> {
        let (matcher_key, group_index) = regex_matcher_group_key(invocation)?;
        let runtime = self.framework().text.borrow();
        let state = runtime.regex_matchers.get(&matcher_key)?;
        let range = state.last_groups.get(group_index)?.as_ref()?;

        utf16_units_before_byte(&state.input, range.end)
    }

    pub(crate) fn regex_matcher_replace_all(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let matcher_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(replacement) = &invocation.arguments[1] else {
            return None;
        };
        let runtime = self.framework().text.borrow();
        let state = runtime.regex_matchers.get(&matcher_key)?;
        let regex = cached_regex(&state.pattern)?;

        let replacement = regex_replacement(replacement)?;
        Some(
            regex
                .replace_all(&state.input, replacement.as_str())
                .to_string(),
        )
    }

    pub(crate) fn regex_matcher_search_snapshot(
        &self,
        matcher_key: &str,
    ) -> Option<(String, String, usize)> {
        let runtime = self.framework().text.borrow();
        let state = runtime.regex_matchers.get(matcher_key)?;
        if state.region.is_some() {
            return None;
        }

        Some((
            state.pattern.clone(),
            state.input.clone(),
            state.search_start,
        ))
    }

    pub(crate) fn write_regex_matcher_no_match(
        &self,
        matcher_key: &str,
        search_start: usize,
    ) -> Option<()> {
        let mut runtime = self.framework().text.borrow_mut();
        let state = runtime.regex_matchers.get_mut(matcher_key)?;

        state.search_start = search_start;
        state.last_groups.clear();

        Some(())
    }

    pub(crate) fn write_regex_matcher_match(
        &self,
        matcher_key: &str,
        search_start: usize,
        groups: Vec<Option<RegexMatchRange>>,
    ) -> Option<()> {
        let mut runtime = self.framework().text.borrow_mut();
        let state = runtime.regex_matchers.get_mut(matcher_key)?;

        state.search_start = search_start;
        state.last_groups = groups;

        Some(())
    }

    pub(crate) fn array_length(&self, array: &DexValue) -> Option<i32> {
        let length = self.array_len(array)?;

        i32::try_from(length).ok()
    }

    pub(crate) fn read_array_value(&self, array: &DexValue, index: i32) -> Option<DexValue> {
        if index < 0 {
            return None;
        }

        self.array_get(array, index as usize)
    }

    pub(crate) fn write_array_value(
        &self,
        array: &DexValue,
        index: i32,
        value: DexValue,
    ) -> Option<()> {
        if index < 0 {
            return None;
        }

        self.array_set_normalized(array, index as usize, value)
            .then_some(())
    }

    pub(crate) fn system_arraycopy(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 5 {
            return None;
        }
        let source = &invocation.arguments[0];
        let DexValue::Int(source_position) = invocation.arguments[1] else {
            return None;
        };
        let target = &invocation.arguments[2];
        let DexValue::Int(target_position) = invocation.arguments[3] else {
            return None;
        };
        let DexValue::Int(length) = invocation.arguments[4] else {
            return None;
        };
        let source_position = usize::try_from(source_position).ok()?;
        let target_position = usize::try_from(target_position).ok()?;
        let length = usize::try_from(length).ok()?;
        self.array_copy_range(source, source_position, target, target_position, length)
            .then_some(())
    }

    pub(crate) fn initialize_string_from_char_array(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(object)
                if object.class_descriptor == std::rc::Rc::from("Ljava/lang/String;") => {}
            DexValue::Reference(reference)
                if reference_descriptor(reference) == Some("Ljava/lang/String;") => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => return None,
        }

        let text = self.char_array_string(
            &invocation.arguments[1],
            invocation.arguments[2].clone(),
            invocation.arguments[3].clone(),
        )?;
        let key = map_identity_key(&invocation.arguments[0]);

        self.framework()
            .text
            .borrow_mut()
            .string_values
            .insert(key, text);

        Some(())
    }

    pub(crate) fn initialize_string_from_full_char_array(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(object)
                if object.class_descriptor == std::rc::Rc::from("Ljava/lang/String;") => {}
            DexValue::Reference(reference)
                if reference_descriptor(reference) == Some("Ljava/lang/String;") => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => return None,
        }

        let count = self.array_len(&invocation.arguments[1])?;
        let count = i32::try_from(count).ok()?;
        let text = self.char_array_string(
            &invocation.arguments[1],
            DexValue::Int(0),
            DexValue::Int(count),
        )?;
        let key = map_identity_key(&invocation.arguments[0]);

        self.framework()
            .text
            .borrow_mut()
            .string_values
            .insert(key, text);

        Some(())
    }

    pub(crate) fn boring_layout_is_boring(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 5 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }

        if !dex_value_is_nullable_object_like(&invocation.arguments[2])
            || !dex_value_is_nullable_object_like(&invocation.arguments[4])
        {
            return None;
        }

        let DexValue::Int(_) = invocation.arguments[3] else {
            return None;
        };
        let text = self.char_sequence_text(&invocation.arguments[0])?;
        if text.contains('\n') || text.contains('\t') {
            return Some(DexValue::Null);
        }

        let metrics = match &invocation.arguments[4] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[4].clone(),
            DexValue::Null | DexValue::Int(0) => {
                self.allocate_object("Landroid/text/BoringLayout$Metrics;".to_owned())
            }
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };
        let size = self
            .paint_text_size(&invocation.arguments[1])
            .unwrap_or(16.0);
        let text_size = size.max(0.0);
        let width = self
            .text_layout_measure_desired_width(&text, &invocation.arguments[1])?
            .ceil() as i32;
        let ascent = -(text_size * 0.8).ceil() as i32;
        let descent = (text_size * 0.2).ceil() as i32;
        let top = -(text_size * 0.95).ceil() as i32;
        let bottom = (text_size * 0.25).ceil() as i32;

        for (field, value) in [
            (boring_layout_metrics_width_field(), width),
            (paint_font_metrics_int_field("top"), top),
            (paint_font_metrics_int_field("ascent"), ascent),
            (paint_font_metrics_int_field("descent"), descent),
            (paint_font_metrics_int_field("bottom"), bottom),
            (paint_font_metrics_int_field("leading"), 0),
        ] {
            self.write_stored_instance_field(&metrics, &field, DexValue::Int(value))
                .then_some(())?;
        }

        Some(metrics)
    }

    pub(crate) fn initialize_boring_layout(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 12 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[2])
            || !dex_value_is_object_like(&invocation.arguments[4])
            || !dex_value_is_nullable_object_like(&invocation.arguments[7])
            || !dex_value_is_nullable_object_like(&invocation.arguments[9])
        {
            return None;
        }

        let _text = self.char_sequence_text(&invocation.arguments[1])?;
        let DexValue::Int(width) = invocation.arguments[3] else {
            return None;
        };
        let spacing_mult = read_float_argument(&invocation.arguments[5])?;
        let spacing_add = read_float_argument(&invocation.arguments[6])?;
        let DexValue::Int(include_pad) = invocation.arguments[8] else {
            return None;
        };
        let DexValue::Int(ellipsized_width) = invocation.arguments[10] else {
            return None;
        };
        let DexValue::Int(trust_width) = invocation.arguments[11] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_char_sequence_field("text"),
            invocation.arguments[1].clone(),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_paint_field(),
            invocation.arguments[2].clone(),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_int_field("width"),
            DexValue::Int(width),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_alignment_field(),
            invocation.arguments[4].clone(),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_float_field("spacingMult"),
            DexValue::Float(spacing_mult),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_float_field("spacingAdd"),
            DexValue::Float(spacing_add),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_metrics_field(),
            normalize_nullable_object(&invocation.arguments[7])?,
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_int_field("includePad"),
            DexValue::Int(include_pad),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_truncate_at_field(),
            normalize_nullable_object(&invocation.arguments[9])?,
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_int_field("ellipsizedWidth"),
            DexValue::Int(ellipsized_width),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_int_field("trustWidth"),
            DexValue::Int(trust_width),
        )
        .then_some(())?;

        let height = boring_layout_metrics_height(self, &invocation.arguments[7]).unwrap_or(0);
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_int_field("height"),
            DexValue::Int(height),
        )
        .then_some(())
    }

    pub(crate) fn static_layout_builder_obtain(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 5 {
            return None;
        }

        if matches!(invocation.arguments[0], DexValue::Null | DexValue::Int(0))
            || !dex_value_is_object_like(&invocation.arguments[3])
        {
            return None;
        }

        let text = self.char_sequence_text(&invocation.arguments[0])?;
        let DexValue::Int(start) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(end) = invocation.arguments[2] else {
            return None;
        };
        let text = utf16_string_slice(&text, start, end)?;
        let DexValue::Int(width) = invocation.arguments[4] else {
            return None;
        };

        let builder = self.allocate_object("Landroid/text/StaticLayout$Builder;".to_owned());
        let alignment = DexValue::Reference(std::rc::Rc::from(
            "Landroid/text/Layout$Alignment;.ALIGN_NORMAL",
        ));

        for (field, value) in [
            (
                static_layout_builder_char_sequence_field("text"),
                DexValue::String(std::rc::Rc::from(text)),
            ),
            (
                static_layout_builder_int_field("start"),
                DexValue::Int(start),
            ),
            (static_layout_builder_int_field("end"), DexValue::Int(end)),
            (
                static_layout_builder_int_field("width"),
                DexValue::Int(width),
            ),
            (
                static_layout_builder_object_field("alignment", "Landroid/text/Layout$Alignment;"),
                alignment,
            ),
            (
                static_layout_builder_int_field("includePad"),
                DexValue::Int(1),
            ),
            (
                static_layout_builder_float_field("spacingMult"),
                DexValue::Float(1.0),
            ),
            (
                static_layout_builder_float_field("spacingAdd"),
                DexValue::Float(0.0),
            ),
            (
                static_layout_builder_int_field("ellipsizedWidth"),
                DexValue::Int(width),
            ),
            (
                static_layout_builder_int_field("maxLines"),
                DexValue::Int(i32::MAX),
            ),
        ] {
            self.write_stored_instance_field(&builder, &field, value)
                .then_some(())?;
        }

        self.write_stored_instance_field(
            &builder,
            &static_layout_builder_object_field("paint", "Landroid/text/TextPaint;"),
            invocation.arguments[3].clone(),
        )
        .then_some(())?;

        Some(builder)
    }

    pub(crate) fn static_layout_builder_set_object(
        &self,
        invocation: &DexInvocation,
        field_name: &str,
        type_descriptor: &str,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_object_field(field_name, type_descriptor),
            invocation.arguments[1].clone(),
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn static_layout_builder_set_nullable_object(
        &self,
        invocation: &DexInvocation,
        field_name: &str,
        type_descriptor: &str,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_nullable_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_object_field(field_name, type_descriptor),
            normalize_nullable_object(&invocation.arguments[1])?,
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn static_layout_builder_set_int(
        &self,
        invocation: &DexInvocation,
        field_name: &str,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_int_field(field_name),
            DexValue::Int(value),
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn static_layout_builder_set_bool(
        &self,
        invocation: &DexInvocation,
        field_name: &str,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        if value != 0 && value != 1 {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_int_field(field_name),
            DexValue::Int(value),
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn static_layout_builder_set_line_spacing(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let spacing_add = read_float_argument(&invocation.arguments[1])?;
        let spacing_mult = read_float_argument(&invocation.arguments[2])?;

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_float_field("spacingAdd"),
            DexValue::Float(spacing_add),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_float_field("spacingMult"),
            DexValue::Float(spacing_mult),
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn static_layout_builder_set_indents(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_nullable_object_like(&invocation.arguments[1])
            || !dex_value_is_nullable_object_like(&invocation.arguments[2])
        {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_object_field("leftIndents", "[I"),
            normalize_nullable_object(&invocation.arguments[1])?,
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &static_layout_builder_object_field("rightIndents", "[I"),
            normalize_nullable_object(&invocation.arguments[2])?,
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn static_layout_builder_build(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let builder = &invocation.arguments[0];
        let text = self
            .read_stored_instance_field(builder, &static_layout_builder_char_sequence_field("text"))
            .unwrap_or_else(|| DexValue::String(std::rc::Rc::from(String::new())));
        let text_string = self.char_sequence_text(&text)?;
        let paint = self
            .read_stored_instance_field(
                builder,
                &static_layout_builder_object_field("paint", "Landroid/text/TextPaint;"),
            )
            .filter(dex_value_is_object_like)?;
        let width = self
            .read_stored_instance_field(builder, &static_layout_builder_int_field("width"))
            .and_then(|value| match value {
                DexValue::Int(value) => Some(value),
                _ => None,
            })?;
        let alignment = self
            .read_stored_instance_field(
                builder,
                &static_layout_builder_object_field("alignment", "Landroid/text/Layout$Alignment;"),
            )
            .unwrap_or_else(|| {
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/text/Layout$Alignment;.ALIGN_NORMAL",
                ))
            });
        let spacing_mult = self
            .read_stored_instance_field(builder, &static_layout_builder_float_field("spacingMult"))
            .and_then(|value| match value {
                DexValue::Float(value) => Some(value),
                _ => None,
            })
            .unwrap_or(1.0);
        let spacing_add = self
            .read_stored_instance_field(builder, &static_layout_builder_float_field("spacingAdd"))
            .and_then(|value| match value {
                DexValue::Float(value) => Some(value),
                _ => None,
            })
            .unwrap_or(0.0);
        let include_pad = self
            .read_stored_instance_field(builder, &static_layout_builder_int_field("includePad"))
            .and_then(|value| match value {
                DexValue::Int(value) => Some(value),
                _ => None,
            })
            .unwrap_or(1);
        let ellipsized_width = self
            .read_stored_instance_field(
                builder,
                &static_layout_builder_int_field("ellipsizedWidth"),
            )
            .and_then(|value| match value {
                DexValue::Int(value) => Some(value),
                _ => None,
            })
            .unwrap_or(width);
        let ellipsize = self
            .read_stored_instance_field(
                builder,
                &static_layout_builder_object_field(
                    "ellipsize",
                    "Landroid/text/TextUtils$TruncateAt;",
                ),
            )
            .unwrap_or(DexValue::Null);

        let layout = self.allocate_object("Landroid/text/StaticLayout;".to_owned());
        for (field, value) in [
            (text_layout_char_sequence_field("text"), text),
            (text_layout_paint_field(), paint.clone()),
            (text_layout_int_field("width"), DexValue::Int(width)),
            (text_layout_alignment_field(), alignment),
            (
                text_layout_float_field("spacingMult"),
                DexValue::Float(spacing_mult),
            ),
            (
                text_layout_float_field("spacingAdd"),
                DexValue::Float(spacing_add),
            ),
            (
                boring_layout_int_field("includePad"),
                DexValue::Int(include_pad),
            ),
            (boring_layout_truncate_at_field(), ellipsize),
            (
                boring_layout_int_field("ellipsizedWidth"),
                DexValue::Int(ellipsized_width),
            ),
            (boring_layout_int_field("trustWidth"), DexValue::Int(0)),
        ] {
            self.write_stored_instance_field(&layout, &field, value)
                .then_some(())?;
        }

        for field_name in [
            "maxLines",
            "breakStrategy",
            "hyphenationFrequency",
            "justificationMode",
            "useLineSpacingFromFallbacks",
            "useBoundsForWidth",
        ] {
            if let Some(value) = self
                .read_stored_instance_field(builder, &static_layout_builder_int_field(field_name))
            {
                self.write_stored_instance_field(
                    &layout,
                    &text_layout_int_field(field_name),
                    value,
                )
                .then_some(())?;
            }
        }

        for (field_name, type_descriptor) in [
            ("leftIndents", "[I"),
            ("rightIndents", "[I"),
            ("lineBreakConfig", "Landroid/graphics/text/LineBreakConfig;"),
        ] {
            if let Some(value) = self.read_stored_instance_field(
                builder,
                &static_layout_builder_object_field(field_name, type_descriptor),
            ) {
                self.write_stored_instance_field(
                    &layout,
                    &text_layout_object_field(field_name, type_descriptor),
                    value,
                )
                .then_some(())?;
            }
        }

        let metrics = self.allocate_object("Landroid/text/BoringLayout$Metrics;".to_owned());
        let text_size = self.paint_text_size(&paint).unwrap_or(16.0).max(0.0);
        let width = self
            .text_layout_measure_desired_width(&text_string, &paint)?
            .ceil() as i32;
        let top = -(text_size * 0.95).ceil() as i32;
        let ascent = -(text_size * 0.8).ceil() as i32;
        let descent = (text_size * 0.2).ceil() as i32;
        let bottom = (text_size * 0.25).ceil() as i32;
        for (field, value) in [
            (boring_layout_metrics_width_field(), width),
            (paint_font_metrics_int_field("top"), top),
            (paint_font_metrics_int_field("ascent"), ascent),
            (paint_font_metrics_int_field("descent"), descent),
            (paint_font_metrics_int_field("bottom"), bottom),
            (paint_font_metrics_int_field("leading"), 0),
        ] {
            self.write_stored_instance_field(&metrics, &field, DexValue::Int(value))
                .then_some(())?;
        }

        let line_count = i32::try_from(self.text_layout_lines(&layout)?.len()).ok()?;
        let metric_height = bottom.saturating_sub(top).max(0);
        let line_height = ((metric_height as f32 * spacing_mult) + spacing_add)
            .ceil()
            .max(0.0) as i32;
        let height = line_count.max(1).saturating_mul(line_height);
        self.write_stored_instance_field(&layout, &boring_layout_metrics_field(), metrics)
            .then_some(())?;
        self.write_stored_instance_field(
            &layout,
            &boring_layout_int_field("height"),
            DexValue::Int(height),
        )
        .then_some(())?;

        Some(layout)
    }

    pub(crate) fn initialize_line_break_config_builder(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        for field_name in ["lineBreakStyle", "lineBreakWordStyle", "hyphenation"] {
            self.write_stored_instance_field(
                &invocation.arguments[0],
                &line_break_config_builder_int_field(field_name),
                DexValue::Int(0),
            )
            .then_some(())?;
        }

        Some(())
    }

    pub(crate) fn line_break_config_builder_set_int(
        &self,
        invocation: &DexInvocation,
        field_name: &str,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &line_break_config_builder_int_field(field_name),
            DexValue::Int(value),
        )
        .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn line_break_config_builder_build(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let config = self.allocate_object("Landroid/graphics/text/LineBreakConfig;".to_owned());
        for field_name in ["lineBreakStyle", "lineBreakWordStyle", "hyphenation"] {
            let value = self
                .read_stored_instance_field(
                    &invocation.arguments[0],
                    &line_break_config_builder_int_field(field_name),
                )
                .unwrap_or(DexValue::Int(0));
            let DexValue::Int(value) = value else {
                return None;
            };
            self.write_stored_instance_field(
                &config,
                &line_break_config_int_field(field_name),
                DexValue::Int(value),
            )
            .then_some(())?;
        }

        Some(config)
    }

    pub(crate) fn layout_alignment_values(&self) -> DexValue {
        self.allocate_filled_array(
            "[Landroid/text/Layout$Alignment;".to_owned(),
            layout_alignment_names()
                .iter()
                .map(|name| {
                    DexValue::Reference(std::rc::Rc::from(format!(
                        "Landroid/text/Layout$Alignment;.{name}"
                    )))
                })
                .collect(),
        )
    }

    pub(crate) fn text_layout_get_line_count(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.text_layout_line_count_for_layout(&invocation.arguments[0])
    }

    pub(crate) fn text_layout_get_desired_width(&self, invocation: &DexInvocation) -> Option<f32> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        if matches!(invocation.arguments[0], DexValue::Null | DexValue::Int(0))
            || !dex_value_is_object_like(&invocation.arguments[3])
        {
            return None;
        }

        let text = self.char_sequence_text(&invocation.arguments[0])?;
        let DexValue::Int(start) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(end) = invocation.arguments[2] else {
            return None;
        };
        let text = utf16_string_slice(&text, start, end)?;

        self.text_layout_measure_desired_width(&text, &invocation.arguments[3])
    }

    pub(crate) fn text_layout_get_line_start(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        if line < 0 {
            return None;
        }

        let lines = self.text_layout_lines(&invocation.arguments[0])?;
        let line = usize::try_from(line).ok()?;
        // cite: frameworks-base StaticLayout.java#getLineStart
        match lines.get(line) {
            Some(layout_line) => Some(layout_line.start),
            None if line == lines.len() => lines.last().map(|last| last.end),
            None => None,
        }
    }

    pub(crate) fn text_layout_get_line_end(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        if line < 0 {
            return None;
        }

        let lines = self.text_layout_lines(&invocation.arguments[0])?;
        let line = usize::try_from(line).ok()?;
        lines.get(line).map(|line| line.end)
    }

    pub(crate) fn text_layout_get_line_for_offset(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(offset) = invocation.arguments[1] else {
            return None;
        };
        if offset < 0 {
            return None;
        }

        let text = self.text_layout_text(&invocation.arguments[0])?;
        let text_length = i32::try_from(text.encode_utf16().count()).ok()?;
        if offset > text_length {
            return None;
        }

        i32::try_from(self.text_layout_line_for_offset(&invocation.arguments[0], offset)?).ok()
    }

    pub(crate) fn text_layout_get_line_for_vertical(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(vertical) = invocation.arguments[1] else {
            return None;
        };
        let line_count = self.text_layout_line_count_for_layout(&invocation.arguments[0])?;
        if line_count <= 1 {
            return Some(0);
        }

        let line_height = self.text_layout_line_height(&invocation.arguments[0], line_count)?;
        if line_height <= 0 {
            return Some(0);
        }

        let mut low = -1;
        let mut high = line_count;
        while high - low > 1 {
            let guess = (high + low) / 2;
            let line_top = guess.checked_mul(line_height)?;
            if line_top > vertical {
                high = guess;
            } else {
                low = guess;
            }
        }

        Some(low.max(0).min(line_count - 1))
    }

    pub(crate) fn text_layout_get_line_metric(
        &self,
        invocation: &DexInvocation,
        metric_name: &str,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        if line < 0 || line >= self.text_layout_line_count_for_layout(&invocation.arguments[0])? {
            return None;
        }

        if let Some(metrics) = self
            .read_stored_instance_field(&invocation.arguments[0], &boring_layout_metrics_field())
        {
            if let Some(value) = self
                .read_stored_instance_field(&metrics, &paint_font_metrics_int_field(metric_name))
            {
                let DexValue::Int(metric) = value else {
                    return None;
                };
                return Some(metric);
            }
        }

        let text_size = self
            .read_stored_instance_field(&invocation.arguments[0], &text_layout_paint_field())
            .and_then(|paint| self.paint_text_size(&paint))
            .unwrap_or(16.0)
            .max(0.0);
        match metric_name {
            "ascent" => Some(-(text_size * 0.8).ceil() as i32),
            "descent" => Some((text_size * 0.2).ceil() as i32),
            "top" => Some(-(text_size * 0.95).ceil() as i32),
            "bottom" => Some((text_size * 0.25).ceil() as i32),
            _ => None,
        }
    }

    pub(crate) fn text_layout_get_line_left(&self, invocation: &DexInvocation) -> Option<f32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        if line < 0 || line >= self.text_layout_line_count_for_layout(&invocation.arguments[0])? {
            return None;
        }

        Some(0.0)
    }

    pub(crate) fn text_layout_get_primary_horizontal(
        &self,
        invocation: &DexInvocation,
    ) -> Option<f32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(offset) = invocation.arguments[1] else {
            return None;
        };
        if offset < 0 {
            return None;
        }

        let text = self.text_layout_text(&invocation.arguments[0])?;
        let text_length = i32::try_from(text.encode_utf16().count()).ok()?;
        if offset > text_length {
            return None;
        }

        let line = self.text_layout_line_for_offset(&invocation.arguments[0], offset)?;
        let line_start = self
            .text_layout_lines(&invocation.arguments[0])?
            .get(line)?
            .start;
        let text = utf16_string_slice(&text, line_start, offset)?;
        let paint =
            self.read_stored_instance_field(&invocation.arguments[0], &text_layout_paint_field())?;

        self.text_layout_measure_desired_width(&text, &paint)
    }

    pub(crate) fn text_layout_get_offset_for_horizontal(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        let horizontal = read_float_argument(&invocation.arguments[2])?;
        let line_count = self.text_layout_line_count_for_layout(&invocation.arguments[0])?;
        if line < 0 || line >= line_count {
            return None;
        }

        let text = self.text_layout_text(&invocation.arguments[0])?;
        let lines = self.text_layout_lines(&invocation.arguments[0])?;
        let layout_line = lines.get(usize::try_from(line).ok()?)?;
        let line_start = layout_line.start;
        let line_end = text_layout_line_visible_end(&text, line_start, layout_line.end)?;
        if horizontal <= 0.0 || line_start >= line_end {
            return Some(line_start);
        }

        let paint =
            self.read_stored_instance_field(&invocation.arguments[0], &text_layout_paint_field())?;
        let mut best_offset = line_start;
        let mut best_distance = f32::INFINITY;
        for offset in line_start..=line_end {
            let text = utf16_string_slice(&text, line_start, offset)?;
            let measured = self.text_layout_measure_desired_width(&text, &paint)?;
            let distance = (measured - horizontal).abs();
            if distance < best_distance {
                best_distance = distance;
                best_offset = offset;
            }
        }

        Some(best_offset)
    }

    pub(crate) fn text_layout_get_ellipsis_count(&self, invocation: &DexInvocation) -> Option<i32> {
        self.text_layout_line_ellipsis(invocation, |line| line.ellipsis_count)
    }

    pub(crate) fn text_layout_get_ellipsis_start(&self, invocation: &DexInvocation) -> Option<i32> {
        self.text_layout_line_ellipsis(invocation, |line| line.ellipsis_start)
    }

    fn text_layout_line_ellipsis(
        &self,
        invocation: &DexInvocation,
        pick: fn(&TextLayoutLine) -> i32,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        if line < 0 || line >= self.text_layout_line_count_for_layout(&invocation.arguments[0])? {
            return None;
        }

        let lines = self.text_layout_lines(&invocation.arguments[0])?;
        lines.get(usize::try_from(line).ok()?).map(pick)
    }

    pub(crate) fn text_layout_get_height(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = self.read_stored_instance_field(
            &invocation.arguments[0],
            &boring_layout_int_field("height"),
        )?;
        let DexValue::Int(height) = value else {
            return None;
        };

        Some(height)
    }

    pub(crate) fn text_layout_get_line_baseline(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        let line_count = self.text_layout_line_count_for_layout(&invocation.arguments[0])?;
        if line < 0 || line >= line_count {
            return None;
        }

        let include_pad = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &boring_layout_int_field("includePad"),
            )
            .and_then(|value| match value {
                DexValue::Int(value) => Some(value != 0),
                _ => None,
            })
            .unwrap_or(false);
        let metric_name = if include_pad { "top" } else { "ascent" };
        let baseline_metric =
            self.text_layout_metric_from_layout(&invocation.arguments[0], metric_name)?;
        let line_height = self.text_layout_line_height(&invocation.arguments[0], line_count)?;
        let line_top = line.saturating_mul(line_height);

        Some(line_top.saturating_sub(baseline_metric))
    }

    pub(crate) fn text_layout_get_line_top(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        let line_count = self.text_layout_line_count_for_layout(&invocation.arguments[0])?;
        if line < 0 || line > line_count {
            return None;
        }

        let line_height = self.text_layout_line_height(&invocation.arguments[0], line_count)?;
        line.checked_mul(line_height)
    }

    // cite: frameworks-base Layout.java#getLineBottom, getLineTop
    pub(crate) fn text_layout_get_line_bottom(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(line) = invocation.arguments[1] else {
            return None;
        };
        let next_line = line.checked_add(1)?;
        let line_count = self.text_layout_line_count_for_layout(&invocation.arguments[0])?;
        if next_line < 0 || next_line > line_count {
            return None;
        }

        let line_height = self.text_layout_line_height(&invocation.arguments[0], line_count)?;
        next_line.checked_mul(line_height)
    }

    pub(crate) fn text_layout_get_text(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.read_stored_instance_field(
            &invocation.arguments[0],
            &text_layout_char_sequence_field("text"),
        )
        .or_else(|| Some(DexValue::String(std::rc::Rc::from(String::new()))))
    }

    pub(crate) fn text_layout_get_paint(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.read_stored_instance_field(&invocation.arguments[0], &text_layout_paint_field())
    }

    pub(crate) fn text_layout_is_fallback_line_spacing_enabled(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &text_layout_int_field("useLineSpacingFromFallbacks"),
            )
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(value) = value else {
            return None;
        };
        if value != 0 && value != 1 {
            return None;
        }

        Some(value)
    }

    pub(crate) fn text_layout_draw(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        let text = self.text_layout_text(&invocation.arguments[0])?;
        let paint =
            self.read_stored_instance_field(&invocation.arguments[0], &text_layout_paint_field())?;
        let lines = self.text_layout_lines(&invocation.arguments[0])?;
        let canvas_key = self.text_layout_canvas_key(&invocation.arguments[1]);
        let new_ops = if lines.len() == 1 && lines[0].ellipsis_count == 0 {
            vec![CanvasDrawOp::TextLayout {
                text,
                paint,
                layout: invocation.arguments[0].clone(),
            }]
        } else {
            let text_size = self.paint_text_size(&paint).unwrap_or(16.0).max(0.0);
            let line_count = i32::try_from(lines.len()).ok()?;
            let line_height = self.text_layout_line_height(&invocation.arguments[0], line_count)?;
            let units: Vec<u16> = text.encode_utf16().collect();
            lines
                .iter()
                .enumerate()
                .map(|(index, line)| CanvasDrawOp::Text {
                    text: text_layout_line_visible_text(&units, line),
                    x: 0.0,
                    y: text_size + (index as f32) * (line_height as f32),
                    paint: paint.clone(),
                })
                .collect()
        };
        self.framework()
            .graphics
            .borrow_mut()
            .canvas_draw_ops
            .entry(canvas_key)
            .or_default()
            .extend(new_ops);

        Some(())
    }

    fn text_layout_canvas_key(&self, canvas: &DexValue) -> String {
        let canvas_key = map_identity_key(canvas);
        let runtime = self.framework().graphics.borrow();

        if runtime.canvas_draw_ops.contains_key(&canvas_key) {
            return canvas_key;
        }

        let is_platform_canvas = matches!(
            value_class_descriptor(canvas),
            Some("Landroid/graphics/Canvas;" | "Landroid/graphics/RecordingCanvas;")
        );
        if !is_platform_canvas {
            if let Some(active_canvas_key) = &runtime.active_canvas_key {
                return active_canvas_key.clone();
            }
        }

        canvas_key
    }

    fn text_layout_text(&self, layout: &DexValue) -> Option<String> {
        self.read_stored_instance_field(layout, &text_layout_char_sequence_field("text"))
            .and_then(|value| self.char_sequence_text(&value))
            .or_else(|| Some(String::new()))
    }

    fn text_layout_line_count_for_layout(&self, layout: &DexValue) -> Option<i32> {
        i32::try_from(self.text_layout_lines(layout)?.len()).ok()
    }

    // cite: frameworks-base StaticLayout.java#generate, calculateEllipsis
    // cite: frameworks-base Layout.java#getEllipsisStart, getEllipsisCount
    fn text_layout_lines(&self, layout: &DexValue) -> Option<Vec<TextLayoutLine>> {
        let text = self.text_layout_text(layout)?;
        let units: Vec<u16> = text.encode_utf16().collect();
        let int_field = |field: DexFieldId| match self.read_stored_instance_field(layout, &field) {
            Some(DexValue::Int(value)) => Some(value),
            _ => None,
        };
        let width = int_field(text_layout_int_field("width")).unwrap_or(i32::MAX);
        let max_lines = int_field(text_layout_int_field("maxLines"))
            .unwrap_or(i32::MAX)
            .max(1) as usize;
        let ellipsized_width =
            int_field(boring_layout_int_field("ellipsizedWidth")).unwrap_or(width);
        let ellipsize = match self
            .read_stored_instance_field(layout, &boring_layout_truncate_at_field())
        {
            None | Some(DexValue::Null) | Some(DexValue::Int(0)) => TextLayoutEllipsize::None,
            Some(DexValue::Reference(value)) if value.ends_with(".END") => TextLayoutEllipsize::End,
            Some(DexValue::Reference(value)) if value.ends_with(".START") => {
                TextLayoutEllipsize::Start
            }
            Some(DexValue::Reference(value)) if value.ends_with(".MIDDLE") => {
                TextLayoutEllipsize::Middle
            }
            Some(DexValue::Reference(value)) if value.ends_with(".MARQUEE") => {
                TextLayoutEllipsize::None
            }
            Some(_) => return None,
        };
        let paint = self.read_stored_instance_field(layout, &text_layout_paint_field());
        let wraps = width > 0 && width < i32::MAX / 2 && paint.is_some();
        let measure = |start: usize, end: usize| -> Option<f32> {
            let slice = String::from_utf16_lossy(&units[start..end]);
            self.text_layout_measure_desired_width(&slice, paint.as_ref()?)
        };
        let width_limit = width as f32;

        let mut lines: Vec<TextLayoutLine> = Vec::new();
        let mut position = 0_usize;
        loop {
            let newline = units[position..].iter().position(|unit| *unit == 10);
            let paragraph_end = newline.map_or(units.len(), |index| position + index + 1);
            let visible_end = if newline.is_some() {
                paragraph_end - 1
            } else {
                paragraph_end
            };
            let mut line_start = position;
            loop {
                let mut line_end = visible_end;
                if wraps && measure(line_start, visible_end)? > width_limit {
                    let mut fit_end = line_start;
                    let mut last_break = line_start;
                    for candidate in line_start + 1..=visible_end {
                        let mut trimmed = candidate;
                        while trimmed > line_start && units[trimmed - 1] == 32 {
                            trimmed -= 1;
                        }
                        if measure(line_start, trimmed)? > width_limit {
                            break;
                        }
                        fit_end = candidate;
                        if candidate == visible_end
                            || units[candidate - 1] == 32
                            || units[candidate - 1] == b'-' as u16
                        {
                            last_break = candidate;
                        }
                    }
                    line_end = if last_break > line_start {
                        last_break
                    } else {
                        fit_end.max(line_start + 1)
                    };
                }
                let last_in_paragraph = line_end >= visible_end;
                let end = if last_in_paragraph {
                    paragraph_end
                } else {
                    line_end
                };
                lines.push(TextLayoutLine {
                    start: i32::try_from(line_start).ok()?,
                    end: i32::try_from(end).ok()?,
                    ellipsis_start: 0,
                    ellipsis_count: 0,
                });
                if last_in_paragraph {
                    break;
                }
                line_start = line_end;
            }
            if newline.is_none() {
                break;
            }
            position = paragraph_end;
            if position == units.len() {
                let offset = i32::try_from(position).ok()?;
                lines.push(TextLayoutLine {
                    start: offset,
                    end: offset,
                    ellipsis_start: 0,
                    ellipsis_count: 0,
                });
                break;
            }
        }

        if lines.len() > max_lines {
            lines.truncate(max_lines);
            let single_line = max_lines == 1;
            if ellipsize == TextLayoutEllipsize::End
                || (single_line && ellipsize != TextLayoutEllipsize::None)
            {
                let last = lines.last_mut()?;
                let start = usize::try_from(last.start).ok()?;
                let ellipsis_width =
                    self.text_layout_measure_desired_width("\u{2026}", paint.as_ref()?)?;
                let available = ellipsized_width as f32 - ellipsis_width;
                last.end = i32::try_from(units.len()).ok()?;
                let len = units.len() - start;
                let char_width = |index: usize| measure(start + index, start + index + 1);
                match ellipsize {
                    TextLayoutEllipsize::End => {
                        let mut keep = 0_usize;
                        while start + keep < units.len()
                            && measure(start, start + keep + 1)? <= available
                        {
                            keep += 1;
                        }
                        last.ellipsis_start = i32::try_from(keep).ok()?;
                        last.ellipsis_count = last.end - last.start - last.ellipsis_start;
                    }
                    TextLayoutEllipsize::Start => {
                        let mut sum = 0.0_f32;
                        let mut index = len;
                        while index > 0 {
                            let width = char_width(index - 1)?;
                            if width + sum > available {
                                while index < len && char_width(index)? == 0.0 {
                                    index += 1;
                                }
                                break;
                            }
                            sum += width;
                            index -= 1;
                        }
                        last.ellipsis_start = 0;
                        last.ellipsis_count = i32::try_from(index).ok()?;
                    }
                    TextLayoutEllipsize::Middle => {
                        let right_available = available / 2.0;
                        let mut right_sum = 0.0_f32;
                        let mut right = len;
                        while right > 0 {
                            let width = char_width(right - 1)?;
                            if width + right_sum > right_available {
                                while right < len && char_width(right)? == 0.0 {
                                    right += 1;
                                }
                                break;
                            }
                            right_sum += width;
                            right -= 1;
                        }
                        let left_available = available - right_sum;
                        let mut left_sum = 0.0_f32;
                        let mut left = 0_usize;
                        while left < right {
                            let width = char_width(left)?;
                            if width + left_sum > left_available {
                                break;
                            }
                            left_sum += width;
                            left += 1;
                        }
                        last.ellipsis_start = i32::try_from(left).ok()?;
                        last.ellipsis_count = i32::try_from(right - left).ok()?;
                    }
                    TextLayoutEllipsize::None => {}
                }
            }
        }
        Some(lines)
    }

    fn text_layout_metric_from_layout(&self, layout: &DexValue, metric_name: &str) -> Option<i32> {
        let metrics = self.read_stored_instance_field(layout, &boring_layout_metrics_field())?;
        let value =
            self.read_stored_instance_field(&metrics, &paint_font_metrics_int_field(metric_name))?;
        let DexValue::Int(metric) = value else {
            return None;
        };

        Some(metric)
    }

    fn text_layout_line_height(&self, layout: &DexValue, line_count: i32) -> Option<i32> {
        if line_count <= 0 {
            return None;
        }

        let value = self.read_stored_instance_field(layout, &boring_layout_int_field("height"))?;
        let DexValue::Int(height) = value else {
            return None;
        };

        Some(height / line_count)
    }

    fn text_layout_line_for_offset(&self, layout: &DexValue, offset: i32) -> Option<usize> {
        let lines = self.text_layout_lines(layout)?;
        let mut line = 0_usize;
        for (candidate, layout_line) in lines.iter().enumerate() {
            if layout_line.start <= offset {
                line = candidate;
            } else {
                break;
            }
        }

        Some(line)
    }

    fn text_layout_measure_desired_width(&self, text: &str, paint: &DexValue) -> Option<f32> {
        let text_size = self.paint_text_size(paint).unwrap_or(16.0).abs();
        let text_scale_x = self
            .read_stored_instance_field(paint, &paint_text_scale_x_field())
            .unwrap_or(DexValue::Float(1.0));
        let DexValue::Float(text_scale_x) = text_scale_x else {
            return None;
        };
        let text_scale_x = text_scale_x.abs();

        if text_size == 0.0 || text_scale_x == 0.0 {
            return Some(0.0);
        }

        // cite: frameworks-base Layout.java#getDesiredWidthWithLimit
        Some(crate::skia_renderer::measured_label_text_width(text, text_size) as f32 * text_scale_x)
    }

    pub(crate) fn char_array_string(
        &self,
        array: &DexValue,
        offset: DexValue,
        count: DexValue,
    ) -> Option<String> {
        let DexValue::Int(offset) = offset else {
            return None;
        };
        let DexValue::Int(count) = count else {
            return None;
        };
        let offset = usize::try_from(offset).ok()?;
        let count = usize::try_from(count).ok()?;
        let end = offset.checked_add(count)?;
        let slice = self.array_slice_values(array, offset, end)?;
        let mut units = Vec::with_capacity(count);
        for value in slice {
            let DexValue::Int(unit) = value else {
                return None;
            };
            units.push(u16::try_from(unit).ok()?);
        }

        String::from_utf16(&units).ok()
    }

    pub(crate) fn string_text(&self, value: &DexValue) -> Option<String> {
        match value {
            DexValue::String(value) => Some(value.clone().to_string()),
            DexValue::Object(_) | DexValue::Reference(_) => {
                let key = map_identity_key(value);
                self.framework()
                    .text
                    .borrow()
                    .string_values
                    .get(&key)
                    .cloned()
            }
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_) => None,
        }
    }

    pub(crate) fn string_equals(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let left = self.string_text(&invocation.arguments[0])?;
        let Some(right) = self.string_text(&invocation.arguments[1]) else {
            return Some(0);
        };

        Some(i32::from(left == right))
    }

    // cite: libcore String.java#contains
    pub(crate) fn string_contains(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let needle = self.string_text(&invocation.arguments[1])?;

        Some(i32::from(value.contains(&needle)))
    }

    pub(crate) fn string_equals_ignore_case(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        // cite: libcore String.java#equalsIgnoreCase
        let left = self.string_text(&invocation.arguments[0])?;
        if matches!(invocation.arguments[1], DexValue::Null | DexValue::Int(0)) {
            return Some(0);
        }
        let right = self.string_text(&invocation.arguments[1])?;

        Some(i32::from(left.to_lowercase() == right.to_lowercase()))
    }

    pub(crate) fn string_compare_to_ignore_case(&self, invocation: &DexInvocation) -> Option<i32> {
        // cite: libcore String.java#compareToIgnoreCase, compare
        if invocation.arguments.len() != 2 {
            return None;
        }

        self.compare_ignore_case(&invocation.arguments[0], &invocation.arguments[1])
    }

    pub(crate) fn compare_ignore_case(&self, left: &DexValue, right: &DexValue) -> Option<i32> {
        let left = self.string_text(left)?;
        let right = self.string_text(right)?;
        let left_units: Vec<u16> = left.to_lowercase().encode_utf16().collect();
        let right_units: Vec<u16> = right.to_lowercase().encode_utf16().collect();

        for (left_unit, right_unit) in left_units.iter().zip(right_units.iter()) {
            if left_unit != right_unit {
                return Some(i32::from(*left_unit) - i32::from(*right_unit));
            }
        }

        Some(i32::try_from(left_units.len()).ok()? - i32::try_from(right_units.len()).ok()?)
    }

    pub(crate) fn string_starts_with(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let prefix = self.string_text(&invocation.arguments[1])?;

        Some(i32::from(value.starts_with(&prefix)))
    }

    pub(crate) fn string_ends_with(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let suffix = self.string_text(&invocation.arguments[1])?;

        Some(i32::from(value.ends_with(&suffix)))
    }

    // cite: libcore String.java#getChars
    pub(crate) fn string_get_chars(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 5 {
            return None;
        }

        let text = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(src_begin) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(src_end) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Int(dst_begin) = invocation.arguments[4] else {
            return None;
        };
        if src_begin < 0 || src_end < src_begin {
            return None;
        }

        let units: Vec<u16> = text.encode_utf16().collect();
        let src_begin = usize::try_from(src_begin).ok()?;
        let src_end = usize::try_from(src_end).ok()?;
        let dst_begin = usize::try_from(dst_begin).ok()?;
        if src_end > units.len() {
            return None;
        }

        let array_arg = &invocation.arguments[3];
        if dst_begin + (src_end - src_begin) > self.array_len(array_arg)? {
            return None;
        }
        for (offset, unit) in units[src_begin..src_end].iter().enumerate() {
            if !self.array_set(
                array_arg,
                dst_begin + offset,
                DexValue::Int(i32::from(*unit)),
            ) {
                return None;
            }
        }

        Some(())
    }

    pub(crate) fn string_length(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;

        i32::try_from(value.encode_utf16().count()).ok()
    }

    pub(crate) fn string_hash_code(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let mut hash = 0i32;

        for unit in value.encode_utf16() {
            hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
        }

        Some(hash)
    }

    pub(crate) fn string_char_at(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        let index = usize::try_from(index).ok()?;
        let code_unit = value.encode_utf16().nth(index)?;

        Some(i32::from(code_unit))
    }

    pub(crate) fn character_code_point_at_char_sequence(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if matches!(invocation.arguments[0], DexValue::Null | DexValue::Int(0)) {
            return None;
        }

        let sequence = &invocation.arguments[0];
        let length = self.char_sequence_length_value(sequence)?;
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        if index < 0 || index >= length {
            return None;
        }

        let first = u16::try_from(self.char_sequence_char_at_value(sequence, index)?).ok()?;

        if is_high_surrogate(first) {
            let next_index = index.checked_add(1)?;
            if next_index < length {
                let second =
                    u16::try_from(self.char_sequence_char_at_value(sequence, next_index)?).ok()?;
                if is_low_surrogate(second) {
                    let high = u32::from(first) - 0xd800;
                    let low = u32::from(second) - 0xdc00;
                    let code_point = 0x10000 + ((high << 10) | low);

                    return i32::try_from(code_point).ok();
                }
            }
        }

        Some(i32::from(first))
    }

    // cite: libcore AbstractStringBuilder.java#append
    pub(crate) fn char_sequence_full_text(&self, sequence: &DexValue) -> Option<String> {
        if let Some(text) = self.char_sequence_text(sequence) {
            return Some(text);
        }
        let length = self.char_sequence_length_value(sequence)?;
        let mut units = Vec::with_capacity(length.max(0) as usize);
        for index in 0..length {
            let unit = self.char_sequence_char_at_value(sequence, index)?;
            units.push(unit as u16);
        }

        Some(String::from_utf16_lossy(&units))
    }

    fn char_sequence_length_value(&self, sequence: &DexValue) -> Option<i32> {
        if let Some(value) = self.char_sequence_text(sequence) {
            return i32::try_from(value.encode_utf16().count()).ok();
        }

        self.char_sequence_int_method(sequence, "length", "I", "I", Vec::new(), Vec::new())
    }

    // cite: libcore CharSequence.java#charAt
    // cite: libcore String.java#charAt
    fn char_sequence_char_at_value(&self, sequence: &DexValue, index: i32) -> Option<i32> {
        let index_usize = usize::try_from(index).ok();
        match sequence {
            DexValue::String(value) => {
                let idx = index_usize?;
                let unit = if value.is_ascii() {
                    u16::from(*value.as_bytes().get(idx)?)
                } else {
                    value.encode_utf16().nth(idx)?
                };
                return Some(i32::from(unit));
            }
            DexValue::Null => {
                let idx = index_usize?;
                return Some(i32::from(*b"null".get(idx)?));
            }
            DexValue::Object(_) | DexValue::Reference(_) => {
                let runtime = self.framework().text.borrow();
                if let Some(value) = runtime
                    .string_values
                    .get_value(sequence)
                    .or_else(|| runtime.string_builder_values.get_value(sequence))
                {
                    let idx = index_usize?;
                    let unit = if value.is_ascii() {
                        u16::from(*value.as_bytes().get(idx)?)
                    } else {
                        value.encode_utf16().nth(idx)?
                    };
                    return Some(i32::from(unit));
                }
            }
            DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => {
            }
        }

        self.char_sequence_int_method(
            sequence,
            "charAt",
            "CI",
            "C",
            vec!["I".to_owned()],
            vec![DexValue::Int(index)],
        )
    }

    fn char_sequence_int_method(
        &self,
        sequence: &DexValue,
        method_name: &str,
        shorty: &str,
        return_type: &str,
        parameters: Vec<String>,
        arguments: Vec<DexValue>,
    ) -> Option<i32> {
        let class_descriptor = value_class_descriptor(sequence)?;
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: shorty.to_owned(),
                return_type: return_type.to_owned(),
                parameters,
            },
        };
        let resolved = self
            .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)
            .ok()??;
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(sequence.clone());
        initial_arguments.extend(arguments);
        let result = self
            .execute_method(None, &resolved, Some(&initial_arguments), 0)
            .ok()?;

        match result {
            DexExecutionResult::Int(value) => Some(value),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                None
            }
            _ => None,
        }
    }

    pub(crate) fn string_is_empty(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;

        Some(i32::from(value.is_empty()))
    }

    pub(crate) fn string_to_lower_case_locale(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => Some(value.to_lowercase()),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => None,
        }
    }

    pub(crate) fn string_to_upper_case_locale(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => Some(value.to_uppercase()),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => None,
        }
    }

    pub(crate) fn string_substring(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(start) = invocation.arguments[1] else {
            return None;
        };
        let start = usize::try_from(start).ok()?;
        let units: Vec<u16> = value.encode_utf16().collect();

        if start > units.len() {
            return None;
        }

        String::from_utf16(&units[start..])
            .ok()
            .map(|value| DexValue::String(value.into()))
    }

    pub(crate) fn string_substring_range(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(start) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(end) = invocation.arguments[2] else {
            return None;
        };

        utf16_string_slice(&value, start, end).map(|value| DexValue::String(value.into()))
    }

    pub(crate) fn string_index_of(&self, invocation: &DexInvocation) -> Option<i32> {
        if !(2..=3).contains(&invocation.arguments.len()) {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let needle = self.string_text(&invocation.arguments[1])?;
        let from_index = match invocation.arguments.get(2) {
            Some(DexValue::Int(value)) => *value,
            Some(_) => return None,
            None => 0,
        };

        string_index_of_units(&value, &needle, from_index)
    }

    pub(crate) fn string_index_of_code_point(&self, invocation: &DexInvocation) -> Option<i32> {
        if !(2..=3).contains(&invocation.arguments.len()) {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(code_point) = invocation.arguments[1] else {
            return None;
        };
        let from_index = match invocation.arguments.get(2) {
            Some(DexValue::Int(value)) => *value,
            Some(_) => return None,
            None => 0,
        };

        string_index_of_code_point_in_text(&value, code_point, from_index)
    }

    pub(crate) fn string_last_index_of(&self, invocation: &DexInvocation) -> Option<i32> {
        // cite: libcore String.java#lastIndexOf
        if !(2..=3).contains(&invocation.arguments.len()) {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let needle = self.string_text(&invocation.arguments[1])?;
        let from_index = match invocation.arguments.get(2) {
            Some(DexValue::Int(value)) => *value,
            Some(_) => return None,
            None => i32::try_from(value.encode_utf16().count()).ok()?,
        };

        string_last_index_of_units(&value, &needle, from_index)
    }

    pub(crate) fn string_last_index_of_code_point(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        // cite: libcore String.java#lastIndexOf
        if !(2..=3).contains(&invocation.arguments.len()) {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(code_point) = invocation.arguments[1] else {
            return None;
        };
        let from_index = match invocation.arguments.get(2) {
            Some(DexValue::Int(value)) => *value,
            Some(_) => return None,
            None => i32::try_from(value.encode_utf16().count()).ok()? - 1,
        };

        string_last_index_of_code_point_in_text(&value, code_point, from_index)
    }

    pub(crate) fn string_replace_chars(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(old_char) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(new_char) = invocation.arguments[2] else {
            return None;
        };

        replace_utf16_units(&value, old_char, new_char)
    }

    pub(crate) fn string_concat(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let left = self.string_text(&invocation.arguments[0])?;
        let right = self.string_text(&invocation.arguments[1])?;

        Some(DexValue::String(std::rc::Rc::from(format!(
            "{left}{right}"
        ))))
    }

    pub(crate) fn char_sequence_sub_sequence(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let value = self.string_text(&invocation.arguments[0])?;
        let DexValue::Int(start) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(end) = invocation.arguments[2] else {
            return None;
        };

        utf16_string_slice(&value, start, end).map(|value| DexValue::String(value.into()))
    }

    pub(crate) fn string_split(&self, invocation: &DexInvocation) -> Option<DexValue> {
        // cite: libcore String.java#split
        let (value, pattern, limit) = match invocation.arguments.as_slice() {
            [value, pattern] => (value, pattern, 0),
            [value, pattern, DexValue::Int(limit)] => (value, pattern, *limit),
            _ => return None,
        };

        let value = self.string_text(value)?;
        let pattern = self.string_text(pattern)?;
        let parts = if let Some(delimiter) = string_split_literal_delimiter(&pattern) {
            string_fast_split(&value, delimiter, limit)
        } else {
            string_regex_split(&value, &pattern, limit)?
        };
        let values = parts
            .into_iter()
            .map(|value| DexValue::String(value.into()))
            .collect();

        Some(self.allocate_filled_array("[Ljava/lang/String;".to_owned(), values))
    }

    pub(crate) fn string_format(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<String>> {
        let (format, argument_array) = match invocation.arguments.as_slice() {
            [DexValue::String(format), arguments] => (format, arguments),
            [locale, DexValue::String(format), arguments] => {
                match locale {
                    DexValue::Null => {}
                    value if dex_value_is_object_like(value) => {}
                    _ => return Ok(None),
                }
                (format, arguments)
            }
            _ => return Ok(None),
        };
        let values = self.format_arguments(argument_array, depth)?;

        Ok(values.and_then(|values| format_java_string(format, &values)))
    }

    // cite: libcore Formatter.java#printString
    pub(crate) fn format_arguments(
        &self,
        array: &DexValue,
        depth: usize,
    ) -> Result<Option<Vec<DexValue>>> {
        let Some(mut values) = self.array_to_vec(array) else {
            return Ok(None);
        };
        for value in &mut values {
            if dex_value_is_object_like(value) && format_string_argument(value).is_none() {
                let text = self.string_value_of_object(value, depth)?;
                *value = DexValue::String(std::rc::Rc::from(text));
            }
        }
        Ok(Some(values))
    }

    // cite: libcore Formatter.java#Formatter, format, toString
    pub(crate) fn initialize_formatter(&self, invocation: &DexInvocation) -> Option<()> {
        let [formatter, output, _locale] = invocation.arguments.as_slice() else {
            return None;
        };
        if !dex_value_is_object_like(output) {
            return None;
        }
        self.framework()
            .text
            .borrow_mut()
            .formatter_outputs
            .insert_value(formatter, output.clone());

        Some(())
    }

    fn formatter_output(&self, formatter: &DexValue) -> Option<DexValue> {
        self.framework()
            .text
            .borrow()
            .formatter_outputs
            .get_value(formatter)
            .cloned()
    }

    pub(crate) fn formatter_format(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let (formatter, format, argument_array) = match invocation.arguments.as_slice() {
            [formatter, DexValue::String(format), arguments]
            | [formatter, _, DexValue::String(format), arguments] => (formatter, format, arguments),
            _ => return None,
        };
        let text = format_java_string(format, &self.array_to_vec(argument_array)?)?;
        self.append_string_builder_text(self.formatter_output(formatter)?, &text)?;

        Some(formatter.clone())
    }

    pub(crate) fn formatter_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        let output = self.formatter_output(invocation.arguments.first()?)?;
        self.char_sequence_text(&output)
    }

    pub(crate) fn initialize_string_builder(&self, invocation: &DexInvocation) -> Option<()> {
        let builder = invocation.arguments.first()?;
        let initial_value = match invocation.arguments.get(1) {
            Some(DexValue::Int(_)) => String::new(),
            Some(value) => self.char_sequence_text(value)?,
            None => String::new(),
        };
        self.framework()
            .text
            .borrow_mut()
            .string_builder_values
            .insert_value(builder, initial_value);

        Some(())
    }

    pub(crate) fn append_string_builder(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let appended = self.string_builder_append_text(&invocation.arguments[1])?;

        self.append_string_builder_text(builder, &appended)
    }

    pub(crate) fn append_string_builder_text(
        &self,
        builder: DexValue,
        appended: &str,
    ) -> Option<DexValue> {
        let mut runtime = self.framework().text.borrow_mut();
        let value = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        value.push_str(appended);

        Some(builder)
    }

    pub(crate) fn append_string_builder_char_sequence(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let appended = self.char_sequence_text(&invocation.arguments[1])?;
        let mut runtime = self.framework().text.borrow_mut();
        let value = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        value.push_str(&appended);

        Some(builder)
    }

    // cite: libcore AbstractStringBuilder.java#append
    pub(crate) fn append_string_builder_char_array_range(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 4 {
            return None;
        }
        let builder = invocation.arguments[0].clone();
        let appended = self.char_array_string(
            &invocation.arguments[1],
            invocation.arguments[2].clone(),
            invocation.arguments[3].clone(),
        )?;
        self.framework()
            .text
            .borrow_mut()
            .string_builder_values
            .entry_or_default_value(&builder)
            .push_str(&appended);

        Some(builder)
    }

    pub(crate) fn append_string_builder_char_sequence_range(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let text = self.char_sequence_full_text(&invocation.arguments[1])?;
        let DexValue::Int(start) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Int(end) = invocation.arguments[3] else {
            return None;
        };
        let appended = utf16_string_slice(&text, start, end)?;
        let mut runtime = self.framework().text.borrow_mut();
        let value = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        value.push_str(&appended);

        Some(builder)
    }

    pub(crate) fn append_string_builder_char(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        let character = char::from_u32(value as u32)?;
        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        text.push(character);

        Some(builder)
    }

    pub(crate) fn append_string_builder_code_point(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let DexValue::Int(code_point) = invocation.arguments[1] else {
            return None;
        };
        let code_point = u32::try_from(code_point).ok()?;
        if (0xd800..=0xdfff).contains(&code_point) {
            return None;
        }
        let character = char::from_u32(code_point)?;
        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        text.push(character);

        Some(builder)
    }

    pub(crate) fn append_string_builder_boolean(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        if value == 0 {
            text.push_str("false");
        } else {
            text.push_str("true");
        }

        Some(builder)
    }

    // cite: libcore AbstractStringBuilder.java#append
    pub(crate) fn append_string_builder_long(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let DexValue::Long(value) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[2] else {
            return None;
        };
        if value != high_slot_value {
            return None;
        }

        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime
            .string_builder_values
            .entry_or_default_value(&builder);
        text.push_str(&value.to_string());

        Some(builder)
    }

    pub(crate) fn append_string_builder_float(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let value = java_float_to_string(read_float_argument(&invocation.arguments[1])?)?;
        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime
            .string_builder_values
            .entry_or_default_value(&builder);

        text.push_str(&value);

        Some(builder)
    }

    pub(crate) fn append_string_builder_double(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let [builder, DexValue::Long(bits), ..] = invocation.arguments.as_slice() else {
            return None;
        };
        let value = crate::framework::java::math::impls::java_double_to_string(f64::from_bits(
            *bits as u64,
        ))?;
        self.framework()
            .text
            .borrow_mut()
            .string_builder_values
            .entry_or_default_value(builder)
            .push_str(&value);

        Some(builder.clone())
    }

    pub(crate) fn insert_string_builder_char(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(value) = invocation.arguments[2] else {
            return None;
        };
        let index = usize::try_from(index).ok()?;
        let code_unit = u16::try_from(value).ok()?;
        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime
            .string_builder_values
            .entry_or_default_value(&builder);
        let mut units: Vec<u16> = text.encode_utf16().collect();

        if index > units.len() {
            return None;
        }

        units.insert(index, code_unit);
        *text = String::from_utf16(&units).ok()?;

        Some(builder)
    }

    pub(crate) fn reverse_string_builder(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let builder = invocation.arguments[0].clone();
        let mut runtime = self.framework().text.borrow_mut();
        let text = runtime.string_builder_values.get_value_mut(&builder)?;
        let reversed: String = text.chars().rev().collect();

        *text = reversed;

        Some(builder)
    }

    pub(crate) fn string_builder_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        Some(
            self.framework()
                .text
                .borrow()
                .string_builder_values
                .get_value(&invocation.arguments[0])
                .cloned()
                .unwrap_or_default(),
        )
    }

    pub(crate) fn string_builder_length(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let value = self
            .framework()
            .text
            .borrow()
            .string_builder_values
            .get_value(&invocation.arguments[0])?
            .encode_utf16()
            .count();

        i32::try_from(value).ok()
    }

    pub(crate) fn char_sequence_text(&self, value: &DexValue) -> Option<String> {
        match value {
            DexValue::String(value) => Some(value.clone().to_string()),
            DexValue::Null => Some("null".to_owned()),
            DexValue::Object(_) | DexValue::Reference(_) => {
                let runtime = self.framework().text.borrow();
                runtime
                    .string_values
                    .get_value(value)
                    .or_else(|| runtime.string_builder_values.get_value(value))
                    .cloned()
            }
            DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => {
                None
            }
        }
    }

    pub(crate) fn object_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.object_value_to_string(&invocation.arguments[0])
    }

    // cite: libcore Integer.java#toString
    // cite: libcore Long.java#toString
    // cite: libcore Boolean.java#toString
    pub(crate) fn object_value_to_string(&self, value: &DexValue) -> Option<String> {
        match value {
            DexValue::String(value) => Some(value.clone().to_string()),
            DexValue::Reference(reference) => {
                if let Some(display) = boxed_reference_display_value(reference) {
                    return Some(display);
                }

                self.object_to_string_default(value)
            }
            DexValue::Object(_) => self.object_to_string_default(value),
            DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Uninitialized => None,
        }
    }

    // cite: libcore Object.java#toString
    // cite: libcore Enum.java#toString
    fn object_to_string_default(&self, value: &DexValue) -> Option<String> {
        let descriptor = value_class_descriptor(value)?;
        if self.descriptor_matches_type(descriptor, "Ljava/lang/Enum;") {
            if let Some(name) = self.enum_name_value(value) {
                return Some(name);
            }
        }
        let key = map_identity_key(value);

        if matches!(
            descriptor,
            "Ljava/lang/StringBuilder;" | "Ljava/lang/StringBuffer;"
        ) {
            if let Some(value) = self
                .framework()
                .text
                .borrow()
                .string_builder_values
                .get(&key)
            {
                return Some(value.clone());
            }
        }

        if let Some(value) = self.framework().text.borrow().string_values.get(&key) {
            return Some(value.clone());
        }

        let class_name =
            descriptor_to_java_name(descriptor).unwrap_or_else(|| descriptor.to_owned());
        let identity_hash = stable_hash_i32(&key);

        Some(format!("{class_name}@{:x}", identity_hash as u32))
    }

    pub(crate) fn string_builder_append_text(&self, value: &DexValue) -> Option<String> {
        match value {
            DexValue::String(value) => Some(value.clone().to_string()),
            DexValue::Int(value) => Some(value.to_string()),
            DexValue::Long(value) => Some(value.to_string()),
            DexValue::Null => Some("null".to_owned()),
            DexValue::Object(_) | DexValue::Reference(_) => self
                .string_text(value)
                .or_else(|| self.object_value_to_string(value)),
            DexValue::Float(value) => Some(value.to_string()),
            DexValue::Uninitialized => None,
        }
    }

    pub(crate) fn initialize_string_reader(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::String(text) = &invocation.arguments[1] else {
            return None;
        };

        let reader_key = map_identity_key(&invocation.arguments[0]);
        let state = StringReaderState {
            units: text.encode_utf16().collect(),
            position: 0,
            closed: false,
        };

        self.framework()
            .text
            .borrow_mut()
            .string_reader_values
            .insert(reader_key, state);

        Some(())
    }

    pub(crate) fn read_string_reader_char(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let reader_key = map_identity_key(&invocation.arguments[0]);
        let mut runtime = self.framework().text.borrow_mut();
        let state = runtime.string_reader_values.get_mut(&reader_key)?;

        if state.closed {
            return None;
        }

        let Some(unit) = state.units.get(state.position).copied() else {
            return Some(-1);
        };
        state.position += 1;

        Some(i32::from(unit))
    }

    pub(crate) fn read_string_reader_buffer(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let reader_key = map_identity_key(&invocation.arguments[0]);
        let array_arg = &invocation.arguments[1];
        let DexValue::Int(offset) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Int(length) = invocation.arguments[3] else {
            return None;
        };
        let offset = usize::try_from(offset).ok()?;
        let length = usize::try_from(length).ok()?;

        let array_len = self.array_len(array_arg)?;
        if offset > array_len {
            return None;
        }
        if length > array_len - offset {
            return None;
        }

        let (units, read_count) = {
            let mut text = self.framework().text.borrow_mut();
            let state = text.string_reader_values.get_mut(&reader_key)?;
            if state.closed {
                return None;
            }
            if length == 0 {
                return Some(0);
            }
            if state.position >= state.units.len() {
                return Some(-1);
            }

            let remaining = state.units.len() - state.position;
            let read_count = length.min(remaining);
            let end = state.position + read_count;
            let units = state.units[state.position..end].to_vec();
            state.position = end;

            (units, read_count)
        };

        for (index, unit) in units.into_iter().enumerate() {
            if !self.array_set(array_arg, offset + index, DexValue::Int(i32::from(unit))) {
                return None;
            }
        }

        i32::try_from(read_count).ok()
    }

    pub(crate) fn close_string_reader(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let reader_key = map_identity_key(&invocation.arguments[0]);
        let mut runtime = self.framework().text.borrow_mut();
        let state = runtime.string_reader_values.get_mut(&reader_key)?;
        state.closed = true;

        Some(())
    }

    pub(crate) fn require_string_reader_receiver(&self, invocation: &DexInvocation) -> Option<()> {
        let receiver = invocation.arguments.first()?;
        let reader_key = map_identity_key(receiver);

        if self
            .framework()
            .text
            .borrow()
            .string_reader_values
            .contains_key(&reader_key)
        {
            return Some(());
        }

        None
    }

    pub(crate) fn initialize_string_writer(&self, invocation: &DexInvocation) -> Option<()> {
        let writer = invocation.arguments.first()?;
        let writer_key = map_identity_key(writer);

        self.framework()
            .text
            .borrow_mut()
            .string_writer_values
            .insert(writer_key, String::new());

        Some(())
    }

    pub(crate) fn write_string_writer_string(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let text = self.char_sequence_text(&invocation.arguments[1])?;
        self.push_string_writer_text(&invocation.arguments[0], &text)
    }

    pub(crate) fn write_string_writer_string_range(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let text = self.char_sequence_text(&invocation.arguments[1])?;
        let DexValue::Int(start) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Int(len) = invocation.arguments[3] else {
            return None;
        };
        let end = start.checked_add(len)?;
        let slice = utf16_string_slice(&text, start, end)?;

        self.push_string_writer_text(&invocation.arguments[0], &slice)
    }

    // cite: libcore StringWriter.java#write
    pub(crate) fn write_string_writer_char_array_range(
        &self,
        writer: &DexValue,
        array_arg: &DexValue,
        offset: i32,
        length: i32,
    ) -> Option<()> {
        let offset = usize::try_from(offset).ok()?;
        let length = usize::try_from(length).ok()?;
        let array_len = self.array_len(array_arg)?;
        if offset > array_len || length > array_len - offset {
            return None;
        }
        let mut units = Vec::with_capacity(length);
        for idx in offset..offset + length {
            let value = self.array_get(array_arg, idx)?;
            let DexValue::Int(ch) = value else {
                return None;
            };
            units.push(ch as u16);
        }
        let text = String::from_utf16_lossy(&units);
        self.push_string_writer_text(writer, &text)
    }

    pub(crate) fn write_string_writer_char(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        let character = char::from_u32(value as u32)?;

        self.push_string_writer_text(&invocation.arguments[0], &character.to_string())
    }

    pub(crate) fn append_string_writer(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let writer = invocation.arguments[0].clone();
        let text = self.char_sequence_text(&invocation.arguments[1])?;

        self.push_string_writer_text(&writer, &text)?;

        Some(writer)
    }

    pub(crate) fn append_string_writer_range(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let writer = invocation.arguments[0].clone();
        let text = self.char_sequence_text(&invocation.arguments[1])?;
        let DexValue::Int(start) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Int(end) = invocation.arguments[3] else {
            return None;
        };
        let slice = utf16_string_slice(&text, start, end)?;

        self.push_string_writer_text(&writer, &slice)?;

        Some(writer)
    }

    pub(crate) fn append_string_writer_char(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let writer = invocation.arguments[0].clone();
        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        let character = char::from_u32(value as u32)?;

        self.push_string_writer_text(&writer, &character.to_string())?;

        Some(writer)
    }

    pub(crate) fn string_writer_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let writer_key = map_identity_key(&invocation.arguments[0]);

        Some(
            self.framework()
                .text
                .borrow()
                .string_writer_values
                .get(&writer_key)
                .cloned()
                .unwrap_or_default(),
        )
    }

    pub(crate) fn require_string_writer_receiver(&self, invocation: &DexInvocation) -> Option<()> {
        let receiver = invocation.arguments.first()?;
        let descriptor = value_class_descriptor(receiver)?;

        if descriptor == "Ljava/io/StringWriter;" {
            return Some(());
        }

        None
    }

    pub(crate) fn push_string_writer_text(&self, writer: &DexValue, text: &str) -> Option<()> {
        let writer_key = map_identity_key(writer);
        let mut runtime = self.framework().text.borrow_mut();
        let value = runtime.string_writer_values.entry(writer_key).or_default();

        value.push_str(text);

        Some(())
    }
}

// cite: libcore Formatter.java#parse
pub(crate) fn format_java_string(format: &str, arguments: &[DexValue]) -> Option<String> {
    let mut result = String::new();
    let mut chars = format.chars().peekable();
    let mut argument_index = 0usize;

    while let Some(character) = chars.next() {
        if character != '%' {
            result.push(character);
            continue;
        }

        if chars.peek() == Some(&'%') {
            chars.next();
            result.push('%');
            continue;
        }

        // cite: libcore Formatter.java#Flags, leadingSign
        let plus_sign = chars.next_if_eq(&'+').is_some();
        let mut leading_zero = false;
        let mut first_number = 0usize;
        let mut saw_first_digits = false;
        if chars.peek() == Some(&'0') {
            chars.next();
            leading_zero = true;
            saw_first_digits = true;
        }
        while let Some(digit) = chars.peek().and_then(|value| value.to_digit(10)) {
            chars.next();
            saw_first_digits = true;
            first_number = first_number.checked_mul(10)?.checked_add(digit as usize)?;
        }

        let (explicit_index, mut zero_pad, mut width) =
            if saw_first_digits && !leading_zero && chars.peek() == Some(&'$') {
                chars.next();
                (Some(first_number.checked_sub(1)?), false, 0usize)
            } else {
                (None, leading_zero, first_number)
            };

        if explicit_index.is_some() {
            if chars.peek() == Some(&'0') {
                chars.next();
                zero_pad = true;
            }
            while let Some(digit) = chars.peek().and_then(|value| value.to_digit(10)) {
                chars.next();
                width = width.checked_mul(10)?.checked_add(digit as usize)?;
            }
        }

        let mut precision: Option<usize> = None;
        if chars.peek() == Some(&'.') {
            chars.next();
            let mut prec_value = 0usize;
            let mut saw_prec_digits = false;
            while let Some(digit) = chars.peek().and_then(|value| value.to_digit(10)) {
                chars.next();
                saw_prec_digits = true;
                prec_value = prec_value.checked_mul(10)?.checked_add(digit as usize)?;
            }
            if !saw_prec_digits {
                return None;
            }
            precision = Some(prec_value);
        }

        // cite: libcore Formatter.java#FormatSpecifier, checkFloat
        let conversion = chars.next()?;
        let argument = match explicit_index {
            Some(index) => arguments.get(index)?,
            None => {
                let value = arguments.get(argument_index)?;
                argument_index += 1;
                value
            }
        };
        let formatted = match conversion {
            's' => format_string_argument(argument)?,
            'S' => format_string_argument(argument)?.to_uppercase(),
            'd' => {
                let value = format_integer_argument(argument)?;
                if plus_sign && value >= 0 {
                    format!("+{value}")
                } else {
                    value.to_string()
                }
            }
            'x' => format!("{:x}", unsigned_integer_argument(argument)?),
            'X' => format!("{:X}", unsigned_integer_argument(argument)?),
            // cite: libcore Formatter.java#printBoolean
            'b' => match argument {
                DexValue::Null | DexValue::Int(0) => "false".to_owned(),
                DexValue::Reference(reference) if reference.starts_with("Ljava/lang/Boolean;") => {
                    boxed_reference_display_value(reference)?
                }
                _ => "true".to_owned(),
            },
            // cite: libcore Formatter.java#printCharacter
            'c' => u32::try_from(format_integer_argument(argument)?)
                .ok()
                .and_then(char::from_u32)?
                .to_string(),
            'f' => {
                let value = format_float_argument(argument)?;
                let digits = precision.unwrap_or(6);
                if value.is_nan() {
                    "NaN".to_owned()
                } else if value.is_infinite() {
                    if value.is_sign_negative() {
                        "-Infinity".to_owned()
                    } else {
                        "Infinity".to_owned()
                    }
                } else {
                    format!("{value:.digits$}")
                }
            }
            _ => return None,
        };
        if plus_sign && conversion != 'd' {
            return None;
        }

        if width > formatted.chars().count() {
            let padding = width - formatted.chars().count();
            let padding_character = if zero_pad { '0' } else { ' ' };
            result.extend(std::iter::repeat(padding_character).take(padding));
        }
        result.push_str(&formatted);
    }

    Some(result)
}

pub(crate) fn format_string_argument(value: &DexValue) -> Option<String> {
    match value {
        DexValue::String(value) => Some(value.clone().to_string()),
        DexValue::Null => Some("null".to_owned()),
        DexValue::Int(value) => Some(value.to_string()),
        DexValue::Long(value) => Some(value.to_string()),
        DexValue::Float(value) => Some(value.to_string()),
        DexValue::Reference(reference) => boxed_reference_display_value(reference),
        DexValue::Object(_) | DexValue::Uninitialized => None,
    }
}

// cite: libcore Formatter.java#print
fn unsigned_integer_argument(value: &DexValue) -> Option<u64> {
    let signed = format_integer_argument(value)?;
    let bits = match value {
        DexValue::Reference(reference) if reference.starts_with("Ljava/lang/Byte;:") => 8,
        DexValue::Reference(reference) if reference.starts_with("Ljava/lang/Short;:") => 16,
        DexValue::Reference(reference) if reference.starts_with("Ljava/lang/Long;:") => 64,
        DexValue::Long(_) => 64,
        _ => 32,
    };
    if bits == 64 {
        Some(signed as u64)
    } else {
        Some(signed as u64 & ((1u64 << bits) - 1))
    }
}

pub(crate) fn format_integer_argument(value: &DexValue) -> Option<i64> {
    match value {
        DexValue::Int(value) => Some(i64::from(*value)),
        DexValue::Long(value) => Some(*value),
        DexValue::Reference(reference) => boxed_integer_reference_value(reference),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Float(_)
        | DexValue::String(_)
        | DexValue::Object(_) => None,
    }
}

// cite: libcore Formatter.java#checkFloat
pub(crate) fn format_float_argument(value: &DexValue) -> Option<f64> {
    match value {
        DexValue::Float(value) => Some(f64::from(*value)),
        DexValue::Long(bits) => Some(f64::from_bits(*bits as u64)),
        DexValue::Reference(reference) => boxed_double_reference_value(reference)
            .map(|bits| f64::from_bits(bits as u64))
            .or_else(|| boxed_float_reference_value(reference).map(f64::from)),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::String(_)
        | DexValue::Object(_) => None,
    }
}

pub(crate) fn boxed_reference_display_value(reference: &str) -> Option<String> {
    if reference == "Ljava/lang/Boolean;:true" {
        return Some("true".to_owned());
    }

    if reference == "Ljava/lang/Boolean;:false" {
        return Some("false".to_owned());
    }

    if let Some(value) = boxed_integer_reference_value(reference) {
        return Some(value.to_string());
    }

    if let Some(value) = boxed_float_reference_value(reference) {
        return Some(value.to_string());
    }

    if let Some(value) = boxed_double_reference_value(reference) {
        return Some(value.to_string());
    }

    None
}

pub(crate) fn regex_matcher_key(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(map_identity_key(&invocation.arguments[0]))
}

pub(crate) fn regex_matcher_group_key(invocation: &DexInvocation) -> Option<(String, usize)> {
    match invocation.arguments.as_slice() {
        [matcher] => Some((map_identity_key(matcher), 0)),
        [matcher, DexValue::Int(group_index)] => {
            let group_index = usize::try_from(*group_index).ok()?;
            Some((map_identity_key(matcher), group_index))
        }
        _ => None,
    }
}

pub(crate) fn regex_capture_groups(
    captures: &fancy_regex::Captures<'_>,
) -> Vec<Option<RegexMatchRange>> {
    let mut groups = Vec::new();

    for index in 0..captures.len() {
        let range = captures.get(index).map(|matched| RegexMatchRange {
            start: matched.start(),
            end: matched.end(),
        });
        groups.push(range);
    }

    groups
}

pub(crate) fn next_regex_search_start(input: &str, match_end: usize) -> usize {
    if match_end >= input.len() {
        return match_end;
    }

    let Some(character) = input.get(match_end..).and_then(|tail| tail.chars().next()) else {
        return match_end;
    };

    if character.len_utf8() == 0 {
        return match_end;
    }

    match_end + character.len_utf8()
}

pub(crate) fn string_index_of_units(value: &str, needle: &str, from_index: i32) -> Option<i32> {
    let value_units: Vec<u16> = value.encode_utf16().collect();
    let needle_units: Vec<u16> = needle.encode_utf16().collect();
    let start = usize::try_from(from_index.max(0)).ok()?;

    if needle_units.is_empty() {
        let index = start.min(value_units.len());
        return i32::try_from(index).ok();
    }

    if start > value_units.len() || needle_units.len() > value_units.len() {
        return Some(-1);
    }

    let last_start = value_units.len() - needle_units.len();
    if start > last_start {
        return Some(-1);
    }

    for index in start..=last_start {
        if value_units[index..index + needle_units.len()] == needle_units {
            return i32::try_from(index).ok();
        }
    }

    Some(-1)
}

pub(crate) fn string_last_index_of_units(
    value: &str,
    needle: &str,
    from_index: i32,
) -> Option<i32> {
    // cite: libcore String.java#lastIndexOf
    if from_index < 0 {
        return Some(-1);
    }

    let value_units: Vec<u16> = value.encode_utf16().collect();
    let needle_units: Vec<u16> = needle.encode_utf16().collect();
    let right_index =
        i32::try_from(value_units.len()).ok()? - i32::try_from(needle_units.len()).ok()?;
    let from_index = from_index.min(right_index);

    if needle_units.is_empty() {
        return Some(from_index);
    }
    if from_index < 0 {
        return Some(-1);
    }

    let from_index = usize::try_from(from_index).ok()?;
    for start in (0..=from_index).rev() {
        if value_units[start..start + needle_units.len()] == needle_units {
            return i32::try_from(start).ok();
        }
    }

    Some(-1)
}

pub(crate) fn string_index_of_code_point_in_text(
    value: &str,
    code_point: i32,
    from_index: i32,
) -> Option<i32> {
    if code_point < 0 {
        return Some(-1);
    }

    let needle = if code_point <= 0xffff {
        vec![code_point as u16]
    } else {
        let Some(character) = char::from_u32(code_point as u32) else {
            return Some(-1);
        };
        let mut units = [0_u16; 2];
        character.encode_utf16(&mut units).to_vec()
    };
    let units: Vec<u16> = value.encode_utf16().collect();
    let start = usize::try_from(from_index.max(0)).ok()?;

    if needle.len() > units.len() || start > units.len() {
        return Some(-1);
    }

    let last_start = units.len() - needle.len();
    if start > last_start {
        return Some(-1);
    }

    for index in start..=last_start {
        if units[index..index + needle.len()] == needle {
            return i32::try_from(index).ok();
        }
    }

    Some(-1)
}

pub(crate) fn string_last_index_of_code_point_in_text(
    value: &str,
    code_point: i32,
    from_index: i32,
) -> Option<i32> {
    if from_index < 0 {
        return Some(-1);
    }

    let code_point = u32::try_from(code_point).ok()?;
    let character = char::from_u32(code_point)?;
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut needle = [0_u16; 2];
    let needle = character.encode_utf16(&mut needle);

    if needle.len() > units.len() {
        return Some(-1);
    }

    let from_index = usize::try_from(from_index).ok()?;
    let mut index = from_index.min(units.len() - needle.len());

    loop {
        if units[index..index + needle.len()] == *needle {
            return i32::try_from(index).ok();
        }

        if index == 0 {
            return Some(-1);
        }

        index -= 1;
    }
}

pub(crate) fn replace_utf16_units(value: &str, old_char: i32, new_char: i32) -> Option<String> {
    let old_char = u16::try_from(old_char).ok()?;
    let new_char = u16::try_from(new_char).ok()?;
    let mut units: Vec<u16> = value.encode_utf16().collect();

    for unit in &mut units {
        if *unit == old_char {
            *unit = new_char;
        }
    }

    String::from_utf16(&units).ok()
}

pub(crate) fn string_builder_capacity_constructor(invocation: &DexInvocation) -> Option<()> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {}
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => return None,
    }

    let DexValue::Int(capacity) = invocation.arguments[1] else {
        return None;
    };
    if capacity < 0 {
        return None;
    }

    Some(())
}

pub(crate) fn runtime_available_processors() -> i32 {
    std::thread::available_parallelism()
        .map(|value| value.get().min(i32::MAX as usize) as i32)
        .unwrap_or(1)
}

#[cfg(test)]
pub(crate) fn text_paint_background_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/TextPaint;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "bgColor".to_owned(),
    }
}

pub(crate) fn boring_layout_metrics_width_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/BoringLayout$Metrics;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "width".to_owned(),
    }
}

pub(crate) fn paint_font_metrics_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint$FontMetricsInt;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn text_layout_char_sequence_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/Layout;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn text_layout_paint_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/Layout;".to_owned(),
        type_descriptor: "Landroid/text/TextPaint;".to_owned(),
        name: "paint".to_owned(),
    }
}

pub(crate) fn text_layout_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/Layout;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn text_layout_float_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/Layout;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn text_layout_object_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/Layout;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn text_layout_alignment_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/Layout;".to_owned(),
        type_descriptor: "Landroid/text/Layout$Alignment;".to_owned(),
        name: "alignment".to_owned(),
    }
}

pub(crate) fn boring_layout_metrics_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/BoringLayout;".to_owned(),
        type_descriptor: "Landroid/text/BoringLayout$Metrics;".to_owned(),
        name: "metrics".to_owned(),
    }
}

pub(crate) fn boring_layout_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/BoringLayout;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn boring_layout_truncate_at_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/BoringLayout;".to_owned(),
        type_descriptor: "Landroid/text/TextUtils$TruncateAt;".to_owned(),
        name: "ellipsize".to_owned(),
    }
}

pub(crate) fn static_layout_builder_char_sequence_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/StaticLayout$Builder;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn static_layout_builder_object_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/StaticLayout$Builder;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn static_layout_builder_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/StaticLayout$Builder;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn static_layout_builder_float_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/StaticLayout$Builder;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn line_break_config_builder_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/text/LineBreakConfig$Builder;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn line_break_config_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/text/LineBreakConfig;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn break_iterator_string_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/text/BreakIterator;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn break_iterator_object_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/text/BreakIterator;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn break_iterator_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/text/BreakIterator;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn layout_alignment_names() -> &'static [&'static str] {
    &["ALIGN_NORMAL", "ALIGN_OPPOSITE", "ALIGN_CENTER"]
}

fn is_line_break_opportunity(unit: i32) -> bool {
    matches!(
        unit,
        0x0009 | 0x000a | 0x000b | 0x000c | 0x0020 | 0x0085 | 0x2028 | 0x2029
    )
}

fn boundary_already_added(boundaries: &[i32], boundary: i32) -> bool {
    boundaries.last().copied() == Some(boundary)
}

fn normalize_nullable_object(value: &DexValue) -> Option<DexValue> {
    match value {
        DexValue::Null | DexValue::Int(0) => Some(DexValue::Null),
        DexValue::Object(_) | DexValue::Reference(_) => Some(value.clone()),
        DexValue::Uninitialized
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

struct TextLayoutLine {
    start: i32,
    end: i32,
    ellipsis_start: i32,
    ellipsis_count: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextLayoutEllipsize {
    None,
    Start,
    Middle,
    End,
}

fn text_layout_line_visible_text(units: &[u16], line: &TextLayoutLine) -> String {
    let start = line.start as usize;
    let end = line.end as usize;
    let mut visible = Vec::new();
    if line.ellipsis_count > 0 {
        let ellipsis_from = start + line.ellipsis_start as usize;
        let ellipsis_to = ellipsis_from + line.ellipsis_count as usize;
        visible.extend_from_slice(&units[start..ellipsis_from]);
        visible.push(0x2026);
        visible.extend_from_slice(&units[ellipsis_to..end]);
        while matches!(visible.last(), Some(10 | 13)) {
            visible.pop();
        }
    } else {
        visible.extend_from_slice(&units[start..end]);
        while matches!(visible.last(), Some(10 | 13)) {
            visible.pop();
        }
    }
    String::from_utf16_lossy(&visible)
}

fn text_layout_line_visible_end(text: &str, start: i32, end: i32) -> Option<i32> {
    if start < 0 || end < start {
        return None;
    }

    let units: Vec<u16> = text.encode_utf16().collect();
    let start = usize::try_from(start).ok()?;
    let mut end = usize::try_from(end).ok()?;
    if end > units.len() {
        return None;
    }

    while end > start {
        let unit = units[end - 1];
        if unit == b'\n' as u16 || unit == b'\r' as u16 {
            end -= 1;
        } else {
            break;
        }
    }

    i32::try_from(end).ok()
}

fn string_split_literal_delimiter(pattern: &str) -> Option<char> {
    // cite: libcore Pattern.java#fastSplit, FASTSPLIT_METACHARACTERS
    const METACHARACTERS: &str = "\\?*+[](){}^$.|";

    let mut chars = pattern.chars();
    let first = chars.next()?;
    let second = chars.next();
    if chars.next().is_some() {
        return None;
    }

    let delimiter = match (first, second) {
        (ch, None) if !METACHARACTERS.contains(ch) => ch,
        ('\\', Some(ch)) if METACHARACTERS.contains(ch) => ch,
        _ => return None,
    };
    if delimiter.len_utf16() != 1 {
        return None;
    }

    Some(delimiter)
}

fn string_fast_split(value: &str, delimiter: char, limit: i32) -> Vec<String> {
    // cite: libcore Pattern.java#fastSplit
    if value.is_empty() {
        return vec![String::new()];
    }

    let mut boundaries = Vec::new();
    for (index, _) in value.match_indices(delimiter) {
        if limit > 0 && boundaries.len() as i32 + 1 == limit {
            break;
        }
        boundaries.push(index);
    }

    let mut last_part_end = value.len();
    if limit == 0 {
        while boundaries
            .last()
            .is_some_and(|index| index + delimiter.len_utf8() == last_part_end)
        {
            last_part_end = boundaries.pop().unwrap_or(last_part_end);
        }
        if boundaries.is_empty() && last_part_end == 0 {
            return Vec::new();
        }
    }

    let mut parts = Vec::with_capacity(boundaries.len() + 1);
    let mut begin = 0;
    for index in boundaries {
        parts.push(value[begin..index].to_owned());
        begin = index + delimiter.len_utf8();
    }
    parts.push(value[begin..last_part_end].to_owned());

    parts
}

fn string_regex_split(value: &str, pattern: &str, limit: i32) -> Option<Vec<String>> {
    // cite: libcore Pattern.java#split
    let re = regex::Regex::new(pattern).ok()?;
    if value.is_empty() {
        return Some(vec![String::new()]);
    }
    let mut parts: Vec<String> = if limit > 0 {
        re.splitn(value, limit as usize)
            .map(str::to_owned)
            .collect()
    } else {
        re.split(value).map(str::to_owned).collect()
    };
    if limit == 0 {
        while parts.last().is_some_and(|s| s.is_empty()) {
            parts.pop();
        }
    }
    Some(parts)
}

fn is_high_surrogate(unit: u16) -> bool {
    (0xd800..=0xdbff).contains(&unit)
}

fn is_low_surrogate(unit: u16) -> bool {
    (0xdc00..=0xdfff).contains(&unit)
}

fn boring_layout_metrics_height(program: &dyn FrameworkVm, metrics: &DexValue) -> Option<i32> {
    if !dex_value_is_object_like(metrics) {
        return None;
    }

    let top = program.read_stored_instance_field(metrics, &paint_font_metrics_int_field("top"))?;
    let bottom =
        program.read_stored_instance_field(metrics, &paint_font_metrics_int_field("bottom"))?;
    let DexValue::Int(top) = top else {
        return None;
    };
    let DexValue::Int(bottom) = bottom else {
        return None;
    };

    Some(bottom.saturating_sub(top).max(0))
}

pub(crate) fn system_get_property(invocation: &DexInvocation) -> Option<DexValue> {
    let key = match invocation.arguments.as_slice() {
        [DexValue::String(key)] => key,
        [DexValue::String(key), DexValue::String(_)] => key,
        [DexValue::String(key), DexValue::Null] => key,
        _ => return None,
    };

    if let Some(value) = bootstrap_system_property(key) {
        return Some(DexValue::String(std::rc::Rc::from(value)));
    }

    match invocation.arguments.as_slice() {
        [DexValue::String(_)] => Some(DexValue::Null),
        [DexValue::String(_), default_value] => Some(default_value.clone()),
        _ => None,
    }
}

pub(crate) fn print_stream_write(invocation: &DexInvocation) -> Option<()> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => Some(()),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

pub(crate) fn bootstrap_system_property(key: &str) -> Option<String> {
    match key {
        "file.separator" => Some("/".to_owned()),
        "java.vm.name" => Some("Aesop Fenestra".to_owned()),
        "line.separator" => Some("\n".to_owned()),
        "os.name" => Some(std::env::consts::OS.to_owned()),
        "path.separator" => Some(":".to_owned()),
        _ => None,
    }
}

// cite: libcore Pattern.java#Lower, Upper, ASCII, Alpha, Digit, Alnum, Punct, Graph, Print, Blank, Cntrl, XDigit, Space
fn posix_class<'a>(
    escape: char,
    after: &std::iter::Peekable<std::str::Chars<'a>>,
) -> Option<(String, std::iter::Peekable<std::str::Chars<'a>>)> {
    let negation = match escape {
        'p' => "",
        'P' => "^",
        _ => return None,
    };
    let mut rest = after.clone();
    rest.next_if_eq(&'{')?;
    let name: String = std::iter::from_fn(|| rest.next_if(|next| *next != '}')).collect();
    rest.next_if_eq(&'}')?;
    let posix = [
        "Lower", "Upper", "ASCII", "Alpha", "Digit", "Alnum", "Punct", "Graph", "Print", "Blank",
        "Cntrl", "XDigit", "Space",
    ];
    posix.contains(&name.as_str()).then(|| {
        let name = name.to_ascii_lowercase();
        (format!("[[:{negation}{name}:]]"), rest)
    })
}

// cite: libcore Pattern.java#RemoveQEQuoting
pub(crate) fn translate_java_regex_quoting(pattern: &str) -> String {
    let mut result = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();

    while let Some(current) = chars.next() {
        if current != '\\' {
            result.push(current);
            continue;
        }

        match chars.next() {
            Some('Q') => {
                let mut literal = String::new();
                while let Some(current) = chars.next() {
                    if current == '\\' && chars.peek() == Some(&'E') {
                        chars.next();
                        break;
                    }
                    literal.push(current);
                }
                result.push_str(&regex::escape(&literal));
            }
            Some(escaped) => {
                if let Some((class, rest)) = posix_class(escaped, &chars) {
                    result.push_str(&class);
                    chars = rest;
                    continue;
                }
                result.push('\\');
                result.push(escaped);
            }
            None => result.push('\\'),
        }
    }

    result
}
