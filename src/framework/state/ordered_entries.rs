use crate::dex_interpreter::DexValue;
use crate::fxhash::FxHashMap;

pub(crate) type MapEntry = (DexValue, DexValue);

const COMPACT_MIN_SLOTS: usize = 32;

#[derive(Debug, Clone, Default)]
pub(crate) struct OrderedEntries {
    positions: FxHashMap<String, usize>,
    slots: Vec<Option<(String, MapEntry)>>,
}

impl OrderedEntries {
    pub(crate) fn len(&self) -> usize {
        self.positions.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub(crate) fn contains_key(&self, key: &str) -> bool {
        self.positions.contains_key(key)
    }

    pub(crate) fn get(&self, key: &str) -> Option<&MapEntry> {
        let position = *self.positions.get(key)?;
        self.slots[position].as_ref().map(|(_, entry)| entry)
    }

    // cite: libcore LinkedHashMap.java#linkNodeLast, afterNodeAccess
    pub(crate) fn insert(&mut self, key: String, entry: MapEntry) -> Option<MapEntry> {
        if let Some(position) = self.positions.get(&key).copied() {
            let slot = self.slots[position].as_mut()?;
            return Some(std::mem::replace(&mut slot.1, entry));
        }
        self.positions.insert(key.clone(), self.slots.len());
        self.slots.push(Some((key, entry)));
        None
    }

    // cite: libcore LinkedHashMap.java#afterNodeRemoval
    pub(crate) fn remove(&mut self, key: &str) -> Option<MapEntry> {
        let position = self.positions.remove(key)?;
        let removed = self.slots[position].take().map(|(_, entry)| entry);
        if self.slots.len() >= COMPACT_MIN_SLOTS && self.positions.len() * 2 < self.slots.len() {
            self.compact();
        }
        removed
    }

    pub(crate) fn clear(&mut self) {
        self.positions.clear();
        self.slots.clear();
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &MapEntry> {
        self.slots
            .iter()
            .filter_map(|slot| slot.as_ref().map(|(_, entry)| entry))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &MapEntry)> {
        self.slots
            .iter()
            .filter_map(|slot| slot.as_ref().map(|(key, entry)| (key, entry)))
    }

    fn compact(&mut self) {
        self.slots.retain(Option::is_some);
        for (position, slot) in self.slots.iter().enumerate() {
            if let Some((key, _)) = slot {
                self.positions.insert(key.clone(), position);
            }
        }
    }
}

impl FromIterator<(String, MapEntry)> for OrderedEntries {
    fn from_iter<I: IntoIterator<Item = (String, MapEntry)>>(entries: I) -> Self {
        let mut ordered = Self::default();
        for (key, entry) in entries {
            ordered.insert(key, entry);
        }
        ordered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> MapEntry {
        (DexValue::String(std::rc::Rc::from(text)), DexValue::Int(0))
    }

    fn keys(entries: &OrderedEntries) -> Vec<String> {
        entries.iter().map(|(key, _)| key.clone()).collect()
    }

    #[test]
    fn iteration_follows_insertion_order_and_reinsertion_keeps_the_position() {
        // cite: libcore LinkedHashMap.java#LinkedHashMap
        let mut entries = OrderedEntries::default();
        for key in ["z", "a", "m", "b"] {
            entries.insert(key.to_owned(), entry(key));
        }
        entries.insert("a".to_owned(), entry("again"));

        assert_eq!(keys(&entries), ["z", "a", "m", "b"]);
        assert_eq!(entries.len(), 4);
        assert_eq!(entries.get("a"), Some(&entry("again")));
    }

    #[test]
    fn removal_then_reinsertion_moves_the_key_to_the_end() {
        // cite: libcore LinkedHashMap.java#afterNodeRemoval
        let mut entries = OrderedEntries::default();
        for key in ["a", "b", "c"] {
            entries.insert(key.to_owned(), entry(key));
        }
        assert_eq!(entries.remove("b"), Some(entry("b")));
        entries.insert("b".to_owned(), entry("b"));

        assert_eq!(keys(&entries), ["a", "c", "b"]);
        assert!(!entries.contains_key("x"));
    }

    #[test]
    fn many_removals_compact_without_losing_order() {
        // cite: libcore LinkedHashMap.java#afterNodeRemoval
        let mut entries = OrderedEntries::default();
        for number in 0..100 {
            entries.insert(format!("k{number}"), entry("v"));
        }
        for number in 0..90 {
            entries.remove(&format!("k{number}"));
        }

        assert_eq!(
            keys(&entries),
            (90..100).map(|n| format!("k{n}")).collect::<Vec<_>>()
        );
        assert_eq!(entries.get("k95"), Some(&entry("v")));
        assert_eq!(entries.len(), 10);
    }
}
