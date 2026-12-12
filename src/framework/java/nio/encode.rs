use super::decode::{supported_charset_name, CoderOutcome};
use crate::framework::state::{CharsetEncoderState, CodingAction};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EncodeResult {
    pub(crate) bytes: Vec<u8>,
    pub(crate) consumed: usize,
    pub(crate) outcome: CoderOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charset {
    Utf8,
    UsAscii,
    Iso88591,
    Utf16,
    Utf16Be,
    Utf16Le,
}

enum Step {
    Bytes { bytes: Vec<u8>, units: usize },
    Incomplete,
    Malformed(usize),
    Unmappable(usize),
}

fn charset_of(name: &str) -> Option<Charset> {
    match supported_charset_name(name)? {
        "UTF-8" => Some(Charset::Utf8),
        "US-ASCII" => Some(Charset::UsAscii),
        "ISO-8859-1" => Some(Charset::Iso88591),
        "UTF-16" => Some(Charset::Utf16),
        "UTF-16BE" => Some(Charset::Utf16Be),
        "UTF-16LE" => Some(Charset::Utf16Le),
        _ => None,
    }
}

// cite: libcore CharsetEncoder.java#replacement, isLegalReplacement
fn replacement_bytes(charset: Charset) -> Vec<u8> {
    match charset {
        Charset::Utf8 | Charset::UsAscii | Charset::Iso88591 => vec![b'?'],
        Charset::Utf16 | Charset::Utf16Be => vec![0xff, 0xfd],
        Charset::Utf16Le => vec![0xfd, 0xff],
    }
}

// cite: libcore CharsetEncoder.java#encode, flush, reset, onMalformedInput, onUnmappableCharacter
pub(crate) fn encode(
    state: &mut CharsetEncoderState,
    input: &[u16],
    output_room: usize,
    end_of_input: bool,
) -> Option<EncodeResult> {
    let charset = charset_of(&state.charset)?;
    let mut bytes: Vec<u8> = Vec::new();
    let mut consumed = 0usize;
    let outcome = loop {
        let rest = &input[consumed..];
        if rest.is_empty() {
            break CoderOutcome::Underflow;
        }
        if charset == Charset::Utf16 && !state.byte_order_mark_written {
            if bytes.len() + 2 > output_room {
                break CoderOutcome::Overflow;
            }
            bytes.extend_from_slice(&[0xfe, 0xff]);
            state.byte_order_mark_written = true;
            continue;
        }
        let (action, error_length, malformed) = match next_step(charset, rest) {
            Step::Bytes {
                bytes: encoded,
                units,
            } => {
                if bytes.len() + encoded.len() > output_room {
                    break CoderOutcome::Overflow;
                }
                bytes.extend_from_slice(&encoded);
                consumed += units;
                continue;
            }
            Step::Incomplete if !end_of_input => break CoderOutcome::Underflow,
            Step::Incomplete => (state.malformed, rest.len(), true),
            Step::Malformed(length) => (state.malformed, length, true),
            Step::Unmappable(length) => (state.unmappable, length, false),
        };
        if action == CodingAction::Report {
            break if malformed {
                CoderOutcome::Malformed(error_length)
            } else {
                CoderOutcome::Unmappable(error_length)
            };
        }
        if action == CodingAction::Replace {
            let replacement = replacement_bytes(charset);
            if bytes.len() + replacement.len() > output_room {
                break CoderOutcome::Overflow;
            }
            bytes.extend_from_slice(&replacement);
        }
        consumed += error_length;
    };
    Some(EncodeResult {
        bytes,
        consumed,
        outcome,
    })
}

fn next_step(charset: Charset, rest: &[u16]) -> Step {
    let unit = rest[0];
    let (scalar, units) = match scalar_at(rest) {
        Scalar::Value(character, units) => (character, units),
        Scalar::Incomplete => return Step::Incomplete,
        Scalar::Malformed => return Step::Malformed(1),
    };
    let encoded = match charset {
        Charset::Utf8 => {
            let mut buffer = [0u8; 4];
            scalar.encode_utf8(&mut buffer).as_bytes().to_vec()
        }
        Charset::UsAscii => {
            if scalar as u32 > 0x7f {
                return Step::Unmappable(units);
            }
            vec![unit as u8]
        }
        Charset::Iso88591 => {
            if scalar as u32 > 0xff {
                return Step::Unmappable(units);
            }
            vec![unit as u8]
        }
        Charset::Utf16 | Charset::Utf16Be => rest[..units]
            .iter()
            .flat_map(|code_unit| code_unit.to_be_bytes())
            .collect(),
        Charset::Utf16Le => rest[..units]
            .iter()
            .flat_map(|code_unit| code_unit.to_le_bytes())
            .collect(),
    };
    Step::Bytes {
        bytes: encoded,
        units,
    }
}

enum Scalar {
    Value(char, usize),
    Incomplete,
    Malformed,
}

fn scalar_at(rest: &[u16]) -> Scalar {
    let first = rest[0];
    match first {
        0xd800..=0xdbff => match rest.get(1) {
            Some(second @ 0xdc00..=0xdfff) => {
                let value =
                    0x10000 + ((u32::from(first) - 0xd800) << 10) + (u32::from(*second) - 0xdc00);
                match char::from_u32(value) {
                    Some(character) => Scalar::Value(character, 2),
                    None => Scalar::Malformed,
                }
            }
            Some(_) => Scalar::Malformed,
            None => Scalar::Incomplete,
        },
        0xdc00..=0xdfff => Scalar::Malformed,
        _ => match char::from_u32(u32::from(first)) {
            Some(character) => Scalar::Value(character, 1),
            None => Scalar::Malformed,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoder(
        name: &str,
        malformed: CodingAction,
        unmappable: CodingAction,
    ) -> CharsetEncoderState {
        CharsetEncoderState {
            charset: name.to_owned(),
            malformed,
            unmappable,
            byte_order_mark_written: false,
        }
    }

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn utf8_encodes_bmp_and_supplementary_characters() {
        // cite: libcore CharsetEncoder.java#encode
        let mut state = encoder("UTF-8", CodingAction::Report, CodingAction::Report);
        let result = encode(&mut state, &units("a\u{e9}\u{20ac}\u{1f600}"), 64, true)
            .expect("UTF-8 is supported");

        assert_eq!(result.bytes, "a\u{e9}\u{20ac}\u{1f600}".as_bytes());
        assert_eq!(result.consumed, 5);
        assert_eq!(result.outcome, CoderOutcome::Underflow);
    }

    #[test]
    fn output_overflow_stops_before_a_character_that_does_not_fit() {
        // cite: libcore CharsetEncoder.java#encode
        let mut state = encoder("UTF-8", CodingAction::Report, CodingAction::Report);
        let result = encode(&mut state, &units("a\u{20ac}"), 3, true).expect("supported");

        assert_eq!(result.bytes, b"a");
        assert_eq!(result.consumed, 1);
        assert_eq!(result.outcome, CoderOutcome::Overflow);
    }

    #[test]
    fn lone_surrogates_follow_the_malformed_input_action() {
        // cite: libcore CharsetEncoder.java#onMalformedInput
        let lone = [0x61u16, 0xdc00, 0x62];
        let mut report = encoder("UTF-8", CodingAction::Report, CodingAction::Report);
        let reported = encode(&mut report, &lone, 16, true).expect("supported");
        assert_eq!(reported.outcome, CoderOutcome::Malformed(1));
        assert_eq!(reported.consumed, 1);

        let mut replace = encoder("UTF-8", CodingAction::Replace, CodingAction::Report);
        assert_eq!(
            encode(&mut replace, &lone, 16, true)
                .expect("supported")
                .bytes,
            b"a?b"
        );

        let mut ignore = encoder("UTF-8", CodingAction::Ignore, CodingAction::Report);
        assert_eq!(
            encode(&mut ignore, &lone, 16, true)
                .expect("supported")
                .bytes,
            b"ab"
        );
    }

    #[test]
    fn trailing_high_surrogate_waits_for_more_input_until_end_of_input() {
        // cite: libcore CharsetEncoder.java#encode
        let tail = [0x61u16, 0xd83d];
        let mut state = encoder("UTF-8", CodingAction::Report, CodingAction::Report);
        let waiting = encode(&mut state, &tail, 16, false).expect("supported");
        assert_eq!(waiting.consumed, 1);
        assert_eq!(waiting.outcome, CoderOutcome::Underflow);

        let ended = encode(&mut state, &tail[1..], 16, true).expect("supported");
        assert_eq!(ended.outcome, CoderOutcome::Malformed(1));
    }

    #[test]
    fn ascii_and_latin1_report_unmappable_characters() {
        // cite: libcore CharsetEncoder.java#onUnmappableCharacter
        let mut ascii = encoder("US-ASCII", CodingAction::Report, CodingAction::Report);
        let result = encode(&mut ascii, &units("a\u{e9}"), 16, true).expect("supported");
        assert_eq!(result.bytes, b"a");
        assert_eq!(result.outcome, CoderOutcome::Unmappable(1));

        let mut latin1 = encoder("ISO-8859-1", CodingAction::Report, CodingAction::Replace);
        let result = encode(&mut latin1, &units("\u{e9}\u{20ac}"), 16, true).expect("supported");
        assert_eq!(result.bytes, [0xe9, b'?']);
        assert_eq!(result.outcome, CoderOutcome::Underflow);
    }

    #[test]
    fn utf16_writes_the_big_endian_byte_order_mark_once() {
        // cite: libcore CharsetEncoder.java#encode
        let mut state = encoder("UTF-16", CodingAction::Report, CodingAction::Report);
        let first = encode(&mut state, &units("a"), 16, false).expect("supported");
        assert_eq!(first.bytes, [0xfe, 0xff, 0x00, 0x61]);
        let second = encode(&mut state, &units("b"), 16, true).expect("supported");
        assert_eq!(second.bytes, [0x00, 0x62]);

        let mut little = encoder("UTF-16LE", CodingAction::Report, CodingAction::Report);
        assert_eq!(
            encode(&mut little, &units("a"), 16, true)
                .expect("supported")
                .bytes,
            [0x61, 0x00]
        );
    }

    #[test]
    fn unknown_charsets_are_not_encoded() {
        // cite: libcore Charset.java#forName
        let mut state = encoder("EBCDIC", CodingAction::Report, CodingAction::Report);
        assert!(encode(&mut state, &units("a"), 16, true).is_none());
    }
}
