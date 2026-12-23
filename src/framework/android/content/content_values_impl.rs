use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn write_content_values_string(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let values_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = match &invocation.arguments[2] {
            DexValue::String(value) => DexValue::String(value.clone()),
            DexValue::Null => DexValue::Null,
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
            .content_values_entries
            .insert((values_key, entry_key.clone().to_string()), value);

        Some(())
    }

    pub(crate) fn write_content_values_long(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let values_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = match &invocation.arguments[2] {
            DexValue::Reference(reference) => {
                DexValue::Long(boxed_long_reference_value(reference)?)
            }
            DexValue::Null => DexValue::Null,
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_) => return None,
        };

        self.framework()
            .collections
            .borrow_mut()
            .content_values_entries
            .insert((values_key, entry_key.clone().to_string()), value);

        Some(())
    }
}
