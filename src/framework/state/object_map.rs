use crate::collection_check::assert_not_collected;
use crate::dex_interpreter::DexValue;
use crate::framework::reachability::assert_names_not_collected;

pub(crate) fn value_identity_key(value: &DexValue) -> String {
    match value {
        DexValue::Object(value) => {
            assert_not_collected(value.id);
            format!("object:{}", value.id)
        }
        DexValue::Reference(value) => {
            assert_names_not_collected(value);
            format!("reference:{value}")
        }
        DexValue::Null => "null".to_owned(),
        DexValue::Int(value) => format!("int:{value}"),
        DexValue::Long(value) => format!("long:{value}"),
        DexValue::Float(value) => format!("float:{:08x}", value.to_bits()),
        DexValue::String(value) => format!("string:{value}"),
        DexValue::Uninitialized => "uninitialized".to_owned(),
    }
}

#[derive(Debug)]
pub(crate) struct ObjectMap<V> {
    by_id: crate::fxhash::FxHashMap<u64, V>,
    by_other: crate::fxhash::FxHashMap<String, V>,
}

impl<V> Default for ObjectMap<V> {
    fn default() -> Self {
        Self {
            by_id: crate::fxhash::FxHashMap::default(),
            by_other: crate::fxhash::FxHashMap::default(),
        }
    }
}

pub(crate) enum ObjectMapEntry<'a, V> {
    Id(std::collections::hash_map::Entry<'a, u64, V>),
    Other(std::collections::hash_map::Entry<'a, String, V>),
}

impl<'a, V> ObjectMapEntry<'a, V> {
    pub(crate) fn or_default(self) -> &'a mut V
    where
        V: Default,
    {
        match self {
            Self::Id(entry) => entry.or_default(),
            Self::Other(entry) => entry.or_default(),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn or_insert(self, default: V) -> &'a mut V {
        match self {
            Self::Id(entry) => entry.or_insert(default),
            Self::Other(entry) => entry.or_insert(default),
        }
    }

    pub(crate) fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
        match self {
            Self::Id(entry) => entry.or_insert_with(default),
            Self::Other(entry) => entry.or_insert_with(default),
        }
    }
}

#[inline]
fn parse_object_id_key(key: &str) -> Option<u64> {
    key.strip_prefix("object:")?.parse::<u64>().ok()
}

impl<V> ObjectMap<V> {
    #[inline]
    pub(crate) fn get_id(&self, id: u64) -> Option<&V> {
        assert_not_collected(id);
        self.by_id.get(&id)
    }

    #[inline]
    pub(crate) fn get_id_mut(&mut self, id: u64) -> Option<&mut V> {
        assert_not_collected(id);
        self.by_id.get_mut(&id)
    }

    #[inline]
    pub(crate) fn contains_id(&self, id: u64) -> bool {
        assert_not_collected(id);
        self.by_id.contains_key(&id)
    }

    #[inline]
    pub(crate) fn insert_id(&mut self, id: u64, val: V) -> Option<V> {
        assert_not_collected(id);
        self.by_id.insert(id, val)
    }

    #[inline]
    pub(crate) fn entry_id_or_default(&mut self, id: u64) -> &mut V
    where
        V: Default,
    {
        assert_not_collected(id);
        self.by_id.entry(id).or_default()
    }

    #[inline]
    pub(crate) fn entry_id_or_insert(&mut self, id: u64, default: V) -> &mut V {
        assert_not_collected(id);
        self.by_id.entry(id).or_insert(default)
    }

    #[inline]
    pub(crate) fn get_value(&self, value: &DexValue) -> Option<&V> {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.get(&obj.id)
            }
            other => self.by_other.get(&value_identity_key(other)),
        }
    }

    #[inline]
    pub(crate) fn get_value_mut(&mut self, value: &DexValue) -> Option<&mut V> {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.get_mut(&obj.id)
            }
            other => self.by_other.get_mut(&value_identity_key(other)),
        }
    }

    #[inline]
    pub(crate) fn insert_value(&mut self, value: &DexValue, val: V) -> Option<V> {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.insert(obj.id, val)
            }
            other => self.by_other.insert(value_identity_key(other), val),
        }
    }

    #[inline]
    pub(crate) fn remove_value(&mut self, value: &DexValue) -> Option<V> {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.remove(&obj.id)
            }
            other => self.by_other.remove(&value_identity_key(other)),
        }
    }

    #[inline]
    pub(crate) fn contains_value(&self, value: &DexValue) -> bool {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.contains_key(&obj.id)
            }
            other => self.by_other.contains_key(&value_identity_key(other)),
        }
    }

    #[inline]
    pub(crate) fn entry_or_default_value(&mut self, value: &DexValue) -> &mut V
    where
        V: Default,
    {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.entry(obj.id).or_default()
            }
            other => self.by_other.entry(value_identity_key(other)).or_default(),
        }
    }

    #[inline]
    pub(crate) fn entry_or_insert_value(&mut self, value: &DexValue, default: V) -> &mut V {
        match value {
            DexValue::Object(obj) => {
                assert_not_collected(obj.id);
                self.by_id.entry(obj.id).or_insert(default)
            }
            other => self
                .by_other
                .entry(value_identity_key(other))
                .or_insert(default),
        }
    }

    #[inline]
    pub(crate) fn get(&self, key: &str) -> Option<&V> {
        if let Some(id) = parse_object_id_key(key) {
            assert_not_collected(id);
            return self.by_id.get(&id);
        }
        self.by_other.get(key)
    }

    #[inline]
    pub(crate) fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        if let Some(id) = parse_object_id_key(key) {
            assert_not_collected(id);
            return self.by_id.get_mut(&id);
        }
        self.by_other.get_mut(key)
    }

    #[inline]
    pub(crate) fn insert(&mut self, key: String, val: V) -> Option<V> {
        if let Some(id) = parse_object_id_key(&key) {
            assert_not_collected(id);
            return self.by_id.insert(id, val);
        }
        self.by_other.insert(key, val)
    }

    #[inline]
    pub(crate) fn remove(&mut self, key: &str) -> Option<V> {
        if let Some(id) = parse_object_id_key(key) {
            assert_not_collected(id);
            return self.by_id.remove(&id);
        }
        self.by_other.remove(key)
    }

    #[inline]
    pub(crate) fn contains_key(&self, key: &str) -> bool {
        if let Some(id) = parse_object_id_key(key) {
            assert_not_collected(id);
            return self.by_id.contains_key(&id);
        }
        self.by_other.contains_key(key)
    }

    #[inline]
    pub(crate) fn entry(&mut self, key: String) -> ObjectMapEntry<'_, V> {
        if let Some(id) = parse_object_id_key(&key) {
            assert_not_collected(id);
            return ObjectMapEntry::Id(self.by_id.entry(id));
        }
        ObjectMapEntry::Other(self.by_other.entry(key))
    }

    pub(crate) fn iter_ids(&self) -> impl Iterator<Item = (u64, &V)> {
        self.by_id.iter().map(|(id, value)| (*id, value))
    }

    pub(crate) fn tables_mut(
        &mut self,
    ) -> (
        &mut crate::fxhash::FxHashMap<u64, V>,
        &mut crate::fxhash::FxHashMap<String, V>,
    ) {
        (&mut self.by_id, &mut self.by_other)
    }

    #[allow(dead_code)]
    pub(crate) fn is_empty(&self) -> bool {
        self.by_id.is_empty() && self.by_other.is_empty()
    }

    pub(crate) fn iter_other(&self) -> impl Iterator<Item = (&str, &V)> {
        self.by_other
            .iter()
            .map(|(key, value)| (key.as_str(), value))
    }
}

impl<V> std::ops::Index<&str> for ObjectMap<V> {
    type Output = V;

    fn index(&self, key: &str) -> &Self::Output {
        self.get(key).expect("ObjectMap key not found")
    }
}

impl<V> std::ops::Index<&String> for ObjectMap<V> {
    type Output = V;

    fn index(&self, key: &String) -> &Self::Output {
        self.get(key.as_str()).expect("ObjectMap key not found")
    }
}

#[cfg(test)]
mod object_map_tests {
    use std::rc::Rc;

    use crate::dex_interpreter::DexObjectRef;

    use super::*;

    #[test]
    fn object_map_routes_objects_and_string_keys_to_same_slot() {
        let mut map = ObjectMap::<i32>::default();
        let obj = DexValue::Object(DexObjectRef {
            id: 42,
            class_descriptor: Rc::from("Ljava/lang/Object;"),
        });
        assert_eq!(map.insert_value(&obj, 7), None);
        assert_eq!(map.get_value(&obj), Some(&7));
        assert_eq!(map.get("object:42"), Some(&7));
        *map.entry("object:42".to_owned()).or_insert(0) += 3;
        assert_eq!(map.get_value(&obj), Some(&10));
        assert_eq!(map.remove("object:42"), Some(10));
        assert_eq!(map.get_value(&obj), None);

        let reference = DexValue::Reference(Rc::from("Landroid/view/View;:1"));
        assert_eq!(map.insert_value(&reference, 99), None);
        assert_eq!(map.get_value(&reference), Some(&99));
        assert_eq!(map.get("reference:Landroid/view/View;:1"), Some(&99));
    }
}
