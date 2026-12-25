use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, Hash};
use std::rc::Rc;

use crate::collection_check;
use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::fxhash::{FxHashMap, FxHashSet};
use crate::vm_abi::{object_slot, FIRST_NAME_NUMBER};

use super::state::ObjectMap;

const OBJECT_PREFIX: &str = "object:";
const NAME_NUMBER_PREFIX: &str = "50000";
const STRING_KEY_PREFIX: &str = "string:";

fn leading_number(text: &str) -> Option<u64> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    text[..digits].parse().ok()
}

fn name_numbers(text: &str) -> impl Iterator<Item = u64> + '_ {
    text.match_indices(NAME_NUMBER_PREFIX)
        .filter(|(at, _)| *at == 0 || !text.as_bytes()[at - 1].is_ascii_digit())
        .filter_map(|(at, _)| leading_number(&text[at..]))
        .filter(|number| *number >= FIRST_NAME_NUMBER)
}

fn object_numbers(text: &str) -> impl Iterator<Item = u64> + '_ {
    text.match_indices(OBJECT_PREFIX)
        .filter_map(|(at, prefix)| leading_number(&text[at + prefix.len()..]))
}

pub(crate) fn numbers_in_text(text: &str, numbers: &mut Vec<u64>) {
    if text.contains(OBJECT_PREFIX) {
        numbers.extend(object_numbers(text));
    }
    if text.contains(NAME_NUMBER_PREFIX) {
        numbers.extend(name_numbers(text));
    }
}

fn owner_in_text(text: &str) -> Option<u64> {
    if text.starts_with(STRING_KEY_PREFIX) {
        return None;
    }
    name_numbers(text)
        .next()
        .or_else(|| object_numbers(text).next())
}

#[inline]
pub(crate) fn assert_names_not_collected(text: &str) {
    if collection_check::enabled() {
        name_numbers(text).for_each(collection_check::assert_not_collected);
    }
}

pub(crate) trait Holds {
    fn held(&self, numbers: &mut Vec<u64>);
}

impl Holds for DexValue {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::Object(object) => numbers.push(object.id),
            Self::Reference(text) | Self::String(text) => numbers_in_text(text, numbers),
            Self::Uninitialized | Self::Null | Self::Int(_) | Self::Long(_) | Self::Float(_) => {}
        }
    }
}

impl Holds for String {
    fn held(&self, numbers: &mut Vec<u64>) {
        numbers_in_text(self, numbers);
    }
}

impl<T: Holds> Holds for Option<T> {
    fn held(&self, numbers: &mut Vec<u64>) {
        if let Some(value) = self {
            value.held(numbers);
        }
    }
}

impl<T: Holds> Holds for [T] {
    fn held(&self, numbers: &mut Vec<u64>) {
        self.iter().for_each(|value| value.held(numbers));
    }
}

impl<T: Holds> Holds for Vec<T> {
    fn held(&self, numbers: &mut Vec<u64>) {
        self.as_slice().held(numbers);
    }
}

impl<T: Holds> Holds for VecDeque<T> {
    fn held(&self, numbers: &mut Vec<u64>) {
        self.iter().for_each(|value| value.held(numbers));
    }
}

impl<A: Holds, B: Holds> Holds for (A, B) {
    fn held(&self, numbers: &mut Vec<u64>) {
        self.0.held(numbers);
        self.1.held(numbers);
    }
}

impl<A: Holds, B: Holds, C: Holds> Holds for (A, B, C) {
    fn held(&self, numbers: &mut Vec<u64>) {
        self.0.held(numbers);
        self.1.held(numbers);
        self.2.held(numbers);
    }
}

impl<K: Holds, V: Holds, S> Holds for HashMap<K, V, S> {
    fn held(&self, numbers: &mut Vec<u64>) {
        for (key, value) in self {
            key.held(numbers);
            value.held(numbers);
        }
    }
}

impl Holds for DexParkedExecution {
    fn held(&self, numbers: &mut Vec<u64>) {
        self.held_numbers(numbers);
    }
}

impl Holds for DexExecutionResult {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::Void | Self::Int(_) => {}
            Self::Value(value) | Self::Throw(value) => value.held(numbers),
            Self::Parked(execution) => execution.held(numbers),
        }
    }
}

pub(crate) fn plain<T: Send + ?Sized>(_: &T) {}

macro_rules! holds_nothing {
    ($($type:ty),* $(,)?) => {
        $(impl $crate::framework::reachability::Holds for $type {
            fn held(&self, _: &mut Vec<u64>) {}
        })*
    };
}
pub(crate) use holds_nothing;

macro_rules! holds {
    ($type:ty { $($held:ident),* $(,)?; $($plain:ident),* $(,)? }) => {
        impl $crate::framework::reachability::Holds for $type {
            fn held(&self, numbers: &mut Vec<u64>) {
                let Self { $($held,)* $($plain,)* } = self;
                $($crate::framework::reachability::Holds::held($held, numbers);)*
                $($crate::framework::reachability::plain($plain);)*
            }
        }
    };
}
pub(crate) use holds;

holds_nothing!(i32, i64, usize, bool, f32);

pub(crate) trait TableKey {
    fn owner(&self) -> Option<u64>;
    fn numbers(&self, numbers: &mut Vec<u64>);
}

impl TableKey for u64 {
    fn owner(&self) -> Option<u64> {
        Some(*self)
    }

    fn numbers(&self, numbers: &mut Vec<u64>) {
        numbers.push(*self);
    }
}

impl TableKey for String {
    fn owner(&self) -> Option<u64> {
        owner_in_text(self)
    }

    fn numbers(&self, numbers: &mut Vec<u64>) {
        numbers_in_text(self, numbers);
    }
}

impl<T> TableKey for (String, T) {
    fn owner(&self) -> Option<u64> {
        self.0.owner()
    }

    fn numbers(&self, numbers: &mut Vec<u64>) {
        self.0.numbers(numbers);
    }
}

pub(crate) trait Table {
    type Key: TableKey;
    type Value;

    fn each(&self, visit: &mut dyn FnMut(&Self::Key, &Self::Value));
    fn keep(&mut self, keep: &mut dyn FnMut(&Self::Key, &mut Self::Value) -> bool);
}

impl<K: TableKey + Eq + Hash, V, S: BuildHasher> Table for HashMap<K, V, S> {
    type Key = K;
    type Value = V;

    fn each(&self, visit: &mut dyn FnMut(&K, &V)) {
        self.iter().for_each(|(key, value)| visit(key, value));
    }

    fn keep(&mut self, keep: &mut dyn FnMut(&K, &mut V) -> bool) {
        self.retain(|key, value| keep(key, value));
    }
}

impl<K: TableKey + Ord, V> Table for BTreeMap<K, V> {
    type Key = K;
    type Value = V;

    fn each(&self, visit: &mut dyn FnMut(&K, &V)) {
        self.iter().for_each(|(key, value)| visit(key, value));
    }

    fn keep(&mut self, keep: &mut dyn FnMut(&K, &mut V) -> bool) {
        self.retain(|key, value| keep(key, value));
    }
}

#[derive(Default)]
pub(crate) struct Marks {
    slots: Vec<u64>,
    names: FxHashSet<u64>,
}

impl Marks {
    pub(crate) fn with_slots(slots: usize) -> Self {
        Self {
            slots: vec![0; slots],
            names: FxHashSet::default(),
        }
    }

    pub(crate) fn insert(&mut self, number: u64) -> bool {
        if number >= FIRST_NAME_NUMBER {
            return self.names.insert(number);
        }
        match self.slots.get_mut(object_slot(number)) {
            Some(marked) if *marked != number => {
                *marked = number;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn contains(&self, number: u64) -> bool {
        if number >= FIRST_NAME_NUMBER {
            return self.names.contains(&number);
        }
        self.slots.get(object_slot(number)) == Some(&number)
    }

    fn holds_all_of(&self, value: &impl Holds) -> bool {
        let mut numbers = Vec::new();
        value.held(&mut numbers);
        numbers.iter().all(|number| self.contains(*number))
    }
}

#[derive(Default)]
pub(crate) struct Links {
    pub(crate) roots: Vec<u64>,
    owned: Vec<(u64, u64)>,
    scratch: Vec<u64>,
}

impl Links {
    pub(crate) fn link(&mut self, owner: u64, value: &(impl Holds + ?Sized)) {
        value.held(&mut self.scratch);
        self.owned
            .extend(self.scratch.drain(..).map(|number| (owner, number)));
    }

    pub(crate) fn owned_ranges(&mut self) -> FxHashMap<u64, std::ops::Range<usize>> {
        self.owned.sort_unstable();
        self.owned.dedup();
        let mut ranges = FxHashMap::default();
        let mut start = 0;
        for chunk in self.owned.chunk_by(|left, right| left.0 == right.0) {
            ranges.insert(chunk[0].0, start..start + chunk.len());
            start += chunk.len();
        }
        ranges
    }

    pub(crate) fn owned_numbers(
        &self,
        range: std::ops::Range<usize>,
    ) -> impl Iterator<Item = u64> + '_ {
        self.owned[range].iter().map(|(_, number)| *number)
    }
}

pub(crate) enum Pass<'a> {
    Mark(&'a mut Links),
    Sweep(&'a Marks),
}

impl Pass<'_> {
    pub(crate) fn roots(&mut self, value: &(impl Holds + ?Sized)) {
        if let Self::Mark(links) = self {
            value.held(&mut links.roots);
        }
    }

    pub(crate) fn owned<T: Table>(&mut self, table: &mut T)
    where
        T::Value: Holds,
    {
        self.owned_unless(table, |_| false);
    }

    pub(crate) fn owned_unless<T: Table>(
        &mut self,
        table: &mut T,
        rooted: impl Fn(&T::Value) -> bool,
    ) where
        T::Value: Holds,
    {
        match self {
            Self::Mark(links) => table.each(&mut |key, value| match key.owner() {
                Some(owner) if !rooted(value) => {
                    key.numbers(&mut links.scratch);
                    links.link(owner, value);
                }
                _ => {
                    key.numbers(&mut links.roots);
                    value.held(&mut links.roots);
                }
            }),
            Self::Sweep(_) => self.release_dead(table, |_| {}),
        }
    }

    pub(crate) fn owned_plain<T: Table>(&mut self, table: &mut T)
    where
        T::Value: Send,
    {
        self.owned_plain_with(table, |_| {});
    }

    pub(crate) fn owned_plain_with<T: Table>(
        &mut self,
        table: &mut T,
        release: impl FnMut(&mut T::Value),
    ) where
        T::Value: Send,
    {
        match self {
            Self::Mark(links) => table.each(&mut |key, _| {
                if let Some(owner) = key.owner() {
                    key.numbers(&mut links.scratch);
                    links.link(owner, &[] as &[DexValue]);
                }
            }),
            Self::Sweep(_) => self.release_dead(table, release),
        }
    }

    pub(crate) fn release_dead<T: Table>(
        &mut self,
        table: &mut T,
        mut release: impl FnMut(&mut T::Value),
    ) {
        if let Self::Sweep(marks) = self {
            table.keep(&mut |key, value| {
                let alive = key.owner().is_none_or(|owner| marks.contains(owner));
                if !alive {
                    release(value);
                }
                alive
            });
        }
    }

    pub(crate) fn owned_keys<K: TableKey + Eq + Hash>(&mut self, keys: &mut HashSet<K>) {
        match self {
            Self::Mark(links) => {
                for key in keys.iter() {
                    if let Some(owner) = key.owner() {
                        key.numbers(&mut links.scratch);
                        links.link(owner, &[] as &[DexValue]);
                    }
                }
            }
            Self::Sweep(marks) => {
                keys.retain(|key| key.owner().is_none_or(|owner| marks.contains(owner)));
            }
        }
    }

    pub(crate) fn owned_objects<V: Holds>(&mut self, map: &mut ObjectMap<V>) {
        let (by_id, by_other) = map.tables_mut();
        self.owned(by_id);
        self.owned(by_other);
    }

    pub(crate) fn owned_plain_objects<V: Send>(&mut self, map: &mut ObjectMap<V>) {
        let (by_id, by_other) = map.tables_mut();
        self.owned_plain(by_id);
        self.owned_plain(by_other);
    }

    pub(crate) fn weak<K: Eq + Hash, V, H: Holds>(
        &mut self,
        map: &mut HashMap<K, V>,
        target: impl Fn(&V) -> &H,
    ) {
        if let Self::Sweep(marks) = self {
            map.retain(|_, value| marks.holds_all_of(target(value)));
        }
    }

    // cite: art reference_queue.cc#ClearWhiteReferences
    pub(crate) fn weak_references(&mut self, references: &mut ObjectMap<DexValue>) {
        let (by_id, by_other) = references.tables_mut();
        self.release_dead(by_id, |_| {});
        self.release_dead(by_other, |_| {});
        if let Self::Sweep(marks) = self {
            for referent in by_id.values_mut().chain(by_other.values_mut()) {
                if !marks.holds_all_of(referent) {
                    *referent = DexValue::Null;
                }
            }
        }
    }
}

holds_nothing!(Rc<std::cell::RefCell<Vec<u8>>>);
