use std::collections::HashMap;
#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::path::{Path, PathBuf};

use crate::framework::java_calls::{guest, GuestFlow};
use crate::framework::prelude::*;

const SHARED_PREFERENCES_STORE_FILE: &str = "shared_prefs/store.tsv";
const SHARED_PREFERENCES_STORE_HEADER: &str = "aesopfenestra-shared-preferences-v2";
const LEGACY_SHARED_PREFERENCES_STORE_HEADER: &str = "aesopfenestra-shared-preferences-v1";

enum SharedPreferencesStore {
    Guest(crate::guest_filesystem::ResolvedGuestPath),
    #[cfg(test)]
    Host(PathBuf),
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn default_shared_preferences_reference(&self) -> Option<DexValue> {
        let context = self.active_context_value();
        self.default_shared_preferences_reference_for_context(&context)
    }

    pub(crate) fn default_shared_preferences_reference_for_context(
        &self,
        context: &DexValue,
    ) -> Option<DexValue> {
        let package = self.package_name()?;
        self.shared_preferences_reference_for_context(context, &format!("{package}_preferences"))
    }

    pub(crate) fn shared_preferences_reference(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let context = invocation.arguments.first()?;
        if !dex_value_is_object_like(context) {
            return None;
        }
        let DexValue::String(name) = &invocation.arguments[1] else {
            return None;
        };

        self.shared_preferences_reference_for_context(context, name)
    }

    pub(crate) fn shared_preferences_reference_for_context(
        &self,
        context: &DexValue,
        name: &str,
    ) -> Option<DexValue> {
        let storage = self.context_private_storage_kind(context)?;
        // cite: frameworks-base ContextImpl.java#getSharedPreferences, getSharedPreferencesPath, getPreferencesDir, getDataDir
        let _ = self.ensure_private_storage_directory(storage, "shared_prefs");
        let reference_name = shared_preferences_reference_name(storage, name);
        let preferences = DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/content/SharedPreferences;:{reference_name}"
        )));
        self.framework()
            .storage
            .borrow_mut()
            .shared_preferences_storage_kinds
            .insert(map_identity_key(&preferences), storage);

        Some(preferences)
    }

    pub(crate) fn load_persisted_shared_preferences(&self) -> Result<()> {
        let mut entries = HashMap::new();
        let mut storage_kinds = HashMap::new();
        for storage in [
            crate::guest_filesystem::PrivateStorageKind::CredentialProtected,
            crate::guest_filesystem::PrivateStorageKind::DeviceProtected,
        ] {
            let Some(store) = self.shared_preferences_store(storage)? else {
                continue;
            };
            let contents = match store {
                SharedPreferencesStore::Guest(path) => match path.read() {
                    Ok(bytes) => String::from_utf8(bytes).map_err(|error| {
                        FenestraError::with_source(
                            "SharedPreferences store is not valid UTF-8",
                            error,
                        )
                    })?,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        return Err(FenestraError::with_source(
                            "failed to read SharedPreferences store",
                            error,
                        ));
                    }
                },
                #[cfg(test)]
                SharedPreferencesStore::Host(path) => {
                    if !path.exists() {
                        continue;
                    }
                    fs::read_to_string(&path).map_err(|error| {
                        FenestraError::with_source(
                            format!(
                                "failed to read SharedPreferences store `{}`",
                                path.display()
                            ),
                            error,
                        )
                    })?
                }
            };
            let legacy_store = contents
                .lines()
                .next()
                .is_some_and(|header| header == LEGACY_SHARED_PREFERENCES_STORE_HEADER);
            let stored_entries = parse_shared_preferences_store(&contents)
                .into_iter()
                .map(|((preferences, key), value)| {
                    (
                        (
                            if legacy_store {
                                normalize_legacy_shared_preferences_key(storage, &preferences)
                            } else {
                                preferences
                            },
                            key,
                        ),
                        value,
                    )
                })
                .collect::<HashMap<_, _>>();
            for ((preferences, _), _) in &stored_entries {
                storage_kinds.insert(preferences.clone(), storage);
            }
            entries.extend(stored_entries);
        }

        let mut runtime = self.framework().storage.borrow_mut();
        runtime.shared_preferences_entries = entries;
        runtime.shared_preferences_storage_kinds = storage_kinds;

        Ok(())
    }

    pub(crate) fn read_default_shared_preference_string(&self, key: &str) -> Option<String> {
        let preferences = self.default_shared_preferences_reference()?;
        let entry_key = (map_identity_key(&preferences), key.to_owned());
        match self
            .framework()
            .storage
            .borrow()
            .shared_preferences_entries
            .get(&entry_key)
        {
            Some(DexValue::String(value)) => Some(value.to_string()),
            Some(DexValue::Int(value)) => Some(value.to_string()),
            Some(DexValue::Reference(value)) if value.as_ref() == BOXED_TRUE => {
                Some("true".to_owned())
            }
            Some(DexValue::Reference(value)) if value.as_ref() == BOXED_FALSE => {
                Some("false".to_owned())
            }
            _ => None,
        }
    }

    pub(crate) fn shared_preferences_contains(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let key =
            self.shared_preferences_entry_key(&invocation.arguments[0], &invocation.arguments[1])?;

        Some(i32::from(
            self.framework()
                .storage
                .borrow()
                .shared_preferences_entries
                .contains_key(&key),
        ))
    }

    pub(crate) fn shared_preferences_edit(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        if !matches!(
            invocation.arguments[0],
            DexValue::Object(_) | DexValue::Reference(_)
        ) {
            return None;
        }

        let preferences_key = map_identity_key(&invocation.arguments[0]);
        if !self
            .framework()
            .storage
            .borrow()
            .shared_preferences_storage_kinds
            .contains_key(&preferences_key)
        {
            return None;
        }
        let id = self.alloc_object_id();
        let editor = DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/content/SharedPreferences$Editor;:{id}"
        )));
        let editor_key = map_identity_key(&editor);

        self.framework()
            .storage
            .borrow_mut()
            .shared_preferences_editors
            .insert(
                editor_key,
                SharedPreferencesEditorState {
                    preferences_key,
                    clear_first: false,
                    changes: Vec::new(),
                },
            );

        Some(editor)
    }

    pub(crate) fn shared_preferences_get_boolean(&self, invocation: &DexInvocation) -> Option<i32> {
        let key =
            self.shared_preferences_entry_key(&invocation.arguments[0], &invocation.arguments[1])?;

        match self
            .framework()
            .storage
            .borrow()
            .shared_preferences_entries
            .get(&key)
        {
            Some(DexValue::Int(value)) => Some(*value),
            Some(DexValue::Reference(value)) if value.as_ref() == BOXED_TRUE => Some(1),
            Some(DexValue::Reference(value)) if value.as_ref() == BOXED_FALSE => Some(0),
            _ => shared_preferences_default_boolean(invocation),
        }
    }

    pub(crate) fn shared_preferences_get_string(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let key =
            self.shared_preferences_entry_key(&invocation.arguments[0], &invocation.arguments[1])?;

        if let Some(value) = self
            .framework()
            .storage
            .borrow()
            .shared_preferences_entries
            .get(&key)
        {
            return match value {
                DexValue::String(value) => Some(DexValue::String(value.clone())),
                DexValue::Null => Some(DexValue::Null),
                DexValue::Uninitialized
                | DexValue::Int(_)
                | DexValue::Long(_)
                | DexValue::Float(_)
                | DexValue::Object(_)
                | DexValue::Reference(_) => None,
            };
        }

        shared_preferences_default_string(invocation)
    }

    // cite: frameworks-base SharedPreferencesImpl.java#getStringSet
    pub(crate) fn shared_preferences_get_string_set(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        let Some(key) =
            self.shared_preferences_entry_key(&invocation.arguments[0], &invocation.arguments[1])
        else {
            return Ok(None);
        };
        let stored = self
            .framework()
            .storage
            .borrow()
            .shared_preferences_entries
            .get(&key)
            .cloned();
        match stored {
            None | Some(DexValue::Null) => Ok(invocation.arguments.get(2).cloned()),
            Some(value) => match stored_string_set(&value) {
                Some(elements) => self.new_string_set(elements, depth).map(Some),
                None => Ok(None),
            },
        }
    }

    pub(crate) fn new_string_set(&self, elements: Vec<String>, depth: usize) -> Result<DexValue> {
        let values = elements
            .into_iter()
            .map(|element| DexValue::String(element.into()))
            .collect();
        self.new_java_collection("Ljava/util/HashSet;", values, depth)
    }

    // cite: frameworks-base SharedPreferencesImpl.java#putStringSet
    pub(crate) fn shared_preferences_editor_put_string_set(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<GuestFlow<Option<DexValue>>> {
        let Some(set) = invocation.arguments.get(2) else {
            return Ok(Ok(None));
        };
        let value = if matches!(set, DexValue::Null) {
            DexValue::Null
        } else {
            let mut encoded = Vec::new();
            for element in guest!(self.java_collection_values(set, depth)) {
                let Some(text) = self.string_text(&element) else {
                    return Ok(Ok(None));
                };
                encoded.push(encode_hex(&text));
            }
            DexValue::Reference(format!("{STRING_SET_PREFIX}{}", encoded.join(",")).into())
        };
        Ok(Ok(
            self.write_shared_preferences_editor_value(invocation, value)
        ))
    }

    pub(crate) fn shared_preferences_get_int(&self, invocation: &DexInvocation) -> Option<i32> {
        let key =
            self.shared_preferences_entry_key(&invocation.arguments[0], &invocation.arguments[1])?;

        if let Some(DexValue::Int(value)) = self
            .framework()
            .storage
            .borrow()
            .shared_preferences_entries
            .get(&key)
        {
            return Some(*value);
        }

        shared_preferences_default_int(invocation)
    }

    pub(crate) fn shared_preferences_get_long(&self, invocation: &DexInvocation) -> Option<i64> {
        let key =
            self.shared_preferences_entry_key(&invocation.arguments[0], &invocation.arguments[1])?;

        if let Some(DexValue::Long(value)) = self
            .framework()
            .storage
            .borrow()
            .shared_preferences_entries
            .get(&key)
        {
            return Some(*value);
        }

        shared_preferences_default_long(invocation)
    }

    // cite: frameworks-base SharedPreferencesImpl.java#putBoolean
    pub(crate) fn shared_preferences_editor_put_boolean(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[2] else {
            return None;
        };
        let boxed = if value == 0 { BOXED_FALSE } else { BOXED_TRUE };

        self.write_shared_preferences_editor_value(invocation, DexValue::Reference(boxed.into()))
    }

    pub(crate) fn shared_preferences_editor_put_string(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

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

        self.write_shared_preferences_editor_value(invocation, value)
    }

    pub(crate) fn shared_preferences_editor_put_int(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[2] else {
            return None;
        };

        self.write_shared_preferences_editor_value(invocation, DexValue::Int(value))
    }

    pub(crate) fn shared_preferences_editor_put_long(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 4 {
            return None;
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

        self.write_shared_preferences_editor_value(invocation, DexValue::Long(value))
    }

    pub(crate) fn write_shared_preferences_editor_value(
        &self,
        invocation: &DexInvocation,
        value: DexValue,
    ) -> Option<DexValue> {
        let key = shared_preferences_editor_key(&invocation.arguments[1])?;
        let editor = invocation.arguments[0].clone();
        let editor_key = map_identity_key(&editor);

        self.framework()
            .storage
            .borrow_mut()
            .shared_preferences_editors
            .get_mut(&editor_key)?
            .changes
            .push(SharedPreferencesEditorChange::Put { key, value });

        Some(editor)
    }

    pub(crate) fn shared_preferences_editor_remove(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let key = shared_preferences_editor_key(&invocation.arguments[1])?;
        let editor = invocation.arguments[0].clone();
        let editor_key = map_identity_key(&editor);

        self.framework()
            .storage
            .borrow_mut()
            .shared_preferences_editors
            .get_mut(&editor_key)?
            .changes
            .push(SharedPreferencesEditorChange::Remove { key });

        Some(editor)
    }

    pub(crate) fn shared_preferences_editor_clear(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let editor = invocation.arguments[0].clone();
        let editor_key = map_identity_key(&editor);

        self.framework()
            .storage
            .borrow_mut()
            .shared_preferences_editors
            .get_mut(&editor_key)?
            .clear_first = true;

        Some(editor)
    }

    pub(crate) fn shared_preferences_editor_apply(&self, invocation: &DexInvocation) -> Option<()> {
        let _persisted = self.apply_shared_preferences_editor(invocation)?;

        Some(())
    }

    pub(crate) fn shared_preferences_editor_commit(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        Some(i32::from(self.apply_shared_preferences_editor(invocation)?))
    }

    fn apply_shared_preferences_editor(&self, invocation: &DexInvocation) -> Option<bool> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let editor_key = map_identity_key(&invocation.arguments[0]);
        let state = self.take_shared_preferences_editor_state(&editor_key)?;
        let entries = {
            let mut runtime = self.framework().storage.borrow_mut();

            if state.clear_first {
                runtime
                    .shared_preferences_entries
                    .retain(|(preferences_key, _key), _value| {
                        preferences_key != &state.preferences_key
                    });
            }

            for change in state.changes {
                match change {
                    SharedPreferencesEditorChange::Put { key, value } => {
                        runtime
                            .shared_preferences_entries
                            .insert((state.preferences_key.clone(), key), value);
                    }
                    SharedPreferencesEditorChange::Remove { key } => {
                        runtime
                            .shared_preferences_entries
                            .remove(&(state.preferences_key.clone(), key));
                    }
                }
            }

            runtime.shared_preferences_entries.clone()
        };

        Some(self.persist_shared_preferences_entries(&entries))
    }

    fn take_shared_preferences_editor_state(
        &self,
        editor_key: &str,
    ) -> Option<SharedPreferencesEditorState> {
        let mut runtime = self.framework().storage.borrow_mut();
        let state = runtime.shared_preferences_editors.get_mut(editor_key)?;
        let applied = state.clone();

        state.clear_first = false;
        state.changes.clear();

        Some(applied)
    }

    fn persist_shared_preferences_entries(
        &self,
        entries: &HashMap<(String, String), DexValue>,
    ) -> bool {
        let storage_kinds = self
            .framework()
            .storage
            .borrow()
            .shared_preferences_storage_kinds
            .clone();
        if entries
            .keys()
            .any(|(preferences, _)| !storage_kinds.contains_key(preferences))
        {
            return false;
        }
        let credential_entries = entries
            .iter()
            .filter(|((preferences, _), _)| {
                storage_kinds.get(preferences).copied()
                    == Some(crate::guest_filesystem::PrivateStorageKind::CredentialProtected)
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<HashMap<_, _>>();
        let device_entries = entries
            .iter()
            .filter(|((preferences, _), _)| {
                storage_kinds.get(preferences).copied()
                    == Some(crate::guest_filesystem::PrivateStorageKind::DeviceProtected)
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<HashMap<_, _>>();

        let credential_persisted = self.persist_shared_preferences_store(
            crate::guest_filesystem::PrivateStorageKind::CredentialProtected,
            &credential_entries,
        );
        let device_storage_available = self.guest_filesystem().is_some();
        #[cfg(test)]
        let device_storage_available =
            device_storage_available || self.app_device_data_dir().is_some();
        let device_persisted = if device_storage_available {
            self.persist_shared_preferences_store(
                crate::guest_filesystem::PrivateStorageKind::DeviceProtected,
                &device_entries,
            )
        } else {
            device_entries.is_empty()
        };

        credential_persisted && device_persisted
    }

    fn persist_shared_preferences_store(
        &self,
        storage: crate::guest_filesystem::PrivateStorageKind,
        entries: &HashMap<(String, String), DexValue>,
    ) -> bool {
        let Ok(Some(store)) = self.shared_preferences_store(storage) else {
            return false;
        };
        let contents = serialize_shared_preferences_store(entries);
        match store {
            SharedPreferencesStore::Guest(path) => path.atomic_replace(contents.as_bytes()).is_ok(),
            #[cfg(test)]
            SharedPreferencesStore::Host(path) => {
                persist_host_shared_preferences_store(&path, contents.as_bytes())
            }
        }
    }

    fn shared_preferences_store(
        &self,
        storage: crate::guest_filesystem::PrivateStorageKind,
    ) -> Result<Option<SharedPreferencesStore>> {
        if let Some(filesystem) = self.guest_filesystem() {
            let _ = self.ensure_private_storage_directory(storage, "shared_prefs");
            let guest_path = filesystem.private_guest_path(storage, SHARED_PREFERENCES_STORE_FILE);
            let resolved = filesystem.resolve(
                &guest_path,
                crate::external_storage::ExternalStorageAccess::Write,
                self.external_storage_policy(),
            )?;
            return Ok(Some(SharedPreferencesStore::Guest(resolved)));
        }

        #[cfg(test)]
        {
            let data_dir = match storage {
                crate::guest_filesystem::PrivateStorageKind::CredentialProtected => {
                    self.test_app_data_dir()
                }
                crate::guest_filesystem::PrivateStorageKind::DeviceProtected => {
                    self.app_device_data_dir()
                }
            };
            return Ok(data_dir
                .map(|path| SharedPreferencesStore::Host(shared_preferences_store_path(path))));
        }

        #[cfg(not(test))]
        Ok(None)
    }
}

#[cfg(test)]
fn persist_host_shared_preferences_store(store_path: &Path, contents: &[u8]) -> bool {
    let Some(parent) = store_path.parent() else {
        return false;
    };

    if fs::create_dir_all(parent).is_err() {
        return false;
    }

    let temp_path = store_path.with_extension("tmp");

    if fs::write(&temp_path, contents).is_err() {
        return false;
    }

    replace_shared_preferences_store(&temp_path, store_path)
}

fn shared_preferences_reference_name(
    storage: crate::guest_filesystem::PrivateStorageKind,
    name: &str,
) -> String {
    let domain = match storage {
        crate::guest_filesystem::PrivateStorageKind::CredentialProtected => "ce",
        crate::guest_filesystem::PrivateStorageKind::DeviceProtected => "de",
    };
    let encoded_name = name
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("{domain}:{encoded_name}")
}

fn normalize_legacy_shared_preferences_key(
    storage: crate::guest_filesystem::PrivateStorageKind,
    preferences: &str,
) -> String {
    const PREFIX: &str = "reference:Landroid/content/SharedPreferences;:";
    let Some(name) = preferences.strip_prefix(PREFIX) else {
        return preferences.to_owned();
    };
    format!(
        "{PREFIX}{}",
        shared_preferences_reference_name(storage, name)
    )
}

impl dyn FrameworkVm + '_ {
    fn shared_preferences_entry_key(
        &self,
        preferences: &DexValue,
        key: &DexValue,
    ) -> Option<(String, String)> {
        let preferences_key = map_identity_key(preferences);
        if !self
            .framework()
            .storage
            .borrow()
            .shared_preferences_storage_kinds
            .contains_key(&preferences_key)
        {
            return None;
        }
        let DexValue::String(key) = key else {
            return None;
        };

        Some((preferences_key, key.clone().to_string()))
    }
}

pub(crate) fn shared_preferences_editor_key(key: &DexValue) -> Option<String> {
    let DexValue::String(key) = key else {
        return None;
    };

    Some(key.clone().to_string())
}

pub(crate) fn shared_preferences_default_boolean(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    let DexValue::Int(default_value) = invocation.arguments[2] else {
        return None;
    };

    Some(default_value)
}

pub(crate) fn shared_preferences_default_string(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    match &invocation.arguments[2] {
        DexValue::String(value) => Some(DexValue::String(value.clone())),
        DexValue::Null => Some(DexValue::Null),
        DexValue::Int(0) => Some(DexValue::Null),
        DexValue::Uninitialized
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => None,
        DexValue::Int(_) => None,
    }
}

pub(crate) fn shared_preferences_default_int(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    let DexValue::Int(default_value) = invocation.arguments[2] else {
        return None;
    };

    Some(default_value)
}

pub(crate) fn shared_preferences_default_long(invocation: &DexInvocation) -> Option<i64> {
    if invocation.arguments.len() != 4 {
        return None;
    }

    let DexValue::Long(default_value) = invocation.arguments[2] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
        return None;
    };

    if default_value != high_slot_value {
        return None;
    }

    Some(default_value)
}

#[cfg(test)]
fn shared_preferences_store_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join(SHARED_PREFERENCES_STORE_FILE)
}

const STRING_SET_PREFIX: &str = "shared-preferences-string-set:";
const BOXED_TRUE: &str = "Ljava/lang/Boolean;:true";
const BOXED_FALSE: &str = "Ljava/lang/Boolean;:false";

pub(crate) fn stored_string_set(value: &DexValue) -> Option<Vec<String>> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    reference
        .strip_prefix(STRING_SET_PREFIX)?
        .split(',')
        .filter(|element| !element.is_empty())
        .map(decode_hex_string)
        .collect()
}

fn serialize_shared_preferences_store(entries: &HashMap<(String, String), DexValue>) -> String {
    let mut lines = Vec::new();
    lines.push(SHARED_PREFERENCES_STORE_HEADER.to_owned());

    let mut entries = entries.iter().collect::<Vec<_>>();
    entries.sort_by(|left, right| left.0.cmp(right.0));

    for ((preferences_key, key), value) in entries {
        if let Some((kind, encoded_value)) = encode_shared_preferences_value(value) {
            lines.push(format!(
                "{}\t{}\t{}\t{}",
                encode_hex(preferences_key),
                encode_hex(key),
                kind,
                encoded_value
            ));
        }
    }

    lines.push(String::new());
    lines.join("\n")
}

fn parse_shared_preferences_store(contents: &str) -> HashMap<(String, String), DexValue> {
    let mut entries = HashMap::new();
    let mut lines = contents.lines();

    if !matches!(
        lines.next(),
        Some(SHARED_PREFERENCES_STORE_HEADER | LEGACY_SHARED_PREFERENCES_STORE_HEADER)
    ) {
        return entries;
    }

    for line in lines {
        if line.is_empty() {
            continue;
        }

        let parts = line.split('\t').collect::<Vec<_>>();
        if parts.len() != 4 {
            continue;
        }

        let Some(preferences_key) = decode_hex_string(parts[0]) else {
            continue;
        };
        let Some(key) = decode_hex_string(parts[1]) else {
            continue;
        };
        let Some(value) = decode_shared_preferences_value(parts[2], parts[3]) else {
            continue;
        };

        entries.insert((preferences_key, key), value);
    }

    entries
}

fn encode_shared_preferences_value(value: &DexValue) -> Option<(&'static str, String)> {
    match value {
        DexValue::Int(value) => Some(("int", value.to_string())),
        DexValue::Long(value) => Some(("long", value.to_string())),
        DexValue::String(value) => Some(("string", encode_hex(value))),
        DexValue::Null => Some(("null", String::new())),
        DexValue::Reference(reference) if reference.as_ref() == BOXED_TRUE => {
            Some(("boolean", "true".to_owned()))
        }
        DexValue::Reference(reference) if reference.as_ref() == BOXED_FALSE => {
            Some(("boolean", "false".to_owned()))
        }
        DexValue::Reference(reference) => reference
            .strip_prefix(STRING_SET_PREFIX)
            .map(|encoded| ("string_set", encoded.to_owned())),
        DexValue::Uninitialized | DexValue::Float(_) | DexValue::Object(_) => None,
    }
}

fn decode_shared_preferences_value(kind: &str, encoded_value: &str) -> Option<DexValue> {
    match kind {
        "int" => encoded_value.parse::<i32>().ok().map(DexValue::Int),
        "boolean" => match encoded_value {
            "true" => Some(DexValue::Reference(BOXED_TRUE.into())),
            "false" => Some(DexValue::Reference(BOXED_FALSE.into())),
            _ => None,
        },
        "long" => encoded_value.parse::<i64>().ok().map(DexValue::Long),
        "string" => decode_hex_string(encoded_value).map(|value| DexValue::String(value.into())),
        "null" => Some(DexValue::Null),
        "string_set" => Some(DexValue::Reference(
            format!("{STRING_SET_PREFIX}{encoded_value}").into(),
        )),
        _ => None,
    }
}

fn encode_hex(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(value.len() * 2);

    for byte in value.as_bytes() {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }

    encoded
}

fn decode_hex_string(value: &str) -> Option<String> {
    if value.len() % 2 != 0 {
        return None;
    }

    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let high = decode_hex_nibble(pair[0])?;
        let low = decode_hex_nibble(pair[1])?;
        bytes.push((high << 4) | low);
    }

    String::from_utf8(bytes).ok()
}

fn decode_hex_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
fn replace_shared_preferences_store(source: &Path, destination: &Path) -> bool {
    if fs::rename(source, destination).is_ok() {
        return true;
    }

    if destination.exists() && fs::remove_file(destination).is_err() {
        return false;
    }

    fs::rename(source, destination).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base SharedPreferencesImpl.java#putStringSet, getStringSet
    #[test]
    fn string_sets_survive_the_store_round_trip_aosp_shared_preferences_impl() {
        let elements = format!("{},{}", encode_hex("a,b"), encode_hex("video"));
        let value = decode_shared_preferences_value("string_set", &elements).unwrap();
        assert_eq!(
            encode_shared_preferences_value(&value),
            Some(("string_set", elements))
        );
        assert_eq!(
            stored_string_set(&value),
            Some(vec!["a,b".to_owned(), "video".to_owned()])
        );
    }
}
