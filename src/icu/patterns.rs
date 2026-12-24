use super::{functions, wide, Object, ParseError};

pub(crate) struct PatternError {
    pub(crate) description: &'static str,
    pub(crate) index: i32,
}

fn description(status: i32) -> &'static str {
    match status {
        0x10303 => "Unrecognized backslash escape sequence in pattern",
        0x10304 => "Incorrect Unicode property",
        0x10305 => "Use of regexp feature that is not yet implemented",
        0x10306 => "Incorrectly nested parentheses in regexp pattern",
        0x10307 => "Decimal number is too large",
        0x10308 => "Error in {min,max} interval",
        0x10309 => "In {min,max}, max is less than min",
        0x1030a => "Back-reference to a non-existent capture group",
        0x1030b => "Invalid value for match mode flags",
        0x1030c => "Look-Behind pattern matches must have a bounded maximum length",
        0x1030d => "Regexps cannot have UnicodeSets containing strings",
        0x1030e => "Octal character constants must be <= 0377",
        0x1030f => "Missing closing bracket in character class",
        0x10310 => "In a character range [x-y], x is greater than y",
        0x10315 => "Invalid capture group name",
        _ => "Syntax error in regexp pattern",
    }
}

pub(crate) fn pattern_error(pattern: &str, flags: i32) -> Option<PatternError> {
    let functions = functions()?;
    let pattern = wide(pattern);
    let (mut error, mut status) = (ParseError::default(), 0);
    let opened = Object::open(functions.uregex_close, |opening| unsafe {
        let handle = (functions.uregex_open)(
            pattern.as_ptr(),
            pattern.len() as i32 - 1,
            flags as u32,
            &mut error,
            &mut status,
        );
        *opening = status;
        handle
    });
    opened.is_none().then(|| PatternError {
        description: description(status),
        index: error.offset,
    })
}
