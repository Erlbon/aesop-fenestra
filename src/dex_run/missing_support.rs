use super::*;
use crate::framework::vm::FrameworkVm;

// cite: libcore NoSuchMethodError.java#NoSuchMethodError
const NO_SUCH_METHOD_ERROR: &str = "Ljava/lang/NoSuchMethodError;";
// cite: libcore UnsatisfiedLinkError.java#UnsatisfiedLinkError
const UNSATISFIED_LINK_ERROR: &str = "Ljava/lang/UnsatisfiedLinkError;";
// cite: libcore NoClassDefFoundError.java#NoClassDefFoundError
const NO_CLASS_DEF_FOUND_ERROR: &str = "Ljava/lang/NoClassDefFoundError;";
const ANDROID_PACKAGES: [&str; 4] = ["Landroid/", "Ldalvik/", "Ljava/", "Ljavax/"];

impl DexProgram {
    pub(super) fn missing_code_method(
        &self,
        method: &DexMethodId,
        native: bool,
    ) -> Result<DexExecutionResult> {
        let error = FenestraError::new(format!(
            "DEX method has no code item\nnext missing primitive: method {}.{}",
            method.class_descriptor,
            method.display_signature()
        ));
        if self.strict_missing {
            return Err(error);
        }
        let error_class = if native {
            UNSATISFIED_LINK_ERROR
        } else {
            NO_SUCH_METHOD_ERROR
        };
        match self.handle_missing_call(error_class, method, None, error)? {
            DexInvocationResult::Void => Ok(DexExecutionResult::Void),
            DexInvocationResult::Value(value) => Ok(DexExecutionResult::Value(value)),
            DexInvocationResult::Throw(exception) => Ok(DexExecutionResult::Throw(exception)),
            _ => Err(FenestraError::new("invalid diagnostic execution result")),
        }
    }

    fn handle_missing_call(
        &self,
        error_class: &str,
        method: &DexMethodId,
        caller: Option<&str>,
        error: FenestraError,
    ) -> Result<DexInvocationResult> {
        let signature = format!("{}.{}", method.class_descriptor, method.display_signature());
        let primitive = format!("method {signature}");
        let caller = caller.unwrap_or("<runtime entrypoint>");
        let reason = error.to_string();
        if self.strict_missing {
            if error.has_missing_context() {
                return Err(error);
            }
            let detail = format!(
                "{reason}\nmissing call: {signature}\ncaller class: {caller}\npolicy: strict"
            );
            crate::missing::annotate(error.missing_primitive().unwrap_or(&primitive), &detail);
            return Err(error.with_context(&format!(
                "missing call: {signature}\ncaller class: {caller}\npolicy: strict"
            )));
        }

        let absent = error.missing_primitive() == Some(primitive.as_str())
            && !self.framework_has_method(method);
        let class_absent = self.load_class(&method.class_descriptor).is_none()
            && !crate::framework::FrameworkRegistry::global()
                .is_framework_class(&method.class_descriptor);
        let error_class = if class_absent {
            NO_CLASS_DEF_FOUND_ERROR
        } else {
            error_class
        };
        let substitute = (!absent)
            .then(|| diagnostic_return_value(&method.proto.return_type))
            .transpose()?;
        let outcome = match &substitute {
            Some(result) => format!("substitute: {result:?}"),
            None => format!("thrown: {error_class}"),
        };
        let detail = format!(
            "abandoned call: {signature}\ncaller class: {caller}\npolicy: best-effort; call abandoned, side effects may be incomplete\n{outcome}\nreason: {reason}"
        );
        if error.missing_primitive() == Some(primitive.as_str()) {
            crate::missing::annotate(&primitive, &detail);
        } else if let Some(cause) = error.missing_primitive() {
            crate::missing::record_abandoned_call(cause, &signature, &detail);
        }
        if let Some(result) = substitute {
            return Ok(result);
        }
        let cause = error.missing_primitive().unwrap_or(&primitive);
        let thrown = self.allocate_object(error_class.to_owned());
        self.write_stored_instance_field(
            &thrown,
            &DexFieldId {
                class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                name: "detailMessage".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
            },
            DexValue::String(Rc::from(cause)),
        );
        let of_android = ANDROID_PACKAGES
            .iter()
            .any(|package| method.class_descriptor.starts_with(package));
        if !class_absent || of_android {
            self.framework()
                .window
                .borrow_mut()
                .note_missing_function(crate::missing::short_name(cause));
            self.framework().view.borrow_mut().request_draw_traversal();
        }
        Ok(DexInvocationResult::Throw(thrown))
    }

    fn framework_has_method(&self, method: &DexMethodId) -> bool {
        let registry = crate::framework::FrameworkRegistry::global();
        let signature = method.display_signature();
        let proto = &signature[method.name.len()..];
        let mut current = Some(method.class_descriptor.clone());
        while let Some(class) = current {
            if registry.method(&class, &method.name, proto).is_some() {
                return true;
            }
            current = self.superclass_descriptor(&class);
        }
        false
    }
}

fn diagnostic_return_value(descriptor: &str) -> Result<DexInvocationResult> {
    let value = match descriptor {
        "V" => return Ok(DexInvocationResult::Void),
        "Z" | "B" | "C" | "S" | "I" => DexValue::Int(0),
        "J" | "D" => DexValue::Long(0),
        "F" => DexValue::Float(0.0),
        descriptor if descriptor.starts_with('L') || descriptor.starts_with('[') => DexValue::Null,
        _ => {
            return Err(FenestraError::new(format!(
                "invalid return descriptor for missing call: {descriptor}"
            )));
        }
    };
    Ok(DexInvocationResult::Value(value))
}

impl DexRunInvocationHandler<'_> {
    pub(super) fn finish_invocation(
        &self,
        method_index: u32,
        result: Result<DexInvocationResult>,
    ) -> Result<DexInvocationResult> {
        match result {
            Err(error) if error.missing_primitive().is_some() => {
                let method = self
                    .program
                    .method_id(self.current_dex_file_index, method_index)?;
                self.program.handle_missing_call(
                    NO_SUCH_METHOD_ERROR,
                    &method,
                    self.current_class_descriptor.as_deref(),
                    error,
                )
            }
            result => result,
        }
    }
}
