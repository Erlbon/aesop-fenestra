use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn initialize_bundle(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.is_empty() {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        self.framework()
            .collections
            .borrow_mut()
            .bundle_entries
            .retain(|(entry_bundle_key, _), _| entry_bundle_key != &bundle_key);

        Some(())
    }

    // cite: frameworks-base Bundle.java#Bundle
    pub(crate) fn initialize_bundle_copy(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let source = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => {
                self.framework()
                    .collections
                    .borrow_mut()
                    .bundle_entries
                    .retain(|(entry_bundle_key, _), _| entry_bundle_key != &bundle_key);
                return Some(());
            }
            DexValue::Object(_) | DexValue::Reference(_) => {
                map_identity_key(&invocation.arguments[1])
            }
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        let entries: Vec<((String, String), DexValue)> = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .iter()
            .filter(|((entry_bundle_key, _), _)| entry_bundle_key == &source)
            .map(|((_, entry_key), value)| ((bundle_key.clone(), entry_key.clone()), value.clone()))
            .collect();

        let mut runtime = self.framework().collections.borrow_mut();
        runtime
            .bundle_entries
            .retain(|(entry_bundle_key, _), _| entry_bundle_key != &bundle_key);
        for (key, value) in entries {
            runtime.bundle_entries.insert(key, value);
        }

        Some(())
    }

    pub(crate) fn bundle_contains_key(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };

        Some(i32::from(
            self.framework()
                .collections
                .borrow()
                .bundle_entries
                .contains_key(&(bundle_key, entry_key.clone().to_string())),
        ))
    }

    pub(crate) fn bundle_size(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let count = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .keys()
            .filter(|(entry_bundle_key, _)| entry_bundle_key == &bundle_key)
            .count();

        i32::try_from(count).ok()
    }

    pub(crate) fn bundle_is_empty(&self, invocation: &DexInvocation) -> Option<i32> {
        let size = self.bundle_size(invocation)?;

        Some(i32::from(size == 0))
    }

    // cite: frameworks-base BaseBundle.java#putBoolean, putInt, putLong, putDouble, getInt, getLong, getFloat, getDouble, getBoolean
    pub(crate) fn read_bundle_scalar(
        &self,
        invocation: &DexInvocation,
        box_descriptor: &str,
        default_value: DexValue,
    ) -> Option<DexValue> {
        if !matches!(invocation.arguments.len(), 2 | 3) {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let default_value = match invocation.arguments.get(2) {
            Some(value) => value.clone(),
            None => default_value,
        };

        let Some(stored) = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .get(&(bundle_key, entry_key.clone().to_string()))
            .cloned()
        else {
            return Some(default_value);
        };

        // cite: frameworks-base BaseBundle.java#getInt
        let DexValue::Reference(reference) = &stored else {
            return Some(default_value);
        };
        let Some(payload) = reference
            .strip_prefix(box_descriptor)
            .and_then(|rest| rest.strip_prefix(':'))
        else {
            return Some(default_value);
        };

        let unboxed = match box_descriptor {
            "Ljava/lang/Boolean;" => Some(DexValue::Int(i32::from(payload == "true"))),
            "Ljava/lang/Integer;" => payload.parse().ok().map(DexValue::Int),
            "Ljava/lang/Long;" => payload.parse().ok().map(DexValue::Long),
            "Ljava/lang/Float;" => u32::from_str_radix(payload, 16)
                .ok()
                .map(|bits| DexValue::Float(f32::from_bits(bits))),
            "Ljava/lang/Double;" => u64::from_str_radix(payload, 16)
                .ok()
                .map(|bits| DexValue::Long(bits as i64)),
            _ => None,
        };

        Some(unboxed.unwrap_or(default_value))
    }

    // cite: frameworks-base BaseBundle.java#getString
    pub(crate) fn read_bundle_string(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if !matches!(invocation.arguments.len(), 2 | 3) {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let default_value = match invocation.arguments.get(2) {
            Some(DexValue::Null | DexValue::Int(0)) | None => DexValue::Null,
            Some(value) => DexValue::String(std::rc::Rc::from(self.string_text(value)?)),
        };
        if matches!(invocation.arguments[1], DexValue::Null | DexValue::Int(0)) {
            return Some(default_value);
        }
        let entry_key = self.string_text(&invocation.arguments[1])?;

        let stored = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .get(&(bundle_key, entry_key))
            .cloned();
        match stored {
            Some(value) if self.string_text(&value).is_some() => Some(value),
            _ => Some(default_value),
        }
    }

    pub(crate) fn write_bundle_scalar(
        &self,
        invocation: &DexInvocation,
        box_descriptor: &str,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        // cite: frameworks-base BaseBundle.java#putInt
        let value = match (box_descriptor, &invocation.arguments[2]) {
            ("Ljava/lang/Boolean;", DexValue::Int(value)) => DexValue::Reference(
                std::rc::Rc::from(format!("Ljava/lang/Boolean;:{}", *value != 0)),
            ),
            ("Ljava/lang/Integer;", DexValue::Int(value)) => {
                DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Integer;:{value}")))
            }
            ("Ljava/lang/Long;", DexValue::Long(value)) => {
                DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Long;:{value}")))
            }
            ("Ljava/lang/Float;", DexValue::Float(value)) => DexValue::Reference(
                std::rc::Rc::from(format!("Ljava/lang/Float;:{:08x}", value.to_bits())),
            ),
            ("Ljava/lang/Double;", DexValue::Long(bits)) => DexValue::Reference(std::rc::Rc::from(
                format!("Ljava/lang/Double;:{:016x}", *bits as u64),
            )),
            _ => return None,
        };

        self.framework()
            .collections
            .borrow_mut()
            .bundle_entries
            .insert((bundle_key, entry_key.clone().to_string()), value);

        Some(())
    }

    // cite: frameworks-base Bundle.java#putSerializable, putParcelable
    pub(crate) fn write_bundle_object(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = match &invocation.arguments[2] {
            value @ (DexValue::Null
            | DexValue::String(_)
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Object(_)
            | DexValue::Reference(_)) => value.clone(),
            DexValue::Uninitialized => return None,
        };

        self.framework()
            .collections
            .borrow_mut()
            .bundle_entries
            .insert((bundle_key, entry_key.clone().to_string()), value);

        Some(())
    }

    pub(crate) fn write_bundle_string(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = match &invocation.arguments[2] {
            DexValue::String(value) => DexValue::String(value.clone()),
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => return None,
        };

        self.framework()
            .collections
            .borrow_mut()
            .bundle_entries
            .insert((bundle_key, entry_key.clone().to_string()), value);

        Some(())
    }

    // cite: frameworks-base Bundle.java#putCharSequence
    pub(crate) fn write_bundle_char_sequence(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = match &invocation.arguments[2] {
            DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_) => {
                invocation.arguments[2].clone()
            }
            DexValue::Null => DexValue::Null,
            DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => {
                return None
            }
        };

        self.framework()
            .collections
            .borrow_mut()
            .bundle_entries
            .insert((bundle_key, entry_key.clone().to_string()), value);

        Some(())
    }

    // cite: frameworks-base BaseBundle.java#get
    pub(crate) fn bundle_get(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };

        Some(
            self.framework()
                .collections
                .borrow()
                .bundle_entries
                .get(&(bundle_key, entry_key.clone().to_string()))
                .cloned()
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn bundle_key_set(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let keys = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .keys()
            .filter(|(entry_bundle_key, _)| entry_bundle_key == &bundle_key)
            .map(|(_, entry_key)| DexValue::String(std::rc::Rc::from(entry_key.clone())))
            .collect::<Vec<_>>();
        let set = self.allocate_object("Ljava/util/Set;".to_owned());

        self.framework()
            .collections
            .borrow_mut()
            .list_entries
            .insert(map_identity_key(&set), keys);

        Some(set)
    }

    pub(crate) fn bundle_get_object_entry(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 && invocation.arguments.len() != 3 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };

        Some(
            self.framework()
                .collections
                .borrow()
                .bundle_entries
                .get(&(bundle_key, entry_key.clone().to_string()))
                .cloned()
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn remove_bundle_entry(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let bundle_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .collections
            .borrow_mut()
            .bundle_entries
            .remove(&(bundle_key, entry_key.clone().to_string()));

        Some(())
    }

    pub(crate) fn bundle_put_all(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let target_key = map_identity_key(&invocation.arguments[0]);
        let source_key = map_identity_key(&invocation.arguments[1]);
        let copied = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .iter()
            .filter(|((entry_bundle_key, _), _)| entry_bundle_key == &source_key)
            .map(|((_, entry_key), value)| (entry_key.clone(), value.clone()))
            .collect::<Vec<_>>();
        let mut runtime = self.framework().collections.borrow_mut();

        for (entry_key, value) in copied {
            runtime
                .bundle_entries
                .insert((target_key.clone(), entry_key), value);
        }

        Some(())
    }
}
