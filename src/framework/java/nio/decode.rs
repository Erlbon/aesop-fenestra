use crate::framework::state::{CharsetDecoderState, CodingAction};

const REPLACEMENT_UNIT: u16 = 0xFFFD;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoderOutcome {
    Underflow,
    Overflow,
    Malformed(usize),
    Unmappable(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecodeResult {
    pub(crate) units: Vec<u16>,
    pub(crate) consumed: usize,
    pub(crate) outcome: CoderOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SupportedCharset {
    Utf8,
    UsAscii,
    Iso88591,
    Utf16,
    Utf16Be,
    Utf16Le,
}

enum Step {
    Units {
        units: [u16; 2],
        count: usize,
        bytes: usize,
    },
    Skip(usize),
    Incomplete,
    Malformed(usize),
}

// cite: libcore Charset.java#forName, aliases
pub(crate) fn supported_charset_name(name: &str) -> Option<&'static str> {
    supported_charset(name).map(|charset| match charset {
        SupportedCharset::Utf8 => "UTF-8",
        SupportedCharset::UsAscii => "US-ASCII",
        SupportedCharset::Iso88591 => "ISO-8859-1",
        SupportedCharset::Utf16 => "UTF-16",
        SupportedCharset::Utf16Be => "UTF-16BE",
        SupportedCharset::Utf16Le => "UTF-16LE",
    })
}

fn supported_charset(name: &str) -> Option<SupportedCharset> {
    match name.to_ascii_uppercase().as_str() {
        "UTF-8" | "UTF8" => Some(SupportedCharset::Utf8),
        "US-ASCII" | "ASCII" => Some(SupportedCharset::UsAscii),
        "ISO-8859-1" | "ISO8859_1" | "LATIN1" => Some(SupportedCharset::Iso88591),
        "UTF-16" | "UTF16" => Some(SupportedCharset::Utf16),
        "UTF-16BE" => Some(SupportedCharset::Utf16Be),
        "UTF-16LE" => Some(SupportedCharset::Utf16Le),
        _ => None,
    }
}

// cite: libcore CharsetDecoder.java#decode, flush, reset, onMalformedInput, onUnmappableCharacter
pub(crate) fn decode(
    state: &mut CharsetDecoderState,
    input: &[u8],
    output_room: usize,
    end_of_input: bool,
) -> Option<DecodeResult> {
    let charset = supported_charset(&state.charset)?;
    let mut units: Vec<u16> = Vec::new();
    let mut consumed = 0usize;
    let outcome = loop {
        let rest = &input[consumed..];
        if rest.is_empty() {
            break CoderOutcome::Underflow;
        }
        let error_length = match next_step(charset, state, rest) {
            Step::Units {
                units: decoded,
                count,
                bytes,
            } => {
                if units.len() + count > output_room {
                    break CoderOutcome::Overflow;
                }
                units.extend_from_slice(&decoded[..count]);
                consumed += bytes;
                continue;
            }
            Step::Skip(bytes) => {
                consumed += bytes;
                continue;
            }
            Step::Incomplete if !end_of_input => break CoderOutcome::Underflow,
            Step::Incomplete => rest.len(),
            Step::Malformed(length) => length,
        };
        match state.malformed {
            CodingAction::Report => break CoderOutcome::Malformed(error_length),
            CodingAction::Replace => {
                if units.len() + 1 > output_room {
                    break CoderOutcome::Overflow;
                }
                units.push(REPLACEMENT_UNIT);
                consumed += error_length;
            }
            CodingAction::Ignore => consumed += error_length,
        }
    };
    Some(DecodeResult {
        units,
        consumed,
        outcome,
    })
}

fn next_step(charset: SupportedCharset, state: &mut CharsetDecoderState, rest: &[u8]) -> Step {
    match charset {
        SupportedCharset::Utf8 => utf8_step(rest),
        SupportedCharset::UsAscii => ascii_step(rest[0]),
        SupportedCharset::Iso88591 => single_unit(u16::from(rest[0]), 1),
        SupportedCharset::Utf16Be => utf16_step(rest, true),
        SupportedCharset::Utf16Le => utf16_step(rest, false),
        SupportedCharset::Utf16 => utf16_with_byte_order_mark_step(state, rest),
    }
}

fn single_unit(unit: u16, bytes: usize) -> Step {
    Step::Units {
        units: [unit, 0],
        count: 1,
        bytes,
    }
}

fn ascii_step(byte: u8) -> Step {
    if byte < 0x80 {
        single_unit(u16::from(byte), 1)
    } else {
        Step::Malformed(1)
    }
}

fn utf8_step(rest: &[u8]) -> Step {
    let window = &rest[..rest.len().min(4)];
    let valid = match std::str::from_utf8(window) {
        Ok(text) => text,
        Err(error) if error.valid_up_to() > 0 => {
            std::str::from_utf8(&window[..error.valid_up_to()]).unwrap_or("")
        }
        Err(error) => {
            return match error.error_len() {
                Some(length) => Step::Malformed(length),
                None => Step::Incomplete,
            }
        }
    };
    let Some(ch) = valid.chars().next() else {
        return Step::Incomplete;
    };
    let mut buffer = [0u16; 2];
    let encoded = ch.encode_utf16(&mut buffer);
    Step::Units {
        units: [encoded[0], encoded.get(1).copied().unwrap_or(0)],
        count: encoded.len(),
        bytes: ch.len_utf8(),
    }
}

fn utf16_unit(bytes: &[u8], big_endian: bool) -> u16 {
    if big_endian {
        u16::from_be_bytes([bytes[0], bytes[1]])
    } else {
        u16::from_le_bytes([bytes[0], bytes[1]])
    }
}

fn utf16_step(rest: &[u8], big_endian: bool) -> Step {
    if rest.len() < 2 {
        return Step::Incomplete;
    }
    let first = utf16_unit(rest, big_endian);
    match first {
        0xD800..=0xDBFF => {
            if rest.len() < 4 {
                return Step::Incomplete;
            }
            let second = utf16_unit(&rest[2..], big_endian);
            if (0xDC00..=0xDFFF).contains(&second) {
                Step::Units {
                    units: [first, second],
                    count: 2,
                    bytes: 4,
                }
            } else {
                Step::Malformed(2)
            }
        }
        0xDC00..=0xDFFF => Step::Malformed(2),
        _ => single_unit(first, 2),
    }
}

fn utf16_with_byte_order_mark_step(state: &mut CharsetDecoderState, rest: &[u8]) -> Step {
    if let Some(big_endian) = state.utf16_big_endian {
        return utf16_step(rest, big_endian);
    }
    if rest.len() < 2 {
        return Step::Incomplete;
    }
    match [rest[0], rest[1]] {
        [0xFE, 0xFF] => {
            state.utf16_big_endian = Some(true);
            Step::Skip(2)
        }
        [0xFF, 0xFE] => {
            state.utf16_big_endian = Some(false);
            Step::Skip(2)
        }
        _ => {
            state.utf16_big_endian = Some(true);
            utf16_step(rest, true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoder(name: &str, action: CodingAction) -> CharsetDecoderState {
        CharsetDecoderState {
            charset: name.to_string(),
            malformed: action,
            unmappable: action,
            utf16_big_endian: None,
        }
    }

    // cite: libcore CharsetDecoder.java#decode
    #[test]
    fn utf8_decodes_all_input_and_reports_underflow() {
        let mut state = decoder("UTF-8", CodingAction::Report);
        let result = decode(&mut state, "aé€".as_bytes(), 16, true).unwrap();
        assert_eq!(result.units, vec![0x61, 0xE9, 0x20AC]);
        assert_eq!(result.consumed, 6);
        assert_eq!(result.outcome, CoderOutcome::Underflow);
    }

    // cite: libcore CharsetDecoder.java#decode
    #[test]
    fn utf8_incomplete_tail_is_left_unconsumed_until_end_of_input() {
        let mut state = decoder("UTF-8", CodingAction::Report);
        let bytes = [0x61, 0xE2, 0x82];
        let result = decode(&mut state, &bytes, 16, false).unwrap();
        assert_eq!(result.units, vec![0x61]);
        assert_eq!(result.consumed, 1);
        assert_eq!(result.outcome, CoderOutcome::Underflow);
        let result = decode(&mut state, &bytes[1..], 16, true).unwrap();
        assert_eq!(result.outcome, CoderOutcome::Malformed(2));
        assert_eq!(result.consumed, 0);
    }

    // cite: libcore CharsetDecoder.java#decode
    #[test]
    fn output_overflow_stops_before_a_character_that_does_not_fit() {
        let mut state = decoder("UTF-8", CodingAction::Report);
        let result = decode(&mut state, "a😀".as_bytes(), 2, false).unwrap();
        assert_eq!(result.units, vec![0x61]);
        assert_eq!(result.consumed, 1);
        assert_eq!(result.outcome, CoderOutcome::Overflow);
        let result = decode(&mut state, "😀".as_bytes(), 2, false).unwrap();
        assert_eq!(result.units, vec![0xD83D, 0xDE00]);
    }

    // cite: libcore CharsetDecoder.java#onMalformedInput, decode
    #[test]
    fn malformed_input_follows_the_coding_action() {
        let bytes = [0x61, 0xFF, 0x62];
        let mut report = decoder("UTF-8", CodingAction::Report);
        let result = decode(&mut report, &bytes, 16, true).unwrap();
        assert_eq!(result.units, vec![0x61]);
        assert_eq!(result.consumed, 1);
        assert_eq!(result.outcome, CoderOutcome::Malformed(1));
        let mut replace = decoder("UTF-8", CodingAction::Replace);
        let result = decode(&mut replace, &bytes, 16, true).unwrap();
        assert_eq!(result.units, vec![0x61, 0xFFFD, 0x62]);
        let mut ignore = decoder("UTF-8", CodingAction::Ignore);
        let result = decode(&mut ignore, &bytes, 16, true).unwrap();
        assert_eq!(result.units, vec![0x61, 0x62]);
    }

    // cite: libcore CharsetDecoder.java#decode
    #[test]
    fn latin1_and_ascii_map_single_bytes() {
        let mut latin1 = decoder("ISO-8859-1", CodingAction::Report);
        let result = decode(&mut latin1, &[0x41, 0xE9], 16, true).unwrap();
        assert_eq!(result.units, vec![0x41, 0xE9]);
        let mut ascii = decoder("US-ASCII", CodingAction::Report);
        let result = decode(&mut ascii, &[0x41, 0xE9], 16, true).unwrap();
        assert_eq!(result.outcome, CoderOutcome::Malformed(1));
    }

    // cite: libcore CharsetDecoder.java#decode
    #[test]
    fn utf16_reads_the_byte_order_mark_once() {
        let mut state = decoder("UTF-16", CodingAction::Report);
        let result = decode(&mut state, &[0xFF, 0xFE, 0x41, 0x00], 16, true).unwrap();
        assert_eq!(result.units, vec![0x41]);
        assert_eq!(state.utf16_big_endian, Some(false));
        let mut state = decoder("UTF-16", CodingAction::Report);
        let result = decode(&mut state, &[0x00, 0x41], 16, true).unwrap();
        assert_eq!(result.units, vec![0x41]);
    }

    // cite: libcore Charset.java#forName
    #[test]
    fn unknown_charsets_are_not_decoded() {
        let mut state = decoder("X-UNKNOWN", CodingAction::Report);
        assert!(decode(&mut state, b"a", 4, true).is_none());
        assert_eq!(supported_charset_name("utf8"), Some("UTF-8"));
    }
}
