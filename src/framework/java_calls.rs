use crate::dex::DexProto;
use crate::framework::prelude::*;
use crate::framework::vm::ClassInitializationResult;

const CONTEXT: &str = "Java library call";
const OBJECT: &str = "Ljava/lang/Object;";
const STRING: &str = "Ljava/lang/String;";
const LOCALE: &str = "Ljava/util/Locale;";

pub(crate) type GuestFlow<T> = std::result::Result<T, DexExecutionResult>;

macro_rules! guest {
    ($expression:expr) => {
        match $expression? {
            Ok(value) => value,
            Err(thrown) => return Ok(Err(thrown)),
        }
    };
}
pub(crate) use guest;

macro_rules! export {
    ($expression:expr) => {
        match $expression? {
            Ok(value) => value,
            Err(thrown) => return Ok(Some(thrown)),
        }
    };
}
pub(crate) use export;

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

fn register_values(parameters: &[&str], arguments: &[DexValue]) -> Vec<DexValue> {
    let mut values = Vec::with_capacity(arguments.len());
    for (parameter, argument) in parameters.iter().zip(arguments) {
        values.push(argument.clone());
        if matches!(*parameter, "J" | "D") {
            values.push(argument.clone());
        }
    }
    values
}

fn reference_value(value: DexValue) -> DexValue {
    match value {
        DexValue::Int(0) => DexValue::Null,
        value => value,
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

    pub(crate) fn try_new_java_object(
        &self,
        class_descriptor: &str,
        parameters: &[&str],
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        self.initialize_java_class(class_descriptor, depth)?;
        let object = self.allocate_object(class_descriptor.to_owned());
        let mut values = vec![object.clone()];
        values.extend(register_values(parameters, arguments));
        let method = method_id(class_descriptor, "<init>", parameters, "V");
        Ok(match self.run_java_exact(&method, values, depth)? {
            thrown @ DexExecutionResult::Throw(_) => Err(thrown),
            _ => Ok(object),
        })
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
        values.extend(register_values(parameters, arguments));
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
        self.call_java_exact(&method, register_values(parameters, arguments), depth)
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
        let result = self.finished_java_call(depth, || {
            self.dispatch_object_method(
                receiver,
                name,
                proto(parameters, return_type),
                register_values(parameters, arguments),
                CONTEXT,
                depth,
            )
        })?;
        self.java_result_value(result, name, return_type)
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
        let value = self
            .read_static_field(&field)
            .or_else(|| self.bootstrap_static_field(&field));
        value.ok_or_else(|| {
            FenestraError::new(format!(
                "{CONTEXT}: no value in static field {}",
                field.display_signature()
            ))
        })
    }

    fn initialize_java_class(&self, class_descriptor: &str, depth: usize) -> Result<()> {
        loop {
            match self.ensure_class_initialized(class_descriptor, depth)? {
                ClassInitializationResult::Complete => return Ok(()),
                ClassInitializationResult::Throw(exception) => {
                    return Err(FenestraError::new(format!(
                        "{CONTEXT}: initializing {class_descriptor} threw {}",
                        self.describe_uncaught_throw(&exception)
                    )))
                }
                ClassInitializationResult::Parked(execution) => {
                    self.complete_parked_current_thread(execution, depth)?
                }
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
        let result = self.run_java_exact(method, arguments, depth)?;
        self.java_result_value(result, &name, &method.proto.return_type)
    }

    fn run_java_exact(
        &self,
        method: &DexMethodId,
        arguments: Vec<DexValue>,
        depth: usize,
    ) -> Result<DexExecutionResult> {
        let name = format!("{}.{}", method.class_descriptor, method.display_signature());
        let resolved = self.resolve_exact_method(method)?;
        let invocation = DexInvocation {
            kind: DexInvokeKind::Direct,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: arguments.into_iter().collect(),
        };
        self.finished_java_call(depth, || match &resolved {
            Some(resolved) => {
                self.execute_method(None, resolved, Some(&invocation.arguments), depth + 1)
            }
            None => self
                .invoke_registered_framework_method(method, Some(&invocation), depth, None)?
                .ok_or_else(|| {
                    FenestraError::new(format!("{CONTEXT}: next missing primitive: method {name}"))
                }),
        })
    }

    // cite: libcore LockSupport.java#park, unpark
    fn finished_java_call(
        &self,
        depth: usize,
        call: impl Fn() -> Result<DexExecutionResult>,
    ) -> Result<DexExecutionResult> {
        loop {
            let mut execution = match call()? {
                DexExecutionResult::Parked(execution) => execution,
                result => return Ok(result),
            };
            let call_again = execution.take_retry_invocation();
            let result = self.complete_parked_call(execution, depth)?;
            if !call_again {
                return Ok(result);
            }
        }
    }

    // cite: libcore ArrayList.java#ArrayList, add
    pub(crate) fn new_array_list(&self, values: Vec<DexValue>, depth: usize) -> Result<DexValue> {
        self.new_java_collection("Ljava/util/ArrayList;", values, depth)
    }

    // cite: libcore Collection.java#add
    pub(crate) fn new_java_collection(
        &self,
        class_descriptor: &str,
        values: Vec<DexValue>,
        depth: usize,
    ) -> Result<DexValue> {
        let collection = self.new_java_object(class_descriptor, &[], &[], depth)?;
        for value in values {
            self.call_java_method(&collection, "add", &[OBJECT], "Z", &[value], depth)?;
        }
        Ok(collection)
    }

    // cite: libcore Map.java#put
    pub(crate) fn new_java_map(
        &self,
        class_descriptor: &str,
        pairs: Vec<(DexValue, DexValue)>,
        depth: usize,
    ) -> Result<DexValue> {
        let map = self.new_java_object(class_descriptor, &[], &[], depth)?;
        for (key, value) in pairs {
            let pair = [key, value];
            self.call_java_method(&map, "put", &[OBJECT, OBJECT], OBJECT, &pair, depth)?;
        }
        Ok(map)
    }

    // cite: libcore Locale.java#getDefault
    pub(crate) fn default_locale(&self, depth: usize) -> Result<DexValue> {
        self.call_java_static(LOCALE, "getDefault", &[], LOCALE, &[], depth)
    }

    // cite: libcore Locale.java#forLanguageTag
    pub(crate) fn locale_for_tag(&self, tag: &str, depth: usize) -> Result<DexValue> {
        let tag = DexValue::String(tag.into());
        self.call_java_static(LOCALE, "forLanguageTag", &[STRING], LOCALE, &[tag], depth)
    }

    // cite: libcore Locale.java#getLanguage, getScript, getCountry
    pub(crate) fn locale_subtags(
        &self,
        locale: &DexValue,
        depth: usize,
    ) -> Result<(String, String, String)> {
        let subtag = |name| -> Result<String> {
            let value = self.call_java_method(locale, name, &[], STRING, &[], depth)?;
            Ok(self.string_text(&value).unwrap_or_default())
        };
        Ok((
            subtag("getLanguage")?,
            subtag("getScript")?,
            subtag("getCountry")?,
        ))
    }

    // cite: libcore Collection.java#toArray
    pub(crate) fn java_collection_values(
        &self,
        collection: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<Vec<DexValue>>> {
        let array = guest!(self.try_java_method(
            collection,
            "toArray",
            &[],
            "[Ljava/lang/Object;",
            &[],
            depth
        ));
        let values = self.array_to_vec(&array).ok_or_else(|| {
            FenestraError::new(format!(
                "{CONTEXT}: toArray returned {array:?}, not an array"
            ))
        })?;
        Ok(Ok(values.into_iter().map(reference_value).collect()))
    }

    // cite: libcore Map.java#entrySet, Entry, getKey, getValue
    pub(crate) fn java_map_pairs(
        &self,
        map: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<Vec<(DexValue, DexValue)>>> {
        let set = guest!(self.try_java_method(map, "entrySet", &[], "Ljava/util/Set;", &[], depth));
        let entries = guest!(self.java_collection_values(&set, depth));
        let mut pairs = Vec::with_capacity(entries.len());
        for entry in entries {
            pairs.push((
                guest!(self.try_java_method(&entry, "getKey", &[], OBJECT, &[], depth)),
                guest!(self.try_java_method(&entry, "getValue", &[], OBJECT, &[], depth)),
            ));
        }
        Ok(Ok(pairs))
    }

    pub(crate) fn try_java_method(
        &self,
        receiver: &DexValue,
        name: &str,
        parameters: &[&str],
        return_type: &str,
        arguments: &[DexValue],
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let result = self.finished_java_call(depth, || {
            self.dispatch_object_method(
                receiver,
                name,
                proto(parameters, return_type),
                register_values(parameters, arguments),
                CONTEXT,
                depth,
            )
        })?;
        match result {
            DexExecutionResult::Throw(_) => Ok(Err(result)),
            result => self.java_result_value(result, name, return_type).map(Ok),
        }
    }

    fn java_result_value(
        &self,
        result: DexExecutionResult,
        name: &str,
        return_type: &str,
    ) -> Result<DexValue> {
        match result {
            DexExecutionResult::Value(value) if return_type.starts_with(['L', '[']) => {
                Ok(reference_value(value))
            }
            DexExecutionResult::Value(value) => Ok(value),
            DexExecutionResult::Int(value) => Ok(DexValue::Int(value)),
            DexExecutionResult::Void => Ok(DexValue::Null),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "{CONTEXT}: {name} threw {}",
                self.describe_uncaught_throw(&exception)
            ))),
            DexExecutionResult::Parked(_) => unreachable!(),
        }
    }
}
