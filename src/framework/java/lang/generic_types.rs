use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::prelude::*;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

const PARAMETERIZED_TYPE: &str = "Ljava/lang/reflect/ParameterizedType;";
const WILDCARD_TYPE: &str = "Ljava/lang/reflect/WildcardType;";
const GENERIC_ARRAY_TYPE: &str = "Ljava/lang/reflect/GenericArrayType;";
const PARAMETERIZED_TYPE_IMPL: &str = "Llibcore/reflect/ParameterizedTypeImpl;";
const WILDCARD_TYPE_IMPL: &str = "Llibcore/reflect/WildcardTypeImpl;";
const GENERIC_ARRAY_TYPE_IMPL: &str = "Llibcore/reflect/GenericArrayTypeImpl;";
const TYPE_VARIABLE: &str = "Ljava/lang/reflect/TypeVariable;";
const TYPE_VARIABLE_IMPL: &str = "Llibcore/reflect/TypeVariableImpl;";
const GENERIC_DECLARATION: &str = "Ljava/lang/reflect/GenericDeclaration;";
const STRING: &str = "Ljava/lang/String;";
const TYPE: &str = "Ljava/lang/reflect/Type;";
const CLASS: &str = "Ljava/lang/Class;";
const TYPE_ARRAY: &str = "[Ljava/lang/reflect/Type;";
const OBJECT: &str = "Ljava/lang/Object;";

// cite: libcore ParameterizedType.java#getActualTypeArguments, getRawType, getOwnerType
const PARAMETERIZED_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getActualTypeArguments",
        proto: "()[Ljava/lang/reflect/Type;",
        handler: get_actual_type_arguments,
    },
    MethodSpec {
        name: "getRawType",
        proto: "()Ljava/lang/reflect/Type;",
        handler: get_raw_type,
    },
    MethodSpec {
        name: "getOwnerType",
        proto: "()Ljava/lang/reflect/Type;",
        handler: get_owner_type,
    },
];

// cite: libcore WildcardType.java#getUpperBounds, getLowerBounds
const WILDCARD_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getUpperBounds",
        proto: "()[Ljava/lang/reflect/Type;",
        handler: get_upper_bounds,
    },
    MethodSpec {
        name: "getLowerBounds",
        proto: "()[Ljava/lang/reflect/Type;",
        handler: get_lower_bounds,
    },
];

// cite: libcore GenericArrayType.java#getGenericComponentType
const GENERIC_ARRAY_METHODS: &[MethodSpec] = &[MethodSpec {
    name: "getGenericComponentType",
    proto: "()Ljava/lang/reflect/Type;",
    handler: get_generic_component_type,
}];

// cite: libcore TypeVariable.java#getBounds, getGenericDeclaration, getName
const TYPE_VARIABLE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getBounds",
        proto: "()[Ljava/lang/reflect/Type;",
        handler: get_bounds,
    },
    MethodSpec {
        name: "getGenericDeclaration",
        proto: "()Ljava/lang/reflect/GenericDeclaration;",
        handler: get_generic_declaration,
    },
    MethodSpec {
        name: "getName",
        proto: "()Ljava/lang/String;",
        handler: get_name,
    },
];

// cite: libcore TypeVariableImpl.java#equals, hashCode, toString
const TYPE_VARIABLE_IMPL_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getBounds",
        proto: "()[Ljava/lang/reflect/Type;",
        handler: get_bounds,
    },
    MethodSpec {
        name: "getGenericDeclaration",
        proto: "()Ljava/lang/reflect/GenericDeclaration;",
        handler: get_generic_declaration,
    },
    MethodSpec {
        name: "getName",
        proto: "()Ljava/lang/String;",
        handler: get_name,
    },
    MethodSpec {
        name: "equals",
        proto: "(Ljava/lang/Object;)Z",
        handler: type_variable_equals,
    },
    MethodSpec {
        name: "hashCode",
        proto: "()I",
        handler: type_variable_hash_code,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: get_name,
    },
];

// cite: libcore ParameterizedTypeImpl.java#ParameterizedTypeImpl
// cite: libcore WildcardTypeImpl.java#WildcardTypeImpl
// cite: libcore GenericArrayTypeImpl.java#GenericArrayTypeImpl
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    interface(PARAMETERIZED_TYPE, PARAMETERIZED_METHODS),
    interface(WILDCARD_TYPE, WILDCARD_METHODS),
    interface(GENERIC_ARRAY_TYPE, GENERIC_ARRAY_METHODS),
    interface(TYPE_VARIABLE, TYPE_VARIABLE_METHODS),
    implementation(
        PARAMETERIZED_TYPE_IMPL,
        &[PARAMETERIZED_TYPE],
        PARAMETERIZED_METHODS,
    ),
    implementation(WILDCARD_TYPE_IMPL, &[WILDCARD_TYPE], WILDCARD_METHODS),
    implementation(
        GENERIC_ARRAY_TYPE_IMPL,
        &[GENERIC_ARRAY_TYPE],
        GENERIC_ARRAY_METHODS,
    ),
    implementation(
        TYPE_VARIABLE_IMPL,
        &[TYPE_VARIABLE],
        TYPE_VARIABLE_IMPL_METHODS,
    ),
];

const fn interface(descriptor: &'static str, methods: &'static [MethodSpec]) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: None,
        interfaces: &[TYPE],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods,
    }
}

const fn implementation(
    descriptor: &'static str,
    interfaces: &'static [&'static str],
    methods: &'static [MethodSpec],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(OBJECT),
        interfaces,
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods,
    }
}

fn field(owner: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: owner.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn class_value(descriptor: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!("{CLASS}:{descriptor}")))
}

fn read_field(
    call: &FrameworkCall<'_>,
    owner: &str,
    name: &str,
    type_descriptor: &str,
) -> Option<DexValue> {
    call.read_field(call.arg(0)?, &field(owner, name, type_descriptor))
}

fn read_type_array(
    call: &FrameworkCall<'_>,
    owner: &str,
    name: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some(stored) = read_field(call, owner, name, TYPE_ARRAY) else {
        return Ok(None);
    };
    let Some(elements) = call.vm().array_to_vec(&stored) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array(TYPE_ARRAY, elements),
    )))
}

fn read_type(
    call: &FrameworkCall<'_>,
    owner: &str,
    name: &str,
) -> Result<Option<DexExecutionResult>> {
    Ok(read_field(call, owner, name, TYPE).map(DexExecutionResult::Value))
}

// cite: libcore ParameterizedTypeImpl.java#getActualTypeArguments
fn get_actual_type_arguments(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_type_array(call, PARAMETERIZED_TYPE_IMPL, "typeArguments")
}

// cite: libcore ParameterizedTypeImpl.java#getRawType
fn get_raw_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_field(call, PARAMETERIZED_TYPE_IMPL, "rawType", CLASS).map(DexExecutionResult::Value))
}

// cite: libcore ParameterizedTypeImpl.java#getOwnerType
fn get_owner_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_type(call, PARAMETERIZED_TYPE_IMPL, "ownerType")
}

// cite: libcore WildcardTypeImpl.java#getUpperBounds
fn get_upper_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_type_array(call, WILDCARD_TYPE_IMPL, "upperBounds")
}

// cite: libcore WildcardTypeImpl.java#getLowerBounds
fn get_lower_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_type_array(call, WILDCARD_TYPE_IMPL, "lowerBounds")
}

// cite: libcore GenericArrayTypeImpl.java#getGenericComponentType
fn get_generic_component_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_type(call, GENERIC_ARRAY_TYPE_IMPL, "componentType")
}

// cite: libcore TypeVariableImpl.java#resolve, nextLayer
// cite: libcore TypeVariableImpl.java#findFormalVar
#[derive(Clone)]
pub(crate) struct TypeVariableLayer {
    pub(crate) variables: Vec<(String, DexValue)>,
}

// cite: libcore TypeVariable.java#getBounds
fn get_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_type_array(call, TYPE_VARIABLE_IMPL, "bounds")
}

// cite: libcore TypeVariable.java#getGenericDeclaration
fn get_generic_declaration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_field(
        call,
        TYPE_VARIABLE_IMPL,
        "genericDeclaration",
        GENERIC_DECLARATION,
    )
    .map(DexExecutionResult::Value))
}

// cite: libcore TypeVariableImpl.java#getName, toString
fn get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_field(call, TYPE_VARIABLE_IMPL, "name", STRING).map(DexExecutionResult::Value))
}

// cite: libcore TypeVariableImpl.java#equals
fn type_variable_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Object(other)) = call.arg(1) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if other.class_descriptor.to_string() != TYPE_VARIABLE_IMPL {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let other = DexValue::Object(other.clone());
    let same = [
        ("name", STRING),
        ("genericDeclaration", GENERIC_DECLARATION),
    ]
    .into_iter()
    .all(|(name, type_descriptor)| {
        let this = call.arg(0).and_then(|this| {
            call.read_field(this, &field(TYPE_VARIABLE_IMPL, name, type_descriptor))
        });
        this.is_some()
            && this == call.read_field(&other, &field(TYPE_VARIABLE_IMPL, name, type_descriptor))
    });
    Ok(Some(DexExecutionResult::Int(i32::from(same))))
}

// cite: libcore TypeVariableImpl.java#hashCode
fn type_variable_hash_code(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(None)
}

struct SignatureParser<'a, 'vm> {
    vm: &'a (dyn FrameworkVm + 'vm),
    chars: Vec<char>,
    position: usize,
    scope: Vec<TypeVariableLayer>,
}

impl SignatureParser<'_, '_> {
    fn symbol(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn expect(&mut self, expected: char) -> Option<()> {
        (self.symbol()? == expected).then(|| self.position += 1)
    }

    fn identifier(&mut self) -> Option<String> {
        let start = self.position;
        while let Some(symbol) = self.symbol() {
            if matches!(symbol, ':' | '/' | ';' | '<' | '.') {
                break;
            }
            self.position += 1;
        }
        (self.position > start).then(|| self.chars[start..self.position].iter().collect())
    }

    // cite: libcore GenericSignatureParser.java#parseMethodTypeSignature, parseTypeSignature, parseReturnType
    fn method_signature(&mut self, declaration: DexValue) -> Option<(Vec<DexValue>, DexValue)> {
        self.formal_type_parameters(declaration)?;
        self.expect('(')?;
        let mut parameters = Vec::new();
        while self.symbol()? != ')' {
            parameters.push(self.type_signature()?);
        }
        self.expect(')')?;
        let return_type = if self.symbol()? == 'V' {
            self.position += 1;
            class_value("V")
        } else {
            self.type_signature()?
        };
        Some((parameters, return_type))
    }

    // cite: libcore GenericSignatureParser.java#parseTypeSignature
    fn type_signature(&mut self) -> Option<DexValue> {
        let symbol = self.symbol()?;
        if matches!(symbol, 'B' | 'C' | 'D' | 'F' | 'I' | 'J' | 'S' | 'Z') {
            self.position += 1;
            return Some(class_value(&symbol.to_string()));
        }
        self.field_type_signature()
    }

    // cite: libcore GenericSignatureParser.java#parseFieldTypeSignature
    // cite: libcore GenericArrayTypeImpl.java#getGenericComponentType
    fn field_type_signature(&mut self) -> Option<DexValue> {
        match self.symbol()? {
            'L' => self.class_type_signature(),
            '[' => {
                self.position += 1;
                let component = self.type_signature()?;
                let array = self.vm.allocate_object(GENERIC_ARRAY_TYPE_IMPL.to_owned());
                self.vm.write_stored_instance_field(
                    &array,
                    &field(GENERIC_ARRAY_TYPE_IMPL, "componentType", TYPE),
                    component,
                );
                Some(array)
            }
            'T' => self.type_variable_signature(),
            _ => None,
        }
    }

    // cite: libcore GenericSignatureParser.java#parseOptFormalTypeParameters, parseFormalTypeParameter
    fn formal_type_parameters(&mut self, declaration: DexValue) -> Option<()> {
        self.scope.push(TypeVariableLayer {
            variables: Vec::new(),
        });
        if self.symbol() != Some('<') {
            return Some(());
        }
        self.position += 1;
        while self.symbol()? != '>' {
            let name = self.identifier()?;
            self.expect(':')?;
            let variable = self.vm.allocate_object(TYPE_VARIABLE_IMPL.to_owned());
            self.write_type_variable(
                &variable,
                "name",
                STRING,
                DexValue::String(name.as_str().into()),
            );
            self.write_type_variable(
                &variable,
                "genericDeclaration",
                GENERIC_DECLARATION,
                declaration.clone(),
            );
            self.write_type_variable(&variable, "bounds", TYPE_ARRAY, self.type_array(Vec::new()));
            self.scope
                .last_mut()?
                .variables
                .push((name, variable.clone()));
            let mut bounds = Vec::new();
            if matches!(self.symbol()?, 'L' | '[' | 'T') {
                bounds.push(self.field_type_signature()?);
            }
            while self.symbol()? == ':' {
                self.position += 1;
                bounds.push(self.field_type_signature()?);
            }
            self.write_type_variable(&variable, "bounds", TYPE_ARRAY, self.type_array(bounds));
        }
        self.expect('>')
    }

    fn write_type_variable(
        &self,
        variable: &DexValue,
        name: &str,
        type_descriptor: &str,
        value: DexValue,
    ) {
        self.vm.write_stored_instance_field(
            variable,
            &field(TYPE_VARIABLE_IMPL, name, type_descriptor),
            value,
        );
    }

    fn type_array(&self, elements: Vec<DexValue>) -> DexValue {
        self.vm
            .allocate_filled_array(TYPE_ARRAY.to_owned(), elements)
    }

    // cite: libcore GenericSignatureParser.java#parseTypeVariableSignature
    // cite: libcore TypeVariableImpl.java#resolve, findFormalVar
    fn type_variable_signature(&mut self) -> Option<DexValue> {
        self.expect('T')?;
        let name = self.identifier()?;
        self.expect(';')?;
        self.scope
            .iter()
            .rev()
            .flat_map(|layer| layer.variables.iter())
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, variable)| variable.clone())
    }

    // cite: libcore GenericSignatureParser.java#parseClassTypeSignature
    // cite: libcore ParameterizedTypeImpl.java#getResolvedType, getOwnerType
    fn class_type_signature(&mut self) -> Option<DexValue> {
        self.expect('L')?;
        let mut descriptor = String::from("L");
        descriptor.push_str(&self.identifier()?);
        while self.symbol()? == '/' {
            self.position += 1;
            descriptor.push('/');
            descriptor.push_str(&self.identifier()?);
        }
        let mut arguments = self.type_arguments()?;
        let mut owner: Option<DexValue> = None;
        while self.symbol()? == '.' {
            self.position += 1;
            let enclosing = self.resolved(&descriptor, owner.take(), arguments);
            descriptor.push('$');
            descriptor.push_str(&self.identifier()?);
            owner = Some(enclosing);
            arguments = self.type_arguments()?;
        }
        self.expect(';')?;
        Some(self.resolved(&descriptor, owner, arguments))
    }

    fn resolved(
        &self,
        raw_descriptor: &str,
        owner: Option<DexValue>,
        arguments: Vec<DexValue>,
    ) -> DexValue {
        let raw_descriptor = format!("{raw_descriptor};");
        if owner.is_none() && arguments.is_empty() {
            return class_value(&raw_descriptor);
        }
        let owner = owner.unwrap_or_else(|| self.vm.class_declaring_class_value(&raw_descriptor));
        let parameterized = self.vm.allocate_object(PARAMETERIZED_TYPE_IMPL.to_owned());
        let write = |name: &str, type_descriptor: &str, value: DexValue| {
            self.vm.write_stored_instance_field(
                &parameterized,
                &field(PARAMETERIZED_TYPE_IMPL, name, type_descriptor),
                value,
            );
        };
        write("rawType", CLASS, class_value(&raw_descriptor));
        write("ownerType", TYPE, owner);
        write(
            "typeArguments",
            TYPE_ARRAY,
            self.vm
                .allocate_filled_array(TYPE_ARRAY.to_owned(), arguments),
        );
        parameterized
    }

    // cite: libcore GenericSignatureParser.java#parseOptTypeArguments
    fn type_arguments(&mut self) -> Option<Vec<DexValue>> {
        let mut arguments = Vec::new();
        if self.symbol()? == '<' {
            self.position += 1;
            while self.symbol()? != '>' {
                arguments.push(self.type_argument()?);
            }
            self.expect('>')?;
        }
        Some(arguments)
    }

    // cite: libcore GenericSignatureParser.java#parseTypeArgument
    // cite: libcore WildcardTypeImpl.java#getUpperBounds, getLowerBounds
    fn type_argument(&mut self) -> Option<DexValue> {
        let object = class_value(OBJECT);
        let (upper, lower) = match self.symbol()? {
            '*' => {
                self.position += 1;
                (vec![object], Vec::new())
            }
            '+' => {
                self.position += 1;
                (vec![self.field_type_signature()?], Vec::new())
            }
            '-' => {
                self.position += 1;
                (vec![object], vec![self.field_type_signature()?])
            }
            _ => return self.field_type_signature(),
        };
        let wildcard = self.vm.allocate_object(WILDCARD_TYPE_IMPL.to_owned());
        for (name, bounds) in [("upperBounds", upper), ("lowerBounds", lower)] {
            self.vm.write_stored_instance_field(
                &wildcard,
                &field(WILDCARD_TYPE_IMPL, name, TYPE_ARRAY),
                self.vm.allocate_filled_array(TYPE_ARRAY.to_owned(), bounds),
            );
        }
        Some(wildcard)
    }
}

fn signature_annotation_text(annotations: Vec<DexAnnotation>) -> Option<Option<String>> {
    let Some(signature) = annotations
        .into_iter()
        .find(|annotation| annotation.type_descriptor == "Ldalvik/annotation/Signature;")
    else {
        return Some(None);
    };
    let parts = signature.elements.into_iter().find_map(|element| {
        match (element.name == "value", element.value) {
            (true, DexAnnotationValue::Array(parts)) => Some(parts),
            _ => None,
        }
    })?;
    let mut text = String::new();
    for part in parts {
        let DexAnnotationValue::String(part) = part else {
            return None;
        };
        text.push_str(&part);
    }
    Some(Some(text))
}

impl dyn FrameworkVm + '_ {
    // cite: libcore GenericSignatureParser.java#parseForMethod
    pub(crate) fn parse_generic_method_signature(
        &self,
        signature: &str,
        declaration: &DexValue,
        scope: Vec<TypeVariableLayer>,
    ) -> Option<(Vec<DexValue>, DexValue)> {
        let mut parser = SignatureParser {
            vm: self,
            chars: signature.chars().collect(),
            position: 0,
            scope,
        };
        parser.method_signature(declaration.clone())
    }

    // cite: libcore GenericSignatureParser.java#parseForClass
    pub(crate) fn parse_generic_class_type_parameters(
        &self,
        signature: &str,
        declaration: &DexValue,
        scope: Vec<TypeVariableLayer>,
    ) -> Option<Vec<TypeVariableLayer>> {
        let mut parser = SignatureParser {
            vm: self,
            chars: signature.chars().collect(),
            position: 0,
            scope,
        };
        parser.formal_type_parameters(declaration.clone())?;
        Some(parser.scope)
    }

    // cite: art dex_file_annotations.cc#GetSignatureValue
    fn method_signature_text(&self, method: &DexValue) -> Option<Option<String>> {
        let (class_descriptor, _, _) = reflect_method_parts(method)?;
        let loaded_class = self.load_class(class_descriptor)?;
        let (dex_file_index, method_index) = self.reflected_method_site(method)?;
        signature_annotation_text(
            self.dex_files()[dex_file_index]
                .method_annotations(&loaded_class.class_def, method_index)
                .ok()?,
        )
    }

    // cite: art dex_file_annotations.cc#GetSignatureValue
    fn class_signature_text(&self, descriptor: &str) -> Option<Option<String>> {
        let loaded_class = self.load_class(descriptor)?;
        signature_annotation_text(
            self.dex_files()[loaded_class.dex_file_index]
                .class_annotations(&loaded_class.class_def)
                .ok()?,
        )
    }

    // cite: libcore TypeVariableImpl.java#nextLayer
    fn class_type_variable_scope(&self, descriptor: &str) -> Option<Vec<TypeVariableLayer>> {
        let mut scope = match self.class_declaring_class_value(descriptor) {
            DexValue::Reference(declaring) => {
                let outer = declaring.strip_prefix("Ljava/lang/Class;:")?;
                self.class_type_variable_scope(outer)?
            }
            _ => Vec::new(),
        };
        if self.load_class(descriptor).is_none() {
            return Some(scope);
        }
        let Some(signature) = self.class_signature_text(descriptor)? else {
            scope.push(TypeVariableLayer {
                variables: Vec::new(),
            });
            return Some(scope);
        };
        self.parse_generic_class_type_parameters(&signature, &class_value(descriptor), scope)
    }

    // cite: libcore Class.java#getTypeParameters, getGenericSignatureAnnotation
    pub(crate) fn class_get_type_parameters(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let descriptor = class_reference_descriptor(invocation)?;
        self.load_class(descriptor)?;
        let variables = self
            .class_type_variable_scope(descriptor)?
            .pop()?
            .variables
            .into_iter()
            .map(|(_, variable)| variable)
            .collect();
        Some(self.allocate_filled_array("[Ljava/lang/reflect/TypeVariable;".to_owned(), variables))
    }

    fn method_generic_types(
        &self,
        method: &DexValue,
        signature: &str,
    ) -> Option<(Vec<DexValue>, DexValue)> {
        let (class_descriptor, _, _) = reflect_method_parts(method)?;
        let scope = self.class_type_variable_scope(class_descriptor)?;
        self.parse_generic_method_signature(signature, method, scope)
    }

    // cite: libcore Method.java#getGenericParameterTypes
    pub(crate) fn reflect_method_get_generic_parameter_types(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let method = invocation.arguments.first()?;
        let Some(signature) = self.method_signature_text(method)? else {
            return self.reflect_method_get_parameter_types(invocation);
        };
        let (parameters, _) = self.method_generic_types(method, &signature)?;
        Some(self.allocate_filled_array(TYPE_ARRAY.to_owned(), parameters))
    }

    // cite: libcore Method.java#getGenericReturnType
    pub(crate) fn reflect_method_get_generic_return_type(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        let method = invocation.arguments.first()?;
        let Some(signature) = self.method_signature_text(method)? else {
            return self.reflect_method_get_return_type(invocation);
        };
        let (_, return_type) = self.method_generic_types(method, &signature)?;
        Some(return_type)
    }
}
