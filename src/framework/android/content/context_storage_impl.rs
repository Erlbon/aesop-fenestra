use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn context_private_storage_kind(
        &self,
        context: &DexValue,
    ) -> Option<crate::guest_filesystem::PrivateStorageKind> {
        let mut current = context.clone();
        let mut visited = std::collections::HashSet::new();
        loop {
            let key = map_identity_key(&current);
            if !visited.insert(key.clone()) {
                break;
            }
            if let Some(storage) = self
                .framework()
                .storage
                .borrow()
                .context_storage_kinds
                .get(&key)
                .copied()
            {
                return Some(storage);
            }
            // cite: frameworks-base ContextWrapper.java#getDataDir, getFilesDir, getCacheDir, createDeviceProtectedStorageContext, isDeviceProtectedStorage
            let Some(base) =
                self.read_stored_instance_field(&current, &context_wrapper_base_field())
            else {
                break;
            };
            if !dex_value_is_object_like(&base) {
                break;
            }
            current = base;
        }

        let current_key = map_identity_key(&current);
        let runtime = self.framework().app.borrow();
        let is_application = runtime
            .application_instance
            .as_ref()
            .is_some_and(|application| map_identity_key(application) == current_key);
        let is_activity = runtime
            .activity_stack
            .iter()
            .any(|activity| map_identity_key(&activity.receiver) == current_key);
        drop(runtime);
        let is_bootstrap_application = map_identity_key(&self.application_value()) == current_key;
        let is_bootstrap_context = current_key == "reference:Landroid/content/Context;.bootstrap";

        // cite: frameworks-base ContextImpl.java#ContextImpl, createAppContext
        (is_application || is_activity || is_bootstrap_application || is_bootstrap_context)
            .then_some(self.default_private_storage())
    }

    pub(crate) fn create_private_storage_context(
        &self,
        source: &DexValue,
        storage: crate::guest_filesystem::PrivateStorageKind,
    ) -> Option<DexValue> {
        self.context_private_storage_kind(source)?;
        // cite: frameworks-base ContextImpl.java#createDeviceProtectedStorageContext, createCredentialProtectedStorageContext
        let context = self.allocate_object("Landroid/app/ContextImpl;".to_owned());
        self.framework()
            .storage
            .borrow_mut()
            .context_storage_kinds
            .insert(map_identity_key(&context), storage);

        Some(context)
    }

    pub(crate) fn context_is_private_storage(
        &self,
        context: &DexValue,
        storage: crate::guest_filesystem::PrivateStorageKind,
    ) -> Option<i32> {
        // cite: frameworks-base ContextImpl.java#isDeviceProtectedStorage, isCredentialProtectedStorage
        Some(i32::from(
            self.context_private_storage_kind(context)? == storage,
        ))
    }

    // cite: frameworks-base ContextImpl.java#checkPermission, checkSelfPermission
    pub(crate) fn context_check_permission(&self, invocation: &DexInvocation) -> Option<i32> {
        let DexValue::String(permission) = invocation.arguments.get(1)? else {
            return None;
        };
        let storage_permission = self
            .external_storage_policy()
            .permission_granted(permission);
        if storage_permission.is_some()
            && invocation.arguments.get(2)? != &DexValue::Int(BOOTSTRAP_PROCESS_ID)
        {
            return None;
        }
        if storage_permission.is_some()
            && invocation.arguments.get(3)? != &DexValue::Int(self.process_uid())
        {
            return None;
        }
        Some(
            storage_permission.map_or(ANDROID_PERMISSION_GRANTED, |granted| {
                if granted {
                    ANDROID_PERMISSION_GRANTED
                } else {
                    ANDROID_PERMISSION_DENIED
                }
            }),
        )
    }

    // cite: frameworks-base ContextImpl.java#checkSelfPermission
    pub(crate) fn context_check_self_permission(&self, invocation: &DexInvocation) -> Option<i32> {
        let DexValue::String(permission) = invocation.arguments.get(1)? else {
            return None;
        };
        let storage_permission = self
            .external_storage_policy()
            .permission_granted(permission);
        Some(
            storage_permission.map_or(ANDROID_PERMISSION_GRANTED, |granted| {
                if granted {
                    ANDROID_PERMISSION_GRANTED
                } else {
                    ANDROID_PERMISSION_DENIED
                }
            }),
        )
    }

    // cite: frameworks-base ContextImpl.java#getDataDir
    pub(crate) fn context_data_dir_file(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let context = context_receiver(invocation)?;
        let storage = self.context_private_storage_kind(context)?;
        let path = self
            .guest_filesystem()
            .as_ref()?
            .private_guest_path(storage, "");
        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/io/File;:{path}"
        ))))
    }

    // cite: frameworks-base ContextImpl.java#getFilesDir, getNoBackupFilesDir, getCacheDir, getCodeCacheDir, getDataDir
    pub(crate) fn context_private_directory_file(
        &self,
        invocation: &DexInvocation,
        child: &str,
    ) -> Option<DexValue> {
        let context = context_receiver(invocation)?;
        let path = self.ensure_context_private_directory(context, child)?;
        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/io/File;:{path}"
        ))))
    }

    // cite: frameworks-base ContextImpl.java#getExternalFilesDirs
    // cite: frameworks-base Environment.java#buildExternalStorageAppFilesDirs, buildPaths
    pub(crate) fn context_external_files_dirs(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let _context = context_receiver(invocation)?;
        match &invocation.arguments[1] {
            DexValue::String(type_name) => {
                self.build_external_files_dirs_array(Some(type_name.as_ref()))
            }
            DexValue::Null | DexValue::Int(0) => self.build_external_files_dirs_array(None),
            _ => None,
        }
    }

    fn build_external_files_dirs_array(&self, type_name: Option<&str>) -> Option<DexValue> {
        let package_name = self.package_name()?;
        let mut guest_path = format!(
            "{}/Android/data/{package_name}/files",
            crate::external_storage::GUEST_PRIMARY_EXTERNAL_ROOT
        );
        if let Some(type_name) = type_name {
            guest_path.push('/');
            guest_path.push_str(type_name);
        }

        if let Some(filesystem) = self.guest_filesystem() {
            if let Ok(resolved) = filesystem.resolve(
                &guest_path,
                crate::external_storage::ExternalStorageAccess::Write,
                self.external_storage_policy(),
            ) {
                let _ = resolved.mkdir_all();
            }
        }

        Some(self.allocate_filled_array(
            "[Ljava/io/File;".to_owned(),
            vec![DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/io/File;:{guest_path}"
            )))],
        ))
    }

    // cite: frameworks-base ContextImpl.java#deleteFile, makeFilename, getFilesDir
    pub(crate) fn context_delete_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let context = context_receiver(invocation)?;
        let DexValue::String(name) = &invocation.arguments[1] else {
            return None;
        };
        if name.contains('/') {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        }
        let directory = self.ensure_context_private_directory(context, "files")?;
        let file = DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/io/File;:{directory}/{name}"
        )));
        let delete_invocation = DexInvocation {
            arguments: smallvec::smallvec![file],
            ..invocation.clone()
        };
        self.file_delete(&delete_invocation)
            .map(DexExecutionResult::Int)
    }

    // cite: frameworks-base ContextImpl.java#openFileInput, makeFilename, getFilesDir
    pub(crate) fn context_open_file_input(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let context = context_receiver(invocation)?;
        let DexValue::String(name) = &invocation.arguments[1] else {
            return None;
        };
        if name.contains('/') {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        }
        let directory = self.ensure_context_private_directory(context, "files")?;
        let stream = self.allocate_object("Ljava/io/FileInputStream;".to_owned());
        let open_invocation = DexInvocation {
            arguments: smallvec::smallvec![
                stream.clone(),
                DexValue::String(std::rc::Rc::from(format!("{directory}/{name}")))
            ],
            ..invocation.clone()
        };
        Some(
            match self.initialize_file_input_stream_from_file(&open_invocation)? {
                DexExecutionResult::Void => DexExecutionResult::Value(stream),
                thrown => thrown,
            },
        )
    }

    pub(crate) fn context_database_path_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let context = context_receiver(invocation)?;
        let storage = self.context_private_storage_kind(context)?;

        let DexValue::String(name) = &invocation.arguments[1] else {
            return None;
        };
        if name.is_empty() {
            return Some(DexExecutionResult::Throw(self.allocate_object(
                "Ljava/lang/StringIndexOutOfBoundsException;".to_owned(),
            )));
        }
        let _ = self.guest_filesystem()?;

        // cite: frameworks-base ContextImpl.java#getDatabasePath, getDatabasesDir, makeFilename
        let path = match self.resolve_database_guest_path(storage, name) {
            Ok(Some(path)) => path,
            Ok(None) => return None,
            Err(()) => {
                return Some(DexExecutionResult::Throw(
                    self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
                ));
            }
        };

        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!("Ljava/io/File;:{path}")),
        )))
    }

    // cite: frameworks-base ContextImpl.java#getDatabasePath, getDatabasesDir, makeFilename
    pub(crate) fn resolve_database_guest_path(
        &self,
        storage: crate::guest_filesystem::PrivateStorageKind,
        name: &str,
    ) -> std::result::Result<Option<String>, ()> {
        if name.starts_with('/') {
            let path = crate::guest_filesystem::normalize_guest_file_path(name);
            self.try_create_absolute_database_parent(&path);
            return Ok(Some(path));
        }
        if name.contains('/') {
            return Err(());
        }
        let Some(database_dir) = self.ensure_private_storage_directory(storage, "databases") else {
            return Ok(None);
        };
        Ok(Some(format!("{database_dir}/{name}")))
    }

    // cite: frameworks-base ApplicationPackageManager.java#checkPermission
    // cite: frameworks-base PermissionManager.java#checkPackageNamePermission
    pub(crate) fn package_manager_check_permission(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let DexValue::String(permission) = &invocation.arguments[1] else {
            return None;
        };
        let DexValue::String(package_name) = &invocation.arguments[2] else {
            return None;
        };

        if package_name.as_ref() != self.bootstrap_process_name() {
            return Some(ANDROID_PERMISSION_DENIED);
        }

        let granted = self
            .external_storage_policy()
            .permission_granted(permission)
            .unwrap_or(true);

        Some(if granted {
            ANDROID_PERMISSION_GRANTED
        } else {
            ANDROID_PERMISSION_DENIED
        })
    }

    // cite: frameworks-base ContextImpl.java#getSharedPreferencesPath, getPreferencesDir, makeFilename
    pub(crate) fn context_shared_preferences_path_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let context = context_receiver(invocation)?;
        let DexValue::String(name) = &invocation.arguments[1] else {
            return None;
        };
        if name.contains('/') {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        }
        let directory = self.ensure_context_private_directory(context, "shared_prefs")?;
        let path = format!("{directory}/{name}.xml");

        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!("Ljava/io/File;:{path}")),
        )))
    }

    pub(crate) fn ensure_private_storage_directory(
        &self,
        storage: crate::guest_filesystem::PrivateStorageKind,
        child: &str,
    ) -> Option<String> {
        let filesystem = self.guest_filesystem()?;
        let guest_path = filesystem.private_guest_path(storage, child);
        if let Ok(path) = filesystem.resolve(
            &guest_path,
            crate::external_storage::ExternalStorageAccess::Write,
            self.external_storage_policy(),
        ) {
            let _ = path.mkdir_all();
        }

        Some(guest_path)
    }

    fn ensure_context_private_directory(&self, context: &DexValue, child: &str) -> Option<String> {
        let storage = self.context_private_storage_kind(context)?;
        self.ensure_private_storage_directory(storage, child)
    }

    fn try_create_absolute_database_parent(&self, guest_path: &str) {
        let Some((parent, _)) = guest_path.rsplit_once('/') else {
            return;
        };
        let parent = if parent.is_empty() { "/" } else { parent };
        let Some(filesystem) = self.guest_filesystem() else {
            return;
        };
        let Ok(parent) = filesystem.resolve(
            parent,
            crate::external_storage::ExternalStorageAccess::Write,
            self.external_storage_policy(),
        ) else {
            return;
        };
        if !parent
            .metadata()
            .is_ok_and(|metadata| metadata.kind == crate::capability_fs::MetadataKind::Directory)
        {
            let _ = parent.mkdir();
        }
    }
}

fn context_receiver(invocation: &DexInvocation) -> Option<&DexValue> {
    if invocation.arguments.len() != 1 && invocation.arguments.len() != 2 {
        return None;
    }
    let context = invocation.arguments.first()?;
    dex_value_is_object_like(context).then_some(context)
}

fn context_wrapper_base_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/ContextWrapper;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mBase".to_owned(),
    }
}
