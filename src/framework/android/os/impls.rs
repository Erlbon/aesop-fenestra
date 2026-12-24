use crate::framework::android::os::handler::thread_looper_field;
use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn initialize_atomic_boolean(
        &self,
        invocation: &DexInvocation,
        initial_value: i32,
    ) -> Option<()> {
        let object = invocation.arguments.first()?;

        self.framework()
            .collections
            .borrow_mut()
            .atomic_boolean_values
            .insert_value(object, normalize_atomic_boolean(initial_value));

        Some(())
    }

    pub(crate) fn atomic_boolean_get(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        Some(
            self.framework()
                .collections
                .borrow()
                .atomic_boolean_values
                .get_value(&invocation.arguments[0])
                .copied()
                .unwrap_or(0),
        )
    }

    pub(crate) fn atomic_boolean_set(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .collections
            .borrow_mut()
            .atomic_boolean_values
            .insert_value(&invocation.arguments[0], normalize_atomic_boolean(value));

        Some(())
    }

    pub(crate) fn atomic_boolean_get_and_set(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(update) = invocation.arguments[1] else {
            return None;
        };
        let mut runtime = self.framework().collections.borrow_mut();
        let previous = runtime
            .atomic_boolean_values
            .insert_value(&invocation.arguments[0], normalize_atomic_boolean(update))
            .unwrap_or(0);

        Some(previous)
    }

    pub(crate) fn atomic_boolean_compare_and_set(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::Int(expected) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(update) = invocation.arguments[2] else {
            return None;
        };
        let expected = normalize_atomic_boolean(expected);
        let update = normalize_atomic_boolean(update);
        let mut runtime = self.framework().collections.borrow_mut();
        let current = runtime
            .atomic_boolean_values
            .get_value(&invocation.arguments[0])
            .copied()
            .unwrap_or(0);

        if current != expected {
            return Some(0);
        }

        runtime
            .atomic_boolean_values
            .insert_value(&invocation.arguments[0], update);
        Some(1)
    }

    pub(crate) fn initialize_atomic_integer(
        &self,
        invocation: &DexInvocation,
        initial_value: i32,
    ) -> Option<()> {
        let object = invocation.arguments.first()?;

        self.framework()
            .collections
            .borrow_mut()
            .atomic_integer_values
            .insert_value(object, initial_value);

        Some(())
    }

    pub(crate) fn atomic_integer_get(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        Some(
            self.framework()
                .collections
                .borrow()
                .atomic_integer_values
                .get_value(&invocation.arguments[0])
                .copied()
                .unwrap_or(0),
        )
    }

    pub(crate) fn atomic_integer_set(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .collections
            .borrow_mut()
            .atomic_integer_values
            .insert_value(&invocation.arguments[0], value);

        Some(())
    }

    pub(crate) fn atomic_integer_add(&self, invocation: &DexInvocation) -> Option<(i32, i32)> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(delta) = invocation.arguments[1] else {
            return None;
        };
        let mut runtime = self.framework().collections.borrow_mut();
        let value = runtime
            .atomic_integer_values
            .entry_or_insert_value(&invocation.arguments[0], 0);
        let previous = *value;

        *value = (*value).checked_add(delta)?;

        Some((previous, *value))
    }

    pub(crate) fn atomic_integer_compare_and_set(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::Int(expected) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(update) = invocation.arguments[2] else {
            return None;
        };
        let mut runtime = self.framework().collections.borrow_mut();
        let value = runtime
            .atomic_integer_values
            .entry_or_insert_value(&invocation.arguments[0], 0);

        if *value != expected {
            return Some(0);
        }

        *value = update;
        Some(1)
    }

    pub(crate) fn increment_atomic_integer(&self, invocation: &DexInvocation) -> Option<i32> {
        let object = invocation.arguments.first()?;
        let mut runtime = self.framework().collections.borrow_mut();
        let value = runtime
            .atomic_integer_values
            .entry_or_insert_value(object, 0);

        *value = (*value).checked_add(1)?;

        Some(*value)
    }

    pub(crate) fn get_and_increment_atomic_integer(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        let object = invocation.arguments.first()?;
        let mut runtime = self.framework().collections.borrow_mut();
        let value = runtime
            .atomic_integer_values
            .entry_or_insert_value(object, 0);
        let previous = *value;

        *value = (*value).checked_add(1)?;

        Some(previous)
    }

    pub(crate) fn decrement_atomic_integer(&self, invocation: &DexInvocation) -> Option<i32> {
        let object = invocation.arguments.first()?;
        let mut runtime = self.framework().collections.borrow_mut();
        let value = runtime
            .atomic_integer_values
            .entry_or_insert_value(object, 0);

        *value = (*value).checked_sub(1)?;

        Some(*value)
    }

    pub(crate) fn initialize_atomic_reference(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let object_key = atomic_reference_key(&invocation.arguments[0])?;
        let value = atomic_reference_value(&invocation.arguments[1])?;

        self.framework()
            .collections
            .borrow_mut()
            .atomic_reference_values
            .insert(object_key, value);

        Some(())
    }

    pub(crate) fn initialize_empty_atomic_reference(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let object_key = atomic_reference_key(&invocation.arguments[0])?;

        self.framework()
            .collections
            .borrow_mut()
            .atomic_reference_values
            .insert(object_key, DexValue::Null);

        Some(())
    }

    pub(crate) fn atomic_reference_get(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let object_key = atomic_reference_key(&invocation.arguments[0])?;

        Some(
            self.framework()
                .collections
                .borrow()
                .atomic_reference_values
                .get(&object_key)
                .cloned()
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn atomic_reference_set(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let object_key = atomic_reference_key(&invocation.arguments[0])?;

        let value = atomic_reference_value(&invocation.arguments[1])?;

        self.framework()
            .collections
            .borrow_mut()
            .atomic_reference_values
            .insert(object_key, value);

        Some(())
    }

    pub(crate) fn atomic_reference_get_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let object_key = atomic_reference_key(&invocation.arguments[0])?;
        let update = atomic_reference_value(&invocation.arguments[1])?;
        let mut runtime = self.framework().collections.borrow_mut();
        let previous = runtime
            .atomic_reference_values
            .insert(object_key, update)
            .unwrap_or(DexValue::Null);

        Some(previous)
    }

    pub(crate) fn atomic_reference_compare_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let object_key = atomic_reference_key(&invocation.arguments[0])?;
        let expected = atomic_reference_value(&invocation.arguments[1])?;
        let update = atomic_reference_value(&invocation.arguments[2])?;
        let mut runtime = self.framework().collections.borrow_mut();
        let current = runtime
            .atomic_reference_values
            .get(&object_key)
            .cloned()
            .unwrap_or(DexValue::Null);

        if current != expected {
            return Some(0);
        }

        runtime.atomic_reference_values.insert(object_key, update);
        Some(1)
    }

    pub(crate) fn initialize_atomic_reference_array(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let size = usize::try_from(primitive_int_argument(&invocation.arguments[1])?).ok()?;
        let array_key = atomic_reference_key(&invocation.arguments[0])?;

        self.array_insert_by_key(array_key, vec![DexValue::Null; size]);

        Some(())
    }

    pub(crate) fn atomic_reference_array_length(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.array_length(&invocation.arguments[0])
    }

    pub(crate) fn atomic_reference_array_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let index = primitive_int_argument(&invocation.arguments[1])?;

        self.read_array_value(&invocation.arguments[0], index)
    }

    pub(crate) fn atomic_reference_array_set(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let index = primitive_int_argument(&invocation.arguments[1])?;
        let value = atomic_reference_value(&invocation.arguments[2])?;

        self.write_array_value(&invocation.arguments[0], index, value)
    }

    pub(crate) fn atomic_reference_array_get_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let index = usize::try_from(primitive_int_argument(&invocation.arguments[1])?).ok()?;
        let value = atomic_reference_value(&invocation.arguments[2])?;
        let previous = self.array_get(&invocation.arguments[0], index)?;
        if !self.array_set(&invocation.arguments[0], index, value) {
            return None;
        }

        Some(previous)
    }

    pub(crate) fn atomic_reference_array_compare_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let index = usize::try_from(primitive_int_argument(&invocation.arguments[1])?).ok()?;
        let expected = atomic_reference_value(&invocation.arguments[2])?;
        let update = atomic_reference_value(&invocation.arguments[3])?;
        let current = self.array_get(&invocation.arguments[0], index)?;

        if current != expected {
            return Some(0);
        }

        if !self.array_set(&invocation.arguments[0], index, update) {
            return None;
        }
        Some(1)
    }

    pub(crate) fn atomic_reference_field_updater_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (target_descriptor, value_descriptor, field_name) =
            atomic_reference_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(DexValue::Null);
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: value_descriptor,
            name: field_name,
        };

        Some(
            self.read_stored_instance_field(target, &field)
                .and_then(|stored| atomic_reference_value(&stored))
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn atomic_reference_field_updater_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let (target_descriptor, value_descriptor, field_name) =
            atomic_reference_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(());
        }
        let value = atomic_reference_value(&invocation.arguments[2])?;

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: value_descriptor,
            name: field_name,
        };

        self.write_stored_instance_field(target, &field, value)
            .then_some(())
    }

    pub(crate) fn atomic_reference_field_updater_get_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        // cite: libcore AtomicReferenceFieldUpdater.java#getAndSet
        if invocation.arguments.len() != 3 {
            return None;
        }

        let (target_descriptor, value_descriptor, field_name) =
            atomic_reference_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(DexValue::Null);
        }
        let value = atomic_reference_value(&invocation.arguments[2])?;
        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: value_descriptor,
            name: field_name,
        };
        let previous = self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
            .and_then(|stored| atomic_reference_value(&stored))?;
        self.write_stored_instance_field(target, &field, value)
            .then_some(previous)
    }

    pub(crate) fn atomic_reference_field_updater_compare_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let (target_descriptor, value_descriptor, field_name) =
            atomic_reference_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(0);
        }
        let expected = atomic_reference_value(&invocation.arguments[2])?;
        let update = atomic_reference_value(&invocation.arguments[3])?;

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: value_descriptor,
            name: field_name,
        };
        let current = self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
            .and_then(|stored| atomic_reference_value(&stored))?;

        if current != expected {
            return Some(0);
        }

        self.write_stored_instance_field(target, &field, update)
            .then_some(1)
    }

    pub(crate) fn atomic_integer_field_updater_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_integer_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(0);
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "I".to_owned(),
            name: field_name,
        };

        match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Int(value)) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn atomic_integer_field_updater_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_integer_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(());
        }
        let DexValue::Int(value) = invocation.arguments[2] else {
            return None;
        };

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "I".to_owned(),
            name: field_name,
        };

        self.write_stored_instance_field(target, &field, DexValue::Int(value))
            .then_some(())
    }

    pub(crate) fn atomic_integer_field_updater_compare_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_integer_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(0);
        }
        let DexValue::Int(expected) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Int(update) = invocation.arguments[3] else {
            return None;
        };

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "I".to_owned(),
            name: field_name,
        };
        let current = match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Int(value)) => value,
            _ => return None,
        };

        if current != expected {
            return Some(0);
        }

        self.write_stored_instance_field(target, &field, DexValue::Int(update))
            .then_some(1)
    }

    pub(crate) fn atomic_integer_field_updater_increment_and_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (_current, next) = self.atomic_integer_field_updater_add(invocation, 1)?;

        Some(next)
    }

    pub(crate) fn atomic_integer_field_updater_get_and_increment(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (current, _next) = self.atomic_integer_field_updater_add(invocation, 1)?;

        Some(current)
    }

    pub(crate) fn atomic_integer_field_updater_get_and_decrement(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (current, _next) = self.atomic_integer_field_updater_add(invocation, -1)?;

        Some(current)
    }

    pub(crate) fn atomic_integer_field_updater_add_and_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let DexValue::Int(delta) = invocation.arguments[2] else {
            return None;
        };

        let (_current, next) = self.atomic_integer_field_updater_add(invocation, delta)?;

        Some(next)
    }

    pub(crate) fn atomic_integer_field_updater_decrement_and_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (_current, next) = self.atomic_integer_field_updater_add(invocation, -1)?;

        Some(next)
    }

    fn atomic_integer_field_updater_add(
        &self,
        invocation: &DexInvocation,
        delta: i32,
    ) -> Option<(i32, i32)> {
        if invocation.arguments.len() < 2 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_integer_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some((0, 0));
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "I".to_owned(),
            name: field_name,
        };
        let current = match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Int(value)) => value,
            _ => return None,
        };
        let next = current.checked_add(delta)?;

        self.write_stored_instance_field(target, &field, DexValue::Int(next))
            .then_some((current, next))
    }

    pub(crate) fn atomic_long_field_updater_get(&self, invocation: &DexInvocation) -> Option<i64> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_long_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(0);
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "J".to_owned(),
            name: field_name,
        };

        match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Long(value)) => Some(value),
            Some(DexValue::Int(value)) => Some(i64::from(value)),
            _ => None,
        }
    }

    pub(crate) fn atomic_long_field_updater_get_and_increment(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i64> {
        let (current, _next) = self.atomic_long_field_updater_add(invocation, 1)?;

        Some(current)
    }

    pub(crate) fn atomic_long_field_updater_increment_and_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i64> {
        let (_current, next) = self.atomic_long_field_updater_add(invocation, 1)?;

        Some(next)
    }

    pub(crate) fn atomic_long_field_updater_get_and_decrement(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i64> {
        let (current, _next) = self.atomic_long_field_updater_add(invocation, -1)?;

        Some(current)
    }

    pub(crate) fn atomic_long_field_updater_decrement_and_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i64> {
        let (_current, next) = self.atomic_long_field_updater_add(invocation, -1)?;

        Some(next)
    }

    fn atomic_long_field_updater_add(
        &self,
        invocation: &DexInvocation,
        delta: i64,
    ) -> Option<(i64, i64)> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_long_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some((0, 0));
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "J".to_owned(),
            name: field_name,
        };
        let current = match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Long(value)) => value,
            Some(DexValue::Int(value)) => i64::from(value),
            _ => return None,
        };
        let next = current.checked_add(delta)?;

        self.write_stored_instance_field(target, &field, DexValue::Long(next))
            .then_some((current, next))
    }

    pub(crate) fn atomic_long_field_updater_add_and_get(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i64> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_long_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(0);
        }
        let DexValue::Long(delta) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(delta_high_slot) = invocation.arguments[3] else {
            return None;
        };
        if delta != delta_high_slot {
            return None;
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "J".to_owned(),
            name: field_name,
        };
        let current = match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Long(value)) => value,
            Some(DexValue::Int(value)) => i64::from(value),
            _ => return None,
        };
        let next = current.checked_add(delta)?;

        self.write_stored_instance_field(target, &field, DexValue::Long(next))
            .then_some(next)
    }

    pub(crate) fn atomic_long_field_updater_set(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_long_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(());
        }
        let DexValue::Long(value) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
            return None;
        };
        if value != high_slot_value {
            return None;
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "J".to_owned(),
            name: field_name,
        };

        self.write_stored_instance_field(target, &field, DexValue::Long(value))
            .then_some(())
    }

    pub(crate) fn atomic_long_field_updater_compare_and_set(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 6 {
            return None;
        }

        let (target_descriptor, field_name) =
            atomic_long_field_updater_parts(&invocation.arguments[0])?;
        let target = &invocation.arguments[1];
        let class_descriptor = value_class_descriptor(target)?;
        if !self.descriptor_matches_type(class_descriptor, &target_descriptor) {
            return Some(0);
        }
        let DexValue::Long(expected) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(expected_high_slot) = invocation.arguments[3] else {
            return None;
        };
        let DexValue::Long(update) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Long(update_high_slot) = invocation.arguments[5] else {
            return None;
        };
        if expected != expected_high_slot || update != update_high_slot {
            return None;
        }

        let field = DexFieldId {
            class_descriptor: target_descriptor,
            type_descriptor: "J".to_owned(),
            name: field_name,
        };
        let current = match self
            .read_stored_instance_field(target, &field)
            .or_else(|| self.default_field_value(&field))
        {
            Some(DexValue::Long(value)) => value,
            Some(DexValue::Int(value)) => i64::from(value),
            _ => return None,
        };

        if current != expected {
            return Some(0);
        }

        self.write_stored_instance_field(target, &field, DexValue::Long(update))
            .then_some(1)
    }

    pub(crate) fn initialize_weak_reference(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = invocation.arguments[1].clone();

        self.framework()
            .collections
            .borrow_mut()
            .weak_reference_values
            .insert_value(&invocation.arguments[0], value);

        Some(())
    }

    pub(crate) fn initialize_weak_reference_with_queue(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !matches!(
            invocation.arguments[2],
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::Null
        ) {
            return None;
        }

        let weak_reference_invocation = DexInvocation {
            arguments: smallvec::smallvec![
                invocation.arguments[0].clone(),
                invocation.arguments[1].clone(),
            ],
            ..invocation.clone()
        };

        self.initialize_weak_reference(&weak_reference_invocation)
    }

    // cite: libcore Reference.java#clear
    pub(crate) fn weak_reference_clear(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.framework()
            .collections
            .borrow_mut()
            .weak_reference_values
            .insert_value(&invocation.arguments[0], DexValue::Null);

        Some(())
    }

    // cite: libcore Reference.java#get
    pub(crate) fn weak_reference_get(
        &self,
        invocation: Option<&DexInvocation>,
    ) -> Option<DexValue> {
        let Some(invocation) = invocation else {
            return Some(DexValue::Null);
        };

        if invocation.arguments.len() != 1 {
            return None;
        }

        Some(
            self.framework()
                .collections
                .borrow()
                .weak_reference_values
                .get_value(&invocation.arguments[0])
                .cloned()
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn initialize_handler(&self, invocation: &DexInvocation) -> Option<()> {
        let handler_key = map_identity_key(&invocation.arguments[0]);
        let looper = match invocation.arguments.as_slice() {
            [_handler] => self.current_looper(),
            [_handler, DexValue::Object(_) | DexValue::Reference(_)] => {
                invocation.arguments[1].clone()
            }
            _ => return None,
        };

        self.set_handler_looper(handler_key, looper);

        Some(())
    }

    // cite: frameworks-base Looper.java#myLooper, getMainLooper
    pub(crate) fn looper_of_thread(&self, thread: &DexValue) -> Option<DexValue> {
        if matches!(thread, DexValue::Reference(name) if name.as_ref() == "Ljava/lang/Thread;:main")
        {
            return Some(DexValue::Reference(std::rc::Rc::from(
                "Landroid/os/Looper;:main",
            )));
        }
        self.read_stored_instance_field(thread, &thread_looper_field())
    }

    pub(crate) fn current_looper(&self) -> DexValue {
        self.looper_of_thread(&self.current_guest_thread())
            .unwrap_or(DexValue::Reference(std::rc::Rc::from(
                "Landroid/os/Looper;:main",
            )))
    }

    pub(crate) fn create_async_handler(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let looper = match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[0].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        Some(self.create_handler_for_looper(looper))
    }

    pub(crate) fn create_handler_for_looper(&self, looper: DexValue) -> DexValue {
        let handler = self.allocate_object("Landroid/os/Handler;".to_owned());
        let handler_key = map_identity_key(&handler);

        self.set_handler_looper(handler_key, looper);

        handler
    }

    pub(crate) fn handler_looper(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);

        Some(
            self.vm_handler_looper(&handler_key)
                .unwrap_or(DexValue::Reference(std::rc::Rc::from(
                    "Landroid/os/Looper;:main",
                ))),
        )
    }

    pub(crate) fn post_handler_runnable(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.vm_post_handler_runnable(handler_key, runnable, 0, false);

        Some(())
    }

    pub(crate) fn executor_execute(&self, invocation: &DexInvocation) -> Option<()> {
        // cite: frameworks-base HandlerExecutor.java#execute
        // cite: libcore ThreadPoolExecutor.java#execute
        let is_main_executor = matches!(
            invocation.arguments.first()?,
            DexValue::Reference(executor)
                if executor.as_ref() == "Ljava/util/concurrent/Executor;.main"
        );
        if is_main_executor {
            return self.post_handler_runnable(invocation);
        }

        let is_pool_executor = match invocation.arguments.first()? {
            DexValue::Reference(executor) => {
                executor.as_ref() == "Ljava/util/concurrent/ExecutorService;.single"
                    || executor.as_ref() == "Ljava/util/concurrent/ExecutorService;.cached"
                    || executor.as_ref() == "Ljava/util/concurrent/ScheduledExecutorService;.single"
                    || executor.starts_with("Ljava/util/concurrent/ExecutorService;.fixed/")
            }
            DexValue::Object(object) => {
                let mut current = Some(object.class_descriptor.as_ref().to_owned());
                let mut matched = false;
                while let Some(desc) = current {
                    if matches!(
                        desc.as_str(),
                        "Ljava/util/concurrent/ThreadPoolExecutor;"
                            | "Ljava/util/concurrent/ScheduledThreadPoolExecutor;"
                            | "Ljava/util/concurrent/AbstractExecutorService;"
                    ) {
                        matched = true;
                        break;
                    }
                    current = self.superclass_descriptor(&desc);
                }
                matched
            }
            _ => false,
        };
        if !is_pool_executor {
            return None;
        }
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }

        let executor_key = map_identity_key(&invocation.arguments[0]);
        let worker = {
            let mut app = self.framework().app.borrow_mut();
            let existing = app
                .executor_workers
                .get(&executor_key)
                .and_then(|workers| {
                    workers
                        .iter()
                        .find(|w| !app.busy_executor_workers.contains(&map_identity_key(w)))
                })
                .cloned();
            if let Some(worker) = existing {
                app.busy_executor_workers.insert(map_identity_key(&worker));
                worker
            } else {
                drop(app);
                let worker = self.allocate_object("Ljava/lang/Thread;".to_owned());
                let mut app = self.framework().app.borrow_mut();
                app.busy_executor_workers.insert(map_identity_key(&worker));
                app.executor_workers
                    .entry(executor_key)
                    .or_default()
                    .push(worker.clone());
                worker
            }
        };
        self.write_stored_instance_field(
            &worker,
            &DexFieldId {
                class_descriptor: "Ljava/lang/Thread;".to_owned(),
                name: "target".to_owned(),
                type_descriptor: "Ljava/lang/Runnable;".to_owned(),
            },
            invocation.arguments[1].clone(),
        );
        self.write_stored_instance_field(
            &worker,
            &DexFieldId {
                class_descriptor: "Ljava/lang/Thread;".to_owned(),
                name: "started".to_owned(),
                type_descriptor: "Z".to_owned(),
            },
            DexValue::Int(1),
        );
        self.post_main_thread_start_thread(worker);
        Some(())
    }

    // cite: libcore FutureTask.java#FutureTask
    pub(crate) fn future_task_init(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &future_task_callable_field(),
            invocation.arguments[1].clone(),
        );

        Some(())
    }

    // cite: libcore FutureTask.java#FutureTask
    pub(crate) fn future_task_init_runnable(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &future_task_runnable_field(),
            invocation.arguments[1].clone(),
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &future_task_runnable_result_field(),
            invocation.arguments[2].clone(),
        );

        Some(())
    }

    // cite: libcore FutureTask.java#cancel
    pub(crate) fn future_task_cancel(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(_may_interrupt) = invocation.arguments[1] else {
            return None;
        };

        let receiver = &invocation.arguments[0];
        let already_done = self.read_stored_instance_field(receiver, &future_task_done_field())
            == Some(DexValue::Int(1));
        if already_done {
            return Some(0);
        }

        self.write_stored_instance_field(receiver, &future_task_done_field(), DexValue::Int(1));
        self.write_stored_instance_field(
            receiver,
            &future_task_cancelled_field(),
            DexValue::Int(1),
        );

        Some(1)
    }

    // cite: libcore FutureTask.java#isCancelled
    pub(crate) fn future_task_is_cancelled(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            match self.read_stored_instance_field(
                &invocation.arguments[0],
                &future_task_cancelled_field(),
            ) {
                Some(DexValue::Int(1)) => 1,
                _ => 0,
            },
        )
    }

    // cite: libcore FutureTask.java#isDone
    pub(crate) fn future_task_is_done(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            match self
                .read_stored_instance_field(&invocation.arguments[0], &future_task_done_field())
            {
                Some(DexValue::Int(1)) => 1,
                _ => 0,
            },
        )
    }

    pub(crate) fn post_handler_runnable_at_front(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.vm_post_handler_runnable(handler_key, runnable, 0, true);

        Some(())
    }

    pub(crate) fn post_delayed_handler_runnable(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };
        let DexValue::Long(delay_millis) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
            return None;
        };

        if high_slot_value != delay_millis {
            return None;
        }

        self.vm_post_handler_runnable(handler_key, runnable, delay_millis, false);

        Some(())
    }

    // cite: frameworks-base Handler.java#removeCallbacks
    // cite: frameworks-base MessageQueue.java#removeMessages
    pub(crate) fn remove_handler_callbacks(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.remove_handler_runnables(&handler_key, Some(&runnable));

        Some(())
    }

    pub(crate) fn post_choreographer_frame_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2
            || !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.store_choreographer_frame_callback(invocation.arguments[1].clone(), 0)
    }

    pub(crate) fn post_delayed_choreographer_frame_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let DexValue::Long(delay_millis) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
            return None;
        };
        if delay_millis != high_slot_value {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.store_choreographer_frame_callback(invocation.arguments[1].clone(), delay_millis)
    }

    pub(crate) fn remove_choreographer_frame_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2
            || !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.vm_remove_choreographer_frame_callback(&invocation.arguments[1]);

        Some(())
    }

    pub(crate) fn post_choreographer_callback(
        &self,
        invocation: &DexInvocation,
        delayed: bool,
    ) -> Option<()> {
        let expected_len = if delayed { 6 } else { 4 };
        if invocation.arguments.len() != expected_len
            || !dex_value_is_object_like(&invocation.arguments[0])
        {
            return None;
        }
        let DexValue::Int(callback_type) = invocation.arguments[1] else {
            return None;
        };
        if !(0..=4).contains(&callback_type) || !dex_value_is_object_like(&invocation.arguments[2])
        {
            return None;
        }
        let delay_millis = if delayed {
            let DexValue::Long(delay_millis) = invocation.arguments[4] else {
                return None;
            };
            let DexValue::Long(high_slot_value) = invocation.arguments[5] else {
                return None;
            };
            if delay_millis != high_slot_value {
                return None;
            }
            delay_millis
        } else {
            0
        };

        // cite: frameworks-base Choreographer.java#postCallback, postCallbackDelayedInternal
        self.post_choreographer_runnable_callback(
            callback_type,
            invocation.arguments[2].clone(),
            invocation.arguments[3].clone(),
            delay_millis,
        );

        Some(())
    }

    pub(crate) fn remove_choreographer_callbacks(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 4 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(callback_type) = invocation.arguments[1] else {
            return None;
        };
        if !(0..=4).contains(&callback_type) {
            return None;
        }

        // cite: frameworks-base Choreographer.java#removeCallbacks, removeCallbacksInternal
        self.remove_choreographer_runnable_callbacks(
            callback_type,
            &invocation.arguments[2],
            &invocation.arguments[3],
        );

        Some(())
    }

    fn store_choreographer_frame_callback(
        &self,
        callback: DexValue,
        delay_millis: i64,
    ) -> Option<()> {
        // cite: frameworks-base Choreographer.java#postFrameCallbackDelayed, postCallbackDelayedInternal
        self.vm_post_choreographer_frame_callback(callback, delay_millis);

        Some(())
    }

    pub(crate) fn handler_obtain_message(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(what) = invocation.arguments[1] else {
            return None;
        };
        let object = match &invocation.arguments[2] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[2].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        let message = self.allocate_object("Landroid/os/Message;".to_owned());
        self.write_stored_instance_field(&message, &message_int_field("what"), DexValue::Int(what));
        self.write_stored_instance_field(&message, &message_object_field("obj"), object);
        self.write_stored_instance_field(
            &message,
            &message_handler_field("target"),
            invocation.arguments[0].clone(),
        );

        Some(message)
    }
}

pub(crate) fn message_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn message_object_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn message_handler_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn atomic_reference_key(value: &DexValue) -> Option<String> {
    match value {
        DexValue::Object(_) | DexValue::Reference(_) => Some(map_identity_key(value)),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

pub(crate) fn atomic_reference_value(value: &DexValue) -> Option<DexValue> {
    match value {
        DexValue::Null | DexValue::Int(0) => Some(DexValue::Null),
        DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_) => Some(value.clone()),
        DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => None,
    }
}

fn normalize_atomic_boolean(value: i32) -> i32 {
    if value == 0 {
        0
    } else {
        1
    }
}

pub(crate) fn atomic_reference_field_updater_parts(
    value: &DexValue,
) -> Option<(String, String, String)> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let payload =
        reference.strip_prefix("Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;:")?;

    let mut parts = payload.splitn(3, ':');
    let target_descriptor = parts.next()?;
    let value_or_field = parts.next();
    let field_name = parts.next();

    if let (Some(value_descriptor), Some(field_name)) = (value_or_field, field_name) {
        return Some((
            target_descriptor.to_owned(),
            value_descriptor.to_owned(),
            field_name.to_owned(),
        ));
    }

    let (target_descriptor, field_name) = payload.rsplit_once('.')?;

    Some((
        target_descriptor.to_owned(),
        "Ljava/lang/Object;".to_owned(),
        field_name.to_owned(),
    ))
}

pub(crate) fn atomic_integer_field_updater_parts(value: &DexValue) -> Option<(String, String)> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let payload =
        reference.strip_prefix("Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;:")?;
    let (target_descriptor, field_name) = payload.rsplit_once(':')?;

    Some((target_descriptor.to_owned(), field_name.to_owned()))
}

pub(crate) fn atomic_long_field_updater_parts(value: &DexValue) -> Option<(String, String)> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let payload =
        reference.strip_prefix("Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;:")?;
    let (target_descriptor, field_name) = payload.rsplit_once(':')?;

    Some((target_descriptor.to_owned(), field_name.to_owned()))
}

pub(crate) fn future_task_callable_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/util/concurrent/Callable;".to_owned(),
        name: "callable".to_owned(),
    }
}

pub(crate) fn future_task_runnable_field() -> DexFieldId {
    // cite: libcore FutureTask.java#FutureTask
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Runnable;".to_owned(),
        name: "runnable".to_owned(),
    }
}

pub(crate) fn future_task_runnable_result_field() -> DexFieldId {
    // cite: libcore Executors.java#callable, RunnableAdapter
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "runnableResult".to_owned(),
    }
}

pub(crate) fn future_task_done_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "done".to_owned(),
    }
}

pub(crate) fn future_task_cancelled_field() -> DexFieldId {
    // cite: libcore FutureTask.java#cancel, isCancelled
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "cancelled".to_owned(),
    }
}

pub(crate) fn future_task_outcome_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "outcome".to_owned(),
    }
}

pub(crate) fn future_task_exception_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "outcomeException".to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn lock_support_unpark(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Null | DexValue::Int(0) => Some(()),
            value if dex_value_is_object_like(value) => {
                self.unpark_thread(value)?;
                Some(())
            }
            _ => None,
        }
    }
}
