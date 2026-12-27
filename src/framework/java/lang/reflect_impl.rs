use crate::framework::prelude::*;

pub(crate) const APP_CLASS_LOADER: &str = "Ljava/lang/ClassLoader;.app";
pub(crate) const BOOT_CLASS_LOADER: &str = "Ljava/lang/ClassLoader;.bootstrap";
const SERIALIZATION_COPY_KEY: &str = "serialization:";
const SERIALIZATION_MEMBERS: [&str; 7] = [
    "serialVersionUID",
    "serialPersistentFields",
    "writeObject",
    "readObject",
    "readObjectNoData",
    "writeReplace",
    "readResolve",
];
const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";

pub(crate) fn class_reference(descriptor: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn class_for_name(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if invocation.arguments.len() != 1 {
            return Err(FenestraError::new(format!(
                "Class.forName expected 1 argument, got {}",
                invocation.arguments.len()
            )));
        }

        // cite: art java_lang_Class.cc#Class_classForName
        if matches!(invocation.arguments[0], DexValue::Null | DexValue::Int(0)) {
            return Ok(DexExecutionResult::Throw(
                self.allocate_generated_exception(DexGeneratedException {
                    class_descriptor: "Ljava/lang/NullPointerException;".to_owned(),
                    detail_message: None,
                }),
            ));
        }

        let DexValue::String(class_name) = &invocation.arguments[0] else {
            return Err(FenestraError::new("Class.forName name is not a String"));
        };

        self.class_for_name_result(class_name, true, false, depth)
    }

    pub(crate) fn class_for_name_with_loader(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if invocation.arguments.len() != 3 {
            return Err(FenestraError::new(format!(
                "Class.forName with loader expected 3 arguments, got {}",
                invocation.arguments.len()
            )));
        }

        // cite: art java_lang_Class.cc#Class_classForName
        if matches!(invocation.arguments[0], DexValue::Null | DexValue::Int(0)) {
            return Ok(DexExecutionResult::Throw(
                self.allocate_generated_exception(DexGeneratedException {
                    class_descriptor: "Ljava/lang/NullPointerException;".to_owned(),
                    detail_message: None,
                }),
            ));
        }

        let DexValue::String(class_name) = &invocation.arguments[0] else {
            return Err(FenestraError::new("Class.forName name is not a String"));
        };
        let DexValue::Int(initialize) = invocation.arguments[1] else {
            return Err(FenestraError::new(
                "Class.forName initialize argument is not boolean-compatible",
            ));
        };
        let bootstrap_only = match &invocation.arguments[2] {
            DexValue::Null | DexValue::Int(0) => true,
            DexValue::Reference(loader)
                if loader.as_ref() == "Ljava/lang/ClassLoader;.bootstrap" =>
            {
                true
            }
            DexValue::Reference(loader) if loader.as_ref() == "Ljava/lang/ClassLoader;.app" => {
                false
            }
            DexValue::Object(_) | DexValue::Reference(_) => {
                return Err(FenestraError::new(
                    "Class.forName custom ClassLoader dispatch is not implemented yet\nnext missing primitive: Class.forName custom ClassLoader dispatch",
                ));
            }
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => {
                return Err(FenestraError::new(
                    "Class.forName loader argument is not a ClassLoader",
                ));
            }
        };

        self.class_for_name_result(class_name, initialize != 0, bootstrap_only, depth)
    }

    fn class_for_name_result(
        &self,
        class_name: &str,
        initialize: bool,
        bootstrap_only: bool,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        // cite: art java_lang_Class.cc#Class_classForName
        // cite: art descriptors_names.cc#IsValidBinaryClassName, DotToDescriptor
        let Some(descriptor) = class_for_name_descriptor(class_name) else {
            return Ok(DexExecutionResult::Throw(
                self.allocate_generated_exception(DexGeneratedException {
                    class_descriptor: "Ljava/lang/ClassNotFoundException;".to_owned(),
                    detail_message: Some(format!("Invalid name: {class_name}")),
                }),
            ));
        };
        let Some(class_reference) =
            self.class_reference_for_descriptor(&descriptor, bootstrap_only)
        else {
            return Ok(DexExecutionResult::Throw(
                self.allocate_generated_exception(DexGeneratedException {
                    class_descriptor: "Ljava/lang/ClassNotFoundException;".to_owned(),
                    detail_message: Some(class_name.to_string()),
                }),
            ));
        };

        if initialize {
            let descriptor =
                class_reference_descriptor_from_value(&class_reference).ok_or_else(|| {
                    FenestraError::new("Class.forName produced an invalid Class reference")
                })?;
            match self.ensure_class_initialized(descriptor, depth + 1)? {
                ClassInitializationResult::Complete => {}
                ClassInitializationResult::Throw(exception) => {
                    return Ok(DexExecutionResult::Throw(exception));
                }
                ClassInitializationResult::Parked(mut execution) => {
                    execution.replace_void_result_after_current_steps(class_reference);
                    return Ok(DexExecutionResult::Parked(execution));
                }
            }
        }

        Ok(DexExecutionResult::Value(class_reference))
    }

    pub(crate) fn class_loader_load_class(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let bootstrap_only = match &invocation.arguments[0] {
            DexValue::Reference(loader)
                if loader.as_ref() == "Ljava/lang/ClassLoader;.bootstrap" =>
            {
                true
            }
            DexValue::Reference(loader) if loader.as_ref() == "Ljava/lang/ClassLoader;.app" => {
                false
            }
            DexValue::Object(_) | DexValue::Reference(_) => return None,
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };
        let DexValue::String(class_name) = &invocation.arguments[1] else {
            if matches!(invocation.arguments[1], DexValue::Null | DexValue::Int(0)) {
                return Some(DexExecutionResult::Throw(
                    self.allocate_generated_exception(DexGeneratedException {
                        class_descriptor: "Ljava/lang/NullPointerException;".to_owned(),
                        detail_message: None,
                    }),
                ));
            }
            return None;
        };

        // cite: libcore ClassLoader.java#loadClass
        let class_reference = class_for_name_descriptor(class_name)
            .filter(|_| !class_name.starts_with('['))
            .and_then(|descriptor| {
                self.class_reference_for_descriptor(&descriptor, bootstrap_only)
            });
        if let Some(class_reference) = class_reference {
            return Some(DexExecutionResult::Value(class_reference));
        }

        Some(DexExecutionResult::Throw(
            self.allocate_generated_exception(DexGeneratedException {
                class_descriptor: "Ljava/lang/ClassNotFoundException;".to_owned(),
                detail_message: Some(class_name.to_string()),
            }),
        ))
    }

    pub(crate) fn class_get_class_loader(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.class_loader_of(class_reference_descriptor_from_value(
            &invocation.arguments[0],
        )?)
    }

    // cite: libcore Class.java#getClassLoader
    pub(crate) fn class_loader_of(&self, descriptor: &str) -> Option<DexValue> {
        if is_primitive_descriptor(descriptor) {
            return Some(DexValue::Null);
        }

        let bootstrap_loader = self.class_descriptor_uses_bootstrap_loader(descriptor)?;

        Some(DexValue::Reference(std::rc::Rc::from(
            if bootstrap_loader {
                BOOT_CLASS_LOADER
            } else {
                APP_CLASS_LOADER
            },
        )))
    }

    fn class_reference_for_descriptor(
        &self,
        descriptor: &str,
        bootstrap_only: bool,
    ) -> Option<DexValue> {
        if !self.class_descriptor_available_to_loader(descriptor, bootstrap_only) {
            return None;
        }

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/lang/Class;:{descriptor}"
        ))))
    }

    fn class_descriptor_available_to_loader(&self, descriptor: &str, bootstrap_only: bool) -> bool {
        if let Some(component) = descriptor.strip_prefix('[') {
            if is_primitive_descriptor(component) {
                return component != "V";
            }
            return self.class_descriptor_available_to_loader(component, bootstrap_only);
        }

        is_bootstrap_class_descriptor(descriptor)
            || crate::java_library::has_class(descriptor)
            || (!bootstrap_only && self.load_class(descriptor).is_some())
    }

    fn class_descriptor_uses_bootstrap_loader(&self, descriptor: &str) -> Option<bool> {
        if let Some(component) = descriptor.strip_prefix('[') {
            if is_primitive_descriptor(component) {
                return Some(true);
            }
            return self.class_descriptor_uses_bootstrap_loader(component);
        }

        if crate::java_library::has_class(descriptor) {
            return Some(true);
        }
        if self.load_class(descriptor).is_some() {
            return Some(false);
        }
        is_bootstrap_class_descriptor(descriptor).then_some(true)
    }

    // cite: art class.cc#Class::IsInSamePackage
    fn class_descriptors_share_runtime_package(&self, left: &str, right: &str) -> bool {
        let Some(left_bootstrap_loader) = self.class_descriptor_uses_bootstrap_loader(left) else {
            return false;
        };
        let Some(right_bootstrap_loader) = self.class_descriptor_uses_bootstrap_loader(right)
        else {
            return false;
        };
        if left_bootstrap_loader != right_bootstrap_loader {
            return false;
        }

        let left_package = left
            .rsplit_once('/')
            .map(|(package, _)| package)
            .unwrap_or("");
        let right_package = right
            .rsplit_once('/')
            .map(|(package, _)| package)
            .unwrap_or("");
        left_package == right_package
    }

    // cite: art reflection.cc#VerifyAccess
    fn class_new_instance_constructor_accessible(
        &self,
        declaring_class: &str,
        access_flags: u32,
        caller_class: &str,
    ) -> bool {
        if access_flags & JAVA_ACC_PUBLIC != 0 || declaring_class == caller_class {
            return true;
        }
        if access_flags & JAVA_ACC_PRIVATE != 0 {
            return false;
        }

        self.class_descriptors_share_runtime_package(declaring_class, caller_class)
    }

    pub(crate) fn class_new_instance(
        &self,
        invocation: &DexInvocation,
        caller_descriptor: Option<&str>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if invocation.arguments.len() != 1 {
            return Err(FenestraError::new(format!(
                "Class.newInstance expected 1 argument, got {}",
                invocation.arguments.len()
            )));
        }

        // cite: art entrypoint_utils-inl.h#FindMethodToCall
        if matches!(invocation.arguments[0], DexValue::Null | DexValue::Int(0)) {
            return Ok(DexExecutionResult::Throw(
                self.allocate_generated_exception(DexGeneratedException {
                    class_descriptor: "Ljava/lang/NullPointerException;".to_owned(),
                    detail_message: None,
                }),
            ));
        }

        let descriptor = class_reference_descriptor_from_value(&invocation.arguments[0])
            .ok_or_else(|| FenestraError::new("Class.newInstance receiver is not a Class"))?;
        let pretty_class = class_new_instance_pretty_class(descriptor)?;
        let loaded_class = self.load_class(descriptor);

        // cite: art java_lang_Class.cc#Class_newInstance
        if is_primitive_descriptor(descriptor) || descriptor.starts_with('[') {
            return Ok(self.class_new_instance_failure(
                "Ljava/lang/InstantiationException;",
                format!("{pretty_class} cannot be instantiated"),
            ));
        }

        if loaded_class.is_none() {
            return match bootstrap_new_instance_kind(descriptor) {
                Some(BootstrapNewInstanceKind::Abstract) => {
                    Ok(self.class_new_instance_failure(
                        "Ljava/lang/InstantiationException;",
                        format!("{pretty_class} cannot be instantiated"),
                    ))
                }
                Some(BootstrapNewInstanceKind::MissingZeroArgumentConstructor) => {
                    Ok(self.class_new_instance_failure(
                        "Ljava/lang/InstantiationException;",
                        format!("{pretty_class} has no zero argument constructor"),
                    ))
                }
                Some(BootstrapNewInstanceKind::PublicZeroArgumentConstructor) => {
                    if descriptor == "Ljava/lang/String;" {
                        // cite: art java_lang_Class.cc#Class_newInstance
                        Ok(DexExecutionResult::Value(DexValue::String(
                            std::rc::Rc::from(""),
                        )))
                    } else {
                        self.class_new_instance_bootstrap(descriptor, depth)
                    }
                }
                None => Err(FenestraError::new(format!(
                    "Class.newInstance bootstrap class metadata is not implemented yet\nclass: {descriptor}\nnext missing primitive: Class.newInstance class metadata {descriptor}"
                ))),
            };
        }

        let access_flags = loaded_class
            .as_ref()
            .map(|loaded| loaded.class_def.access_flags)
            .ok_or_else(|| FenestraError::new("Class.newInstance lost loaded class metadata"))?;

        // cite: art java_lang_Class.cc#Class_newInstance
        if access_flags & (JAVA_ACC_INTERFACE | JAVA_ACC_ABSTRACT) != 0 {
            return Ok(self.class_new_instance_failure(
                "Ljava/lang/InstantiationException;",
                format!("{pretty_class} cannot be instantiated"),
            ));
        }

        // cite: art class-inl.h#Class::CanAccess
        // cite: art java_lang_Class.cc#Class_newInstance
        if access_flags & JAVA_ACC_PUBLIC == 0 {
            let caller_descriptor = caller_descriptor.ok_or_else(|| {
                FenestraError::new(format!(
                    "Class.newInstance cannot check access without the Java caller\nclass: {descriptor}"
                ))
            })?;
            if !self.class_descriptors_share_runtime_package(descriptor, caller_descriptor) {
                return Ok(self.class_new_instance_failure(
                    "Ljava/lang/IllegalAccessException;",
                    format!(
                        "{pretty_class} is not accessible from {}",
                        class_new_instance_pretty_class(caller_descriptor)?
                    ),
                ));
            }
        }

        let constructor_method = DexMethodId {
            class_descriptor: descriptor.to_owned(),
            name: "<init>".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };

        // cite: art class.cc#Class::GetDeclaredConstructor
        // cite: art java_lang_Class.cc#Class_newInstance
        let Some(constructor) = self.resolve_exact_method(&constructor_method)? else {
            return Ok(self.class_new_instance_failure(
                "Ljava/lang/InstantiationException;",
                format!("{pretty_class} has no zero argument constructor"),
            ));
        };

        let receiver = self.allocate_object(descriptor.to_owned());

        // cite: art reflection.cc#VerifyAccess
        // cite: art java_lang_Class.cc#Class_newInstance
        if constructor.encoded_method.access_flags & JAVA_ACC_PUBLIC == 0 {
            let caller_descriptor = caller_descriptor.ok_or_else(|| {
                FenestraError::new(format!(
                    "Class.newInstance cannot check constructor access without the Java caller\nclass: {descriptor}"
                ))
            })?;
            if !self.class_new_instance_constructor_accessible(
                descriptor,
                constructor.encoded_method.access_flags,
                caller_descriptor,
            ) {
                return Ok(self.class_new_instance_failure(
                    "Ljava/lang/IllegalAccessException;",
                    format!(
                        "void {}.<init>() is not accessible from {}",
                        descriptor_to_pretty_name(descriptor).ok_or_else(|| {
                            FenestraError::new(format!(
                                "Class.newInstance target descriptor is invalid\ndescriptor: {descriptor}"
                            ))
                        })?,
                        class_new_instance_pretty_class(caller_descriptor)?
                    ),
                ));
            }
        }

        // cite: art java_lang_Class.cc#Class_newInstance
        match self.ensure_class_initialized(descriptor, depth + 1)? {
            ClassInitializationResult::Complete => {}
            ClassInitializationResult::Throw(exception) => {
                return Ok(DexExecutionResult::Throw(exception));
            }
            ClassInitializationResult::Parked(mut execution) => {
                self.append_parked_invoke_exact_void(
                    &mut execution,
                    constructor_method,
                    vec![receiver.clone()],
                );
                execution.replace_void_result_after_current_steps(receiver);
                return Ok(DexExecutionResult::Parked(execution));
            }
        }
        let result = self.execute_method(
            None,
            &constructor,
            Some(std::slice::from_ref(&receiver)),
            depth + 1,
        )?;

        // cite: libcore Class.java#newInstance
        match result {
            DexExecutionResult::Void => Ok(DexExecutionResult::Value(receiver)),
            DexExecutionResult::Throw(exception) => Ok(DexExecutionResult::Throw(exception)),
            DexExecutionResult::Parked(mut execution) => {
                execution.replace_void_result_after_current_steps(receiver);
                Ok(DexExecutionResult::Parked(execution))
            }
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => Err(FenestraError::new(
                "Class.newInstance constructor returned a value",
            )),
        }
    }

    fn class_new_instance_bootstrap(
        &self,
        descriptor: &str,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let constructor = DexMethodId {
            class_descriptor: descriptor.to_owned(),
            name: "<init>".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        // cite: art java_lang_Class.cc#Class_newInstance
        let receiver = self.allocate_object(descriptor.to_owned());
        let invocation = DexInvocation {
            kind: DexInvokeKind::Direct,
            range: false,
            method_index: 0,
            argument_registers: std::iter::once(0).collect(),
            arguments: std::iter::once(receiver.clone()).collect(),
        };
        match self.ensure_class_initialized(descriptor, depth + 1)? {
            ClassInitializationResult::Complete => {}
            ClassInitializationResult::Throw(exception) => {
                return Ok(DexExecutionResult::Throw(exception));
            }
            ClassInitializationResult::Parked(mut execution) => {
                self.append_parked_invoke_builtin_void(&mut execution, constructor, invocation);
                execution.replace_void_result_after_current_steps(receiver);
                return Ok(DexExecutionResult::Parked(execution));
            }
        }
        match self.invoke_builtin_method(&constructor, Some(&invocation)) {
            Some(DexExecutionResult::Void) => Ok(DexExecutionResult::Value(receiver)),
            None => Err(FenestraError::new(format!(
                "Class.newInstance bootstrap constructor metadata is not implemented yet\nclass: {descriptor}\nnext missing primitive: Class.newInstance constructor metadata {descriptor}"
            ))),
            Some(DexExecutionResult::Throw(exception)) => Ok(DexExecutionResult::Throw(exception)),
            Some(DexExecutionResult::Parked(mut execution)) => {
                execution.replace_void_result_after_current_steps(receiver);
                Ok(DexExecutionResult::Parked(execution))
            }
            Some(DexExecutionResult::Int(_) | DexExecutionResult::Value(_)) => Err(
                FenestraError::new("Class.newInstance bootstrap constructor returned a value"),
            ),
        }
    }

    fn class_new_instance_failure(
        &self,
        class_descriptor: &str,
        detail_message: String,
    ) -> DexExecutionResult {
        DexExecutionResult::Throw(self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: class_descriptor.to_owned(),
            detail_message: Some(detail_message),
        }))
    }

    pub(crate) fn reflect_array_new_instance(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let component_descriptor = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        if component_descriptor == "V" {
            return None;
        }

        let DexValue::Int(length) = invocation.arguments[1] else {
            return None;
        };

        self.allocate_array(format!("[{component_descriptor}"), length)
    }

    pub(crate) fn class_get_superclass(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;

        if descriptor == "Ljava/lang/Object;" {
            return Some(DexValue::Null);
        }

        let Some(superclass) = self.superclass_descriptor(descriptor) else {
            return Some(DexValue::Null);
        };

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/lang/Class;:{superclass}"
        ))))
    }

    pub(crate) fn class_get_generic_superclass(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        self.class_get_superclass(invocation)
    }

    pub(crate) fn class_get_interfaces(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;

        let interfaces = self
            .class_interface_descriptors(descriptor)
            .into_iter()
            .map(|interface_descriptor| {
                DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/lang/Class;:{interface_descriptor}"
                )))
            })
            .collect();

        Some(self.allocate_filled_array("[Ljava/lang/Class;".to_owned(), interfaces))
    }

    pub(crate) fn class_get_generic_interfaces(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;

        let interfaces = self
            .class_interface_descriptors(descriptor)
            .into_iter()
            .map(|interface_descriptor| {
                DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/lang/Class;:{interface_descriptor}"
                )))
            })
            .collect();

        Some(self.allocate_filled_array("[Ljava/lang/reflect/Type;".to_owned(), interfaces))
    }

    pub(crate) fn class_get_declared_fields(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;

        if let Some(loaded_class) = self.load_class(descriptor) {
            let mut fields = Vec::new();

            for encoded_field in loaded_class
                .class_def
                .static_fields
                .iter()
                .chain(loaded_class.class_def.instance_fields.iter())
            {
                let field = self
                    .field_id(loaded_class.dex_file_index, encoded_field.field_index)
                    .ok()?;
                fields.push(reflect_dex_field_value(&field, encoded_field.access_flags));
            }

            return Some(
                self.allocate_filled_array("[Ljava/lang/reflect/Field;".to_owned(), fields),
            );
        }

        // cite: libcore Class.java#getDeclaredFields
        let fields = crate::framework::FrameworkRegistry::global()
            .static_field_names(descriptor)
            .into_iter()
            .map(|name| {
                DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/lang/reflect/Field;:{descriptor}:{name}"
                )))
            })
            .collect();
        Some(self.allocate_filled_array("[Ljava/lang/reflect/Field;".to_owned(), fields))
    }

    pub(crate) fn class_get_declared_field(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if invocation.arguments[0] == DexValue::Null {
            return Some(DexExecutionResult::Value(DexValue::Null));
        }

        let descriptor = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        let DexValue::String(field_name) = &invocation.arguments[1] else {
            return None;
        };

        if let Some(loaded_class) = self.load_class(descriptor) {
            // cite: libcore Class.java#getDeclaredField
            return Some(match self.dex_class_field(&loaded_class, field_name) {
                Some((field, access_flags)) => {
                    DexExecutionResult::Value(reflect_dex_field_value(&field, access_flags))
                }
                None => self.no_such_field(field_name),
            });
        }

        let Some(field) = reflect_bootstrap_field(descriptor, field_name) else {
            // cite: libcore Buffer.java#Buffer
            let absent = descriptor == "Ljava/nio/Buffer;"
                || framework_class_never_has(descriptor, field_name);
            return absent.then(|| self.no_such_field(field_name));
        };

        Some(DexExecutionResult::Value(reflect_framework_field_value(
            &field,
        )))
    }

    // cite: libcore Class.java#getField
    pub(crate) fn class_get_field(&self, invocation: &DexInvocation) -> Option<DexExecutionResult> {
        let [class, DexValue::String(field_name)] = invocation.arguments.as_slice() else {
            return None;
        };
        let classes = self.field_lookup_order(class_reference_descriptor_from_value(class)?);
        let field = classes.iter().find_map(|class| {
            let Some(loaded_class) = self.load_class(class) else {
                return reflect_bootstrap_field(class, field_name)
                    .map(|field| reflect_framework_field_value(&field));
            };
            self.dex_class_field(&loaded_class, field_name)
                .filter(|(_, access_flags)| access_flags & crate::framework::ACC_PUBLIC != 0)
                .map(|(field, access_flags)| reflect_dex_field_value(&field, access_flags))
        });
        if let Some(field) = field {
            return Some(DexExecutionResult::Value(field));
        }
        classes
            .iter()
            .all(|class| {
                self.load_class(class).is_some() || framework_class_never_has(class, field_name)
            })
            .then(|| self.no_such_field(field_name))
    }

    // cite: art java_lang_Class.cc#GetPublicFieldRecursive
    fn field_lookup_order(&self, class_descriptor: &str) -> Vec<String> {
        let mut order = vec![class_descriptor.to_owned()];
        for interface in self.class_interface_descriptors(class_descriptor) {
            order.extend(self.field_lookup_order(&interface));
        }
        if let Some(superclass) = self.superclass_descriptor(class_descriptor) {
            order.extend(self.field_lookup_order(&superclass));
        }
        order
    }

    fn dex_class_field(
        &self,
        loaded_class: &LoadedClass,
        field_name: &str,
    ) -> Option<(std::rc::Rc<DexFieldId>, u32)> {
        let class = &loaded_class.class_def;
        class
            .static_fields
            .iter()
            .chain(class.instance_fields.iter())
            .find_map(|encoded_field| {
                let field = self
                    .field_id(loaded_class.dex_file_index, encoded_field.field_index)
                    .ok()?;
                (field.name == field_name).then_some((field, encoded_field.access_flags))
            })
    }

    fn no_such_field(&self, field_name: &str) -> DexExecutionResult {
        DexExecutionResult::Throw(self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Ljava/lang/NoSuchFieldException;".to_owned(),
            detail_message: Some(field_name.to_owned()),
        }))
    }

    pub(crate) fn class_is_assignable_from(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let target = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        if invocation.arguments[1] == DexValue::Null {
            return Some(0);
        }

        let candidate = class_reference_descriptor_from_value(&invocation.arguments[1])?;
        Some(i32::from(self.descriptor_matches_type(candidate, target)))
    }

    pub(crate) fn class_get_modifiers(&self, invocation: &DexInvocation) -> Option<i32> {
        let descriptor = class_reference_descriptor(invocation)?;

        let mut access_flags = self.class_access_flags(descriptor);
        if descriptor.contains('$') {
            access_flags |= DEX_ACC_STATIC;
        }

        i32::try_from(access_flags).ok()
    }

    // cite: libcore Class.java#getAccessFlags
    pub(crate) fn class_access_flags(&self, descriptor: &str) -> u32 {
        self.load_class(descriptor)
            .map(|loaded_class| loaded_class.class_def.access_flags)
            .unwrap_or_else(|| bootstrap_class_modifiers(descriptor))
    }

    // cite: libcore Class.java#getAnnotation
    pub(crate) fn class_get_annotation(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let descriptor = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        let annotation_descriptor =
            class_reference_descriptor_from_value(&invocation.arguments[1])?;

        if let Some(annotation) =
            self.declared_runtime_annotation(descriptor, annotation_descriptor)
        {
            return self.annotation_instance(&annotation);
        }

        if !self.annotation_type_is_inherited(annotation_descriptor) {
            return Some(DexValue::Null);
        }

        let mut superclass = self
            .load_class(descriptor)
            .and_then(|loaded_class| loaded_class.class_def.superclass_descriptor.clone());
        while let Some(descriptor) = superclass {
            if let Some(annotation) =
                self.declared_runtime_annotation(&descriptor, annotation_descriptor)
            {
                return self.annotation_instance(&annotation);
            }
            superclass = self
                .load_class(&descriptor)
                .and_then(|loaded_class| loaded_class.class_def.superclass_descriptor.clone());
        }

        Some(DexValue::Null)
    }

    // cite: art dex_file_annotations.cc#GetAnnotationForClass
    fn declared_runtime_annotation(
        &self,
        descriptor: &str,
        annotation_descriptor: &str,
    ) -> Option<DexAnnotation> {
        let loaded_class = self.load_class(descriptor)?;
        let annotations = self.dex_files()[loaded_class.dex_file_index]
            .class_annotations(&loaded_class.class_def)
            .ok()?;

        annotations.into_iter().find(|annotation| {
            annotation.visibility == DEX_VISIBILITY_RUNTIME
                && annotation.type_descriptor == annotation_descriptor
        })
    }

    // cite: libcore Field.java#getAnnotation, isAnnotationPresent
    // cite: art dex_file_annotations.cc#GetAnnotationForField
    pub(crate) fn field_get_annotation(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let annotation_descriptor =
            class_reference_descriptor_from_value(&invocation.arguments[1])?;
        let annotations = self.field_runtime_annotations(&invocation.arguments[0])?;
        match annotations
            .into_iter()
            .find(|annotation| annotation.type_descriptor == annotation_descriptor)
        {
            Some(annotation) => self.annotation_instance(&annotation),
            None => Some(DexValue::Null),
        }
    }

    // cite: libcore Field.java#getAnnotations, getDeclaredAnnotations
    // cite: art dex_file_annotations.cc#GetAnnotationsForField
    pub(crate) fn field_get_annotations(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let [field] = invocation.arguments.as_slice() else {
            return None;
        };
        let annotations = self.field_runtime_annotations(field)?;
        self.annotation_array(&annotations)
    }

    fn field_runtime_annotations(&self, field: &DexValue) -> Option<Vec<DexAnnotation>> {
        let field = reflect_field_reference(field)?.field;
        let Some(loaded_class) = self.load_class(&field.class_descriptor) else {
            return Some(Vec::new());
        };
        let dex_file = &self.dex_files()[loaded_class.dex_file_index];
        let class_def = &loaded_class.class_def;
        let encoded = class_def
            .static_fields
            .iter()
            .chain(&class_def.instance_fields)
            .find(|encoded| {
                dex_file
                    .field(encoded.field_index)
                    .is_ok_and(|candidate| candidate.name == field.name)
            });
        let Some(encoded) = encoded else {
            return Some(Vec::new());
        };
        let annotations = dex_file
            .field_annotations(class_def, encoded.field_index)
            .ok()?;
        Some(runtime_visible(annotations))
    }

    pub(crate) fn reflected_method_site(&self, method: &DexValue) -> Option<(usize, u32)> {
        let (class_descriptor, method_name, proto_key) = reflect_method_parts(method)?;
        let loaded_class = self.load_class(class_descriptor)?;
        let dex_file = &self.dex_files()[loaded_class.dex_file_index];
        let class_def = &loaded_class.class_def;
        class_def
            .direct_methods
            .iter()
            .chain(&class_def.virtual_methods)
            .find(|encoded| {
                dex_file
                    .method(encoded.method_index)
                    .is_ok_and(|candidate| {
                        candidate.name == method_name
                            && reflect_proto_key(&candidate.proto) == proto_key
                    })
            })
            .map(|encoded| (loaded_class.dex_file_index, encoded.method_index))
    }

    // cite: libcore Method.java#getAnnotation, isAnnotationPresent
    // cite: art dex_file_annotations.cc#GetAnnotationForMethod
    pub(crate) fn method_get_annotation(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let annotation_descriptor =
            class_reference_descriptor_from_value(&invocation.arguments[1])?;
        let annotations = self.method_runtime_annotations(&invocation.arguments[0])?;
        match annotations
            .into_iter()
            .find(|annotation| annotation.type_descriptor == annotation_descriptor)
        {
            Some(annotation) => self.annotation_instance(&annotation),
            None => Some(DexValue::Null),
        }
    }

    // cite: libcore Method.java#getAnnotations, getDeclaredAnnotations
    // cite: art dex_file_annotations.cc#GetAnnotationsForMethod
    pub(crate) fn method_get_annotations(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let [method] = invocation.arguments.as_slice() else {
            return None;
        };
        let annotations = self.method_runtime_annotations(method)?;
        self.annotation_array(&annotations)
    }

    fn method_runtime_annotations(&self, method: &DexValue) -> Option<Vec<DexAnnotation>> {
        let (class_descriptor, _, _) = reflect_method_parts(method)?;
        let Some(loaded_class) = self.load_class(class_descriptor) else {
            return Some(Vec::new());
        };
        let Some((dex_file_index, method_index)) = self.reflected_method_site(method) else {
            return Some(Vec::new());
        };
        let annotations = self.dex_files()[dex_file_index]
            .method_annotations(&loaded_class.class_def, method_index)
            .ok()?;
        Some(runtime_visible(annotations))
    }

    fn annotation_array(&self, annotations: &[DexAnnotation]) -> Option<DexValue> {
        let instances = annotations
            .iter()
            .map(|annotation| self.annotation_instance(annotation))
            .collect::<Option<Vec<_>>>()?;
        Some(self.allocate_filled_array("[Ljava/lang/annotation/Annotation;".to_owned(), instances))
    }

    // cite: libcore Method.java#getParameterAnnotations
    // cite: art dex_file_annotations.cc#GetParameterAnnotations
    pub(crate) fn method_get_parameter_annotations(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let (class_descriptor, _, key) = reflect_method_parts(&invocation.arguments[0])?;
        let (parameters, _) = parse_reflect_proto_key(key)?;
        let loaded_class = self.load_class(class_descriptor)?;
        let (dex_file_index, method_index) =
            self.reflected_method_site(&invocation.arguments[0])?;
        let declared = self.dex_files()[dex_file_index]
            .method_parameter_annotations(&loaded_class.class_def, method_index)
            .ok()?;
        let mut per_parameter = Vec::with_capacity(parameters.len());
        for index in 0..parameters.len() {
            let mut instances = Vec::new();
            for annotation in declared
                .as_ref()
                .and_then(|lists| lists.get(index))
                .into_iter()
                .flatten()
                .filter(|annotation| annotation.visibility == DEX_VISIBILITY_RUNTIME)
            {
                instances.push(self.annotation_instance(annotation)?);
            }
            per_parameter.push(
                self.allocate_filled_array(
                    "[Ljava/lang/annotation/Annotation;".to_owned(),
                    instances,
                ),
            );
        }
        Some(self.allocate_filled_array(
            "[[Ljava/lang/annotation/Annotation;".to_owned(),
            per_parameter,
        ))
    }

    // cite: libcore Class.java#getAnnotation
    fn annotation_type_is_inherited(&self, annotation_descriptor: &str) -> bool {
        self.declared_runtime_annotation(annotation_descriptor, "Ljava/lang/annotation/Inherited;")
            .is_some()
    }

    fn annotation_instance(&self, annotation: &DexAnnotation) -> Option<DexValue> {
        let object = self.allocate_object(annotation.type_descriptor.clone());
        let object_key = map_identity_key(&object);
        for element in &annotation.elements {
            let value = self.annotation_element_dex_value(&element.value, OBJECT_ARRAY)?;
            self.insert_annotation_element(object_key.clone(), element.name.clone(), value);
        }
        // cite: art dex_file_annotations.cc#GetAnnotationValue, ProcessAnnotationValue (an element
        // that the annotation item does not carry takes the AnnotationDefault of its annotation class)
        for default in self.annotation_defaults(&annotation.type_descriptor) {
            if annotation
                .elements
                .iter()
                .any(|element| element.name == default.name)
            {
                continue;
            }
            if let Some(value) = self.annotation_element_dex_value(&default.value, OBJECT_ARRAY) {
                self.insert_annotation_element(object_key.clone(), default.name, value);
            }
        }

        Some(object)
    }

    // cite: art dex_file_annotations.cc#GetAnnotationDefaultValue; dalvik.annotation.AnnotationDefault
    fn annotation_defaults(&self, annotation_descriptor: &str) -> Vec<DexAnnotationElement> {
        let Some(loaded_class) = self.load_class(annotation_descriptor) else {
            return Vec::new();
        };
        let Ok(annotations) = self.dex_files()[loaded_class.dex_file_index]
            .class_annotations(&loaded_class.class_def)
        else {
            return Vec::new();
        };
        for annotation in annotations {
            if annotation.type_descriptor != "Ldalvik/annotation/AnnotationDefault;" {
                continue;
            }
            for element in annotation.elements {
                if let (true, DexAnnotationValue::Annotation(defaults)) =
                    (element.name == "value", element.value)
                {
                    return defaults.elements;
                }
            }
        }
        Vec::new()
    }

    // cite: libcore Class.java#getRecordAnnotationElement
    // cite: art java_lang_Class.cc#Class_getRecordAnnotationElement
    pub(crate) fn record_annotation_element(
        &self,
        descriptor: &str,
        name: &str,
        array_descriptor: &str,
    ) -> Option<DexValue> {
        let loaded_class = self.load_class(descriptor)?;
        let annotations = self.dex_files()[loaded_class.dex_file_index]
            .class_annotations(&loaded_class.class_def)
            .ok()?;
        let element = annotations
            .iter()
            .filter(|annotation| annotation.type_descriptor == "Ldalvik/annotation/Record;")
            .flat_map(|annotation| &annotation.elements)
            .find(|element| element.name == name);
        match element {
            Some(element) => self.annotation_element_dex_value(&element.value, array_descriptor),
            None => Some(DexValue::Null),
        }
    }

    fn annotation_element_dex_value(
        &self,
        value: &DexAnnotationValue,
        array_descriptor: &str,
    ) -> Option<DexValue> {
        match value {
            DexAnnotationValue::Int(value) => Some(DexValue::Int(*value)),
            DexAnnotationValue::Long(value) => Some(DexValue::Long(*value)),
            DexAnnotationValue::Float(value) => Some(DexValue::Float(*value)),
            DexAnnotationValue::Double(value) => Some(DexValue::Long(value.to_bits() as i64)),
            DexAnnotationValue::String(value) => {
                Some(DexValue::String(std::rc::Rc::from(value.clone())))
            }
            DexAnnotationValue::Type(descriptor) => Some(DexValue::Reference(std::rc::Rc::from(
                format!("Ljava/lang/Class;:{descriptor}"),
            ))),
            DexAnnotationValue::Boolean(value) => Some(DexValue::Int(i32::from(*value))),
            DexAnnotationValue::Null => Some(DexValue::Null),
            DexAnnotationValue::Array(values) => {
                let values = values
                    .iter()
                    .map(|value| self.annotation_element_dex_value(value, &array_descriptor[1..]))
                    .collect::<Option<Vec<DexValue>>>()?;

                Some(self.allocate_filled_array(array_descriptor.to_owned(), values))
            }
            // cite: art dex_file_annotations.cc#ProcessAnnotationValue (kEnum reads the static field)
            DexAnnotationValue::Enum(field) => {
                // cite: art dex_file_annotations.cc#ProcessAnnotationValue
                match self.ensure_class_initialized(&field.class_descriptor, 0) {
                    Ok(ClassInitializationResult::Complete) => {}
                    _ => return None,
                }
                self.enum_value_by_name(&field.class_descriptor, &field.name)
            }
            DexAnnotationValue::Annotation(annotation) => {
                self.annotation_instance(&DexAnnotation {
                    visibility: DEX_VISIBILITY_RUNTIME,
                    type_descriptor: annotation.type_descriptor.clone(),
                    elements: annotation.elements.clone(),
                })
            }
            DexAnnotationValue::Method(_) | DexAnnotationValue::Unsupported { .. } => None,
        }
    }

    pub(crate) fn annotation_element_value(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 || !method.proto.parameters.is_empty() {
            return None;
        }

        let receiver_key = map_identity_key(&invocation.arguments[0]);
        self.get_annotation_element(&receiver_key, &method.name)
    }

    pub(crate) fn class_is_interface(&self, invocation: &DexInvocation) -> Option<i32> {
        let descriptor = class_reference_descriptor(invocation)?;

        let is_interface = self
            .load_class(descriptor)
            .map(|loaded_class| (loaded_class.class_def.access_flags & JAVA_ACC_INTERFACE) != 0)
            .unwrap_or_else(|| is_bootstrap_interface_descriptor(descriptor));

        Some(i32::from(is_interface))
    }

    // cite: libcore Class.java#isSynthetic, isAnnotation, getModifiers
    pub(crate) fn class_is_synthetic(&self, invocation: &DexInvocation) -> Option<i32> {
        let descriptor = class_reference_descriptor(invocation)?;
        let flags = match self.load_class(descriptor) {
            Some(class) => class.class_def.access_flags,
            None if is_bootstrap_class_descriptor(descriptor) => 0,
            None => return None,
        };
        Some(i32::from(flags & JAVA_ACC_SYNTHETIC != 0))
    }

    pub(crate) fn class_is_annotation(&self, invocation: &DexInvocation) -> Option<i32> {
        let descriptor = class_reference_descriptor(invocation)?;
        let loaded_class = self.load_class(descriptor)?;
        Some(i32::from(
            loaded_class.class_def.access_flags & JAVA_ACC_ANNOTATION != 0,
        ))
    }

    // cite: libcore Class.java#isEnum (getSuperclass() == Enum.class)
    pub(crate) fn class_is_enum(&self, invocation: &DexInvocation) -> Option<i32> {
        let descriptor = class_reference_descriptor(invocation)?;
        if descriptor == "Ljava/lang/Enum;" {
            return Some(0);
        }
        let is_enum = match self.load_class(descriptor) {
            Some(loaded_class) => {
                loaded_class.class_def.access_flags & JAVA_ACC_ENUM != 0
                    && loaded_class.class_def.superclass_descriptor.as_deref()
                        == Some("Ljava/lang/Enum;")
            }
            None => {
                self.class_get_superclass(invocation)
                    == Some(DexValue::Reference(std::rc::Rc::from(
                        "Ljava/lang/Class;:Ljava/lang/Enum;",
                    )))
            }
        };

        Some(i32::from(is_enum))
    }

    pub(crate) fn class_has_annotation(
        &self,
        descriptor: &str,
        annotation_type: &str,
    ) -> Option<bool> {
        let Some(loaded_class) = self.load_class(descriptor) else {
            return Some(false);
        };
        let annotations = self.dex_files()[loaded_class.dex_file_index]
            .class_annotations(&loaded_class.class_def)
            .ok()?;
        Some(
            annotations
                .iter()
                .any(|annotation| annotation.type_descriptor == annotation_type),
        )
    }

    // cite: art dex_file_annotations.cc#GetDeclaredClasses (dalvik.annotation.MemberClasses)
    pub(crate) fn class_get_declared_classes(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;
        let mut members = Vec::new();
        if let Some(loaded_class) = self.load_class(descriptor) {
            let annotations = self.dex_files()[loaded_class.dex_file_index]
                .class_annotations(&loaded_class.class_def)
                .ok()?;
            for annotation in annotations {
                if annotation.type_descriptor != "Ldalvik/annotation/MemberClasses;" {
                    continue;
                }
                for element in annotation.elements {
                    if let (true, DexAnnotationValue::Array(values)) =
                        (element.name == "value", element.value)
                    {
                        for value in values {
                            if let DexAnnotationValue::Type(member) = value {
                                members.push(member);
                            }
                        }
                    }
                }
            }
        }

        self.allocate_class_array(&members)
    }

    // cite: art dex_file_annotations.cc#GetDeclaringClass
    pub(crate) fn class_get_declaring_class(&self, invocation: &DexInvocation) -> Option<DexValue> {
        self.class_declaring_class_of(class_reference_descriptor(invocation)?)
    }

    pub(crate) fn class_declaring_class_value(&self, descriptor: &str) -> DexValue {
        self.class_declaring_class_of(descriptor)
            .unwrap_or(DexValue::Null)
    }

    // cite: art dex_file_annotations.cc#GetDeclaringClass
    fn class_declaring_class_of(&self, descriptor: &str) -> Option<DexValue> {
        let Some(loaded_class) = self.load_class(descriptor) else {
            return Some(DexValue::Null);
        };
        let annotations = self.dex_files()[loaded_class.dex_file_index]
            .class_annotations(&loaded_class.class_def)
            .ok()?;
        for annotation in annotations {
            if annotation.type_descriptor != "Ldalvik/annotation/EnclosingClass;" {
                continue;
            }
            for element in annotation.elements {
                if let (true, DexAnnotationValue::Type(enclosing)) =
                    (element.name == "value", element.value)
                {
                    return Some(DexValue::Reference(std::rc::Rc::from(format!(
                        "Ljava/lang/Class;:{enclosing}"
                    ))));
                }
            }
        }
        Some(DexValue::Null)
    }

    // cite: libcore Class.java#getEnclosingClass
    // cite: art dex_file_annotations.cc#GetEnclosingClass
    pub(crate) fn class_get_enclosing_class(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;
        match self.enclosing_method(descriptor)? {
            Some(method) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Class;:{}",
                method.class_descriptor
            )))),
            None => self.class_get_declaring_class(invocation),
        }
    }

    // cite: art dex_file_annotations.cc#GetEnclosingMethod
    fn enclosing_method(&self, descriptor: &str) -> Option<Option<DexMethodId>> {
        let Some(loaded_class) = self.load_class(descriptor) else {
            return Some(None);
        };
        let annotations = self.dex_files()[loaded_class.dex_file_index]
            .class_annotations(&loaded_class.class_def)
            .ok()?;
        Some(
            annotations
                .into_iter()
                .filter(|annotation| {
                    annotation.type_descriptor == "Ldalvik/annotation/EnclosingMethod;"
                })
                .flat_map(|annotation| annotation.elements)
                .find_map(|element| match element.value {
                    DexAnnotationValue::Method(method) if element.name == "value" => Some(method),
                    _ => None,
                }),
        )
    }

    // cite: libcore Class.java#getEnclosingMethod
    pub(crate) fn class_get_enclosing_method(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let method = self.enclosing_method(class_reference_descriptor(invocation)?)?;
        Some(match method {
            Some(method) if !method.name.starts_with('<') => {
                DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/lang/reflect/Method;:{}:{}:{}",
                    method.class_descriptor,
                    method.name,
                    reflect_proto_key(&method.proto)
                )))
            }
            _ => DexValue::Null,
        })
    }

    // cite: libcore Class.java#getEnclosingConstructor
    pub(crate) fn class_get_enclosing_constructor(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let method = self.enclosing_method(class_reference_descriptor(invocation)?)?;
        match method {
            Some(method) if method.name == "<init>" => {
                let parameters = self.allocate_class_array(&method.proto.parameters)?;
                Some(DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/lang/reflect/Constructor;:{}:{}",
                    method.class_descriptor,
                    map_identity_key(&parameters)
                ))))
            }
            _ => Some(DexValue::Null),
        }
    }

    // cite: libcore Class.java#getDeclaredAnnotations
    // cite: art dex_file_annotations.cc#GetAnnotationsForClass
    pub(crate) fn class_get_declared_annotations(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;
        let annotations = match self.load_class(descriptor) {
            Some(loaded_class) => runtime_visible(
                self.dex_files()[loaded_class.dex_file_index]
                    .class_annotations(&loaded_class.class_def)
                    .ok()?,
            ),
            None => Vec::new(),
        };
        self.annotation_array(&annotations)
    }

    pub(crate) fn class_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        let descriptor = class_reference_descriptor(invocation)?;
        let name = class_display_name(descriptor)?;

        if is_primitive_descriptor(descriptor) {
            return Some(name);
        }

        if self.class_is_interface(invocation)? != 0 {
            return Some(format!("interface {name}"));
        }

        Some(format!("class {name}"))
    }

    pub(crate) fn class_is_instance(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let target = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        Some(i32::from(
            self.value_matches_type(&invocation.arguments[1], target),
        ))
    }

    pub(crate) fn class_cast(&self, invocation: &DexInvocation) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let target = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        let value = invocation.arguments[1].clone();
        // cite: libcore Class.java#cast, cannotCastMsg, getName
        if matches!(&value, DexValue::Null | DexValue::Int(0)) {
            return Some(DexExecutionResult::Value(DexValue::Null));
        }
        if !matches!(
            &value,
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::String(_)
        ) {
            return None;
        }

        if self.value_matches_type(&value, target) {
            return Some(DexExecutionResult::Value(value));
        }

        let source_name = class_display_name(value_class_descriptor(&value)?)?;
        let target_name = class_display_name(target)?;
        let exception = self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Ljava/lang/ClassCastException;".to_owned(),
            detail_message: Some(format!("Cannot cast {source_name} to {target_name}")),
        });

        Some(DexExecutionResult::Throw(exception))
    }

    pub(crate) fn reflect_method_invoke(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let (class_descriptor, method_name) = reflect_method_reference(&invocation.arguments[0])?;
        if class_descriptor == "Landroid/os/Handler;" && method_name == "createAsync" {
            let arguments = self.reflect_method_argument_values(&invocation.arguments[2])?;
            if arguments.len() != 1 {
                return None;
            }
            let looper = match &arguments[0] {
                DexValue::Object(_) | DexValue::Reference(_) => arguments[0].clone(),
                DexValue::Uninitialized
                | DexValue::Null
                | DexValue::Int(_)
                | DexValue::Long(_)
                | DexValue::Float(_)
                | DexValue::String(_) => return None,
            };

            return Some(self.create_handler_for_looper(looper));
        }

        // cite: frameworks-base ValueAnimator.java#setDurationScale
        if class_descriptor == "Landroid/animation/ValueAnimator;"
            && method_name == "setDurationScale"
        {
            let arguments = self.reflect_method_argument_values(&invocation.arguments[2])?;
            let [scale] = arguments.as_slice() else {
                return None;
            };
            let float = DexFieldId {
                class_descriptor: String::new(),
                name: String::new(),
                type_descriptor: "F".to_owned(),
            };
            let DexValue::Float(scale) = self.unbox_reflected_field_value(&float, scale)? else {
                return None;
            };
            return (scale == 1.0).then_some(DexValue::Null);
        }

        if class_descriptor == "Ljava/lang/Class;" && method_name == "isRecord" {
            let _target_class = class_reference_descriptor_from_value(&invocation.arguments[1])?;
            let arguments = self.reflect_method_argument_values(&invocation.arguments[2])?;
            if !arguments.is_empty() {
                return None;
            }

            return Some(DexValue::Reference(std::rc::Rc::from(
                "Ljava/lang/Boolean;:false",
            )));
        }

        None
    }

    pub(crate) fn reflect_method_get_return_type(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let (class_descriptor, method_name) = reflect_method_reference(&invocation.arguments[0])?;
        let return_descriptor = match reflect_method_parts(&invocation.arguments[0])
            .and_then(|(_, _, key)| parse_reflect_proto_key(key))
        {
            Some((_, return_type)) => return_type,
            None => self.reflect_method_return_descriptor(class_descriptor, method_name)?,
        };

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/lang/Class;:{return_descriptor}"
        ))))
    }

    pub(crate) fn reflect_method_return_descriptor(
        &self,
        class_descriptor: &str,
        method_name: &str,
    ) -> Option<String> {
        if let Some(loaded_class) = self.load_class(class_descriptor) {
            for encoded_method in loaded_class
                .class_def
                .direct_methods
                .iter()
                .chain(loaded_class.class_def.virtual_methods.iter())
            {
                let Ok(method) =
                    self.method_id(loaded_class.dex_file_index, encoded_method.method_index)
                else {
                    continue;
                };
                if method.name == method_name {
                    return Some(method.proto.return_type.clone());
                }
            }
        }

        bootstrap_method_return_descriptor(class_descriptor, method_name).map(str::to_owned)
    }

    // cite: libcore Class.java#getMethods, getDeclaredMethods; art java_lang_Class.cc#Class_getDeclaredMethodsUnchecked
    // A Method reference of a DEX class carries the method prototype as its third component,
    // for example `Ljava/lang/reflect/Method;:Lcom/example/A;:name:(I)V`.
    pub(crate) fn class_get_methods(
        &self,
        invocation: &DexInvocation,
        declared_only: bool,
    ) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;
        let mut references = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut current = Some(descriptor.to_owned());
        while let Some(class_descriptor) = current {
            let Some(loaded_class) = self.load_class(&class_descriptor) else {
                break;
            };
            for encoded_method in loaded_class
                .class_def
                .direct_methods
                .iter()
                .chain(loaded_class.class_def.virtual_methods.iter())
            {
                let Ok(method) =
                    self.method_id(loaded_class.dex_file_index, encoded_method.method_index)
                else {
                    continue;
                };
                if method.name.starts_with('<') {
                    continue;
                }
                if !declared_only && encoded_method.access_flags & REFLECT_ACC_PUBLIC == 0 {
                    continue;
                }
                let key = reflect_proto_key(&method.proto);
                if !seen.insert(format!("{}{key}", method.name)) {
                    continue;
                }
                references.push(DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/lang/reflect/Method;:{class_descriptor}:{}:{key}",
                    method.name
                ))));
            }
            if declared_only {
                break;
            }
            current = loaded_class.class_def.superclass_descriptor.clone();
        }

        Some(self.allocate_filled_array("[Ljava/lang/reflect/Method;".to_owned(), references))
    }

    // cite: libcore Class.java#getMethod, getDeclaredMethod, getPublicMethodRecursive, findInterfaceMethod
    pub(crate) fn class_get_method_reference(
        &self,
        invocation: &DexInvocation,
        declared_only: bool,
    ) -> Option<DexExecutionResult> {
        let [receiver, DexValue::String(name), parameter_array] = invocation.arguments.as_slice()
        else {
            return None;
        };
        let class_descriptor = class_reference_descriptor_from_value(receiver)?;
        let parameters = self
            .reflect_method_argument_values(parameter_array)?
            .iter()
            .map(|class| class_reference_descriptor_from_value(class).map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;

        let found = if declared_only {
            self.declared_method_return_type(class_descriptor, name, &parameters)
                .map(|return_type| (class_descriptor.to_owned(), return_type))
        } else {
            self.public_method_recursive(class_descriptor, name, &parameters)
        };
        if let Some((owner, return_type)) = found {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from(format!(
                    "Ljava/lang/reflect/Method;:{owner}:{name}:({}){return_type}",
                    parameters.concat()
                )),
            )));
        }

        if crate::framework::FrameworkRegistry::global().is_framework_class(class_descriptor)
            && !framework_class_never_has(class_descriptor, name)
        {
            return None;
        }
        Some(self.no_such_method(class_descriptor, name, &parameters))
    }

    // cite: libcore Class.java#getMethod, getConstructor0
    fn no_such_method(
        &self,
        class_descriptor: &str,
        name: &str,
        parameters: &[String],
    ) -> DexExecutionResult {
        let rendered: Vec<String> = parameters
            .iter()
            .map(|descriptor| self.class_to_string_for_descriptor(descriptor))
            .collect();
        DexExecutionResult::Throw(self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Ljava/lang/NoSuchMethodException;".to_owned(),
            detail_message: Some(format!(
                "{}.{name} [{}]",
                descriptor_to_java_name(class_descriptor).unwrap_or_default(),
                rendered.join(", ")
            )),
        }))
    }

    // cite: libcore Class.java#getPublicMethodRecursive, findInterfaceMethod
    fn public_method_recursive(
        &self,
        class_descriptor: &str,
        name: &str,
        parameters: &[String],
    ) -> Option<(String, String)> {
        let mut current = Some(class_descriptor.to_owned());
        while let Some(descriptor) = current {
            if let Some(return_type) =
                self.declared_method_return_type(&descriptor, name, parameters)
            {
                return Some((descriptor, return_type));
            }
            current = self.superclass_descriptor(&descriptor);
        }
        let mut current = Some(class_descriptor.to_owned());
        while let Some(descriptor) = current {
            for interface in self.class_interface_descriptors(&descriptor).iter().rev() {
                if let Some(found) = self.public_method_recursive(interface, name, parameters) {
                    return Some(found);
                }
            }
            current = self.superclass_descriptor(&descriptor);
        }
        None
    }

    // cite: libcore Class.java#getDeclaredMethodInternal
    fn declared_method_return_type(
        &self,
        class_descriptor: &str,
        name: &str,
        parameters: &[String],
    ) -> Option<String> {
        if let Some(loaded_class) = self.load_class(class_descriptor) {
            for encoded_method in loaded_class
                .class_def
                .direct_methods
                .iter()
                .chain(loaded_class.class_def.virtual_methods.iter())
            {
                let Ok(method) =
                    self.method_id(loaded_class.dex_file_index, encoded_method.method_index)
                else {
                    continue;
                };
                if method.name == name && method.proto.parameters == parameters {
                    return Some(method.proto.return_type.clone());
                }
            }
        }
        let spec = crate::framework::FrameworkRegistry::global().class(class_descriptor)?;
        spec.methods.iter().find_map(|method| {
            let (method_parameters, return_type) = parse_reflect_proto_key(method.proto)?;
            (method.name == name && method_parameters == parameters).then_some(return_type)
        })
    }

    // cite: libcore Class.java#toString
    fn class_to_string_for_descriptor(&self, descriptor: &str) -> String {
        if descriptor.len() == 1 {
            return descriptor_to_pretty_name(descriptor).unwrap_or_default();
        }
        let prefix = if crate::framework::FrameworkRegistry::global().is_interface(descriptor) {
            "interface"
        } else {
            "class"
        };
        format!(
            "{prefix} {}",
            descriptor_to_java_name(descriptor).unwrap_or_default()
        )
    }

    // cite: libcore Method.java#getParameterTypes
    pub(crate) fn reflect_method_get_parameter_types(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let (_, _, key) = reflect_method_parts(&invocation.arguments[0])?;
        let (parameters, _) = parse_reflect_proto_key(key)?;

        self.allocate_class_array(&parameters)
    }

    // cite: libcore Method.java#getModifiers
    pub(crate) fn reflect_method_get_modifiers(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let (class_descriptor, name, key) = reflect_method_parts(&invocation.arguments[0])?;
        let loaded_class = self.load_class(class_descriptor)?;
        for encoded_method in loaded_class
            .class_def
            .direct_methods
            .iter()
            .chain(loaded_class.class_def.virtual_methods.iter())
        {
            let method = self
                .method_id(loaded_class.dex_file_index, encoded_method.method_index)
                .ok()?;
            if method.name == name && reflect_proto_key(&method.proto) == key {
                return Some((encoded_method.access_flags & 0xFFFF) as i32);
            }
        }

        None
    }

    // cite: libcore Method.java#isDefault
    pub(crate) fn reflect_method_is_default(&self, invocation: &DexInvocation) -> Option<i32> {
        const PUBLIC: i32 = 0x0001;
        const STATIC: i32 = 0x0008;
        const ABSTRACT: i32 = 0x0400;
        let modifiers = self.reflect_method_get_modifiers(invocation)?;
        let (class_descriptor, _, _) = reflect_method_parts(&invocation.arguments[0])?;
        let is_interface =
            self.load_class(class_descriptor)?.class_def.access_flags & JAVA_ACC_INTERFACE != 0;
        Some(i32::from(
            is_interface && modifiers & (PUBLIC | STATIC | ABSTRACT) == PUBLIC,
        ))
    }

    // cite: libcore Method.java#invoke; art reflection.cc#InvokeMethod (boxes the result, wraps a
    // thrown exception in InvocationTargetException)
    pub(crate) fn reflect_method_invoke_dex(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        if invocation.arguments.len() != 3 {
            return Ok(None);
        }
        if let Some(arguments) = self.reflect_method_argument_values(&invocation.arguments[2]) {
            if let Some(result) = self.proxy_dispatch_reflected(
                &invocation.arguments[0],
                &invocation.arguments[1],
                &arguments,
                depth,
            )? {
                return Ok(Some(result));
            }
        }
        let Some((class_descriptor, name, key)) = reflect_method_parts(&invocation.arguments[0])
        else {
            return Ok(None);
        };
        let Some((parameters, return_type)) = parse_reflect_proto_key(key) else {
            return Ok(None);
        };
        if self.load_class(class_descriptor).is_none()
            && !crate::framework::FrameworkRegistry::global().is_framework_class(class_descriptor)
        {
            return Ok(None);
        }
        let Some(shorty) = proto_shorty(&return_type, &parameters) else {
            return Ok(None);
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.clone(),
                parameters: parameters.clone(),
            },
        };
        let receiver = &invocation.arguments[1];
        let dispatch_class = match value_class_descriptor(receiver) {
            Some(descriptor) if self.load_class(descriptor).is_some() => descriptor,
            _ => class_descriptor,
        };
        let resolved =
            match self.resolve_exact_method_in_class_hierarchy(dispatch_class, &method)? {
                Some(resolved) => Some(resolved),
                None => self.resolve_exact_method(&method)?,
            };
        // cite: libcore Method.java#invoke
        let is_static = match &resolved {
            Some(resolved) => resolved.encoded_method.access_flags & REFLECT_ACC_STATIC != 0,
            None => matches!(receiver, DexValue::Null | DexValue::Int(0)),
        };

        let Some(arguments) = self.reflect_method_argument_values(&invocation.arguments[2]) else {
            return Ok(None);
        };
        if arguments.len() != parameters.len() {
            return Ok(Some(DexExecutionResult::Throw(
                self.allocate_generated_exception(DexGeneratedException {
                    class_descriptor: "Ljava/lang/IllegalArgumentException;".to_owned(),
                    detail_message: Some(format!(
                        "wrong number of arguments; expected {}, got {}",
                        parameters.len(),
                        arguments.len()
                    )),
                }),
            )));
        }
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        if !is_static {
            if *receiver == DexValue::Null {
                return Ok(Some(DexExecutionResult::Throw(
                    self.allocate_generated_exception(DexGeneratedException {
                        class_descriptor: "Ljava/lang/NullPointerException;".to_owned(),
                        detail_message: None,
                    }),
                )));
            }
            initial_arguments.push(receiver.clone());
        }
        let Some(arguments) = self.unbox_reflected_arguments(&parameters, arguments) else {
            return Ok(None);
        };
        initial_arguments.extend(arguments);

        if let Some(exception) =
            self.initialize_declaring_class(class_descriptor, &invocation.arguments[0], depth)?
        {
            return Ok(Some(DexExecutionResult::Throw(exception)));
        }

        let result = match &resolved {
            Some(resolved) => {
                self.execute_method(None, resolved, Some(&initial_arguments), depth + 1)?
            }
            None => {
                let builtin_invocation = DexInvocation {
                    kind: if is_static {
                        DexInvokeKind::Static
                    } else {
                        DexInvokeKind::Virtual
                    },
                    range: false,
                    method_index: 0,
                    argument_registers: Default::default(),
                    arguments: initial_arguments.iter().cloned().collect(),
                };
                match self.invoke_builtin_method_in_hierarchy_at_depth(
                    &method,
                    &builtin_invocation,
                    depth + 1,
                    None,
                )? {
                    Some(result) => result,
                    None => return Ok(None),
                }
            }
        };
        let box_result = |value: DexValue| {
            if return_type.len() == 1 {
                let return_field = DexFieldId {
                    class_descriptor: String::new(),
                    name: String::new(),
                    type_descriptor: return_type.clone(),
                };
                box_reflected_field_value(&return_field, value)
            } else {
                Some(value)
            }
        };
        match result {
            DexExecutionResult::Void => Ok(Some(DexExecutionResult::Value(DexValue::Null))),
            DexExecutionResult::Int(value) => {
                Ok(box_result(DexValue::Int(value)).map(DexExecutionResult::Value))
            }
            DexExecutionResult::Value(value) => {
                Ok(box_result(value).map(DexExecutionResult::Value))
            }
            DexExecutionResult::Throw(cause) => Ok(Some(self.invocation_target_exception(cause))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "Method.invoke target method did not complete normally\nmethod: {}",
                    invocation.arguments[0]
                )))
            }
        }
    }

    // cite: libcore InvocationTargetException.java#InvocationTargetException
    fn invocation_target_exception(&self, target: DexValue) -> DexExecutionResult {
        let wrapper = self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Ljava/lang/reflect/InvocationTargetException;".to_owned(),
            detail_message: None,
        });
        self.write_stored_instance_field(
            &wrapper,
            &super::core_impl::throwable_cause_field(),
            target,
        );
        DexExecutionResult::Throw(wrapper)
    }

    // cite: art java_lang_reflect_Field.cc#GetFieldValue
    fn initialize_declaring_class(
        &self,
        class_descriptor: &str,
        member: &DexValue,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        match self.ensure_class_initialized(class_descriptor, depth + 1)? {
            ClassInitializationResult::Complete => Ok(None),
            ClassInitializationResult::Throw(exception) => Ok(Some(exception)),
            ClassInitializationResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "reflection could not finish initializing the declaring class\nmember: {member}"
                )))
            }
        }
    }

    pub(crate) fn reflect_method_argument_values(&self, value: &DexValue) -> Option<Vec<DexValue>> {
        match value {
            DexValue::Null | DexValue::Int(0) => Some(Vec::new()),
            DexValue::Object(_) | DexValue::Reference(_) => self.array_to_vec(value),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => None,
        }
    }

    // cite: libcore Constructor.java#newInstance, newInstanceFromSerialization
    pub(crate) fn reflect_constructor_new_instance(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return Err(FenestraError::new(format!(
                "Constructor.newInstance expected 2 arguments, got {}",
                invocation.arguments.len()
            )));
        }

        let (class_descriptor, parameter_key) =
            reflect_constructor_reference(&invocation.arguments[0]).ok_or_else(|| {
                FenestraError::new(format!(
                    "Constructor.newInstance requires a constructor reference\nconstructor: {}",
                    invocation.arguments[0]
                ))
            })?;
        let (allocated_class, parameter_key) =
            match parameter_key.strip_prefix(SERIALIZATION_COPY_KEY) {
                Some(allocated_class) => (allocated_class, "null"),
                None => (class_descriptor, parameter_key),
            };
        let parameters =
            self.reflect_constructor_parameter_descriptors(parameter_key)
                .ok_or_else(|| {
                    FenestraError::new(format!(
                        "Constructor.newInstance could not resolve constructor parameter types\nconstructor: {}",
                        invocation.arguments[0]
                    ))
                })?;
        let arguments = self
            .reflect_method_argument_values(&invocation.arguments[1])
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "Constructor.newInstance requires an Object[] argument list\narguments: {}",
                    invocation.arguments[1]
                ))
            })?;
        if arguments.len() != parameters.len() {
            return Err(FenestraError::new(format!(
                "Constructor.newInstance argument count does not match parameter count\nconstructor: {}\narguments: {}\nparameters: {}",
                invocation.arguments[0],
                arguments.len(),
                parameters.len()
            )));
        }
        let arguments = self
            .unbox_reflected_arguments(&parameters, arguments)
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "Constructor.newInstance arguments do not match the parameter types\nconstructor: {}\narguments: {}",
                    invocation.arguments[0], invocation.arguments[1]
                ))
            })?;

        let constructor_method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "<init>".to_owned(),
            proto: crate::dex::DexProto {
                shorty: proto_shorty("V", &parameters).ok_or_else(|| {
                    FenestraError::new(format!(
                        "Constructor.newInstance could not build constructor shorty\nconstructor: {}",
                        invocation.arguments[0]
                    ))
                })?,
                return_type: "V".to_owned(),
                parameters,
            },
        };
        if let Some(exception) =
            self.initialize_declaring_class(allocated_class, &invocation.arguments[0], depth)?
        {
            return Ok(DexExecutionResult::Throw(exception));
        }
        let Some(resolved) = self.resolve_exact_method(&constructor_method)? else {
            return self
                .allocate_reflected_no_arg_object(allocated_class, &constructor_method)
                .map(DexExecutionResult::Value);
        };

        let object = self.allocate_object(allocated_class.to_owned());
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(object.clone());
        initial_arguments.extend(arguments);

        let result = self.execute_method(None, &resolved, Some(&initial_arguments), depth + 1)?;
        match result {
            DexExecutionResult::Void => Ok(DexExecutionResult::Value(object)),
            DexExecutionResult::Throw(cause) => Ok(self.invocation_target_exception(cause)),
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => {
                Err(FenestraError::new(format!(
                    "Constructor.newInstance target constructor did not complete normally\nconstructor: {}",
                    invocation.arguments[0]
                )))
            }
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "Constructor.newInstance target constructor did not complete normally\nconstructor: {}",
                    invocation.arguments[0]
                )))
            }
        }
    }

    pub(crate) fn allocate_reflected_no_arg_object(
        &self,
        class_descriptor: &str,
        constructor_method: &DexMethodId,
    ) -> Result<DexValue> {
        if !constructor_method.proto.parameters.is_empty() {
            return Err(FenestraError::new(format!(
                "Constructor.newInstance target constructor was not found\nconstructor: {}.{}",
                constructor_method.class_descriptor,
                constructor_method.display_signature()
            )));
        }

        let class_exists = self.load_class(class_descriptor).is_some()
            || is_bootstrap_class_descriptor(class_descriptor);
        if !class_exists {
            return Err(FenestraError::new(format!(
                "Constructor.newInstance target class was not found\nclass: {class_descriptor}"
            )));
        }

        Ok(self.allocate_object(class_descriptor.to_owned()))
    }

    // cite: libcore Class.java#getConstructor, getDeclaredConstructor, getConstructor0
    pub(crate) fn class_get_constructor(
        &self,
        invocation: &DexInvocation,
        public_only: bool,
    ) -> Option<DexExecutionResult> {
        let [class, parameter_types] = invocation.arguments.as_slice() else {
            return None;
        };
        if *class == DexValue::Null {
            return Some(DexExecutionResult::Value(DexValue::Null));
        }
        let descriptor = class_reference_descriptor_from_value(class)?;
        let parameter_key = map_identity_key(parameter_types);
        if self.load_class(descriptor).is_some() {
            let parameters = self.reflect_constructor_parameter_descriptors(&parameter_key)?;
            let accessible = self
                .declared_constructor_access_flags(descriptor, &parameters)
                .is_some_and(|flags| !public_only || flags & JAVA_ACC_PUBLIC != 0);
            if !accessible {
                return Some(self.no_such_method(descriptor, "<init>", &parameters));
            }
        }

        Some(DexExecutionResult::Value(constructor_reference(
            descriptor,
            &parameter_key,
        )))
    }

    fn declared_constructor_access_flags(
        &self,
        class_descriptor: &str,
        parameters: &[String],
    ) -> Option<u32> {
        let loaded = self.load_class(class_descriptor)?;
        loaded.class_def.direct_methods.iter().find_map(|encoded| {
            let method = self
                .method_id(loaded.dex_file_index, encoded.method_index)
                .ok()?;
            (method.name == "<init>" && method.proto.parameters == parameters)
                .then_some(encoded.access_flags)
        })
    }

    // cite: libcore Constructor.java#getModifiers
    pub(crate) fn reflect_constructor_get_modifiers(&self, constructor: &DexValue) -> Option<i32> {
        let (class_descriptor, parameter_key) = declared_constructor(constructor)?;
        if self.load_class(class_descriptor).is_none() {
            return crate::framework::FrameworkRegistry::global()
                .is_framework_class(class_descriptor)
                .then_some(JAVA_ACC_PUBLIC as i32);
        }
        let parameters = self.reflect_constructor_parameter_descriptors(parameter_key)?;
        self.declared_constructor_access_flags(class_descriptor, &parameters)
            .map(|flags| (flags & 0xFFFF) as i32)
    }

    // cite: libcore Class.java#getConstructors, getDeclaredConstructors
    pub(crate) fn class_get_constructors(
        &self,
        invocation: &DexInvocation,
        public_only: bool,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if invocation.arguments[0] == DexValue::Null {
            return Some(DexValue::Null);
        }

        let descriptor = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        let mut constructors = Vec::new();
        if !descriptor.starts_with('L') {
            return Some(self.allocate_filled_array(
                "[Ljava/lang/reflect/Constructor;".to_owned(),
                constructors,
            ));
        }
        let loaded = self.load_class(descriptor)?;

        for encoded in &loaded.class_def.direct_methods {
            if public_only && encoded.access_flags & JAVA_ACC_PUBLIC == 0 {
                continue;
            }
            let method = self
                .method_id(loaded.dex_file_index, encoded.method_index)
                .ok()?;
            if method.name != "<init>" {
                continue;
            }

            let parameter_array = self.allocate_class_array(&method.proto.parameters)?;
            constructors.push(constructor_reference(
                descriptor,
                &map_identity_key(&parameter_array),
            ));
        }

        let array = self.allocate_array(
            "[Ljava/lang/reflect/Constructor;".to_owned(),
            i32::try_from(constructors.len()).ok()?,
        )?;
        self.array_insert_by_key(map_identity_key(&array), constructors);

        Some(array)
    }

    // cite: libcore Constructor.java#getParameterTypes
    pub(crate) fn constructor_get_parameter_types(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let (_, parameter_key) = reflect_constructor_reference(&invocation.arguments[0])?;
        let descriptors = self.reflect_constructor_parameter_descriptors(parameter_key)?;

        self.allocate_class_array(&descriptors)
    }

    fn allocate_class_array(&self, descriptors: &[String]) -> Option<DexValue> {
        let classes: Vec<DexValue> = descriptors
            .iter()
            .map(|descriptor| {
                DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
            })
            .collect();
        let array = self.allocate_array(
            "[Ljava/lang/Class;".to_owned(),
            i32::try_from(classes.len()).ok()?,
        )?;
        self.array_insert_by_key(map_identity_key(&array), classes);

        Some(array)
    }

    pub(crate) fn reflect_constructor_parameter_descriptors(
        &self,
        parameter_key: &str,
    ) -> Option<Vec<String>> {
        if matches!(parameter_key, "int:0" | "null") {
            return Some(Vec::new());
        }

        let parameters = self.array_to_vec_by_key(parameter_key)?;
        let mut descriptors = Vec::with_capacity(parameters.len());

        for parameter in parameters {
            descriptors.push(class_reference_descriptor_from_value(&parameter)?.to_owned());
        }

        Some(descriptors)
    }

    pub(crate) fn value_matches_type(&self, value: &DexValue, target_descriptor: &str) -> bool {
        match value {
            DexValue::Object(object) => {
                self.descriptor_matches_type(&object.class_descriptor, target_descriptor)
            }
            DexValue::Reference(reference) => {
                let Some(descriptor) = reference_descriptor(reference) else {
                    return reference.as_ref() == target_descriptor;
                };

                self.descriptor_matches_type(descriptor, target_descriptor)
            }
            DexValue::String(_) => {
                self.descriptor_matches_type("Ljava/lang/String;", target_descriptor)
            }
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_) => false,
        }
    }

    pub(crate) fn descriptor_matches_type(&self, candidate: &str, target: &str) -> bool {
        // cite: libcore Class.java#isAssignableFrom
        if candidate == target {
            return true;
        }

        if target == "Ljava/lang/Object;"
            && (candidate.starts_with('L') || candidate.starts_with('['))
        {
            return true;
        }

        if candidate.starts_with('[') && target.starts_with('[') {
            return self.descriptor_matches_type(&candidate[1..], &target[1..]);
        }

        self.descriptor_matches_type_inner(candidate, target, &mut Vec::new())
    }

    pub(crate) fn descriptor_matches_type_inner(
        &self,
        candidate: &str,
        target: &str,
        visited: &mut Vec<String>,
    ) -> bool {
        if visited.iter().any(|descriptor| descriptor == candidate) {
            return false;
        }
        visited.push(candidate.to_owned());

        if let Some(matches) = self.proxy_class_matches_type(candidate, target) {
            return matches;
        }

        let Some(loaded_class) = self.load_class(candidate) else {
            return self.bootstrap_descriptor_matches_type(candidate, target, visited);
        };

        for interface_descriptor in &loaded_class.class_def.interface_descriptors {
            if interface_descriptor == target
                || self.descriptor_matches_type_inner(interface_descriptor, target, visited)
            {
                return true;
            }
        }

        let Some(superclass_descriptor) = &loaded_class.class_def.superclass_descriptor else {
            return self.bootstrap_descriptor_matches_type(candidate, target, visited);
        };

        if superclass_descriptor == target
            || self.descriptor_matches_type_inner(superclass_descriptor, target, visited)
        {
            return true;
        }

        self.bootstrap_descriptor_matches_type(candidate, target, visited)
    }

    pub(crate) fn bootstrap_descriptor_matches_type(
        &self,
        candidate: &str,
        target: &str,
        visited: &mut Vec<String>,
    ) -> bool {
        for interface_descriptor in bootstrap_direct_interface_descriptors(candidate) {
            if *interface_descriptor == target
                || self.descriptor_matches_type_inner(interface_descriptor, target, visited)
            {
                return true;
            }
        }

        let Some(superclass_descriptor) = bootstrap_superclass_descriptor(candidate) else {
            return false;
        };

        superclass_descriptor == target
            || self.descriptor_matches_type_inner(superclass_descriptor, target, visited)
    }
}

pub(crate) fn class_get_name(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let descriptor = class_reference_descriptor(invocation)?;

    // cite: libcore Class.java#getName
    primitive_descriptor_to_java_name(descriptor)
        .map(str::to_owned)
        .or_else(|| descriptor_to_java_name(descriptor))
}

fn class_display_name(descriptor: &str) -> Option<String> {
    primitive_descriptor_to_java_name(descriptor)
        .map(str::to_owned)
        .or_else(|| descriptor_to_java_name(descriptor))
}

// cite: art descriptors_names.cc#IsValidBinaryClassName, DotToDescriptor
fn class_for_name_descriptor(class_name: &str) -> Option<String> {
    let mut name = class_name;
    let mut array_dimensions = 0usize;
    while let Some(component) = name.strip_prefix('[') {
        array_dimensions += 1;
        if array_dimensions > 255 {
            return None;
        }
        name = component;
    }

    if array_dimensions != 0 {
        let valid_component = match name {
            "B" | "C" | "D" | "F" | "I" | "J" | "S" | "Z" => true,
            _ => name
                .strip_prefix('L')
                .and_then(|name| name.strip_suffix(';'))
                .is_some_and(valid_binary_class_components),
        };
        if !valid_component {
            return None;
        }
    } else if !valid_binary_class_components(name) {
        return None;
    }

    let descriptor = class_name.replace('.', "/");
    if array_dimensions == 0 {
        Some(format!("L{descriptor};"))
    } else {
        Some(descriptor)
    }
}

fn valid_binary_class_components(name: &str) -> bool {
    !name.is_empty()
        && name
            .split('.')
            .all(|component| !component.is_empty() && component.chars().all(valid_dex_name_char))
}

fn valid_dex_name_char(character: char) -> bool {
    if character.is_ascii() {
        return character == ' '
            || character == '$'
            || character == '-'
            || character == '_'
            || character.is_ascii_alphanumeric();
    }

    let code = character as u32;
    !(0x80..=0x9f).contains(&code)
        && !(0x200b..=0x200f).contains(&code)
        && !(0x2028..=0x202e).contains(&code)
        && !(0xfff0..=0xffff).contains(&code)
}

fn class_new_instance_pretty_class(descriptor: &str) -> Result<String> {
    let name = descriptor_to_pretty_name(descriptor).ok_or_else(|| {
        FenestraError::new(format!(
            "Class.newInstance target descriptor is invalid\ndescriptor: {descriptor}"
        ))
    })?;

    // cite: art class.cc#Class::PrettyClass
    Ok(format!("java.lang.Class<{name}>"))
}

pub(crate) fn primitive_descriptor_to_java_name(descriptor: &str) -> Option<&'static str> {
    match descriptor {
        "Z" => Some("boolean"),
        "B" => Some("byte"),
        "C" => Some("char"),
        "S" => Some("short"),
        "I" => Some("int"),
        "J" => Some("long"),
        "F" => Some("float"),
        "D" => Some("double"),
        "V" => Some("void"),
        _ => None,
    }
}

pub(crate) fn class_get_simple_name(invocation: &DexInvocation) -> Option<String> {
    let name = class_get_name(invocation)?;
    let simple_start = name.rfind(['.', '$']).map(|index| index + 1).unwrap_or(0);

    Some(name[simple_start..].to_owned())
}

pub(crate) fn class_is_array(invocation: &DexInvocation) -> Option<i32> {
    let descriptor = class_reference_descriptor(invocation)?;

    Some(i32::from(descriptor.starts_with('[')))
}

pub(crate) fn class_is_member_class(invocation: &DexInvocation) -> Option<i32> {
    let descriptor = class_reference_descriptor(invocation)?;

    Some(i32::from(descriptor.contains('$')))
}

pub(crate) fn class_is_primitive(invocation: &DexInvocation) -> Option<i32> {
    let descriptor = class_reference_descriptor(invocation)?;

    Some(i32::from(matches!(
        descriptor,
        "Z" | "B" | "C" | "S" | "I" | "J" | "F" | "D" | "V"
    )))
}

pub(crate) fn class_get_component_type(invocation: &DexInvocation) -> Option<DexValue> {
    let descriptor = class_reference_descriptor(invocation)?;
    let Some(component_descriptor) = array_component_descriptor(descriptor) else {
        return Some(DexValue::Null);
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Class;:{component_descriptor}"
    ))))
}

pub(crate) fn array_component_descriptor(descriptor: &str) -> Option<&str> {
    descriptor.strip_prefix('[')
}

pub(crate) fn class_get_package(invocation: &DexInvocation) -> Option<DexValue> {
    let descriptor = class_reference_descriptor(invocation)?;
    // cite: libcore Class.java#getPackage, getPackageName
    let Some(package_name) = descriptor_package_name(descriptor) else {
        return Some(DexValue::Null);
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Package;:{package_name}"
    ))))
}

// cite: libcore Object.java#Object
// cite: libcore Record.java#Record
// cite: libcore ObjectStreamClass.java#getDeclaredSUID, getSerialFields, getPrivateMethod, getInheritableMethod
fn framework_class_never_has(class_descriptor: &str, member: &str) -> bool {
    match class_descriptor {
        "Ljava/lang/Object;" | "Ljava/lang/Record;" => true,
        "Ljava/lang/String;" => SERIALIZATION_MEMBERS.contains(&member),
        _ => false,
    }
}

fn constructor_reference(class_descriptor: &str, parameter_key: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/reflect/Constructor;:{class_descriptor}:{parameter_key}"
    )))
}

// cite: libcore Constructor.java#serializationCopy
pub(crate) fn reflect_constructor_serialization_copy(
    constructor_class: &DexValue,
    allocated_class: &DexValue,
) -> Option<DexValue> {
    let constructor_class = class_reference_descriptor_from_value(constructor_class)?;
    let allocated_class = class_reference_descriptor_from_value(allocated_class)?;
    Some(constructor_reference(
        constructor_class,
        &format!("{SERIALIZATION_COPY_KEY}{allocated_class}"),
    ))
}

fn declared_constructor(value: &DexValue) -> Option<(&str, &str)> {
    reflect_constructor_reference(value)
        .filter(|(_, parameter_key)| !parameter_key.starts_with(SERIALIZATION_COPY_KEY))
}

// cite: libcore Constructor.java#getDeclaringClass, getName
pub(crate) fn reflect_constructor_declaring_class(value: &DexValue) -> Option<&str> {
    declared_constructor(value).map(|(class_descriptor, _)| class_descriptor)
}

pub(crate) fn reflect_method_reference(value: &DexValue) -> Option<(&str, &str)> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let method_reference = reference.strip_prefix("Ljava/lang/reflect/Method;:")?;
    let (class_descriptor, rest) = method_reference.split_once(':')?;
    let (method_name, _parameter_key) = rest.split_once(':')?;

    Some((class_descriptor, method_name))
}

const JAVA_ACC_ENUM: u32 = 0x4000;
const JAVA_ACC_ANNOTATION: u32 = 0x2000;
const REFLECT_ACC_PUBLIC: u32 = 0x0001;
const REFLECT_ACC_STATIC: u32 = 0x0008;

/// Splits a Method reference into declaring class, name and parameter key.
pub(crate) fn reflect_method_parts(value: &DexValue) -> Option<(&str, &str, &str)> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let method_reference = reference.strip_prefix("Ljava/lang/reflect/Method;:")?;
    let (class_descriptor, rest) = method_reference.split_once(':')?;
    let (method_name, key) = rest.split_once(':')?;

    Some((class_descriptor, method_name, key))
}

// cite: art dex_file.h#Signature (the `(params)return` descriptor form)
pub(crate) fn reflect_proto_key(proto: &crate::dex::DexProto) -> String {
    format!("({}){}", proto.parameters.concat(), proto.return_type)
}

pub(crate) fn parse_reflect_proto_key(key: &str) -> Option<(Vec<String>, String)> {
    let rest = key.strip_prefix('(')?;
    let (parameters_text, return_type) = rest.split_once(')')?;
    let mut parameters = Vec::new();
    let mut start = 0;
    let bytes = parameters_text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        while bytes[index] == b'[' {
            index += 1;
            if index >= bytes.len() {
                return None;
            }
        }
        if bytes[index] == b'L' {
            index += parameters_text[index..].find(';')?;
        }
        index += 1;
        parameters.push(parameters_text[start..index].to_owned());
        start = index;
    }

    Some((parameters, return_type.to_owned()))
}

pub(crate) fn reflect_method_get_name(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }
    let (_, name, _) = reflect_method_parts(&invocation.arguments[0])?;

    Some(name.to_owned())
}

pub(crate) fn reflect_method_get_declaring_class(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }
    let (class_descriptor, _, _) = reflect_method_parts(&invocation.arguments[0])?;

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Class;:{class_descriptor}"
    ))))
}

pub(crate) fn reflect_constructor_reference(value: &DexValue) -> Option<(&str, &str)> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let constructor_reference = reference.strip_prefix("Ljava/lang/reflect/Constructor;:")?;

    constructor_reference.split_once(':')
}

fn reflect_framework_field_value(field: &DexFieldId) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/reflect/Field;:{}:{}",
        field.class_descriptor, field.name
    )))
}

fn runtime_visible(annotations: Vec<DexAnnotation>) -> Vec<DexAnnotation> {
    annotations
        .into_iter()
        .filter(|annotation| annotation.visibility == DEX_VISIBILITY_RUNTIME)
        .collect()
}

pub(crate) fn reflect_dex_field_value(field: &DexFieldId, access_flags: u32) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/reflect/Field;:{}:{}:{}:{}",
        field.class_descriptor, field.name, field.type_descriptor, access_flags
    )))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReflectFieldReference {
    field: DexFieldId,
    access_flags: Option<u32>,
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn reflect_field_get_int(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let field = reflect_field_reference(&invocation.arguments[0])?;
        let value = self.reflect_field_read_value(&field, &invocation.arguments[1])?;

        match value {
            DexValue::Int(value) => Some(value),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => None,
        }
    }

    pub(crate) fn reflect_field_get(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        if invocation.arguments.len() != 2 {
            return Ok(None);
        }

        let Some(field) = reflect_field_reference(&invocation.arguments[0]) else {
            return Ok(None);
        };
        if let Some(exception) =
            self.initialize_static_field_class(&field, &invocation.arguments[0], depth)?
        {
            return Ok(Some(DexExecutionResult::Throw(exception)));
        }
        let Some(value) = self.reflect_field_read_value(&field, &invocation.arguments[1]) else {
            return Ok(None);
        };

        Ok(box_reflected_field_value(&field.field, value).map(DexExecutionResult::Value))
    }

    fn initialize_static_field_class(
        &self,
        field: &ReflectFieldReference,
        member: &DexValue,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        if field
            .access_flags
            .is_none_or(|flags| flags & DEX_ACC_STATIC == 0)
        {
            return Ok(None);
        }
        self.initialize_declaring_class(&field.field.class_descriptor, member, depth)
    }

    // cite: libcore Field.java#getLong
    pub(crate) fn reflect_field_get_long(
        &self,
        field_value: &DexValue,
        object: &DexValue,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        let Some(field) = reflect_field_reference(field_value) else {
            return Ok(None);
        };
        if !matches!(
            field.field.type_descriptor.as_str(),
            "B" | "C" | "S" | "I" | "J"
        ) {
            return Ok(Some(DexExecutionResult::Throw(self.allocate_object(
                "Ljava/lang/IllegalArgumentException;".to_owned(),
            ))));
        }
        if let Some(exception) = self.initialize_static_field_class(&field, field_value, depth)? {
            return Ok(Some(DexExecutionResult::Throw(exception)));
        }
        Ok(match self.reflect_field_read_value(&field, object) {
            Some(DexValue::Int(value)) => Some(i64::from(value)),
            Some(DexValue::Long(value)) => Some(value),
            _ => None,
        }
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
    }

    // cite: libcore Field.java#set
    pub(crate) fn reflect_field_set(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let field = reflect_field_reference(&invocation.arguments[0])?;
        let value = self.unbox_reflected_field_value(&field.field, &invocation.arguments[2])?;
        let is_static = field
            .access_flags
            .is_some_and(|flags| flags & DEX_ACC_STATIC != 0);
        if is_static {
            self.write_static_field(&field.field, value);
            return Some(());
        }
        let target = &invocation.arguments[1];
        if !dex_value_is_object_like(target) {
            return None;
        }
        self.write_stored_instance_field(target, &field.field, value)
            .then_some(())
    }

    // cite: art reflection.cc#ArgArray, BuildArgArrayFromObjectArray
    fn unbox_reflected_arguments(
        &self,
        parameters: &[String],
        arguments: Vec<DexValue>,
    ) -> Option<Vec<DexValue>> {
        let mut registers = Vec::with_capacity(arguments.len());
        for (parameter, argument) in parameters.iter().zip(arguments) {
            if parameter.len() != 1 {
                registers.push(argument);
                continue;
            }
            let parameter_field = DexFieldId {
                class_descriptor: String::new(),
                name: String::new(),
                type_descriptor: parameter.clone(),
            };
            let value = self.unbox_reflected_field_value(&parameter_field, &argument)?;
            if matches!(parameter.as_str(), "J" | "D") {
                registers.push(value.clone());
            }
            registers.push(value);
        }
        Some(registers)
    }

    pub(crate) fn unbox_reflected_field_value(
        &self,
        field: &DexFieldId,
        value: &DexValue,
    ) -> Option<DexValue> {
        match field.type_descriptor.as_str() {
            "Z" => match value {
                DexValue::Int(v) => Some(DexValue::Int(i32::from(*v != 0))),
                DexValue::Reference(r) if r.as_ref() == "Ljava/lang/Boolean;:true" => {
                    Some(DexValue::Int(1))
                }
                DexValue::Reference(r) if r.as_ref() == "Ljava/lang/Boolean;:false" => {
                    Some(DexValue::Int(0))
                }
                _ => self.read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "Z".to_owned(),
                    },
                ),
            },
            "B" | "C" | "S" | "I" => match value {
                DexValue::Int(v) => Some(DexValue::Int(*v)),
                DexValue::Reference(r) => {
                    let tail = r.rsplit(':').next()?;
                    tail.parse::<i32>().ok().map(DexValue::Int)
                }
                _ => {
                    let class = value_class_descriptor(value)?;
                    let ty = match class {
                        "Ljava/lang/Byte;" => "B",
                        "Ljava/lang/Character;" => "C",
                        "Ljava/lang/Short;" => "S",
                        "Ljava/lang/Integer;" => "I",
                        _ => return None,
                    };
                    self.read_stored_instance_field(
                        value,
                        &DexFieldId {
                            class_descriptor: class.to_owned(),
                            name: "value".to_owned(),
                            type_descriptor: ty.to_owned(),
                        },
                    )
                }
            },
            "J" => match value {
                DexValue::Long(v) => Some(DexValue::Long(*v)),
                DexValue::Int(v) => Some(DexValue::Long(i64::from(*v))),
                DexValue::Reference(r) => {
                    let tail = r.rsplit(':').next()?;
                    tail.parse::<i64>().ok().map(DexValue::Long)
                }
                _ => self.read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Long;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "J".to_owned(),
                    },
                ),
            },
            "F" => match value {
                DexValue::Float(v) => Some(DexValue::Float(*v)),
                DexValue::Int(v) => Some(DexValue::Float(f32::from_bits(*v as u32))),
                DexValue::Reference(_) => {
                    boxed_number_as_f64(value).map(|number| DexValue::Float(number as f32))
                }
                _ => self.read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Float;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "F".to_owned(),
                    },
                ),
            },
            "D" => match value {
                DexValue::Long(bits) => Some(DexValue::Long(*bits)),
                DexValue::Reference(_) => {
                    boxed_number_as_f64(value).map(|number| DexValue::Long(number.to_bits() as i64))
                }
                _ => self.read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Double;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "D".to_owned(),
                    },
                ),
            },
            _ => Some(value.clone()),
        }
    }

    pub(crate) fn reflect_field_read_value(
        &self,
        field: &ReflectFieldReference,
        object: &DexValue,
    ) -> Option<DexValue> {
        let Some(access_flags) = field.access_flags else {
            return self.bootstrap_static_field(&field.field);
        };

        if access_flags & DEX_ACC_STATIC != 0 {
            return self
                .read_stored_static_field(&field.field)
                .or_else(|| self.bootstrap_static_field(&field.field))
                .or_else(|| self.default_field_value(&field.field));
        }

        match object {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        self.read_stored_instance_field(object, &field.field)
            .or_else(|| self.read_bootstrap_instance_field(object, &field.field))
            .or_else(|| self.default_field_value(&field.field))
    }

    // cite: libcore Unsafe.java#objectFieldOffset
    pub(crate) fn unsafe_named_field_offset(
        &self,
        class_descriptor: &str,
        name: &str,
    ) -> Option<i64> {
        let field = match self.load_class(class_descriptor) {
            Some(loaded) => loaded
                .class_def
                .instance_fields
                .iter()
                .find_map(|encoded| {
                    self.field_id(loaded.dex_file_index, encoded.field_index)
                        .ok()
                        .filter(|field| field.name == name)
                        .map(|field| field.as_ref().clone())
                })?,
            None => DexFieldId {
                class_descriptor: class_descriptor.to_owned(),
                type_descriptor: crate::framework::FrameworkRegistry::global()
                    .instance_field_type(class_descriptor, name)?
                    .to_owned(),
                name: name.to_owned(),
            },
        };
        Some(self.unsafe_field_offset(field))
    }

    pub(crate) fn unsafe_object_field_offset(&self, invocation: &DexInvocation) -> Option<i64> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let field = reflect_field_reference(&invocation.arguments[1])?.field;
        Some(self.unsafe_field_offset(field))
    }

    // cite: libcore Unsafe.java#arrayBaseOffset
    pub(crate) fn unsafe_array_base_offset(&self, invocation: &DexInvocation) -> Option<i32> {
        let component = unsafe_array_class_component(invocation)?;
        component_layout(component).map(|(base, _)| base)
    }

    // cite: libcore Unsafe.java#arrayIndexScale
    pub(crate) fn unsafe_array_index_scale(&self, invocation: &DexInvocation) -> Option<i32> {
        let component = unsafe_array_class_component(invocation)?;
        component_layout(component).map(|(_, scale)| scale)
    }

    // cite: libcore Unsafe.java#compareAndSwapObject
    pub(crate) fn unsafe_compare_and_swap_object(&self, invocation: &DexInvocation) -> Option<i32> {
        let slot = self.unsafe_slot(invocation, 6)?;
        if !slot.holds_reference() {
            return None;
        }
        let expected = unsafe_reference_value(&invocation.arguments[4])?;
        let next = unsafe_reference_value(&invocation.arguments[5])?;
        let current = self.unsafe_slot_read(&slot)?;
        if current != expected {
            return Some(0);
        }
        self.unsafe_slot_write(&slot, next).then_some(1)
    }

    // cite: libcore Unsafe.java#putObjectVolatile, putOrderedObject, putObject
    pub(crate) fn unsafe_put_object_volatile(&self, invocation: &DexInvocation) -> Option<()> {
        let slot = self.unsafe_slot(invocation, 5)?;
        if !slot.holds_reference() {
            return None;
        }
        let value = unsafe_reference_value(&invocation.arguments[4])?;
        self.unsafe_slot_write(&slot, value).then_some(())
    }

    // cite: libcore Unsafe.java#getObjectVolatile, getObject
    pub(crate) fn unsafe_get_object_volatile(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let slot = self.unsafe_slot(invocation, 4)?;
        if !slot.holds_reference() {
            return None;
        }
        self.unsafe_slot_read(&slot)
    }

    // cite: libcore Unsafe.java#getAndSetObject, getObjectVolatile, compareAndSwapObject
    pub(crate) fn unsafe_get_and_set_object(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let slot = self.unsafe_slot(invocation, 5)?;
        if !slot.holds_reference() {
            return None;
        }
        let next = unsafe_reference_value(&invocation.arguments[4])?;
        let current = self.unsafe_slot_read(&slot)?;
        self.unsafe_slot_write(&slot, next).then_some(current)
    }

    // cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale
    fn unsafe_array_index<'a>(&self, target: &'a DexValue, offset: i64) -> Option<(i32, &'a str)> {
        let component = value_class_descriptor(target)?.strip_prefix('[')?;
        let (base, scale) = component_layout(component)?;
        let delta = offset.checked_sub(i64::from(base))?;
        if delta < 0 || delta % i64::from(scale) != 0 {
            return None;
        }
        let index = i32::try_from(delta / i64::from(scale)).ok()?;
        (index < self.array_length(target)?).then_some((index, component))
    }

    // cite: libcore Unsafe.java#objectFieldOffset
    fn unsafe_slot<'a>(
        &self,
        invocation: &'a DexInvocation,
        expected_len: usize,
    ) -> Option<UnsafeSlot<'a>> {
        if invocation.arguments.len() != expected_len {
            return None;
        }
        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }
        let target = &invocation.arguments[1];
        let DexValue::Long(offset) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_offset) = invocation.arguments[3] else {
            return None;
        };
        if offset != high_slot_offset {
            return None;
        }
        if let Some((index, component)) = self.unsafe_array_index(target, offset) {
            return Some(UnsafeSlot::Array {
                target,
                index,
                component,
            });
        }
        let field = self.get_unsafe_field_offset(offset)?;
        Some(UnsafeSlot::Field { target, field })
    }

    fn unsafe_slot_read(&self, slot: &UnsafeSlot<'_>) -> Option<DexValue> {
        let value = match slot {
            UnsafeSlot::Field { target, field } => self
                .read_stored_instance_field(target, field)
                .or_else(|| self.read_bootstrap_instance_field(target, field))
                .or_else(|| self.default_field_value(field)),
            UnsafeSlot::Array { target, index, .. } => self.read_array_value(target, *index),
        }?;
        if slot.holds_reference() {
            Some(unsafe_reference_value(&value).unwrap_or(value))
        } else {
            Some(value)
        }
    }

    // cite: libcore Unsafe.java#getInt, getLong, putInt, putLong
    fn unsafe_read_bytes(&self, slot: &UnsafeSlot<'_>, width: i32) -> Option<u64> {
        let UnsafeSlot::Array { target, index, .. } = slot else {
            return None;
        };
        if index.checked_add(width)? > self.array_length(target)? {
            return None;
        }
        (0..width).try_fold(0u64, |word, at| {
            let DexValue::Int(byte) = self.read_array_value(target, index + at)? else {
                return None;
            };
            Some(word | u64::from(byte as u8) << (8 * at))
        })
    }

    fn unsafe_write_bytes(&self, slot: &UnsafeSlot<'_>, bytes: &[u8]) -> Option<()> {
        let UnsafeSlot::Array { target, index, .. } = slot else {
            return None;
        };
        if index.checked_add(bytes.len() as i32)? > self.array_length(target)? {
            return None;
        }
        for (at, byte) in (*index..).zip(bytes) {
            self.write_array_value(target, at, DexValue::Int(i32::from(*byte as i8)))?;
        }
        Some(())
    }

    fn unsafe_slot_write(&self, slot: &UnsafeSlot<'_>, value: DexValue) -> bool {
        match slot {
            UnsafeSlot::Field { target, field } => {
                self.write_stored_instance_field(target, field, value)
            }
            UnsafeSlot::Array { target, index, .. } => {
                self.write_array_value(target, *index, value).is_some()
            }
        }
    }

    // cite: libcore Unsafe.java#getIntVolatile, getInt
    pub(crate) fn unsafe_get_int_volatile(&self, invocation: &DexInvocation) -> Option<i32> {
        let slot = self.unsafe_slot(invocation, 4)?;
        if slot.is_byte_array() {
            return Some(self.unsafe_read_bytes(&slot, 4)? as u32 as i32);
        }
        if !slot.holds_int() {
            return None;
        }
        match self.unsafe_slot_read(&slot)? {
            DexValue::Int(value) => Some(value),
            _ => None,
        }
    }

    // cite: libcore Unsafe.java#putIntVolatile, putInt, putOrderedInt
    pub(crate) fn unsafe_put_int_volatile(&self, invocation: &DexInvocation) -> Option<()> {
        let slot = self.unsafe_slot(invocation, 5)?;
        let DexValue::Int(value) = invocation.arguments[4] else {
            return None;
        };
        if slot.is_byte_array() {
            return self.unsafe_write_bytes(&slot, &value.to_le_bytes());
        }
        if !slot.holds_int() {
            return None;
        }
        self.unsafe_slot_write(&slot, DexValue::Int(value))
            .then_some(())
    }

    // cite: libcore Unsafe.java#compareAndSwapInt
    pub(crate) fn unsafe_compare_and_swap_int(&self, invocation: &DexInvocation) -> Option<i32> {
        let slot = self.unsafe_slot(invocation, 6)?;
        if !slot.holds_int() {
            return None;
        }
        let DexValue::Int(expected) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Int(next) = invocation.arguments[5] else {
            return None;
        };
        let DexValue::Int(current) = self.unsafe_slot_read(&slot)? else {
            return None;
        };
        if current != expected {
            return Some(0);
        }
        self.unsafe_slot_write(&slot, DexValue::Int(next))
            .then_some(1)
    }

    // cite: libcore Unsafe.java#getAndSetInt, getAndAddInt, getAndBitwiseAndInt
    pub(crate) fn unsafe_get_and_update_int(
        &self,
        invocation: &DexInvocation,
        update: fn(i32, i32) -> i32,
    ) -> Option<i32> {
        let slot = self.unsafe_slot(invocation, 5)?;
        if !slot.holds_int() {
            return None;
        }
        let DexValue::Int(operand) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Int(current) = self.unsafe_slot_read(&slot)? else {
            return None;
        };
        self.unsafe_slot_write(&slot, DexValue::Int(update(current, operand)))
            .then_some(current)
    }

    // cite: libcore Unsafe.java#getLongVolatile, getLong
    pub(crate) fn unsafe_get_long_volatile(&self, invocation: &DexInvocation) -> Option<i64> {
        let slot = self.unsafe_slot(invocation, 4)?;
        if slot.is_byte_array() {
            return Some(self.unsafe_read_bytes(&slot, 8)? as i64);
        }
        if !slot.holds_long() {
            return None;
        }
        match self.unsafe_slot_read(&slot)? {
            DexValue::Long(value) => Some(value),
            _ => None,
        }
    }

    // cite: libcore Unsafe.java#putLongVolatile, putLong, putOrderedLong
    pub(crate) fn unsafe_put_long_volatile(&self, invocation: &DexInvocation) -> Option<()> {
        let slot = self.unsafe_slot(invocation, 6)?;
        if !slot.holds_long() && !slot.is_byte_array() {
            return None;
        }
        let DexValue::Long(value) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Long(high_value) = invocation.arguments[5] else {
            return None;
        };
        if value != high_value {
            return None;
        }
        if slot.is_byte_array() {
            return self.unsafe_write_bytes(&slot, &value.to_le_bytes());
        }
        self.unsafe_slot_write(&slot, DexValue::Long(value))
            .then_some(())
    }

    // cite: libcore Unsafe.java#getBoolean, getFloat, getDouble
    pub(crate) fn unsafe_get_primitive(
        &self,
        invocation: &DexInvocation,
        type_descriptor: &str,
    ) -> Option<DexValue> {
        let slot = self.unsafe_slot(invocation, 4)?;
        if slot.type_descriptor() != type_descriptor {
            return None;
        }
        self.unsafe_slot_read(&slot)
    }

    // cite: libcore Unsafe.java#putBoolean, putByte, putFloat, putDouble
    pub(crate) fn unsafe_put_primitive(
        &self,
        invocation: &DexInvocation,
        type_descriptor: &str,
    ) -> Option<()> {
        let words = if type_descriptor == "D" { 6 } else { 5 };
        let slot = self.unsafe_slot(invocation, words)?;
        if slot.type_descriptor() != type_descriptor {
            return None;
        }
        self.unsafe_slot_write(&slot, invocation.arguments[4].clone())
            .then_some(())
    }

    // cite: libcore Unsafe.java#compareAndSwapLong
    pub(crate) fn unsafe_compare_and_swap_long(&self, invocation: &DexInvocation) -> Option<i32> {
        let slot = self.unsafe_slot(invocation, 8)?;
        if !slot.holds_long() {
            return None;
        }
        let DexValue::Long(expected) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Long(high_expected) = invocation.arguments[5] else {
            return None;
        };
        let DexValue::Long(next) = invocation.arguments[6] else {
            return None;
        };
        let DexValue::Long(high_next) = invocation.arguments[7] else {
            return None;
        };
        if expected != high_expected || next != high_next {
            return None;
        }
        let DexValue::Long(current) = self.unsafe_slot_read(&slot)? else {
            return None;
        };
        if current != expected {
            return Some(0);
        }
        self.unsafe_slot_write(&slot, DexValue::Long(next))
            .then_some(1)
    }

    // cite: libcore Unsafe.java#getAndSetLong
    pub(crate) fn unsafe_get_and_set_long(&self, invocation: &DexInvocation) -> Option<i64> {
        let slot = self.unsafe_slot(invocation, 6)?;
        if !slot.holds_long() {
            return None;
        }
        let DexValue::Long(next) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Long(high_next) = invocation.arguments[5] else {
            return None;
        };
        if next != high_next {
            return None;
        }
        let DexValue::Long(current) = self.unsafe_slot_read(&slot)? else {
            return None;
        };
        self.unsafe_slot_write(&slot, DexValue::Long(next))
            .then_some(current)
    }

    // cite: libcore Unsafe.java#getAndAddLong
    pub(crate) fn unsafe_get_and_add_long(&self, invocation: &DexInvocation) -> Option<i64> {
        let slot = self.unsafe_slot(invocation, 6)?;
        if !slot.holds_long() {
            return None;
        }
        let DexValue::Long(delta) = invocation.arguments[4] else {
            return None;
        };
        let DexValue::Long(high_delta) = invocation.arguments[5] else {
            return None;
        };
        if delta != high_delta {
            return None;
        }
        let DexValue::Long(current) = self.unsafe_slot_read(&slot)? else {
            return None;
        };
        self.unsafe_slot_write(&slot, DexValue::Long(current.wrapping_add(delta)))
            .then_some(current)
    }
}

fn unsafe_reference_value(value: &DexValue) -> Option<DexValue> {
    match value {
        DexValue::Null | DexValue::Int(0) => Some(DexValue::Null),
        DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_) => Some(value.clone()),
        DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => None,
    }
}

enum UnsafeSlot<'a> {
    Field {
        target: &'a DexValue,
        field: DexFieldId,
    },
    Array {
        target: &'a DexValue,
        index: i32,
        component: &'a str,
    },
}

impl UnsafeSlot<'_> {
    fn type_descriptor(&self) -> &str {
        match self {
            UnsafeSlot::Field { field, .. } => field.type_descriptor.as_str(),
            UnsafeSlot::Array { component, .. } => component,
        }
    }

    fn is_byte_array(&self) -> bool {
        matches!(self, UnsafeSlot::Array { component: "B", .. })
    }

    fn holds_reference(&self) -> bool {
        let descriptor = self.type_descriptor();
        descriptor.starts_with('L') || descriptor.starts_with('[')
    }

    fn holds_int(&self) -> bool {
        match self {
            UnsafeSlot::Field { field, .. } => {
                matches!(field.type_descriptor.as_str(), "I" | "Z" | "B" | "C" | "S")
            }
            UnsafeSlot::Array { component, .. } => *component == "I",
        }
    }

    fn holds_long(&self) -> bool {
        match self {
            UnsafeSlot::Field { field, .. } => field.type_descriptor == "J",
            UnsafeSlot::Array { component, .. } => *component == "J",
        }
    }
}

// cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale
fn unsafe_array_class_component(invocation: &DexInvocation) -> Option<&str> {
    if invocation.arguments.len() != 2 {
        return None;
    }
    class_reference_descriptor_from_value(&invocation.arguments[1])?.strip_prefix('[')
}

fn component_layout(component: &str) -> Option<(i32, i32)> {
    unsafe_array_layout(*component.as_bytes().first()?)
}

// cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale
pub(crate) const fn unsafe_array_layout(component: u8) -> Option<(i32, i32)> {
    let scale = match component {
        b'Z' | b'B' => 1,
        b'C' | b'S' => 2,
        b'I' | b'F' | b'L' | b'[' => 4,
        b'J' | b'D' => 8,
        _ => return None,
    };
    let base = if scale == 8 { 16 } else { 12 };
    Some((base, scale))
}

// cite: art reflection.cc#UnboxPrimitive
fn boxed_number_as_f64(value: &DexValue) -> Option<f64> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    boxed_double_reference_value(reference)
        .map(|bits| f64::from_bits(bits as u64))
        .or_else(|| boxed_float_reference_value(reference).map(f64::from))
        .or_else(|| reference.rsplit(':').next()?.parse().ok())
}

pub(crate) fn box_reflected_field_value(field: &DexFieldId, value: DexValue) -> Option<DexValue> {
    match field.type_descriptor.as_str() {
        "Z" => match value {
            DexValue::Int(0) => Some(DexValue::Reference(std::rc::Rc::from(
                "Ljava/lang/Boolean;:false",
            ))),
            DexValue::Int(_) => Some(DexValue::Reference(std::rc::Rc::from(
                "Ljava/lang/Boolean;:true",
            ))),
            _ => None,
        },
        "B" => match value {
            DexValue::Int(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Byte;:{value}"
            )))),
            _ => None,
        },
        "C" => match value {
            DexValue::Int(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Character;:{value}"
            )))),
            _ => None,
        },
        "S" => match value {
            DexValue::Int(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Short;:{value}"
            )))),
            _ => None,
        },
        "I" => match value {
            DexValue::Int(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Integer;:{value}"
            )))),
            _ => None,
        },
        "J" => match value {
            DexValue::Long(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Long;:{value}"
            )))),
            _ => None,
        },
        "F" => match value {
            DexValue::Float(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Float;:{:08x}",
                value.to_bits()
            )))),
            DexValue::Int(value) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Float;:{:08x}",
                value
            )))),
            _ => None,
        },
        "D" => match value {
            DexValue::Long(bits) => Some(DexValue::Reference(std::rc::Rc::from(format!(
                "Ljava/lang/Double;:{bits:016x}"
            )))),
            _ => None,
        },
        _ => match value {
            DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_) | DexValue::Null => {
                Some(value)
            }
            DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => {
                None
            }
        },
    }
}

pub(crate) fn reflect_field_get_name(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(
        reflect_field_reference(&invocation.arguments[0])?
            .field
            .name,
    )
}

// cite: libcore Field.java#getDeclaringClass
pub(crate) fn reflect_field_get_declaring_class(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let field = reflect_field_reference(&invocation.arguments[0])?.field;

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Class;:{}",
        field.class_descriptor
    ))))
}

pub(crate) fn reflect_field_get_type(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let field = reflect_field_reference(&invocation.arguments[0])?.field;

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Class;:{}",
        field.type_descriptor
    ))))
}

pub(crate) fn reflect_field_get_modifiers(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let field = reflect_field_reference(&invocation.arguments[0])?;
    let access_flags = field
        .access_flags
        .unwrap_or(JAVA_ACC_PUBLIC | DEX_ACC_STATIC | JAVA_ACC_FINAL);

    i32::try_from(access_flags).ok()
}

pub(crate) fn reflect_field_is_synthetic(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let field = reflect_field_reference(&invocation.arguments[0])?;
    let access_flags = field.access_flags.unwrap_or(0);

    Some(i32::from(access_flags & JAVA_ACC_SYNTHETIC != 0))
}

pub(crate) fn reflect_field_equals(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    Some(i32::from(
        invocation.arguments[0] == invocation.arguments[1],
    ))
}

pub(crate) fn reflect_field_hash_code(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Reference(reference) = &invocation.arguments[0] else {
        return None;
    };

    Some(stable_hash_i32(reference))
}

pub(crate) fn reflect_field_reference(value: &DexValue) -> Option<ReflectFieldReference> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let field_reference = reference.strip_prefix("Ljava/lang/reflect/Field;:")?;
    if let Some((field_prefix, access_flags)) = field_reference.rsplit_once(':') {
        if let Ok(access_flags) = access_flags.parse::<u32>() {
            let (field_prefix, type_descriptor) = field_prefix.rsplit_once(':')?;
            let (class_descriptor, field_name) = field_prefix.rsplit_once(':')?;

            return Some(ReflectFieldReference {
                field: DexFieldId {
                    class_descriptor: class_descriptor.to_owned(),
                    type_descriptor: type_descriptor.to_owned(),
                    name: field_name.to_owned(),
                },
                access_flags: Some(access_flags),
            });
        }
    }

    let (class_descriptor, field_name) = field_reference.rsplit_once(':')?;
    let field = reflect_bootstrap_field(class_descriptor, field_name)?;

    Some(ReflectFieldReference {
        field,
        access_flags: None,
    })
}

pub(crate) fn reflect_bootstrap_field(
    class_descriptor: &str,
    field_name: &str,
) -> Option<DexFieldId> {
    if class_descriptor == "Landroid/os/Build$VERSION;" && field_name == "SDK_INT" {
        return Some(DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: "I".to_owned(),
            name: field_name.to_owned(),
        });
    }

    if class_descriptor == "Lsun/misc/Unsafe;" && field_name == "theUnsafe" {
        return Some(DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: "Lsun/misc/Unsafe;".to_owned(),
            name: field_name.to_owned(),
        });
    }

    // cite: libcore Buffer.java#mark, position, limit, capacity, address, _elementSizeShift
    if class_descriptor == "Ljava/nio/Buffer;" {
        let type_descriptor = match field_name {
            "mark" | "position" | "limit" | "capacity" | "_elementSizeShift" => "I",
            "address" => "J",
            _ => return None,
        };
        return Some(DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: field_name.to_owned(),
        });
    }

    // cite: libcore Class.java#getDeclaredField
    let type_descriptor = crate::framework::FrameworkRegistry::global()
        .static_field_type(class_descriptor, field_name)?;
    Some(DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: field_name.to_owned(),
    })
}

pub(crate) fn package_get_name(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Reference(reference) = &invocation.arguments[0] else {
        return None;
    };

    reference
        .strip_prefix("Ljava/lang/Package;:")
        .map(str::to_owned)
}

pub(crate) fn class_reference_descriptor(invocation: &DexInvocation) -> Option<&str> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    class_reference_descriptor_from_value(&invocation.arguments[0])
}

pub(crate) fn class_reference_descriptor_from_value(value: &DexValue) -> Option<&str> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    reference.strip_prefix("Ljava/lang/Class;:")
}

pub(crate) fn object_get_class(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let descriptor = value_class_descriptor(&invocation.arguments[0])?;

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Class;:{descriptor}"
    ))))
}

pub(crate) fn object_hash_code(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(stable_hash_i32(&map_identity_key(&invocation.arguments[0])))
}
