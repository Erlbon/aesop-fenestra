use super::core_impl::throwable_cause_field;
use crate::dex::DexProto;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::prelude::*;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const PROXY_DESCRIPTOR: &str = "Ljava/lang/reflect/Proxy;";
const OBJECT_DESCRIPTOR: &str = "Ljava/lang/Object;";
const JAVA_ACC_INTERFACE: u32 = 0x0200;
const PROXY_CLASS_PREFIX: &str = "L$Proxy";

// cite: libcore InvocationHandler.java#InvocationHandler
// cite: libcore Proxy.java#newProxyInstance, getInvocationHandler, isProxyClass
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/InvocationHandler;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: PROXY_DESCRIPTOR,
        superclass: Some(OBJECT_DESCRIPTOR),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "newProxyInstance",
                proto: "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
                handler: new_proxy_instance,
            },
            // cite: libcore Proxy.java#getProxyClass
            MethodSpec {
                name: "getProxyClass",
                proto: "(Ljava/lang/ClassLoader;[Ljava/lang/Class;)Ljava/lang/Class;",
                handler: get_proxy_class,
            },
            // cite: libcore Proxy.java#getInvocationHandler, isProxyClass
            MethodSpec {
                name: "getInvocationHandler",
                proto: "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
                handler: get_invocation_handler,
            },
            MethodSpec {
                name: "isProxyClass",
                proto: "(Ljava/lang/Class;)Z",
                handler: is_proxy_class,
            },
        ],
    },
];

fn new_proxy_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm().proxy_new_instance(invocation).map(Some)
}

// cite: libcore Proxy.java#getProxyClass
fn get_proxy_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(interfaces) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(match call.vm().proxy_class(interfaces) {
        Ok(descriptor) => DexExecutionResult::Value(class_reference(&descriptor)),
        Err(exception) => DexExecutionResult::Throw(exception),
    }))
}

fn get_invocation_handler(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm().proxy_get_invocation_handler(invocation).map(Some)
}

fn is_proxy_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .proxy_is_proxy_class(invocation)
        .map(DexExecutionResult::Int))
}

fn proxy_handler_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: PROXY_DESCRIPTOR.to_owned(),
        type_descriptor: "Ljava/lang/reflect/InvocationHandler;".to_owned(),
        name: "h".to_owned(),
    }
}

fn throw_new(vm: &dyn FrameworkVm, class_descriptor: &str, message: Option<String>) -> DexValue {
    vm.allocate_generated_exception(DexGeneratedException {
        class_descriptor: class_descriptor.to_owned(),
        detail_message: message,
    })
}

impl dyn FrameworkVm + '_ {
    // cite: libcore Proxy.java#newProxyInstance, ProxyClassFactory
    pub(crate) fn proxy_new_instance(
        &self,
        invocation: &DexInvocation,
    ) -> Result<DexExecutionResult> {
        let [_, interfaces, handler] = invocation.arguments.as_slice() else {
            return Err(FenestraError::new(format!(
                "Proxy.newProxyInstance expected 3 arguments, got {}",
                invocation.arguments.len()
            )));
        };
        if *handler == DexValue::Null {
            return Ok(DexExecutionResult::Throw(throw_new(
                self,
                "Ljava/lang/NullPointerException;",
                None,
            )));
        }
        let class_descriptor = match self.proxy_class(interfaces) {
            Ok(descriptor) => descriptor,
            Err(exception) => return Ok(DexExecutionResult::Throw(exception)),
        };
        let proxy = self.allocate_object(class_descriptor);
        self.write_stored_instance_field(&proxy, &proxy_handler_field(), handler.clone());
        Ok(DexExecutionResult::Value(proxy))
    }

    // cite: libcore Proxy.java#getProxyClass, ProxyClassFactory
    fn proxy_class(&self, interfaces: &DexValue) -> std::result::Result<String, DexValue> {
        let npe = || throw_new(self, "Ljava/lang/NullPointerException;", None);
        let interface_values = self.array_to_vec(interfaces).ok_or_else(npe)?;
        let mut descriptors: Vec<String> = Vec::with_capacity(interface_values.len());
        for value in &interface_values {
            let descriptor = class_reference_descriptor_from_value(value).ok_or_else(npe)?;
            let name = descriptor_to_java_name(descriptor).unwrap_or_default();
            let is_interface = match self.load_class(descriptor) {
                Some(loaded) => loaded.class_def.access_flags & JAVA_ACC_INTERFACE != 0,
                None => is_bootstrap_interface_descriptor(descriptor),
            };
            let message = if !is_interface {
                Some(format!("{name} is not an interface"))
            } else if descriptors.iter().any(|seen| seen == descriptor) {
                Some(format!("repeated interface: {name}"))
            } else {
                None
            };
            if let Some(message) = message {
                return Err(throw_new(
                    self,
                    "Ljava/lang/IllegalArgumentException;",
                    Some(message),
                ));
            }
            descriptors.push(descriptor.to_owned());
        }

        let mut state = self.framework().proxy.borrow_mut();
        if let Some(existing) = state.class_by_interfaces.get(&descriptors) {
            return Ok(existing.clone());
        }
        let created = format!("{PROXY_CLASS_PREFIX}{};", state.class_by_interfaces.len());
        state
            .class_by_interfaces
            .insert(descriptors.clone(), created.clone());
        state
            .interfaces_by_class
            .insert(created.clone(), descriptors);
        Ok(created)
    }

    fn proxy_interfaces_of(&self, value: &DexValue) -> Option<Vec<String>> {
        let DexValue::Object(object) = value else {
            return None;
        };
        if !object.class_descriptor.starts_with(PROXY_CLASS_PREFIX) {
            return None;
        }
        self.framework()
            .proxy
            .borrow()
            .interfaces_by_class
            .get(object.class_descriptor.as_ref())
            .cloned()
    }

    // cite: libcore Proxy.java#getInvocationHandler
    pub(crate) fn proxy_get_invocation_handler(
        &self,
        invocation: &DexInvocation,
    ) -> Result<DexExecutionResult> {
        let handler = invocation.arguments.first().and_then(|proxy| {
            self.proxy_interfaces_of(proxy)?;
            self.read_stored_instance_field(proxy, &proxy_handler_field())
        });
        Ok(match handler {
            Some(handler) => DexExecutionResult::Value(handler),
            None => DexExecutionResult::Throw(throw_new(
                self,
                "Ljava/lang/IllegalArgumentException;",
                Some("not a proxy instance".to_owned()),
            )),
        })
    }

    // cite: libcore Proxy.java#isProxyClass
    pub(crate) fn proxy_is_proxy_class(&self, invocation: &DexInvocation) -> Option<i32> {
        let descriptor = class_reference_descriptor_from_value(invocation.arguments.first()?)?;
        Some(i32::from(
            self.framework()
                .proxy
                .borrow()
                .interfaces_by_class
                .contains_key(descriptor),
        ))
    }

    pub(crate) fn proxy_class_matches_type(&self, candidate: &str, target: &str) -> Option<bool> {
        let interfaces = self
            .framework()
            .proxy
            .borrow()
            .interfaces_by_class
            .get(candidate)
            .cloned()?;
        Some(
            target == PROXY_DESCRIPTOR
                || interfaces
                    .iter()
                    .any(|interface| self.descriptor_matches_type(interface, target)),
        )
    }

    // cite: art quick_trampoline_entrypoints.cc#artQuickProxyInvokeHandler
    pub(crate) fn proxy_invoke_call(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        if !matches!(
            invocation.kind,
            DexInvokeKind::Virtual | DexInvokeKind::Interface
        ) {
            return Ok(None);
        }
        let Some(receiver) = invocation.arguments.first() else {
            return Ok(None);
        };
        if self.proxy_interfaces_of(receiver).is_none() {
            return Ok(None);
        }
        // cite: libcore Proxy.java#getMethods
        if method.class_descriptor == OBJECT_DESCRIPTOR
            && !matches!(method.name.as_str(), "hashCode" | "equals" | "toString")
        {
            return Ok(None);
        }
        let mut boxed = Vec::with_capacity(invocation.arguments.len() - 1);
        for (parameter, argument) in method
            .proto
            .parameters
            .iter()
            .zip(&invocation.arguments[1..])
        {
            boxed.push(self.proxy_box_argument(parameter, argument, &method.name)?);
        }
        self.proxy_dispatch(
            receiver,
            &method.class_descriptor,
            &method.name,
            &method.proto,
            boxed,
            depth,
        )
        .map(Some)
    }

    pub(crate) fn proxy_dispatch_reflected(
        &self,
        method_reference: &DexValue,
        receiver: &DexValue,
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        if self.proxy_interfaces_of(receiver).is_none() {
            return Ok(None);
        }
        let Some((class_descriptor, name, key)) = reflect_method_parts(method_reference) else {
            return Ok(None);
        };
        let Some((parameters, return_type)) = parse_reflect_proto_key(key) else {
            return Ok(None);
        };
        let Some(shorty) = proto_shorty(&return_type, &parameters) else {
            return Ok(None);
        };
        let proto = DexProto {
            shorty,
            return_type,
            parameters,
        };
        let result = self.proxy_dispatch(
            receiver,
            class_descriptor,
            name,
            &proto,
            arguments.to_vec(),
            depth,
        )?;
        let DexExecutionResult::Throw(cause) = result else {
            return Ok(Some(result));
        };
        let wrapper = throw_new(self, "Ljava/lang/reflect/InvocationTargetException;", None);
        self.write_stored_instance_field(&wrapper, &throwable_cause_field(), cause);
        Ok(Some(DexExecutionResult::Throw(wrapper)))
    }

    // cite: art entrypoint_utils.cc#InvokeProxyInvocationHandler
    // cite: libcore Proxy.java#invoke
    fn proxy_dispatch(
        &self,
        proxy: &DexValue,
        call_site_class: &str,
        name: &str,
        proto: &DexProto,
        boxed_arguments: Vec<DexValue>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let Some(handler) = self.read_stored_instance_field(proxy, &proxy_handler_field()) else {
            return Err(FenestraError::new(
                "Proxy instance has no InvocationHandler\nnext missing primitive: Proxy.h",
            ));
        };
        let declaring_class = self.proxy_declaring_class(call_site_class, name, proto);
        let method_reference = DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/lang/reflect/Method;:{declaring_class}:{name}:{}",
            reflect_proto_key(proto)
        )));

        let argument_array = if boxed_arguments.is_empty() {
            DexValue::Null
        } else {
            self.allocate_filled_array("[Ljava/lang/Object;".to_owned(), boxed_arguments)
        };

        let result = self.dispatch_object_method(
            &handler,
            "invoke",
            DexProto {
                shorty: "LLLL".to_owned(),
                return_type: OBJECT_DESCRIPTOR.to_owned(),
                parameters: vec![
                    OBJECT_DESCRIPTOR.to_owned(),
                    "Ljava/lang/reflect/Method;".to_owned(),
                    "[Ljava/lang/Object;".to_owned(),
                ],
            },
            vec![proxy.clone(), method_reference.clone(), argument_array],
            "Proxy InvocationHandler.invoke",
            depth,
        )?;

        let value = match result {
            DexExecutionResult::Throw(exception) => {
                return Ok(DexExecutionResult::Throw(self.proxy_wrap_undeclared(
                    exception,
                    &method_reference,
                    &declaring_class,
                )));
            }
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                return Err(FenestraError::new(format!(
                    "Proxy InvocationHandler.invoke did not complete normally\nmethod: {declaring_class}.{name}"
                )));
            }
            DexExecutionResult::Void => DexValue::Null,
            DexExecutionResult::Int(0) => DexValue::Null,
            DexExecutionResult::Int(value) => DexValue::Int(value),
            DexExecutionResult::Value(DexValue::Int(0)) => DexValue::Null,
            DexExecutionResult::Value(value) => value,
        };
        Ok(self.proxy_unbox_result(&proto.return_type, value))
    }

    fn proxy_box_argument(
        &self,
        parameter: &str,
        argument: &DexValue,
        method_name: &str,
    ) -> Result<DexValue> {
        if parameter.len() != 1 {
            return Ok(argument.clone());
        }
        let field = DexFieldId {
            class_descriptor: String::new(),
            name: String::new(),
            type_descriptor: parameter.to_owned(),
        };
        box_reflected_field_value(&field, argument.clone()).ok_or_else(|| {
            FenestraError::new(format!(
                "Proxy cannot box a `{parameter}` argument of {method_name}\nargument: {argument}\nnext missing primitive: Proxy argument boxing"
            ))
        })
    }

    // cite: art reflection.cc#UnboxPrimitiveForResult, UnboxPrimitive
    fn proxy_unbox_result(&self, return_type: &str, value: DexValue) -> DexExecutionResult {
        if return_type == "V" {
            return DexExecutionResult::Void;
        }
        if return_type.len() != 1 {
            if value != DexValue::Null && !self.value_matches_type(&value, return_type) {
                let both_loaded = value_class_descriptor(&value)
                    .is_some_and(|descriptor| self.load_class(descriptor).is_some())
                    && self.load_class(return_type).is_some();
                if both_loaded {
                    return DexExecutionResult::Throw(throw_new(
                        self,
                        "Ljava/lang/ClassCastException;",
                        Some(format!(
                            "Couldn't convert result of type {} to {}",
                            value_class_descriptor(&value)
                                .and_then(descriptor_to_java_name)
                                .unwrap_or_default(),
                            descriptor_to_java_name(return_type).unwrap_or_default()
                        )),
                    ));
                }
            }
            return DexExecutionResult::Value(value);
        }
        let primitive_name = primitive_descriptor_to_java_name(return_type).unwrap_or(return_type);
        if value == DexValue::Null {
            return DexExecutionResult::Throw(throw_new(
                self,
                "Ljava/lang/NullPointerException;",
                Some(format!(
                    "Expected to unbox a '{primitive_name}' primitive type but was returned null"
                )),
            ));
        }
        let field = DexFieldId {
            class_descriptor: String::new(),
            name: String::new(),
            type_descriptor: return_type.to_owned(),
        };
        match self.unbox_reflected_field_value(&field, &value) {
            Some(DexValue::Int(unboxed)) => DexExecutionResult::Int(unboxed),
            Some(unboxed) => DexExecutionResult::Value(unboxed),
            None => DexExecutionResult::Throw(throw_new(
                self,
                "Ljava/lang/ClassCastException;",
                Some(format!(
                    "Couldn't convert result of type {} to {primitive_name}",
                    value_class_descriptor(&value)
                        .and_then(descriptor_to_java_name)
                        .unwrap_or_default()
                )),
            )),
        }
    }

    // cite: art entrypoint_utils.cc#InvokeProxyInvocationHandler
    fn proxy_wrap_undeclared(
        &self,
        exception: DexValue,
        method_reference: &DexValue,
        declaring_class: &str,
    ) -> DexValue {
        let Some(exception_class) = value_class_descriptor(&exception).map(str::to_owned) else {
            return exception;
        };
        let unchecked = self
            .descriptor_matches_type(&exception_class, "Ljava/lang/RuntimeException;")
            || self.descriptor_matches_type(&exception_class, "Ljava/lang/Error;");
        if unchecked {
            return exception;
        }
        let declared = self
            .proxy_declared_exceptions(method_reference, declaring_class)
            .iter()
            .any(|declared| self.descriptor_matches_type(&exception_class, declared));
        if declared {
            return exception;
        }
        let wrapper = throw_new(
            self,
            "Ljava/lang/reflect/UndeclaredThrowableException;",
            None,
        );
        self.write_stored_instance_field(&wrapper, &throwable_cause_field(), exception);
        wrapper
    }

    // cite: art dex_file_annotations.cc#GetExceptionTypesForMethod
    fn proxy_declared_exceptions(
        &self,
        method_reference: &DexValue,
        declaring_class: &str,
    ) -> Vec<String> {
        let Some(loaded_class) = self.load_class(declaring_class) else {
            return Vec::new();
        };
        let Some((dex_file_index, method_index)) = self.reflected_method_site(method_reference)
        else {
            return Vec::new();
        };
        let Ok(annotations) = self.dex_files()[dex_file_index]
            .method_annotations(&loaded_class.class_def, method_index)
        else {
            return Vec::new();
        };
        let mut declared = Vec::new();
        for annotation in annotations
            .into_iter()
            .filter(|annotation| annotation.type_descriptor == "Ldalvik/annotation/Throws;")
        {
            for element in annotation.elements {
                if let (true, DexAnnotationValue::Array(values)) =
                    (element.name == "value", element.value)
                {
                    for value in values {
                        if let DexAnnotationValue::Type(descriptor) = value {
                            declared.push(descriptor);
                        }
                    }
                }
            }
        }
        declared
    }

    // cite: libcore Method.java#getDeclaringClass
    fn proxy_declaring_class(&self, start: &str, name: &str, proto: &DexProto) -> String {
        let mut pending = vec![start.to_owned()];
        let mut visited: Vec<String> = Vec::new();
        while let Some(descriptor) = pending.pop() {
            if visited.contains(&descriptor) {
                continue;
            }
            visited.push(descriptor.clone());
            let Some(loaded_class) = self.load_class(&descriptor) else {
                continue;
            };
            let dex_file = &self.dex_files()[loaded_class.dex_file_index];
            let declares = loaded_class
                .class_def
                .virtual_methods
                .iter()
                .any(|encoded| {
                    dex_file
                        .method(encoded.method_index)
                        .is_ok_and(|candidate| {
                            candidate.name == name
                                && candidate.proto.descriptor() == proto.descriptor()
                        })
                });
            if declares {
                return descriptor;
            }
            pending.extend(loaded_class.class_def.interface_descriptors.iter().cloned());
        }
        start.to_owned()
    }
}
