use std::cell::RefCell;
use std::rc::Rc;

use crate::dex_interpreter::DexStr;

const SHORT_TEXT_BYTES: usize = 32;
const REMEMBERED_TEXTS: usize = 8;

struct RememberedText {
    text: DexStr,
    units: Option<Vec<u16>>,
}

thread_local! {
    static REMEMBERED: RefCell<[Option<RememberedText>; REMEMBERED_TEXTS]> =
        const { RefCell::new([const { None }; REMEMBERED_TEXTS]) };
}

fn with_units<R>(text: &DexStr, read: impl FnOnce(Option<&[u16]>) -> R) -> R {
    let slot = (text.as_ptr() as usize >> 4) % REMEMBERED_TEXTS;
    REMEMBERED.with_borrow_mut(|remembered| {
        let entry = &mut remembered[slot];
        if !entry
            .as_ref()
            .is_some_and(|entry| Rc::ptr_eq(&entry.text, text))
        {
            *entry = Some(RememberedText {
                text: Rc::clone(text),
                units: (!text.is_ascii()).then(|| text.encode_utf16().collect()),
            });
        }
        read(entry.as_ref().and_then(|entry| entry.units.as_deref()))
    })
}

// cite: libcore String.java#length
pub(crate) fn length(text: &DexStr) -> usize {
    if text.len() <= SHORT_TEXT_BYTES {
        return text.encode_utf16().count();
    }
    with_units(text, |units| units.map_or(text.len(), <[u16]>::len))
}

// cite: libcore String.java#charAt
pub(crate) fn unit_at(text: &DexStr, index: usize) -> Option<u16> {
    if text.len() <= SHORT_TEXT_BYTES {
        return text.encode_utf16().nth(index);
    }
    with_units(text, |units| match units {
        Some(units) => units.get(index).copied(),
        None => text.as_bytes().get(index).copied().map(u16::from),
    })
}

pub(crate) fn forget_all() {
    REMEMBERED.with_borrow_mut(|remembered| remembered.fill_with(|| None));
}

// cite: libcore String.java#substring
pub(crate) fn slice(text: &DexStr, start: usize, end: usize) -> Option<String> {
    with_units(text, |units| match units {
        Some(units) => String::from_utf16(units.get(start..end)?).ok(),
        None => text.get(start..end).map(str::to_owned),
    })
}

// cite: libcore String.java#indexOf
pub(crate) fn index_of(text: &DexStr, needle: &[u16], start: usize) -> Option<usize> {
    fn find<T: Copy + Into<u16>>(units: &[T], needle: &[u16], start: usize) -> Option<usize> {
        let start = start.min(units.len());
        let Some(first) = needle.first() else {
            return Some(start);
        };
        let last_start = units.len().checked_sub(needle.len())?;
        (start..=last_start).find(|&index| {
            units[index].into() == *first
                && units[index..index + needle.len()]
                    .iter()
                    .zip(needle)
                    .all(|(unit, wanted)| (*unit).into() == *wanted)
        })
    }
    with_units(text, |units| match units {
        Some(units) => find(units, needle, start),
        None => find(text.as_bytes(), needle, start),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: libcore String.java#charAt, length, substring, indexOf
    #[test]
    fn long_texts_are_read_by_utf16_unit_whether_or_not_they_are_ascii() {
        for prefix in ["a", "æ", "𝄞"] {
            let content = format!("{prefix}{}|end|", "0123456789".repeat(5));
            let units: Vec<u16> = content.encode_utf16().collect();
            let text: DexStr = content.as_str().into();
            assert_eq!(length(&text), units.len());
            for index in [0, 7, units.len() - 1, units.len()] {
                assert_eq!(unit_at(&text, index), units.get(index).copied());
            }
            let bar = index_of(&text, &[u16::from(b'|')], 3).unwrap();
            assert_eq!(slice(&text, bar, units.len()).as_deref(), Some("|end|"));
            assert_eq!(slice(&text, bar, units.len() + 1), None);
            assert_eq!(index_of(&text, &[0x4e2d], 0), None);
            assert_eq!(index_of(&text, &[], units.len() + 9), Some(units.len()));
        }
    }
}
