use crate::capability_fs::MetadataKind;
use crate::external_storage::ExternalStorageAccess;
use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn initialize_file_from_parent_and_child(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let parent = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => None,
            value => self
                .string_text(value)
                .or_else(|| file_path_from_value(self, value)),
        };
        let child = self.string_text(&invocation.arguments[2])?;

        // cite: libcore File.java#File
        // cite: libcore UnixFileSystem.java#normalize, resolve, getDefaultParent
        let path = resolve_file_parent_and_child(parent.as_deref(), &child);

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &file_path_field(),
            DexValue::String(std::rc::Rc::from(path)),
        )
        .then_some(())
    }

    pub(crate) fn initialize_file_from_path(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let pathname = self.string_text(&invocation.arguments[1])?;

        // cite: libcore File.java#File
        // cite: libcore UnixFileSystem.java#normalize
        let path = resolve_file_parent_and_child(None, &pathname);

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &file_path_field(),
            DexValue::String(std::rc::Rc::from(path)),
        )
        .then_some(())
    }

    pub(crate) fn file_get_parent_file(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let path = file_path_from_value(self, &invocation.arguments[0])?;
        // cite: libcore File.java#getParent, getParentFile
        let parent = file_parent_path(&path)?;

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/io/File;:{parent}"
        ))))
    }

    pub(crate) fn file_get_name(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let path = file_path_from_value(self, &invocation.arguments[0])?;
        // cite: libcore File.java#getName
        Some(file_name(&path).to_owned())
    }

    pub(crate) fn file_get_absolute_file(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let absolute_path = self.file_absolute_path(invocation)?;

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/io/File;:{absolute_path}"
        ))))
    }

    pub(crate) fn file_get_absolute_path(&self, invocation: &DexInvocation) -> Option<String> {
        self.file_absolute_path(invocation)
    }

    fn file_absolute_path(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let path = file_path_from_value(self, &invocation.arguments[0])?;
        // cite: libcore File.java#getAbsolutePath
        // cite: libcore UnixFileSystem.java#resolve
        // cite: libcore System.java#getProperties
        Some(crate::guest_filesystem::absolute_guest_path(&path))
    }

    pub(crate) fn file_get_canonical_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let path = file_path_from_value(self, &invocation.arguments[0])?;
        let absolute_path = crate::guest_filesystem::absolute_guest_path(&path);
        let filesystem = self.guest_filesystem()?;
        if filesystem
            .resolve(
                &absolute_path,
                ExternalStorageAccess::Read,
                self.external_storage_policy(),
            )
            .is_err()
        {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/io/IOException;".to_owned()),
            ));
        }
        // cite: libcore File.java#getCanonicalPath
        // cite: libcore canonicalize_md.c#canonicalize, collapse
        let canonical_path = match crate::guest_filesystem::canonical_guest_path(&absolute_path) {
            Ok(path) => path,
            Err(_) => {
                return Some(DexExecutionResult::Throw(
                    self.allocate_object("Ljava/io/IOException;".to_owned()),
                ));
            }
        };

        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!("Ljava/io/File;:{canonical_path}")),
        )))
    }

    pub(crate) fn file_mkdirs(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let Some(path) =
            self.resolved_guest_file(&invocation.arguments[0], ExternalStorageAccess::Write)
        else {
            return Some(0);
        };
        if path
            .metadata()
            .is_ok_and(|metadata| metadata.kind == MetadataKind::Directory)
        {
            return Some(0);
        }

        Some(i32::from(path.mkdir_all().is_ok()))
    }

    pub(crate) fn file_is_directory(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let path = self.resolved_guest_file(&invocation.arguments[0], ExternalStorageAccess::Read);
        Some(i32::from(
            path.and_then(|path| path.metadata().ok())
                .is_some_and(|metadata| metadata.kind == MetadataKind::Directory),
        ))
    }

    // cite: libcore File.java#isHidden
    // cite: libcore UnixFileSystem.java#getBooleanAttributes
    pub(crate) fn file_is_hidden(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let path = file_path_from_value(self, &invocation.arguments[0])?;
        let name = file_name(&path);
        Some(i32::from(name.starts_with('.')))
    }

    pub(crate) fn file_exists(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if let Some(guest_path) = file_path_from_value(self, &invocation.arguments[0]) {
            if self.read_virtual_guest_file(&guest_path).is_some() {
                return Some(1);
            }
        }
        let path = self.resolved_guest_file(&invocation.arguments[0], ExternalStorageAccess::Read);
        Some(i32::from(
            path.and_then(|path| path.metadata().ok())
                .is_some_and(|metadata| metadata.kind != MetadataKind::Symlink),
        ))
    }

    pub(crate) fn initialize_file_output_stream_from_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if !(2..=3).contains(&invocation.arguments.len())
            || !dex_value_is_object_like(&invocation.arguments[0])
        {
            return None;
        }
        let append = matches!(invocation.arguments.get(2), Some(DexValue::Int(flag)) if *flag != 0);

        let guest_path = file_path_from_value(self, &invocation.arguments[1])?;
        self.open_file_output_stream_at(&invocation.arguments[0], guest_path, append)
    }

    pub(crate) fn open_file_output_stream_at(
        &self,
        stream: &DexValue,
        guest_path: String,
        append: bool,
    ) -> Option<DexExecutionResult> {
        let path = match self.resolved_guest_path_result(&guest_path, ExternalStorageAccess::Write)
        {
            Ok(path) => path,
            Err(detail) => {
                let exception = self.file_not_found_exception_for_path(&guest_path, &detail);
                return Some(DexExecutionResult::Throw(exception));
            }
        };
        // cite: libcore FileOutputStream.java#FileOutputStream
        // cite: libcore IoBridge.java#open
        let opened = if append {
            path.open_append().or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => path.open_truncate(),
                _ => Err(error),
            })
        } else {
            path.open_truncate()
        };
        if let Err(error) = opened {
            let exception = self.file_not_found_exception_for_io_error(&guest_path, &error);
            return Some(DexExecutionResult::Throw(exception));
        }

        self.write_stored_instance_field(
            stream,
            &file_output_stream_path_field(),
            DexValue::String(std::rc::Rc::from(guest_path)),
        )
        .then_some(DexExecutionResult::Void)
    }

    fn read_virtual_guest_file(&self, guest_path: &str) -> Option<Vec<u8>> {
        if let Some(fs) = self.guest_filesystem() {
            return fs.read_virtual_file(guest_path);
        }
        crate::guest_filesystem::read_virtual_proc_file(guest_path, &self.bootstrap_process_name())
    }

    pub(crate) fn read_guest_file_bytes(
        &self,
        guest_path: &str,
    ) -> std::result::Result<Vec<u8>, DexValue> {
        if let Some(bytes) = self.read_virtual_guest_file(guest_path) {
            return Ok(bytes);
        }
        let path = self
            .resolved_guest_path_result(guest_path, ExternalStorageAccess::Read)
            .map_err(|detail| self.file_not_found_exception_for_path(guest_path, &detail))?;

        // cite: libcore FileInputStream.java#FileInputStream
        // cite: libcore IoBridge.java#open
        match path.open_read() {
            Ok(mut file) => match file.metadata() {
                Ok(metadata) if !metadata.is_dir() => {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut file, &mut buf).map_err(|error| {
                        self.file_not_found_exception_for_io_error(guest_path, &error)
                    })?;
                    Ok(buf)
                }
                Ok(_) => Err(self.file_not_found_exception_for_path(guest_path, "Is a directory")),
                Err(error) => Err(self.file_not_found_exception_for_io_error(guest_path, &error)),
            },
            Err(error) => Err(self.file_not_found_exception_for_io_error(guest_path, &error)),
        }
    }

    pub(crate) fn initialize_file_input_stream_from_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let guest_path = self
            .string_text(&invocation.arguments[1])
            .or_else(|| file_path_from_value(self, &invocation.arguments[1]))?;
        let bytes = match self.read_guest_file_bytes(&guest_path) {
            Ok(bytes) => bytes,
            Err(exception) => return Some(DexExecutionResult::Throw(exception)),
        };

        self.framework()
            .io_net
            .borrow_mut()
            .input_stream_values
            .insert(
                map_identity_key(&invocation.arguments[0]),
                InputStreamState::from_bytes(bytes),
            );

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &file_input_stream_path_field(),
            DexValue::String(std::rc::Rc::from(guest_path)),
        )
        .then_some(DexExecutionResult::Void)
    }

    // cite: libcore FileOutputStream.java#write
    // cite: libcore OutputStream.java#write
    pub(crate) fn output_stream_write_slice(
        &self,
        receiver: &DexValue,
        bytes: &[u8],
    ) -> Option<DexExecutionResult> {
        let key = map_identity_key(receiver);
        if let Some(write_result) =
            crate::framework::java::net::socket_io::write_all_blocking(self, &key, bytes)
        {
            return Some(match write_result {
                Ok(()) => DexExecutionResult::Void,
                Err(detail) => {
                    let exception = self.allocate_object("Ljava/io/IOException;".to_owned());
                    self.write_stored_instance_field(
                        &exception,
                        &DexFieldId {
                            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                            type_descriptor: "Ljava/lang/String;".to_owned(),
                            name: "detailMessage".to_owned(),
                        },
                        DexValue::String(std::rc::Rc::from(detail)),
                    );
                    DexExecutionResult::Throw(exception)
                }
            });
        }

        if let Some(DexValue::String(guest_path)) =
            self.read_stored_instance_field(receiver, &file_output_stream_path_field())
        {
            let path = match self
                .resolved_guest_path_result(&guest_path, ExternalStorageAccess::Write)
            {
                Ok(path) => path,
                Err(detail) => {
                    let exception = self.file_not_found_exception_for_path(&guest_path, &detail);
                    return Some(DexExecutionResult::Throw(exception));
                }
            };
            let write_result = path
                .open_append()
                .and_then(|mut file| std::io::Write::write_all(&mut file, bytes));
            return Some(match write_result {
                Ok(()) => DexExecutionResult::Void,
                Err(error) => {
                    let exception = self.allocate_object("Ljava/io/IOException;".to_owned());
                    self.write_stored_instance_field(
                        &exception,
                        &DexFieldId {
                            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                            type_descriptor: "Ljava/lang/String;".to_owned(),
                            name: "detailMessage".to_owned(),
                        },
                        DexValue::String(std::rc::Rc::from(error.to_string())),
                    );
                    DexExecutionResult::Throw(exception)
                }
            });
        }

        if let Some(out) =
            self.read_stored_instance_field(receiver, &filter_output_stream_out_field())
        {
            if dex_value_is_object_like(&out) {
                return self.output_stream_write_slice(&out, bytes);
            }
        }

        // cite: libcore ByteArrayOutputStream.java#write
        let is_byte_array_out = matches!(
            receiver,
            DexValue::Object(object) if object.class_descriptor.as_ref() == "Ljava/io/ByteArrayOutputStream;"
        ) || self
            .framework()
            .io_net
            .borrow()
            .byte_array_output_streams
            .contains_key(&key);
        if is_byte_array_out {
            self.framework()
                .io_net
                .borrow_mut()
                .byte_array_output_streams
                .entry(key)
                .or_default()
                .extend_from_slice(bytes);
            return Some(DexExecutionResult::Void);
        }

        Some(DexExecutionResult::Void)
    }

    // cite: libcore FileDescriptor.java#sync
    pub(crate) fn sync_guest_file(&self, guest_path: &str) -> DexExecutionResult {
        let synced = self
            .resolved_guest_path_result(guest_path, ExternalStorageAccess::Write)
            .and_then(|path| {
                path.open_append()
                    .and_then(|file| file.sync_all())
                    .map_err(|error| error.to_string())
            });
        match synced {
            Ok(()) => DexExecutionResult::Void,
            Err(detail) => DexExecutionResult::Throw(self.allocate_generated_exception(
                DexGeneratedException {
                    class_descriptor: "Ljava/io/SyncFailedException;".to_owned(),
                    detail_message: Some(detail),
                },
            )),
        }
    }

    // cite: libcore OutputStream.java#flush
    pub(crate) fn output_stream_flush(&self, receiver: &DexValue) -> Option<DexExecutionResult> {
        if let Some(out) =
            self.read_stored_instance_field(receiver, &filter_output_stream_out_field())
        {
            if dex_value_is_object_like(&out) {
                return self.output_stream_flush(&out);
            }
        }
        Some(DexExecutionResult::Void)
    }

    // cite: libcore FilterOutputStream.java#out
    pub(crate) fn output_stream_socket_key(&self, receiver: &DexValue) -> Option<String> {
        let key = map_identity_key(receiver);
        if self
            .framework()
            .io_net
            .borrow()
            .socket_output_streams
            .contains_key(&key)
        {
            return Some(key);
        }
        let out = self.read_stored_instance_field(receiver, &filter_output_stream_out_field())?;
        if dex_value_is_object_like(&out) {
            return self.output_stream_socket_key(&out);
        }
        None
    }

    pub(crate) fn file_output_stream_channel(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::String(path) = self.read_stored_instance_field(
            &invocation.arguments[0],
            &file_output_stream_path_field(),
        )?
        else {
            return None;
        };

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/nio/channels/FileChannel;:{path}"
        ))))
    }

    // cite: libcore File.java#listFiles
    pub(crate) fn file_list_files_with_filter(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexValue> {
        if invocation.arguments.len() != 2 {
            return Err(FenestraError::new(format!(
                "File.listFiles(FileFilter) expected 2 arguments, got {}",
                invocation.arguments.len()
            )));
        }

        let unfiltered_invocation = DexInvocation {
            arguments: smallvec::smallvec![invocation.arguments[0].clone()],
            ..invocation.clone()
        };
        let Some(unfiltered) = self.file_list_files(&unfiltered_invocation) else {
            return Err(FenestraError::new(
                "File.listFiles(FileFilter) could not resolve the receiver's directory",
            ));
        };
        if unfiltered == DexValue::Null {
            return Ok(DexValue::Null);
        }

        let filter = invocation.arguments[1].clone();
        if filter == DexValue::Null {
            return Ok(unfiltered);
        }

        let candidates = self.array_to_vec(&unfiltered).unwrap_or_default();
        let accept = self.filter_accept_method(&filter, &["Ljava/io/File;"])?;

        let mut kept = Vec::new();
        for candidate in candidates {
            if self.filter_accepts(&accept, &[filter.clone(), candidate.clone()], depth)? {
                kept.push(candidate);
            }
        }

        Ok(self.allocate_filled_array("[Ljava/io/File;".to_owned(), kept))
    }

    // cite: libcore File.java#list, listFiles
    pub(crate) fn file_list_with_name_filter(
        &self,
        invocation: &DexInvocation,
        depth: usize,
        as_files: bool,
    ) -> Result<DexValue> {
        let [directory, filter] = invocation.arguments.as_slice() else {
            return Err(FenestraError::new(
                "File.list(FilenameFilter) expected a directory and a filter",
            ));
        };
        let names_invocation = DexInvocation {
            arguments: smallvec::smallvec![directory.clone()],
            ..invocation.clone()
        };
        let (Some(names), Some(guest_path)) = (
            self.file_list_names(&names_invocation),
            file_path_from_value(self, directory),
        ) else {
            return Err(FenestraError::new(
                "File.list(FilenameFilter) could not resolve the receiver's directory",
            ));
        };
        if names == DexValue::Null {
            return Ok(DexValue::Null);
        }
        let accept = match filter {
            DexValue::Null => None,
            _ => {
                Some(self.filter_accept_method(filter, &["Ljava/io/File;", "Ljava/lang/String;"])?)
            }
        };

        let mut kept = Vec::new();
        for name in self.array_to_vec(&names).unwrap_or_default() {
            if let Some(accept) = &accept {
                let arguments = [filter.clone(), directory.clone(), name.clone()];
                if !self.filter_accepts(accept, &arguments, depth)? {
                    continue;
                }
            }
            if as_files {
                let child = self.string_text(&name).unwrap_or_default();
                let path = resolve_file_parent_and_child(Some(&guest_path), &child);
                kept.push(DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/io/File;:{path}"
                ))));
            } else {
                kept.push(name);
            }
        }

        let array = if as_files {
            "[Ljava/io/File;"
        } else {
            "[Ljava/lang/String;"
        };
        Ok(self.allocate_filled_array(array.to_owned(), kept))
    }

    fn filter_accept_method(
        &self,
        filter: &DexValue,
        parameters: &[&str],
    ) -> Result<std::rc::Rc<ResolvedMethod>> {
        let Some(filter_class) = value_class_descriptor(filter).map(str::to_owned) else {
            return Err(FenestraError::new(
                "File filter requires an object-backed filter",
            ));
        };
        let accept_method = DexMethodId {
            class_descriptor: filter_class.clone(),
            name: "accept".to_owned(),
            proto: crate::dex::DexProto {
                shorty: format!("Z{}", "L".repeat(parameters.len())),
                return_type: "Z".to_owned(),
                parameters: parameters.iter().map(|&p| p.to_owned()).collect(),
            },
        };
        self.resolve_exact_method_in_class_hierarchy(&filter_class, &accept_method)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "File filter accept() was not found\nfilter class: {filter_class}"
                ))
            })
    }

    fn filter_accepts(
        &self,
        accept: &ResolvedMethod,
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<bool> {
        match self.execute_method(None, accept, Some(arguments), depth + 1)? {
            DexExecutionResult::Int(value) => Ok(value != 0),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "File filter accept() threw uncaught {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Value(_) | DexExecutionResult::Void => Err(FenestraError::new(
                "File filter accept() did not return a boolean",
            )),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "File filter accept() did not complete normally",
                ))
            }
        }
    }

    pub(crate) fn file_list_files(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let guest_path = file_path_from_value(self, invocation.arguments.first()?)?;
        let Some(path) = self.resolved_guest_path(&guest_path, ExternalStorageAccess::Read) else {
            return Some(DexValue::Null);
        };

        // cite: libcore File.java#listFiles
        let Ok(entries) = path.read_dir_names() else {
            return Some(DexValue::Null);
        };

        let mut files = Vec::new();
        for name in entries {
            let child_path = resolve_file_parent_and_child(Some(&guest_path), &name);
            files.push(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/io/File;:{child_path}"
            ))));
        }

        Some(self.allocate_filled_array("[Ljava/io/File;".to_owned(), files))
    }

    // cite: libcore File.java#list
    pub(crate) fn file_list_names(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let guest_path = file_path_from_value(self, invocation.arguments.first()?)?;
        let Some(path) = self.resolved_guest_path(&guest_path, ExternalStorageAccess::Read) else {
            return Some(DexValue::Null);
        };
        let Ok(entries) = path.read_dir_names() else {
            return Some(DexValue::Null);
        };
        let names = entries
            .into_iter()
            .map(|name| DexValue::String(std::rc::Rc::from(name)))
            .collect();
        Some(self.allocate_filled_array("[Ljava/lang/String;".to_owned(), names))
    }

    pub(crate) fn file_last_modified(&self, invocation: &DexInvocation) -> Option<i64> {
        let path =
            self.resolved_guest_file(invocation.arguments.first()?, ExternalStorageAccess::Read);

        // cite: libcore File.java#lastModified
        let millis = path
            .and_then(|path| path.metadata().ok())
            .filter(|metadata| metadata.kind != MetadataKind::Symlink)
            .map(|metadata| metadata.modified_millis)
            .unwrap_or(0);

        Some(millis)
    }

    pub(crate) fn initialize_file_writer_from_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let guest_path = file_path_from_value(self, &invocation.arguments[1])?;
        let path = match self.resolved_guest_path_result(&guest_path, ExternalStorageAccess::Write)
        {
            Ok(path) => path,
            Err(detail) => {
                let exception = self.file_not_found_exception_for_path(&guest_path, &detail);
                return Some(DexExecutionResult::Throw(exception));
            }
        };
        // cite: libcore FileWriter.java#FileWriter
        if let Err(error) = path.open_truncate() {
            let exception = self.file_not_found_exception_for_io_error(&guest_path, &error);
            return Some(DexExecutionResult::Throw(exception));
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &file_writer_path_field(),
            DexValue::String(std::rc::Rc::from(guest_path)),
        )
        .then_some(DexExecutionResult::Void)
    }

    fn resolve_file_writer_path(&self, value: &DexValue) -> Option<String> {
        if let Some(DexValue::String(path)) =
            self.read_stored_instance_field(value, &file_writer_path_field())
        {
            return Some(path.to_string());
        }

        let delegate = self.read_stored_instance_field(value, &reader_delegate_field())?;
        self.resolve_file_writer_path(&delegate)
    }

    pub(crate) fn file_writer_write_string(&self, invocation: &DexInvocation) -> Option<()> {
        let writer = invocation.arguments.first()?;
        let DexValue::String(text) = invocation.arguments.get(1)? else {
            return None;
        };
        if let Some(stream) = self.resolve_writer_stream(writer) {
            return matches!(
                self.output_stream_write_slice(&stream, text.as_bytes()),
                Some(DexExecutionResult::Void)
            )
            .then_some(());
        }
        let guest_path = self.resolve_file_writer_path(writer)?;
        let path = self.resolved_guest_path(&guest_path, ExternalStorageAccess::Write)?;

        use std::io::Write;
        let mut file = path.open_append().ok()?;
        file.write_all(text.as_bytes()).ok()?;

        Some(())
    }

    // cite: libcore OutputStreamWriter.java#write
    fn resolve_writer_stream(&self, writer: &DexValue) -> Option<DexValue> {
        if let Some(stream) =
            self.read_stored_instance_field(writer, &output_stream_writer_out_field())
        {
            return Some(stream);
        }
        let delegate = self.read_stored_instance_field(writer, &reader_delegate_field())?;
        self.resolve_writer_stream(&delegate)
    }

    // cite: libcore FileReader.java#FileReader
    // cite: libcore FileInputStream.java#FileInputStream
    pub(crate) fn initialize_file_reader_from_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let guest_path = file_path_from_value(self, &invocation.arguments[1])?;
        Some(self.initialize_file_reader_for_guest_path(&invocation.arguments[0], &guest_path))
    }

    // cite: libcore FileReader.java#FileReader
    pub(crate) fn initialize_file_reader_from_path(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let guest_path = self.string_text(&invocation.arguments[1])?;
        Some(self.initialize_file_reader_for_guest_path(&invocation.arguments[0], &guest_path))
    }

    fn initialize_file_reader_for_guest_path(
        &self,
        receiver: &DexValue,
        guest_path: &str,
    ) -> DexExecutionResult {
        let bytes = match self.read_guest_file_bytes(guest_path) {
            Ok(bytes) => bytes,
            Err(exception) => return DexExecutionResult::Throw(exception),
        };

        self.framework()
            .io_net
            .borrow_mut()
            .input_stream_values
            .insert(
                map_identity_key(receiver),
                InputStreamState::from_bytes(bytes),
            );

        DexExecutionResult::Void
    }

    pub(crate) fn write_reader_delegate(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() < 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &reader_delegate_field(),
            invocation.arguments[1].clone(),
        )
        .then_some(())
    }

    pub(crate) fn resolve_input_stream_key(&self, value: &DexValue) -> Option<String> {
        if dex_value_is_object_like(value) {
            let key = map_identity_key(value);
            if self
                .framework()
                .io_net
                .borrow()
                .input_stream_values
                .contains_key(&key)
            {
                return Some(key);
            }
        }

        let delegate = self.read_stored_instance_field(value, &reader_delegate_field())?;
        self.resolve_input_stream_key(&delegate)
    }

    pub(crate) fn reader_read_line(&self, reader: &DexValue) -> Option<DexValue> {
        let key = self.resolve_input_stream_key(reader)?;
        crate::framework::java::net::socket_io::fill_blocking(self, &key, |stream| {
            stream.bytes[stream.position..].contains(&b'\n')
        });
        let mut runtime = self.framework().io_net.borrow_mut();
        let stream = runtime.input_stream_values.get_mut(&key)?;
        if stream.position >= stream.bytes.len() {
            return Some(DexValue::Null);
        }

        let start = stream.position;
        let mut end = start;
        while end < stream.bytes.len() && stream.bytes[end] != b'\n' {
            end += 1;
        }

        let mut line_bytes = &stream.bytes[start..end];
        if line_bytes.last() == Some(&b'\r') {
            line_bytes = &line_bytes[..line_bytes.len() - 1];
        }
        let line = String::from_utf8_lossy(line_bytes).into_owned();

        stream.position = if end < stream.bytes.len() {
            end + 1
        } else {
            end
        };

        Some(DexValue::String(std::rc::Rc::from(line)))
    }

    // cite: libcore Reader.java#read
    // cite: libcore InputStreamReader.java#read
    pub(crate) fn reader_read_char_buffer(
        &self,
        reader: &DexValue,
        array_arg: &DexValue,
        offset: i32,
        length: i32,
    ) -> Option<i32> {
        let offset = usize::try_from(offset).ok()?;
        let length = usize::try_from(length).ok()?;
        let array_len = self.array_len(array_arg)?;
        if offset > array_len || length > array_len - offset {
            return None;
        }
        let key = self.resolve_input_stream_key(reader)?;
        if length > 0 {
            crate::framework::java::net::socket_io::fill_blocking(self, &key, |stream| {
                complete_utf8_len(&stream.bytes[stream.position..]) > 0
            });
        }
        let (units, eof) = {
            let mut runtime = self.framework().io_net.borrow_mut();
            let stream = runtime.input_stream_values.get_mut(&key)?;
            if stream.position >= stream.bytes.len() {
                (Vec::new(), true)
            } else if length == 0 {
                (Vec::new(), false)
            } else {
                let buffered = &stream.bytes[stream.position..];
                let remaining = match complete_utf8_len(buffered) {
                    0 => buffered,
                    complete => &buffered[..complete],
                };
                let decoded = String::from_utf8_lossy(remaining);
                let mut units = Vec::new();
                let mut bytes_consumed = 0usize;
                for ch in decoded.chars() {
                    let mut buf = [0u16; 2];
                    let encoded = ch.encode_utf16(&mut buf);
                    if units.len() + encoded.len() > length {
                        break;
                    }
                    units.extend_from_slice(encoded);
                    bytes_consumed += ch.len_utf8();
                }
                if bytes_consumed == 0 && !remaining.is_empty() {
                    bytes_consumed = remaining.len();
                }
                stream.position = (stream.position + bytes_consumed).min(stream.bytes.len());
                (units, false)
            }
        };
        if eof {
            return Some(-1);
        }
        for (idx, unit) in units.iter().enumerate() {
            if !self.array_set(array_arg, offset + idx, DexValue::Int(i32::from(*unit))) {
                return None;
            }
        }
        i32::try_from(units.len()).ok()
    }

    fn file_not_found_exception_for_io_error(
        &self,
        path: &str,
        error: &std::io::Error,
    ) -> DexValue {
        self.file_not_found_exception_for_path(path, &guest_io_error_detail(error))
    }

    fn file_not_found_exception_for_path(&self, path: &str, detail: &str) -> DexValue {
        let exception = self.allocate_object("Ljava/io/FileNotFoundException;".to_owned());
        self.write_stored_instance_field(
            &exception,
            &throwable_detail_message_field(),
            DexValue::String(std::rc::Rc::from(format!("{path}: {detail}"))),
        );

        exception
    }

    // cite: frameworks-base StatFs.java#StatFs
    pub(crate) fn initialize_stat_fs(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::String(path) = &invocation.arguments[1] else {
            return None;
        };

        let Some(resolved) = self.resolved_guest_path(path, ExternalStorageAccess::Read) else {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        };
        let Ok(stats) = resolved.volume_stats() else {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        };

        let receiver = &invocation.arguments[0];
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("blockSize"),
            DexValue::Long(stats.block_size as i64),
        );
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("blockCount"),
            DexValue::Long(stats.total_blocks as i64),
        );
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("freeBlocks"),
            DexValue::Long(stats.free_blocks as i64),
        );
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("availableBlocks"),
            DexValue::Long(stats.available_blocks as i64),
        );

        Some(DexExecutionResult::Void)
    }

    fn stat_fs_field_value(&self, invocation: &DexInvocation, name: &str) -> Option<i64> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let DexValue::Long(value) =
            self.read_stored_instance_field(&invocation.arguments[0], &stat_fs_field(name))?
        else {
            return None;
        };

        Some(value)
    }

    // cite: frameworks-base StatFs.java#getBlockSizeLong
    pub(crate) fn stat_fs_block_size(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "blockSize")
    }

    // cite: frameworks-base StatFs.java#getBlockCountLong
    pub(crate) fn stat_fs_block_count(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "blockCount")
    }

    // cite: frameworks-base StatFs.java#getFreeBlocksLong
    pub(crate) fn stat_fs_free_blocks(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "freeBlocks")
    }

    // cite: frameworks-base StatFs.java#getFreeBytes
    pub(crate) fn stat_fs_free_bytes(&self, invocation: &DexInvocation) -> Option<i64> {
        let free_blocks = self.stat_fs_field_value(invocation, "freeBlocks")?;
        let block_size = self.stat_fs_field_value(invocation, "blockSize")?;
        Some(free_blocks.wrapping_mul(block_size))
    }

    // cite: frameworks-base StatFs.java#getAvailableBlocksLong
    pub(crate) fn stat_fs_available_blocks(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "availableBlocks")
    }

    // cite: frameworks-base StatFs.java#getAvailableBytes
    pub(crate) fn stat_fs_available_bytes(&self, invocation: &DexInvocation) -> Option<i64> {
        let available_blocks = self.stat_fs_field_value(invocation, "availableBlocks")?;
        let block_size = self.stat_fs_field_value(invocation, "blockSize")?;
        Some(available_blocks.wrapping_mul(block_size))
    }

    // cite: frameworks-base StatFs.java#getTotalBytes
    pub(crate) fn stat_fs_total_bytes(&self, invocation: &DexInvocation) -> Option<i64> {
        let total_blocks = self.stat_fs_field_value(invocation, "blockCount")?;
        let block_size = self.stat_fs_field_value(invocation, "blockSize")?;
        Some(total_blocks.wrapping_mul(block_size))
    }

    fn resolved_guest_file(
        &self,
        value: &DexValue,
        access: ExternalStorageAccess,
    ) -> Option<crate::guest_filesystem::ResolvedGuestPath> {
        let guest_path = file_path_from_value(self, value)?;
        self.guest_filesystem()
            .as_ref()?
            .resolve(&guest_path, access, self.external_storage_policy())
            .ok()
    }

    fn resolved_guest_path(
        &self,
        guest_path: &str,
        access: ExternalStorageAccess,
    ) -> Option<crate::guest_filesystem::ResolvedGuestPath> {
        self.resolved_guest_path_result(guest_path, access).ok()
    }

    fn resolved_guest_path_result(
        &self,
        guest_path: &str,
        access: ExternalStorageAccess,
    ) -> std::result::Result<crate::guest_filesystem::ResolvedGuestPath, String> {
        let filesystem = self
            .guest_filesystem()
            .ok_or_else(|| "guest filesystem is unavailable".to_owned())?;
        filesystem
            .resolve(guest_path, access, self.external_storage_policy())
            .map_err(|error| error.to_string())
    }
}

#[cfg(not(windows))]
fn guest_io_error_detail(error: &std::io::Error) -> String {
    error.to_string()
}

// cite: bionic bionic_errdefs.h#ENOENT, EACCES, EEXIST, EISDIR, ENOTDIR, ENOTEMPTY, EINVAL, ELOOP
#[cfg(windows)]
fn guest_io_error_detail(error: &std::io::Error) -> String {
    const ERROR_CANT_RESOLVE_FILENAME: i32 = 1921;
    if error.raw_os_error() == Some(ERROR_CANT_RESOLVE_FILENAME) {
        return "Too many symbolic links encountered".to_owned();
    }
    let detail = match error.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory",
        std::io::ErrorKind::PermissionDenied => "Permission denied",
        std::io::ErrorKind::AlreadyExists => "File exists",
        std::io::ErrorKind::IsADirectory => "Is a directory",
        std::io::ErrorKind::NotADirectory => "Not a directory",
        std::io::ErrorKind::DirectoryNotEmpty => "Directory not empty",
        std::io::ErrorKind::InvalidInput | std::io::ErrorKind::InvalidFilename => {
            "Invalid argument"
        }
        _ => return error.to_string(),
    };
    detail.to_owned()
}

const TEMP_FILE_ATTEMPTS: usize = 64;

fn temp_file_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(1);
    nanos | 1
}

fn next_temp_file_state(state: u64) -> u64 {
    let mut value = state;
    value ^= value << 13;
    value ^= value >> 7;
    value ^= value << 17;
    value
}

fn resolve_file_parent_and_child(parent: Option<&str>, child: &str) -> String {
    let child = crate::guest_filesystem::normalize_guest_file_path(child);
    let Some(parent) = parent else {
        return child;
    };
    let parent = if parent.is_empty() { "/" } else { parent };

    if child.is_empty() || child == "/" {
        return parent.to_owned();
    }
    if child.starts_with('/') {
        if parent == "/" {
            return child;
        }
        return format!("{parent}{child}");
    }
    if parent == "/" {
        return format!("/{child}");
    }

    format!("{parent}/{child}")
}

fn file_parent_path(path: &str) -> Option<&str> {
    let prefix_length = usize::from(path.starts_with('/'));
    let index = path.rfind('/')?;
    if index < prefix_length {
        return (prefix_length > 0 && path.len() > prefix_length).then_some(&path[..prefix_length]);
    }

    Some(&path[..index])
}

fn file_name(path: &str) -> &str {
    let prefix_length = usize::from(path.starts_with('/'));
    match path.rfind('/') {
        Some(index) if index >= prefix_length => &path[index + 1..],
        _ => &path[prefix_length..],
    }
}

pub(crate) fn file_path_from_value(program: &dyn FrameworkVm, value: &DexValue) -> Option<String> {
    match value {
        DexValue::Reference(reference) => file_reference_path(reference).map(ToOwned::to_owned),
        DexValue::Object(_) => {
            let DexValue::String(path) =
                program.read_stored_instance_field(value, &file_path_field())?
            else {
                return None;
            };
            Some(path.to_string())
        }
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

fn file_reference_path(reference: &str) -> Option<&str> {
    reference.strip_prefix("Ljava/io/File;:")
}

fn stat_fs_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/StatFs;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: name.to_owned(),
    }
}

fn file_path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    }
}

fn file_output_stream_path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/FileOutputStream;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    }
}

pub(crate) fn filter_output_stream_out_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/FilterOutputStream;".to_owned(),
        type_descriptor: "Ljava/io/OutputStream;".to_owned(),
        name: "out".to_owned(),
    }
}

fn reader_delegate_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/Reader;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "aesopfenestraDelegate".to_owned(),
    }
}

fn file_writer_path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/FileWriter;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "aesopfenestraPath".to_owned(),
    }
}

fn file_input_stream_path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/FileInputStream;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    }
}

fn throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    // cite: libcore File.java#length
    pub(crate) fn file_length(&self, invocation: &DexInvocation) -> Option<i64> {
        let arg = invocation.arguments.first()?;
        if let Some(guest_path) = file_path_from_value(self, arg) {
            if let Some(bytes) = self.read_virtual_guest_file(&guest_path) {
                return Some(bytes.len() as i64);
            }
        }
        let path = self.resolved_guest_file(arg, ExternalStorageAccess::Read);
        let value = path
            .and_then(|path| path.metadata().ok())
            .filter(|metadata| metadata.kind != MetadataKind::Symlink)
            .map(|metadata| metadata.len)
            .unwrap_or(0);
        Some(value as i64)
    }

    // cite: libcore File.java#delete
    pub(crate) fn file_delete(&self, invocation: &DexInvocation) -> Option<i32> {
        let Some(path) =
            self.resolved_guest_file(invocation.arguments.first()?, ExternalStorageAccess::Write)
        else {
            return Some(0);
        };
        if path.is_mutation_protected() {
            return Some(0);
        }
        Some(i32::from(path.remove().is_ok()))
    }

    // cite: libcore File.java#isFile
    pub(crate) fn file_is_file(&self, invocation: &DexInvocation) -> Option<i32> {
        let arg = invocation.arguments.first()?;
        if let Some(guest_path) = file_path_from_value(self, arg) {
            if self.read_virtual_guest_file(&guest_path).is_some() {
                return Some(1);
            }
        }
        let path = self.resolved_guest_file(arg, ExternalStorageAccess::Read);
        Some(i32::from(
            path.and_then(|path| path.metadata().ok())
                .is_some_and(|metadata| metadata.kind == MetadataKind::File),
        ))
    }

    // cite: libcore File.java#getPath
    pub(crate) fn file_get_path(&self, invocation: &DexInvocation) -> Option<String> {
        file_path_from_value(self, invocation.arguments.first()?)
    }

    // cite: libcore File.java#mkdir
    pub(crate) fn file_mkdir(&self, invocation: &DexInvocation) -> Option<i32> {
        let Some(path) =
            self.resolved_guest_file(invocation.arguments.first()?, ExternalStorageAccess::Write)
        else {
            return Some(0);
        };
        Some(i32::from(path.mkdir().is_ok()))
    }

    // cite: libcore File.java#createTempFile
    pub(crate) fn file_create_temp_file(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<DexValue, (&'static str, String)>> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let prefix = self.string_text(&invocation.arguments[0])?;
        if prefix.encode_utf16().count() < 3 {
            return Some(Err((
                "Ljava/lang/IllegalArgumentException;",
                "prefix must be at least 3 characters".to_owned(),
            )));
        }
        let suffix = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => ".tmp".to_owned(),
            value => self.string_text(value)?,
        };
        let directory = file_path_from_value(self, &invocation.arguments[2])?;
        let mut state = temp_file_seed();
        for _ in 0..TEMP_FILE_ATTEMPTS {
            state = next_temp_file_state(state);
            let candidate = DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/io/File;:{}",
                resolve_file_parent_and_child(
                    Some(&directory),
                    &format!("{prefix}{}{suffix}", state as u32 as i32)
                )
            )));
            let Some(path) = self.resolved_guest_file(&candidate, ExternalStorageAccess::Write)
            else {
                return Some(Err((
                    "Ljava/io/IOException;",
                    "Permission denied".to_owned(),
                )));
            };
            match path.create_new() {
                Ok(_) => return Some(Ok(candidate)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Some(Err((
                        "Ljava/io/IOException;",
                        guest_io_error_detail(&error),
                    )))
                }
            }
        }
        Some(Err((
            "Ljava/io/IOException;",
            "Unable to create temporary file".to_owned(),
        )))
    }

    // cite: libcore File.java#createNewFile
    pub(crate) fn file_create_new_file(&self, invocation: &DexInvocation) -> Option<i32> {
        let Some(path) =
            self.resolved_guest_file(invocation.arguments.first()?, ExternalStorageAccess::Write)
        else {
            return Some(0);
        };
        Some(i32::from(path.create_new().is_ok()))
    }

    // cite: libcore File.java#renameTo
    pub(crate) fn file_rename_to(&self, invocation: &DexInvocation) -> Option<i32> {
        let Some(from) =
            self.resolved_guest_file(invocation.arguments.first()?, ExternalStorageAccess::Write)
        else {
            return Some(0);
        };
        let Some(to) =
            self.resolved_guest_file(invocation.arguments.get(1)?, ExternalStorageAccess::Write)
        else {
            return Some(0);
        };
        if from.mount() != to.mount() || from.is_mutation_protected() || to.is_mutation_protected()
        {
            return Some(0);
        }
        Some(i32::from(from.rename_to(&to).is_ok()))
    }

    // cite: libcore File.java#canRead, canWrite
    // cite: libcore UnixFileSystem.java#checkAccess
    pub(crate) fn file_can_access(&self, invocation: &DexInvocation, write: bool) -> Option<i32> {
        let access = if write {
            ExternalStorageAccess::Write
        } else {
            ExternalStorageAccess::Read
        };
        let path = self.resolved_guest_file(invocation.arguments.first()?, access);
        let allowed = path
            .and_then(|path| path.can_access(write).ok())
            .unwrap_or(false);
        Some(i32::from(allowed))
    }
}

// cite: libcore OutputStreamWriter.java#OutputStreamWriter
pub(crate) fn output_stream_writer_out_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/OutputStreamWriter;".to_owned(),
        type_descriptor: "Ljava/io/OutputStream;".to_owned(),
        name: "out".to_owned(),
    }
}

// cite: libcore InputStreamReader.java#read
fn complete_utf8_len(bytes: &[u8]) -> usize {
    let tail_start = bytes.len().saturating_sub(3);
    let split_character = (tail_start..bytes.len()).rev().find(|&index| {
        let sequence_len = match bytes[index] {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => 0,
        };
        index + sequence_len > bytes.len()
    });
    split_character.unwrap_or(bytes.len())
}
