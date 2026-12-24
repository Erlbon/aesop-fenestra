use super::*;
pub(crate) use crate::framework::vm::MethodIntrinsicArguments;

impl MethodIntrinsicArguments for DexInvocationFrame<'_> {
    fn invocation_kind(&self) -> DexInvokeKind {
        self.kind()
    }

    fn argument_count(&self) -> usize {
        DexInvocationFrame::argument_count(self)
    }

    fn argument_value(&self, index: usize) -> Result<Option<DexValue>> {
        self.read_argument(index)
    }
}

// cite: art interpreter_switch_impl-inl.h#IF_EQZ
pub(in crate::dex_run) fn null_assert_argument_is_non_null<A: MethodIntrinsicArguments + ?Sized>(
    invocation: &A,
    index: usize,
) -> Result<bool> {
    Ok(matches!(
        invocation.argument_value(index)?,
        Some(DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_))
    ))
}

// cite: art method_verifier.cc#SetTypesFromSignature, VerifyInvocationArgsFromIterator
pub(in crate::dex_run) fn null_assert_shortcut_applies<A: MethodIntrinsicArguments + ?Sized>(
    invocation: &A,
    resolved: &ResolvedMethod,
    argument_index: usize,
) -> Result<bool> {
    if invocation.invocation_kind() != DexInvokeKind::Static
        || method_parameter_word_count(&resolved.method.proto.parameters)
            != Some(invocation.argument_count())
    {
        return Ok(false);
    }

    null_assert_argument_is_non_null(invocation, argument_index)
}

impl DexRunInvocationHandler<'_> {
    pub(super) fn invoke_supported(
        &mut self,
        invocation: DexInvocation,
    ) -> Result<DexInvocationResult> {
        let method = self
            .program
            .method_id(self.current_dex_file_index, invocation.method_index)?;

        trace_invocation(self.depth, &invocation, &method);
        let has_host_observer = crate::framework::method_has_host_observer(&method);
        if has_host_observer {
            if let Some(result) = self
                .program
                .fw()
                .observe_method_before(&method, &invocation)?
            {
                return Ok(invocation_result_from_execution(result));
            }
        }

        let result = self.invoke_supported_body(&method, &invocation)?;
        if has_host_observer && !matches!(result, DexInvocationResult::Parked(_)) {
            self.program
                .fw()
                .observe_method_after(&method, &invocation)?;
        }
        Ok(result)
    }

    fn invoke_supported_body(
        &mut self,
        method: &Rc<DexMethodId>,
        invocation: &DexInvocation,
    ) -> Result<DexInvocationResult> {
        let direct_kind = matches!(
            invocation.kind,
            DexInvokeKind::Static | DexInvokeKind::Direct
        );
        if let Some(result) = self
            .program
            .fw()
            .proxy_invoke_call(method, invocation, self.depth)?
        {
            return Ok(invocation_result_from_execution(result));
        }
        let method_key = method_cache_key(self.current_dex_file_index, invocation.method_index);
        if direct_kind {
            let cached = self
                .program
                .caches
                .borrow()
                .direct_resolved_methods
                .get(&method_key)
                .cloned();
            if let Some(resolved) = cached {
                if let Some(Some(arg_index)) = self
                    .program
                    .caches
                    .borrow()
                    .null_assert_args
                    .get(&method_key)
                    .copied()
                {
                    if null_assert_shortcut_applies(invocation, &resolved, arg_index)? {
                        return Ok(DexInvocationResult::Void);
                    }
                }
                let result = self.program.execute_method(
                    None,
                    &resolved,
                    Some(&invocation.arguments),
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        }
        if invocation.kind == DexInvokeKind::Super {
            let cached = self
                .program
                .caches
                .borrow()
                .super_resolved_methods
                .get(&method_key)
                .cloned();
            if let Some(resolved) = cached {
                let result = self.program.execute_method(
                    None,
                    &resolved,
                    Some(&invocation.arguments),
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        } else if !direct_kind {
            let cached =
                object_receiver_dispatch_descriptor(invocation).and_then(|receiver_descriptor| {
                    self.program
                        .caches
                        .borrow()
                        .virtual_resolved_methods
                        .get(&method_key)
                        .and_then(|by_receiver| by_receiver.get(receiver_descriptor))
                        .cloned()
                });
            if let Some(resolved) = cached {
                let result = self.program.execute_method(
                    None,
                    &resolved,
                    Some(&invocation.arguments),
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        }

        let proto_descriptor = self
            .program
            .method_proto_descriptor(self.current_dex_file_index, invocation.method_index)?;
        let proto_descriptor: &str = &proto_descriptor;

        if let Some(result) = self.program.fw().dispatch_pre_virtual_framework_method(
            method,
            proto_descriptor,
            invocation,
            self.depth,
        )? {
            return Ok(invocation_result_from_execution(result));
        }

        if java_lang_object_virtual_method(method) {
            if let Some(result) = self.invoke_receiver_dispatched_method(method, invocation)? {
                return Ok(result);
            }
        }

        if android_os_ibinder_method(method) {
            if let Some(result) = self.invoke_receiver_dispatched_method(method, invocation)? {
                return Ok(result);
            }
            // cite: art interpreter_common.h#DoInvoke, FindMethodToCall
            if let Some(receiver_descriptor) = receiver_dispatch_descriptor(invocation) {
                if let Some(result) = self.program.invoke_builtin_method_from_class_hierarchy(
                    receiver_descriptor,
                    method,
                    invocation,
                )? {
                    return Ok(invocation_result_from_execution(result));
                }
            }
        }

        if view_group_should_delay_child_pressed_state_method(method)
            && matches!(
                invocation.kind,
                DexInvokeKind::Virtual | DexInvokeKind::Interface
            )
        {
            // cite: art interpreter_common.h#DoInvoke, FindMethodToCall
            if let Some(result) = self.invoke_receiver_dispatched_method(method, invocation)? {
                return Ok(result);
            }

            let receiver_descriptor =
                receiver_dispatch_descriptor(invocation).ok_or_else(|| {
                    FenestraError::new(
                        "ViewGroup.shouldDelayChildPressedState requires an object-backed receiver",
                    )
                })?;
            if let Some(result) = self.program.invoke_builtin_method_from_class_hierarchy(
                receiver_descriptor,
                method,
                invocation,
            )? {
                return Ok(invocation_result_from_execution(result));
            }

            return Err(FenestraError::new(format!(
                "ViewGroup.shouldDelayChildPressedState is not implemented for the receiver hierarchy\nreceiver: {receiver_descriptor}\nnext missing primitive: ViewGroup.shouldDelayChildPressedState receiver dispatch"
            )));
        }

        if let Some(result) = self.program.fw().dispatch_post_virtual_framework_method(
            method,
            proto_descriptor,
            invocation,
            self.depth,
        )? {
            return Ok(invocation_result_from_execution(result));
        }

        let known_direct_code = direct_kind
            && self
                .program
                .caches
                .borrow()
                .direct_code_methods
                .contains(&method_key);
        let known_virtual_code = !direct_kind
            && object_receiver_dispatch_descriptor(invocation).is_some_and(|receiver_class| {
                self.program
                    .caches
                    .borrow()
                    .virtual_code_methods
                    .get(&method_key)
                    .is_some_and(|classes| classes.contains(receiver_class))
            });
        // cite: art interpreter_common.h#FindMethodToCall
        let guest_virtual_override_first = !direct_kind
            && matches!(
                invocation.kind,
                DexInvokeKind::Virtual | DexInvokeKind::Interface
            )
            && object_receiver_dispatch_descriptor(invocation).is_some_and(|receiver_class| {
                receiver_class != method.class_descriptor
                    && (invocation.kind == DexInvokeKind::Interface
                        || frame_virtual_call_may_dispatch_guest_dex(method))
            });
        if !known_direct_code && !known_virtual_code && !guest_virtual_override_first {
            if let Some(result) = self.program.invoke_registered_framework_method(
                method,
                Some(invocation),
                self.depth,
                self.current_class_descriptor.as_deref(),
            )? {
                return Ok(invocation_result_from_execution(result));
            }
        }

        // cite: libcore AnnotationFactory.java#invoke
        if let Some(value) = self
            .program
            .fw()
            .annotation_element_value(method, invocation)
        {
            return Ok(DexInvocationResult::Value(value));
        }

        if let Some(result) = self.invoke_receiver_dispatched_method(method, invocation)? {
            if let Some(receiver_class) = object_receiver_dispatch_descriptor(invocation) {
                self.program
                    .caches
                    .borrow_mut()
                    .virtual_code_methods
                    .entry(method_key)
                    .or_default()
                    .insert(receiver_class.to_owned());
            }
            return Ok(result);
        }

        if guest_virtual_override_first {
            if let Some(result) = self.program.invoke_registered_framework_method(
                method,
                Some(invocation),
                self.depth,
                self.current_class_descriptor.as_deref(),
            )? {
                return Ok(invocation_result_from_execution(result));
            }
        }

        // cite: art common_throws.cc#ThrowNullPointerExceptionForMethodAccess
        let called_on_null = invocation.kind != DexInvokeKind::Static
            && matches!(
                invocation.arguments.first(),
                Some(DexValue::Null | DexValue::Int(0))
            );
        let called_by_library = self
            .current_class_descriptor
            .as_deref()
            .is_some_and(|class| self.program.is_library_class(class));
        if called_on_null && called_by_library {
            return Ok(DexInvocationResult::Throw(
                self.program
                    .allocate_object("Ljava/lang/NullPointerException;".to_owned()),
            ));
        }

        let resolved_direct_or_static = if invocation.kind == DexInvokeKind::Static {
            // cite: art class.cc#FindClassMethod
            self.program
                .resolve_exact_method_in_class_hierarchy(&method.class_descriptor, method)?
        } else {
            self.program.resolve_exact_method(method)?
        };
        if let Some(resolved) = resolved_direct_or_static {
            if direct_kind && resolved.encoded_method.code_offset != 0 {
                let null_assert = self
                    .program
                    .code_item(&resolved)
                    .ok()
                    .and_then(|code| detect_null_assert_arg(self.program, &resolved, &code));
                let mut caches = self.program.caches.borrow_mut();
                caches.direct_code_methods.insert(method_key);
                caches
                    .direct_resolved_methods
                    .insert(method_key, resolved.clone());
                caches.null_assert_args.insert(method_key, null_assert);
            }
            let result = self.program.execute_method(
                None,
                &resolved,
                Some(&invocation.arguments),
                self.depth + 1,
            )?;
            return Ok(invocation_result_from_execution(result));
        }

        if invocation.kind == DexInvokeKind::Super {
            // cite: art class.cc#FindClassMethodWithSignature
            // cite: art interpreter_common.h#FindMethodToCall
            let resolved = match self
                .program
                .resolve_exact_method_in_class_hierarchy(&method.class_descriptor, method)?
            {
                Some(resolved) => Some(resolved),
                None => self.program.resolve_interface_method_in_class_hierarchy(
                    &method.class_descriptor,
                    method,
                )?,
            };
            if let Some(resolved) = resolved {
                if resolved.encoded_method.code_offset != 0 {
                    self.program
                        .caches
                        .borrow_mut()
                        .super_resolved_methods
                        .insert(method_key, resolved.clone());
                }
                let result = self.program.execute_method(
                    None,
                    &resolved,
                    Some(&invocation.arguments),
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        }

        if let Some(result) = self.program.invoke_third_party_runtime_builtin_hinted(
            Some(Rc::as_ptr(method) as usize),
            method,
            Some(invocation),
        ) {
            return Ok(invocation_result_from_execution(result));
        }

        if let Some(result) = self.program.invoke_builtin_method_in_hierarchy_at_depth(
            method,
            invocation,
            self.depth,
            self.current_class_descriptor.as_deref(),
        )? {
            return Ok(invocation_result_from_execution(result));
        }

        Err(FenestraError::new(format!(
            "DEX invocation not implemented\nkind: {}\nmethod: {}.{}\nargument registers: {}\nnext missing primitive: method {}.{}",
            invocation.instruction_name(),
            method.class_descriptor,
            method.display_signature(),
            argument_registers_display(&invocation.argument_registers),
            method.class_descriptor,
            method.display_signature()
        )))
    }
    pub(super) fn invoke_supported_from_frame(
        &mut self,
        invocation: DexInvocationFrame<'_>,
    ) -> Result<DexInvocationResult> {
        if cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE")
            || method_trace_prefixes().is_some()
        {
            return self.invoke(invocation.materialize()?);
        }

        let method_key = method_cache_key(self.current_dex_file_index, invocation.method_index());
        if matches!(
            invocation.kind(),
            DexInvokeKind::Static | DexInvokeKind::Direct
        ) {
            let cached = self
                .program
                .caches
                .borrow()
                .direct_resolved_methods
                .get(&method_key)
                .cloned();
            if let Some(resolved) = cached {
                if resolved.encoded_method.code_offset == 0 || resolved.has_host_observer {
                    return self.invoke(invocation.materialize()?);
                }
                if let Some(Some(arg_index)) = self
                    .program
                    .caches
                    .borrow()
                    .null_assert_args
                    .get(&method_key)
                    .copied()
                {
                    if null_assert_shortcut_applies(&invocation, &resolved, arg_index)? {
                        return Ok(DexInvocationResult::Void);
                    }
                }
                let result = self.program.execute_method_from_invocation_frame(
                    &resolved,
                    &invocation,
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        }

        if invocation.kind() == DexInvokeKind::Super {
            let cached = self
                .program
                .caches
                .borrow()
                .super_resolved_methods
                .get(&method_key)
                .cloned();
            if let Some(resolved) = cached {
                if resolved.encoded_method.code_offset == 0 || resolved.has_host_observer {
                    return self.invoke(invocation.materialize()?);
                }
                let result = self.program.execute_method_from_invocation_frame(
                    &resolved,
                    &invocation,
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        }

        if matches!(
            invocation.kind(),
            DexInvokeKind::Virtual | DexInvokeKind::Interface
        ) {
            let cached =
                invocation
                    .object_argument_class_descriptor(0)?
                    .and_then(|receiver_descriptor| {
                        self.program
                            .caches
                            .borrow()
                            .virtual_resolved_methods
                            .get(&method_key)
                            .and_then(|by_receiver| by_receiver.get(receiver_descriptor))
                            .cloned()
                    });
            if let Some(resolved) = cached {
                if resolved.encoded_method.code_offset == 0 || resolved.has_host_observer {
                    return self.invoke(invocation.materialize()?);
                }
                let result = self.program.execute_method_from_invocation_frame(
                    &resolved,
                    &invocation,
                    self.depth + 1,
                )?;
                return Ok(invocation_result_from_execution(result));
            }
        }

        if let Some(result) = invoke_uncached_code_from_frame(self, &invocation, method_key)? {
            return Ok(result);
        }

        match self
            .program
            .fast_builtin_for_method(self.current_dex_file_index, invocation.method_index())?
        {
            fast_builtins::CachedFastBuiltin::NoopVoid => {
                return Ok(DexInvocationResult::Void);
            }
            fast_builtins::CachedFastBuiltin::Func(func) => {
                if let Some(result) = func(
                    self,
                    invocation.frame(),
                    invocation.argument_registers(),
                    invocation.kind(),
                )? {
                    return Ok(result);
                }
            }
            fast_builtins::CachedFastBuiltin::None => {}
        }

        self.invoke(invocation.materialize()?)
    }
}
