use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base SparseArray.java#SparseArray
    // cite: frameworks-base SparseBooleanArray.java#SparseBooleanArray
    pub(crate) fn initialize_sparse_array(&self, invocation: &DexInvocation) -> Option<()> {
        if !matches!(invocation.arguments.len(), 1 | 2) {
            return None;
        }
        if invocation.arguments.len() == 2 && !matches!(invocation.arguments[1], DexValue::Int(_)) {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        self.framework()
            .collections
            .borrow_mut()
            .sparse_array_entries
            .entry(array_key)
            .or_default()
            .clear();

        Some(())
    }

    pub(crate) fn sparse_array_size(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let size = self
            .framework()
            .collections
            .borrow()
            .sparse_array_entries
            .get(&array_key)
            .map(Vec::len)
            .unwrap_or(0);

        i32::try_from(size).ok()
    }

    pub(crate) fn sparse_array_put(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::Int(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let entry_key = *entry_key;
        let value = invocation.arguments[2].clone();
        let mut runtime = self.framework().collections.borrow_mut();
        let entries = runtime.sparse_array_entries.entry(array_key).or_default();

        if let Some((_, stored_value)) = entries.iter_mut().find(|(key, _)| *key == entry_key) {
            *stored_value = value;
        } else {
            entries.push((entry_key, value));
        }

        Some(())
    }

    pub(crate) fn sparse_array_get(
        &self,
        invocation: &DexInvocation,
        default_value: Option<DexValue>,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 && invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::Int(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let entry_key = *entry_key;
        let value = self
            .framework()
            .collections
            .borrow()
            .sparse_array_entries
            .get_value(&invocation.arguments[0])
            .and_then(|entries| {
                entries
                    .iter()
                    .find(|(key, _)| *key == entry_key)
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_else(|| default_value.unwrap_or(DexValue::Null));

        Some(value)
    }

    pub(crate) fn sparse_array_remove(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let entry_key = *entry_key;
        let mut runtime = self.framework().collections.borrow_mut();
        let entries = runtime
            .sparse_array_entries
            .entry_or_default_value(&invocation.arguments[0]);

        entries.retain(|(key, _)| *key != entry_key);

        Some(())
    }

    pub(crate) fn sparse_array_remove_at(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(index) = &invocation.arguments[1] else {
            return None;
        };
        let index = *index;
        if index < 0 {
            return None;
        }

        let mut runtime = self.framework().collections.borrow_mut();
        let entries = runtime
            .sparse_array_entries
            .entry_or_default_value(&invocation.arguments[0]);
        let index = usize::try_from(index).ok()?;
        if index < entries.len() {
            entries.remove(index);
        }

        Some(())
    }

    pub(crate) fn sparse_array_clear(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.framework()
            .collections
            .borrow_mut()
            .sparse_array_entries
            .entry_or_default_value(&invocation.arguments[0])
            .clear();

        Some(())
    }

    pub(crate) fn sparse_array_value_at(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(index) = &invocation.arguments[1] else {
            return None;
        };
        let index = *index;
        if index < 0 {
            return None;
        }

        let index = usize::try_from(index).ok()?;
        let value = self
            .framework()
            .collections
            .borrow()
            .sparse_array_entries
            .get_value(&invocation.arguments[0])
            .and_then(|entries| entries.get(index))
            .map(|(_, value)| value.clone())
            .unwrap_or(DexValue::Null);

        Some(value)
    }

    pub(crate) fn sparse_array_key_at(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::Int(index) = &invocation.arguments[1] else {
            return None;
        };
        let index = *index;
        if index < 0 {
            return None;
        }

        let index = usize::try_from(index).ok()?;
        let value = self
            .framework()
            .collections
            .borrow()
            .sparse_array_entries
            .get(&array_key)
            .and_then(|entries| entries.get(index))
            .map(|(key, _)| *key)
            .unwrap_or(0);

        Some(value)
    }

    pub(crate) fn sparse_array_index_of_key(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::Int(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let entry_key = *entry_key;
        let index = self
            .framework()
            .collections
            .borrow()
            .sparse_array_entries
            .get(&array_key)
            .and_then(|entries| entries.iter().position(|(key, _)| *key == entry_key));

        match index {
            Some(index) => i32::try_from(index).ok(),
            None => Some(-1),
        }
    }

    pub(crate) fn sparse_long_array_put(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let DexValue::Long(value) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(value_high_slot) = invocation.arguments[3] else {
            return None;
        };
        if value != value_high_slot {
            return None;
        }

        let sparse_invocation = DexInvocation {
            arguments: smallvec::smallvec![
                invocation.arguments[0].clone(),
                invocation.arguments[1].clone(),
                DexValue::Long(value),
            ],
            ..invocation.clone()
        };

        self.sparse_array_put(&sparse_invocation)
    }

    pub(crate) fn sparse_long_array_get(
        &self,
        invocation: &DexInvocation,
        default_value: i64,
    ) -> Option<i64> {
        if invocation.arguments.len() != 2 && invocation.arguments.len() != 4 {
            return None;
        }

        let mut effective_default = default_value;
        let sparse_invocation = if invocation.arguments.len() == 4 {
            let DexValue::Long(value) = invocation.arguments[2] else {
                return None;
            };
            let DexValue::Long(value_high_slot) = invocation.arguments[3] else {
                return None;
            };
            if value != value_high_slot {
                return None;
            }
            effective_default = value;

            DexInvocation {
                arguments: smallvec::smallvec![
                    invocation.arguments[0].clone(),
                    invocation.arguments[1].clone(),
                    DexValue::Long(value),
                ],
                ..invocation.clone()
            }
        } else {
            invocation.clone()
        };

        match self.sparse_array_get(&sparse_invocation, Some(DexValue::Long(effective_default)))? {
            DexValue::Long(value) => Some(value),
            DexValue::Int(value) => Some(i64::from(value)),
            DexValue::Null
            | DexValue::Uninitialized
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => None,
        }
    }

    pub(crate) fn sparse_long_array_value_at(&self, invocation: &DexInvocation) -> Option<i64> {
        match self.sparse_array_value_at(invocation)? {
            DexValue::Long(value) => Some(value),
            DexValue::Int(value) => Some(i64::from(value)),
            DexValue::Null
            | DexValue::Uninitialized
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => Some(0),
        }
    }

    pub(crate) fn sparse_boolean_array_put(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[2] else {
            return None;
        };
        let sparse_invocation = DexInvocation {
            arguments: smallvec::smallvec![
                invocation.arguments[0].clone(),
                invocation.arguments[1].clone(),
                DexValue::Int(normalize_sparse_boolean(value)),
            ],
            ..invocation.clone()
        };

        self.sparse_array_put(&sparse_invocation)
    }

    pub(crate) fn sparse_boolean_array_get(
        &self,
        invocation: &DexInvocation,
        default_value: i32,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 && invocation.arguments.len() != 3 {
            return None;
        }

        let mut effective_default = normalize_sparse_boolean(default_value);
        let sparse_invocation = if invocation.arguments.len() == 3 {
            let DexValue::Int(value) = invocation.arguments[2] else {
                return None;
            };
            effective_default = normalize_sparse_boolean(value);

            DexInvocation {
                arguments: smallvec::smallvec![
                    invocation.arguments[0].clone(),
                    invocation.arguments[1].clone(),
                    DexValue::Int(effective_default),
                ],
                ..invocation.clone()
            }
        } else {
            invocation.clone()
        };

        match self.sparse_array_get(&sparse_invocation, Some(DexValue::Int(effective_default)))? {
            DexValue::Int(value) => Some(normalize_sparse_boolean(value)),
            DexValue::Long(value) => Some(i32::from(value != 0)),
            DexValue::Null
            | DexValue::Uninitialized
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => None,
        }
    }

    pub(crate) fn sparse_boolean_array_value_at(&self, invocation: &DexInvocation) -> Option<i32> {
        match self.sparse_array_value_at(invocation)? {
            DexValue::Int(value) => Some(normalize_sparse_boolean(value)),
            DexValue::Long(value) => Some(i32::from(value != 0)),
            DexValue::Null
            | DexValue::Uninitialized
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => Some(0),
        }
    }
}

fn normalize_sparse_boolean(value: i32) -> i32 {
    if value == 0 {
        0
    } else {
        1
    }
}
