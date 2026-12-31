use super::*;
use crate::framework::vm::FrameworkVm;

// cite: libcore NoSuchMethodError.java#NoSuchMethodError
const NO_SUCH_METHOD_ERROR: &str = "Ljava/lang/NoSuchMethodError;";
// cite: libcore UnsatisfiedLinkError.java#UnsatisfiedLinkError
const UNSATISFIED_LINK_ERROR: &str = "Ljava/lang/UnsatisfiedLinkError;";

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
        self.handle_missing_call(error_class, method, None, error)
            .map(DexExecutionResult::Throw)
    }

    fn handle_missing_call(
        &self,
        error_class: &str,
        method: &DexMethodId,
        caller: Option<&str>,
        error: FenestraError,
    ) -> Result<DexValue> {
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

        let detail = format!(
            "abandoned call: {signature}\ncaller class: {caller}\npolicy: best-effort; call abandoned, side effects may be incomplete\nthrown: {error_class}\nreason: {reason}"
        );
        if error.missing_primitive() == Some(primitive.as_str()) {
            crate::missing::annotate(&primitive, &detail);
        } else if let Some(cause) = error.missing_primitive() {
            crate::missing::record_abandoned_call(cause, &signature, &detail);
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
        self.framework()
            .window
            .borrow_mut()
            .note_missing_function(crate::missing::short_name(cause));
        self.framework().view.borrow_mut().request_draw_traversal();
        Ok(thrown)
    }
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
                self.program
                    .handle_missing_call(
                        NO_SUCH_METHOD_ERROR,
                        &method,
                        self.current_class_descriptor.as_deref(),
                        error,
                    )
                    .map(DexInvocationResult::Throw)
            }
            result => result,
        }
    }
}
