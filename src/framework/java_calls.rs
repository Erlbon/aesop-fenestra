use crate::dex::DexProto;
use crate::framework::prelude::*;
use crate::framework::vm::ClassInitializationResult;

const CONTEXT: &str = "Java library call";

fn method_id(
    class_descriptor: &str,
    name: &str,
    parameters: &[&str],
    return_type: &str,
) -> DexMethodId {
    DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: name.to_owned(),
        proto: proto(parameters, return_type),
    }
}

fn proto(parameters: &[&str], return_type: &str) -> DexProto {
    DexProto {
        shorty: String::new(),
        return_type: return_type.to_owned(),
        parameters: parameters
            .iter()
            .map(|parameter| (*parameter).to_owned())
            .collect(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn new_java_object(
        &self,
        class_descriptor: &str,
        parameters: &[&str],
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<DexValue> {
        self.initialize_java_class(class_descriptor, depth)?;
        let object = self.allocate_object(class_descriptor.to_owned());
        self.construct_java_object(class_descriptor, &object, parameters, arguments, depth)?;
        Ok(object)
    }

    pub(crate) fn construct_java_object(
        &self,
        class_descriptor: &str,
        object: &DexValue,
        parameters: &[&str],
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<()> {
        let mut values = vec![object.clone()];
        values.extend_from_slice(arguments);
        let method = method_id(class_descriptor, "<init>", parameters, "V");
        self.call_java_exact(&method, values, depth).map(|_| ())
    }

    pub(crate) fn call_java_static(
        &self,
        class_descriptor: &str,
        name: &str,
        parameters: &[&str],
        return_type: &str,
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<DexValue> {
        self.initialize_java_class(class_descriptor, depth)?;
        let method = method_id(class_descriptor, name, parameters, return_type);
        self.call_java_exact(&method, arguments.to_vec(), depth)
    }

    pub(crate) fn call_java_method(
        &self,
        receiver: &DexValue,
        name: &str,
        parameters: &[&str],
        return_type: &str,
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<DexValue> {
        self.dispatch_object_value_method(
            receiver,
            name,
            proto(parameters, return_type),
            arguments.to_vec(),
            CONTEXT,
            depth,
        )
    }

    pub(crate) fn java_static_field(
        &self,
        class_descriptor: &str,
        name: &str,
        type_descriptor: &str,
        depth: usize,
    ) -> Result<DexValue> {
        self.initialize_java_class(class_descriptor, depth)?;
        let field = DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        };
        self.read_static_field(&field).ok_or_else(|| {
            FenestraError::new(format!(
                "{CONTEXT}: no value in static field {}",
                field.display_signature()
            ))
        })
    }

    fn initialize_java_class(&self, class_descriptor: &str, depth: usize) -> Result<()> {
        match self.ensure_class_initialized(class_descriptor, depth)? {
            ClassInitializationResult::Complete => Ok(()),
            ClassInitializationResult::Throw(exception) => Err(FenestraError::new(format!(
                "{CONTEXT}: initializing {class_descriptor} threw {}",
                self.describe_uncaught_throw(&exception)
            ))),
            ClassInitializationResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "{CONTEXT}: initializing {class_descriptor} parked the thread"
                )))
            }
        }
    }

    fn call_java_exact(
        &self,
        method: &DexMethodId,
        arguments: Vec<DexValue>,
        depth: usize,
    ) -> Result<DexValue> {
        let name = format!("{}.{}", method.class_descriptor, method.display_signature());
        let result = match self.resolve_exact_method(method)? {
            Some(resolved) => {
                Some(self.execute_method(None, &resolved, Some(&arguments), depth + 1)?)
            }
            None => {
                let invocation = DexInvocation {
                    kind: DexInvokeKind::Direct,
                    range: false,
                    method_index: 0,
                    argument_registers: Default::default(),
                    arguments: arguments.into_iter().collect(),
                };
                self.invoke_registered_framework_method(method, Some(&invocation), depth, None)?
            }
        };
        let Some(result) = result else {
            return Err(FenestraError::new(format!(
                "{CONTEXT}: next missing primitive: method {name}"
            )));
        };
        match result {
            DexExecutionResult::Value(value) => Ok(value),
            DexExecutionResult::Int(value) => Ok(DexValue::Int(value)),
            DexExecutionResult::Void => Ok(DexValue::Null),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "{CONTEXT}: {name} threw {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "{CONTEXT}: {name} parked the thread"
                )))
            }
        }
    }
}
