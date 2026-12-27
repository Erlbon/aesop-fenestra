use crate::binary_xml::{XmlEvent, XmlStartElement, XmlValue};
use crate::framework::model::{DexPreferenceKind, DexPreferenceSnapshot};
use crate::framework::prelude::*;
use crate::framework::state::{InflatedPreference, XmlParserPosition};

// cite: frameworks-base PreferenceGroup.java#findPreference
const PREFERENCE_KEY_MARKER: &str = ":key/";
const RUNTIME_KEY_PREFIX: &str = "inflated-preference/";

impl dyn FrameworkVm + '_ {
    pub(crate) fn inflate_preferences_from_resource(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<()>> {
        let Some(DexValue::Int(resource_id)) = invocation.arguments.get(1) else {
            return Ok(None);
        };
        let Some(preferences) = self.preferences_from_xml_resource(*resource_id, depth)? else {
            return Ok(None);
        };
        self.framework().app.borrow_mut().inflated_preferences = preferences;

        Ok(Some(()))
    }

    fn preferences_from_xml_resource(
        &self,
        resource_id: i32,
        call_depth: usize,
    ) -> Result<Option<Vec<InflatedPreference>>> {
        if resource_id <= 0 {
            return Err(FenestraError::new(format!(
                "preference XML resource ID must be positive\nresource id: {resource_id}"
            )));
        }
        let Some(apk) = self.cached_apk() else {
            return Ok(None);
        };
        let resource = self
            .resolve_resource_file(resource_id as u32)?
            .ok_or_else(|| preference_resource_error("XML", resource_id as u32))?;
        let events = apk.read_xml_events(&resource.path)?;

        let mut preferences = Vec::new();
        let mut depth = 0usize;
        let mut first = true;

        for (index, event) in events.iter().enumerate() {
            match event {
                XmlEvent::Start(element) => {
                    if first {
                        first = false;
                        depth += 1;
                        continue;
                    }
                    if let Some(mut preference) = self.inflate_preference_element(element, depth)? {
                        if self.load_class(&preference.class_descriptor).is_some() {
                            preference.object = Some(self.new_app_preference(
                                &preference.class_descriptor,
                                resource_id,
                                index,
                                call_depth,
                            )?);
                        }
                        preferences.push(preference);
                    }
                    depth += 1;
                }
                XmlEvent::End(_) => depth = depth.saturating_sub(1),
            }
        }

        Ok(Some(preferences))
    }

    // cite: frameworks-base PreferenceInflater.java#PreferenceInflater
    // cite: frameworks-base GenericInflater.java#createItem, mConstructorSignature
    fn new_app_preference(
        &self,
        class_descriptor: &str,
        resource_id: i32,
        event_index: usize,
        depth: usize,
    ) -> Result<DexValue> {
        let attributes = self
            .resources_get_xml_by_id(resource_id)
            .ok_or_else(|| preference_resource_error("XML", resource_id as u32))?;
        if let Some(parser) = self
            .framework()
            .resources
            .borrow_mut()
            .xml_parsers
            .get_mut(&map_identity_key(&attributes))
        {
            parser.position = XmlParserPosition::Event(event_index);
        }
        self.new_java_object(
            class_descriptor,
            &["Landroid/content/Context;", "Landroid/util/AttributeSet;"],
            &[self.active_context_value(), attributes],
            depth,
        )
    }

    fn inflate_preference_element(
        &self,
        element: &XmlStartElement,
        depth: usize,
    ) -> Result<Option<InflatedPreference>> {
        let class_descriptor = preference_class_descriptor(&element.name);
        let key = self.preference_attribute_string(element, "key")?;
        let title = self
            .preference_attribute_string(element, "title")?
            .unwrap_or_default();
        let summary = self.preference_attribute_string(element, "summary")?;
        let icon_resource_id = match element.attribute("icon").map(|attribute| &attribute.value) {
            Some(XmlValue::Reference(id)) => Some(*id),
            Some(XmlValue::AttributeReference(attr_id)) => {
                self.resolve_preference_icon_attribute(*attr_id)
            }
            _ => None,
        };

        let kind = if element.name.ends_with("PreferenceCategory") {
            DexPreferenceKind::Category
        } else if element.name.ends_with("CheckBoxPreference")
            || element.name.ends_with("SwitchPreference")
        {
            let checked = self
                .preference_stored_value(key.as_deref())
                .and_then(|value| value.parse::<bool>().ok())
                .unwrap_or_else(|| {
                    element
                        .attribute("defaultValue")
                        .and_then(|attribute| attribute.value.as_bool())
                        .unwrap_or(false)
                });
            DexPreferenceKind::Switch { checked }
        } else if element.name.ends_with("ListPreference") {
            let entries = self
                .preference_attribute_string_array(element, "entries")?
                .unwrap_or_default();
            let entry_values = self
                .preference_attribute_string_array(element, "entryValues")?
                .unwrap_or_default();
            let value = match self.preference_stored_value(key.as_deref()) {
                Some(value) => Some(value),
                None => self.preference_attribute_string(element, "defaultValue")?,
            };
            DexPreferenceKind::List {
                value,
                entries,
                entry_values,
            }
        } else {
            DexPreferenceKind::Plain
        };

        Ok(Some(InflatedPreference {
            key,
            title,
            summary,
            icon_resource_id,
            class_descriptor,
            kind,
            depth,
            object: None,
        }))
    }

    fn preference_attribute_string(
        &self,
        element: &XmlStartElement,
        name: &str,
    ) -> Result<Option<String>> {
        let Some(attribute) = element.attribute(name) else {
            return Ok(None);
        };
        match &attribute.value {
            XmlValue::String(value) => Ok(Some(value.clone())),
            XmlValue::Reference(id) => {
                let value = self
                    .resolve_string_resource_text(*id)?
                    .ok_or_else(|| preference_resource_error("string", *id))?;
                Ok(Some(value))
            }
            XmlValue::Integer(value) => Ok(Some(value.to_string())),
            XmlValue::Boolean(value) => Ok(Some(value.to_string())),
            _ => Ok(None),
        }
    }

    fn preference_attribute_string_array(
        &self,
        element: &XmlStartElement,
        name: &str,
    ) -> Result<Option<Vec<String>>> {
        let Some(attribute) = element.attribute(name) else {
            return Ok(None);
        };
        match &attribute.value {
            XmlValue::Reference(id) => {
                let values = self
                    .resolve_text_array_resource(*id)?
                    .ok_or_else(|| preference_resource_error("text array", *id))?;
                let mut strings = Vec::with_capacity(values.len());
                for value in values {
                    let value = value.ok_or_else(|| {
                        FenestraError::new(format!(
                            "preference text array 0x{id:08x} contains a null entry"
                        ))
                    })?;
                    strings.push(value);
                }
                Ok(Some(strings))
            }
            _ => Ok(None),
        }
    }

    fn resolve_preference_icon_attribute(&self, attribute_id: u32) -> Option<u32> {
        let activity = self.active_activity_receiver()?;
        let theme = self.ensure_context_theme(&activity)?;
        match self.resolve_theme_attribute(&theme, attribute_id)? {
            crate::resource_table::ResourcePrimitive::Reference(resource_id) => Some(resource_id),
            _ => None,
        }
    }

    fn preference_stored_value(&self, key: Option<&str>) -> Option<String> {
        self.read_default_shared_preference_string(key?)
    }

    pub(crate) fn preference_find(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let DexValue::String(key) = invocation.arguments.get(1)? else {
            return None;
        };
        let app = self.framework().app.borrow();
        let found = app
            .inflated_preferences
            .iter()
            .find(|preference| preference.key.as_deref() == Some(key.as_ref()));

        Some(found.and_then(preference_value).unwrap_or(DexValue::Null))
    }

    fn preference_key_of(&self, value: &DexValue) -> Option<String> {
        if let Some(key) = preference_reference_key(value) {
            return Some(key);
        }
        self.framework()
            .app
            .borrow()
            .inflated_preferences
            .iter()
            .find(|preference| preference.object.as_ref() == Some(value))?
            .key
            .clone()
    }

    pub(crate) fn preference_set_summary(&self, invocation: &DexInvocation) -> Result<Option<()>> {
        let Some(receiver) = invocation.arguments.first() else {
            return Ok(None);
        };
        let Some(key) = self.preference_key_of(receiver) else {
            return Ok(None);
        };
        let Some(value) = invocation.arguments.get(1) else {
            return Ok(None);
        };
        let summary = match value {
            DexValue::String(value) => Some(value.to_string()),
            DexValue::Null => None,
            DexValue::Int(resource_id) => {
                let resource_id = u32::try_from(*resource_id).map_err(|error| {
                    FenestraError::with_source(
                        format!("Preference summary resource ID is negative: {resource_id}"),
                        error,
                    )
                })?;
                Some(
                    self.resolve_string_resource_text(resource_id)?
                        .ok_or_else(|| preference_resource_error("string", resource_id))?,
                )
            }
            other => self.char_sequence_text(other),
        };
        Ok(self.with_inflated_preference(&key, |preference| preference.summary = summary))
    }

    pub(crate) fn preference_set_title(&self, invocation: &DexInvocation) -> Result<Option<()>> {
        let Some(receiver) = invocation.arguments.first() else {
            return Ok(None);
        };
        let Some(key) = self.preference_key_of(receiver) else {
            return Ok(None);
        };
        let Some(value) = invocation.arguments.get(1) else {
            return Ok(None);
        };
        let title = match value {
            DexValue::String(value) => value.clone(),
            DexValue::Int(resource_id) => {
                let resource_id = u32::try_from(*resource_id).map_err(|error| {
                    FenestraError::with_source(
                        format!("Preference title resource ID is negative: {resource_id}"),
                        error,
                    )
                })?;
                let title = self
                    .resolve_string_resource_text(resource_id)?
                    .ok_or_else(|| preference_resource_error("string", resource_id))?;
                std::rc::Rc::from(title)
            }
            other => {
                let Some(title) = self.char_sequence_text(other) else {
                    return Ok(None);
                };
                std::rc::Rc::from(title)
            }
        };
        Ok(self.with_inflated_preference(&key, |preference| preference.title = title.to_string()))
    }

    pub(crate) fn preference_get_summary(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let key = self.preference_key_of(invocation.arguments.first()?)?;
        let summary = self
            .framework()
            .app
            .borrow()
            .inflated_preferences
            .iter()
            .find(|preference| preference.key.as_deref() == Some(key.as_str()))?
            .summary
            .clone();

        Some(
            summary
                .map(|value| DexValue::String(value.into()))
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn list_preference_get_entry(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let key = self.preference_key_of(invocation.arguments.first()?)?;
        let runtime = self.framework().app.borrow();
        let preference = runtime
            .inflated_preferences
            .iter()
            .find(|preference| preference.key.as_deref() == Some(key.as_str()))?;
        let DexPreferenceKind::List {
            value,
            entries,
            entry_values,
        } = &preference.kind
        else {
            return Some(DexValue::Null);
        };

        let entry = value.as_ref().and_then(|value| {
            entry_values
                .iter()
                .position(|candidate| candidate == value)
                .and_then(|index| entries.get(index))
                .cloned()
        });

        Some(
            entry
                .map(|value| DexValue::String(value.into()))
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn list_preference_get_value(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let key = self.preference_key_of(invocation.arguments.first()?)?;
        let runtime = self.framework().app.borrow();
        let preference = runtime
            .inflated_preferences
            .iter()
            .find(|preference| preference.key.as_deref() == Some(key.as_str()))?;
        let DexPreferenceKind::List { value, .. } = &preference.kind else {
            return Some(DexValue::Null);
        };

        Some(
            value
                .clone()
                .map(|value| DexValue::String(value.into()))
                .unwrap_or(DexValue::Null),
        )
    }

    fn with_inflated_preference(
        &self,
        key: &str,
        update: impl FnOnce(&mut InflatedPreference),
    ) -> Option<()> {
        let mut runtime = self.framework().app.borrow_mut();
        let preference = runtime
            .inflated_preferences
            .iter_mut()
            .find(|preference| preference.key.as_deref() == Some(key))?;
        update(preference);

        Some(())
    }

    // cite: frameworks-base Preference.java#performClick
    pub(crate) fn perform_preference_click(&self, runtime_key: &str) -> Result<i32> {
        let index = runtime_key
            .strip_prefix(RUNTIME_KEY_PREFIX)
            .and_then(|index| index.parse::<usize>().ok());
        let preference = index.and_then(|index| {
            let app = self.framework().app.borrow();
            app.inflated_preferences.get(index).cloned()
        });
        let (Some(index), Some(preference)) = (index, preference) else {
            return Err(FenestraError::new(format!(
                "clicked preference does not exist\nruntime key: {runtime_key}"
            )));
        };
        match preference.kind {
            DexPreferenceKind::Switch { checked } => {
                self.set_preference_checked(index, !checked)?;
            }
            DexPreferenceKind::List { .. } => {
                return Err(FenestraError::new(
                    "a ListPreference cannot show its choices yet\nnext missing primitive: android.preference.ListPreference.showDialog",
                ));
            }
            DexPreferenceKind::Category | DexPreferenceKind::Plain => {}
        }

        let Some(receiver) = preference_value(&preference) else {
            return Ok(1);
        };
        let listener =
            self.read_stored_instance_field(&receiver, &preference_click_listener_field());
        if let Some(listener) = listener.filter(dex_value_is_object_like) {
            self.call_java_method(
                &listener,
                "onPreferenceClick",
                &["Landroid/preference/Preference;"],
                "Z",
                &[receiver],
                0,
            )?;
        }
        Ok(1)
    }

    // cite: frameworks-base TwoStatePreference.java#onClick, setChecked
    // cite: frameworks-base Preference.java#persistBoolean
    pub(crate) fn set_preference_checked(&self, index: usize, checked: bool) -> Result<()> {
        const EDITOR: &str = "Landroid/content/SharedPreferences$Editor;";
        const STRING: &str = "Ljava/lang/String;";
        let key = {
            let mut app = self.framework().app.borrow_mut();
            let preference = &mut app.inflated_preferences[index];
            preference.kind = DexPreferenceKind::Switch { checked };
            preference.key.clone()
        };
        if let (Some(key), Some(store)) = (key, self.default_shared_preferences_reference()) {
            let entry = [
                DexValue::String(key.into()),
                DexValue::Int(i32::from(checked)),
            ];
            let editor = self.call_java_method(&store, "edit", &[], EDITOR, &[], 0)?;
            self.call_java_method(&editor, "putBoolean", &[STRING, "Z"], EDITOR, &entry, 0)?;
            self.call_java_method(&editor, "commit", &[], "Z", &[], 0)?;
        }
        Ok(())
    }

    pub(crate) fn preference_checked(&self, preference: &DexValue) -> Option<(usize, bool)> {
        let key = self.preference_key_of(preference)?;
        let app = self.framework().app.borrow();
        let index = app
            .inflated_preferences
            .iter()
            .position(|preference| preference.key.as_ref() == Some(&key))?;
        match app.inflated_preferences[index].kind {
            DexPreferenceKind::Switch { checked } => Some((index, checked)),
            _ => None,
        }
    }

    pub(crate) fn inflated_preference_snapshot(&self) -> Vec<DexPreferenceSnapshot> {
        self.framework()
            .app
            .borrow()
            .inflated_preferences
            .iter()
            .enumerate()
            .map(|(index, preference)| DexPreferenceSnapshot {
                runtime_key: format!("{RUNTIME_KEY_PREFIX}{index}"),
                key: preference.key.clone(),
                title: preference.title.clone(),
                summary: list_preference_substituted_summary(preference),
                icon_resource_id: preference.icon_resource_id,
                class_descriptor: preference.class_descriptor.clone(),
                kind: preference.kind.clone(),
                depth: preference.depth,
            })
            .collect()
    }
}

pub(crate) fn list_preference_substituted_summary(
    preference: &InflatedPreference,
) -> Option<String> {
    let summary = preference.summary.as_ref()?;
    let DexPreferenceKind::List {
        value,
        entries,
        entry_values,
    } = &preference.kind
    else {
        return Some(summary.clone());
    };

    if !summary.contains("%s") {
        return Some(summary.clone());
    }

    let entry = value
        .as_ref()
        .and_then(|value| entry_values.iter().position(|candidate| candidate == value))
        .and_then(|index| entries.get(index))
        .cloned()
        .unwrap_or_default();

    Some(summary.replacen("%s", &entry, 1))
}

fn preference_resource_error(resource_kind: &str, resource_id: u32) -> FenestraError {
    FenestraError::new(format!(
        "preference {resource_kind} resource 0x{resource_id:08x} was not found"
    ))
}

pub(crate) fn preference_click_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/preference/Preference;".to_owned(),
        type_descriptor: "Landroid/preference/Preference$OnPreferenceClickListener;".to_owned(),
        name: "mOnClickListener".to_owned(),
    }
}

fn preference_value(preference: &InflatedPreference) -> Option<DexValue> {
    preference.object.clone().or_else(|| {
        let key = preference.key.as_ref()?;
        let class_descriptor = &preference.class_descriptor;
        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "{class_descriptor}{PREFERENCE_KEY_MARKER}{key}"
        ))))
    })
}

fn preference_reference_key(value: &DexValue) -> Option<String> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    reference
        .split_once(PREFERENCE_KEY_MARKER)
        .map(|(_, key)| key.to_owned())
}

pub(crate) fn preference_class_descriptor(name: &str) -> String {
    if name.contains('.') {
        return format!("L{};", name.replace('.', "/"));
    }

    format!("Landroid/preference/{name};")
}

#[cfg(test)]
mod tests {
    use crate::framework::prelude::*;

    fn list_preference(value: &str, summary: &str) -> InflatedPreference {
        InflatedPreference {
            key: Some("pref_theme".to_owned()),
            title: "Theme".to_owned(),
            summary: Some(summary.to_owned()),
            icon_resource_id: None,
            class_descriptor: "Landroid/preference/ListPreference;".to_owned(),
            kind: DexPreferenceKind::List {
                value: Some(value.to_owned()),
                entries: vec!["Light".to_owned(), "Dark".to_owned(), "System".to_owned()],
                entry_values: vec!["0".to_owned(), "1".to_owned(), "2".to_owned()],
            },
            depth: 1,
            object: None,
        }
    }

    #[test]
    fn list_preference_summary_substitutes_current_entry_for_percent_s() {
        let preference = list_preference("2", "Current theme: %s");

        assert_eq!(
            list_preference_substituted_summary(&preference),
            Some("Current theme: System".to_owned())
        );
    }

    #[test]
    fn list_preference_summary_without_placeholder_is_unchanged() {
        let preference = list_preference("0", "Choose app theme.");

        assert_eq!(
            list_preference_substituted_summary(&preference),
            Some("Choose app theme.".to_owned())
        );
    }

    #[test]
    fn preference_class_descriptors_map_short_and_custom_names() {
        assert_eq!(
            preference_class_descriptor("CheckBoxPreference"),
            "Landroid/preference/CheckBoxPreference;"
        );
        assert_eq!(
            preference_class_descriptor("org.billthefarmer.currency.AboutPreference"),
            "Lorg/billthefarmer/currency/AboutPreference;"
        );
    }
}
