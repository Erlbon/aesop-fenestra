use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::{abstract_method, descriptor_to_java_name};
use crate::framework::java::lang::reflect_impl as reflection;
use crate::framework::java::net::errors;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

const JAVA_ACC_PUBLIC: u32 = 0x0001;
const JAVA_ACC_PRIVATE: u32 = 0x0002;
const JAVA_ACC_PROTECTED: u32 = 0x0004;
const JAVA_ACC_STATIC: u32 = 0x0008;
const JAVA_ACC_FINAL: u32 = 0x0010;
const JAVA_ACC_VOLATILE: u32 = 0x0040;
const JAVA_ACC_TRANSIENT: u32 = 0x0080;
const JAVA_ACC_ABSTRACT: u32 = 0x0400;

// cite: libcore AnnotatedElement.java#AnnotatedElement
// cite: libcore GenericDeclaration.java#GenericDeclaration
// cite: libcore Type.java#Type
// cite: libcore AccessibleObject.java#AccessibleObject
// cite: libcore Executable.java#Executable
// cite: libcore Method.java#Method
// cite: libcore Constructor.java#Constructor
// cite: libcore Modifier.java#Modifier
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: libcore Annotation.java#annotationType
    FrameworkClassSpec {
        descriptor: "Ljava/lang/annotation/Annotation;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "annotationType",
            proto: "()Ljava/lang/Class;",
            handler: annotation_type,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/AnnotatedElement;",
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
        descriptor: "Ljava/lang/reflect/GenericDeclaration;",
        superclass: None,
        interfaces: &["Ljava/lang/reflect/AnnotatedElement;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Type;",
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
        descriptor: "Ljava/lang/reflect/Member;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore Member.java#getModifiers
        methods: &[MethodSpec {
            name: "getModifiers",
            proto: "()I",
            handler: abstract_method,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/AccessibleObject;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/reflect/AnnotatedElement;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AccessibleObject.java#isAccessible, setAccessible, getAnnotations
            MethodSpec {
                name: "isAccessible",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "setAccessible",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "getAnnotations",
                proto: "()[Ljava/lang/annotation/Annotation;",
                handler: get_annotations,
            },
            // cite: libcore AccessibleObject.java#getAnnotation, isAnnotationPresent
            MethodSpec {
                name: "getAnnotation",
                proto: "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
                handler: accessible_object_get_annotation,
            },
            MethodSpec {
                name: "isAnnotationPresent",
                proto: "(Ljava/lang/Class;)Z",
                handler: accessible_object_is_annotation_present,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Executable;",
        superclass: Some("Ljava/lang/reflect/AccessibleObject;"),
        interfaces: &[
            "Ljava/lang/reflect/Member;",
            "Ljava/lang/reflect/GenericDeclaration;",
        ],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Constructor;",
        superclass: Some("Ljava/lang/reflect/Executable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Constructor.java#getParameterTypes, newInstance
            MethodSpec {
                name: "getParameterTypes",
                proto: "()[Ljava/lang/Class;",
                handler: constructor_get_parameter_types,
            },
            MethodSpec {
                name: "newInstance",
                proto: "([Ljava/lang/Object;)Ljava/lang/Object;",
                handler: constructor_new_instance,
            },
            // cite: libcore Constructor.java#getDeclaringClass, getModifiers, getName, serializationCopy
            MethodSpec {
                name: "getDeclaringClass",
                proto: "()Ljava/lang/Class;",
                handler: constructor_get_declaring_class,
            },
            MethodSpec {
                name: "getModifiers",
                proto: "()I",
                handler: constructor_get_modifiers,
            },
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: constructor_get_name,
            },
            MethodSpec {
                name: "serializationCopy",
                proto: "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
                handler: constructor_serialization_copy,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Method;",
        superclass: Some("Ljava/lang/reflect/Executable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Method.java#invoke, getReturnType
            MethodSpec {
                name: "invoke",
                proto: "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
                handler: method_invoke,
            },
            MethodSpec {
                name: "getReturnType",
                proto: "()Ljava/lang/Class;",
                handler: method_get_return_type,
            },
            // cite: libcore Method.java#getName, getParameterTypes, getModifiers, getDeclaringClass
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: method_get_name,
            },
            MethodSpec {
                name: "getParameterTypes",
                proto: "()[Ljava/lang/Class;",
                handler: method_get_parameter_types,
            },
            // cite: libcore Method.java#getGenericParameterTypes, getGenericReturnType, getParameterAnnotations
            MethodSpec {
                name: "getGenericParameterTypes",
                proto: "()[Ljava/lang/reflect/Type;",
                handler: method_get_generic_parameter_types,
            },
            MethodSpec {
                name: "getGenericReturnType",
                proto: "()Ljava/lang/reflect/Type;",
                handler: method_get_generic_return_type,
            },
            MethodSpec {
                name: "getParameterAnnotations",
                proto: "()[[Ljava/lang/annotation/Annotation;",
                handler: method_get_parameter_annotations,
            },
            MethodSpec {
                name: "getModifiers",
                proto: "()I",
                handler: method_get_modifiers,
            },
            // cite: libcore Method.java#isDefault
            // cite: art modifiers.h#kAccDefault
            MethodSpec {
                name: "isDefault",
                proto: "()Z",
                handler: method_is_default,
            },
            MethodSpec {
                name: "getDeclaringClass",
                proto: "()Ljava/lang/Class;",
                handler: method_get_declaring_class,
            },
        ],
    },
    // cite: libcore RecordComponent.java#getName, getType
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/RecordComponent;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: record_component_without_record,
            },
            MethodSpec {
                name: "getType",
                proto: "()Ljava/lang/Class;",
                handler: record_component_without_record,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Field;",
        superclass: Some("Ljava/lang/reflect/AccessibleObject;"),
        interfaces: &["Ljava/lang/reflect/Member;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getInt",
                proto: "(Ljava/lang/Object;)I",
                handler: field_get_int,
            },
            // cite: libcore Field.java#getLong
            MethodSpec {
                name: "getLong",
                proto: "(Ljava/lang/Object;)J",
                handler: field_get_long,
            },
            MethodSpec {
                name: "get",
                proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
                handler: field_get,
            },
            // cite: libcore Field.java#set
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)V",
                handler: field_set,
            },
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: field_get_name,
            },
            MethodSpec {
                name: "getType",
                proto: "()Ljava/lang/Class;",
                handler: field_get_type,
            },
            // cite: libcore Field.java#getDeclaringClass
            MethodSpec {
                name: "getDeclaringClass",
                proto: "()Ljava/lang/Class;",
                handler: field_get_declaring_class,
            },
            MethodSpec {
                name: "getGenericType",
                proto: "()Ljava/lang/reflect/Type;",
                handler: field_get_type,
            },
            MethodSpec {
                name: "getModifiers",
                proto: "()I",
                handler: field_get_modifiers,
            },
            MethodSpec {
                name: "isSynthetic",
                proto: "()Z",
                handler: field_is_synthetic,
            },
            MethodSpec {
                name: "getAnnotation",
                proto: "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
                handler: field_get_annotation,
            },
            // cite: libcore AccessibleObject.java#isAnnotationPresent
            MethodSpec {
                name: "isAnnotationPresent",
                proto: "(Ljava/lang/Class;)Z",
                handler: field_is_annotation_present,
            },
            MethodSpec {
                name: "setAccessible",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "isAccessible",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: field_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: field_hash_code,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Array;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Array.java#getLength
            MethodSpec {
                name: "getLength",
                proto: "(Ljava/lang/Object;)I",
                handler: array_get_length,
            },
            MethodSpec {
                name: "newInstance",
                proto: "(Ljava/lang/Class;I)Ljava/lang/Object;",
                handler: array_new_instance,
            },
            // cite: libcore Array.java#newInstance
            MethodSpec {
                name: "newInstance",
                proto: "(Ljava/lang/Class;[I)Ljava/lang/Object;",
                handler: array_new_instance_dims,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/reflect/Modifier;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Modifier.java#isInterface, isVolatile, isAbstract, isStatic, isTransient, isFinal, isPrivate, isProtected, isPublic
            MethodSpec {
                name: "isInterface",
                proto: "(I)Z",
                handler: modifier_is_interface,
            },
            MethodSpec {
                name: "isVolatile",
                proto: "(I)Z",
                handler: modifier_is_volatile,
            },
            MethodSpec {
                name: "isAbstract",
                proto: "(I)Z",
                handler: modifier_is_abstract,
            },
            MethodSpec {
                name: "isStatic",
                proto: "(I)Z",
                handler: modifier_is_static,
            },
            MethodSpec {
                name: "isTransient",
                proto: "(I)Z",
                handler: modifier_is_transient,
            },
            MethodSpec {
                name: "isFinal",
                proto: "(I)Z",
                handler: modifier_is_final,
            },
            MethodSpec {
                name: "isPrivate",
                proto: "(I)Z",
                handler: modifier_is_private,
            },
            MethodSpec {
                name: "isProtected",
                proto: "(I)Z",
                handler: modifier_is_protected,
            },
            MethodSpec {
                name: "isPublic",
                proto: "(I)Z",
                handler: modifier_is_public,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: libcore Annotation.java#annotationType
fn annotation_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(annotation) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call.value_class_descriptor(annotation).map(|descriptor| {
        DexExecutionResult::Value(DexValue::Reference(Rc::from(format!(
            "Ljava/lang/Class;:{descriptor}"
        ))))
    }))
}

// cite: libcore AccessibleObject.java#getAnnotations
fn get_annotations(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let annotations = match invocation.arguments.first() {
        Some(DexValue::Reference(reference))
            if reference.starts_with("Ljava/lang/reflect/Method;:") =>
        {
            call.vm().method_get_annotations(invocation)
        }
        Some(DexValue::Reference(reference))
            if reference.starts_with("Ljava/lang/reflect/Field;:") =>
        {
            call.vm().field_get_annotations(invocation)
        }
        _ => None,
    };
    Ok(annotations.map(DexExecutionResult::Value))
}

fn constructor_get_parameter_types(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .constructor_get_parameter_types(invocation)
        .map(DexExecutionResult::Value))
}

fn constructor_new_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .reflect_constructor_new_instance(invocation, call.depth())
        .map(Some)
}

// cite: libcore Constructor.java#getDeclaringClass
fn constructor_get_declaring_class(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(reflection::reflect_constructor_declaring_class)
        .map(|class| DexExecutionResult::Value(reflection::class_reference(class))))
}

// cite: libcore Constructor.java#getModifiers
fn constructor_get_modifiers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|constructor| call.vm().reflect_constructor_get_modifiers(constructor))
        .map(DexExecutionResult::Int))
}

// cite: libcore Constructor.java#getName
fn constructor_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(reflection::reflect_constructor_declaring_class)
        .and_then(descriptor_to_java_name)
        .map(|name| DexExecutionResult::Value(DexValue::String(Rc::from(name)))))
}

// cite: libcore Constructor.java#serializationCopy
fn constructor_serialization_copy(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, constructor_class, allocated_class]) = call.args() else {
        return Ok(None);
    };
    Ok(
        reflection::reflect_constructor_serialization_copy(constructor_class, allocated_class)
            .map(DexExecutionResult::Value),
    )
}

fn method_invoke(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(result) = call
        .vm()
        .reflect_method_invoke_dex(invocation, call.depth())?
    {
        return Ok(Some(result));
    }
    Ok(call
        .vm()
        .reflect_method_invoke(invocation)
        .map(DexExecutionResult::Value))
}

fn method_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_method_get_name(invocation)
        .map(|name| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(name)))))
}

fn method_get_parameter_types(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_method_get_parameter_types(invocation)
        .map(DexExecutionResult::Value))
}

fn method_get_generic_parameter_types(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_method_get_generic_parameter_types(invocation)
        .map(DexExecutionResult::Value))
}

fn method_get_generic_return_type(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_method_get_generic_return_type(invocation)
        .map(DexExecutionResult::Value))
}

fn method_get_parameter_annotations(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .method_get_parameter_annotations(invocation)
        .map(DexExecutionResult::Value))
}

fn method_get_modifiers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_method_get_modifiers(invocation)
        .map(DexExecutionResult::Int))
}

fn method_is_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_method_is_default(invocation)
        .map(DexExecutionResult::Int))
}

fn method_get_declaring_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_method_get_declaring_class(invocation).map(DexExecutionResult::Value))
}

fn method_get_return_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_method_get_return_type(invocation)
        .map(DexExecutionResult::Value))
}

fn field_get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_field_get_int(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore Field.java#getLong
fn field_get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([field, object]) = call.args() else {
        return Ok(None);
    };
    call.vm()
        .reflect_field_get_long(field, object, call.depth())
}

fn field_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm().reflect_field_get(invocation, call.depth())
}

// cite: libcore Field.java#set
fn field_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_field_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn field_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_get_name(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn field_get_declaring_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_get_declaring_class(invocation).map(DexExecutionResult::Value))
}

fn field_get_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_get_type(invocation).map(DexExecutionResult::Value))
}

fn field_get_modifiers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_get_modifiers(invocation).map(DexExecutionResult::Int))
}

fn field_is_synthetic(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_is_synthetic(invocation).map(DexExecutionResult::Int))
}

fn accessible_object_annotation(call: &mut FrameworkCall<'_>) -> Option<DexValue> {
    let invocation = call.invocation()?;
    match invocation.arguments.first()? {
        DexValue::Reference(reference) if reference.starts_with("Ljava/lang/reflect/Method;:") => {
            call.vm().method_get_annotation(invocation)
        }
        DexValue::Reference(reference) if reference.starts_with("Ljava/lang/reflect/Field;:") => {
            call.vm().field_get_annotation(invocation)
        }
        _ => None,
    }
}

fn accessible_object_get_annotation(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(accessible_object_annotation(call).map(DexExecutionResult::Value))
}

fn accessible_object_is_annotation_present(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(accessible_object_annotation(call).map(|annotation| {
        DexExecutionResult::Int(i32::from(!matches!(annotation, DexValue::Null)))
    }))
}

fn field_get_annotation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .field_get_annotation(invocation)
        .map(DexExecutionResult::Value))
}

fn field_is_annotation_present(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .field_get_annotation(invocation)
        .map(|annotation| {
            DexExecutionResult::Int(i32::from(!matches!(annotation, DexValue::Null)))
        }))
}

fn field_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_equals(invocation).map(DexExecutionResult::Int))
}

fn field_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::reflect_field_hash_code(invocation).map(DexExecutionResult::Int))
}

// cite: libcore Array.java#getLength, badArray, notAnArray
fn array_get_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(array, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/NullPointerException;",
            "array == null",
        )));
    }
    if let Some(length) = call.vm().array_length(array) {
        return Ok(Some(DexExecutionResult::Int(length)));
    }
    let class = call
        .value_class_descriptor(array)
        .and_then(descriptor_to_java_name)
        .unwrap_or_default();
    Ok(Some(errors::throw(
        call,
        errors::ILLEGAL_ARGUMENT_EXCEPTION,
        &format!("Not an array: class {class}"),
    )))
}

fn array_new_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reflect_array_new_instance(invocation)
        .map(DexExecutionResult::Value))
}

fn alloc_multidim_array(
    call: &mut FrameworkCall<'_>,
    component: &str,
    dims: &[usize],
) -> Option<DexValue> {
    if dims.is_empty() {
        return None;
    }
    let mut desc = String::with_capacity(dims.len() + component.len());
    for _ in 0..dims.len() {
        desc.push('[');
    }
    desc.push_str(component);
    if dims.len() == 1 {
        return call.vm().allocate_array(desc, dims[0] as i32);
    }
    let mut rows = Vec::with_capacity(dims[0]);
    for _ in 0..dims[0] {
        rows.push(alloc_multidim_array(call, component, &dims[1..])?);
    }
    Some(call.vm().allocate_filled_array(desc, rows))
}

// cite: libcore Array.java#newInstance
fn array_new_instance_dims(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([cls_arg, dims_arr]) = call.args() else {
        return Ok(None);
    };
    let Some(component) =
        crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value(cls_arg)
            .map(str::to_owned)
    else {
        return Ok(None);
    };
    let Some(raw_dims) = call.vm().array_to_vec(dims_arr) else {
        return Ok(None);
    };
    let mut dims = Vec::with_capacity(raw_dims.len());
    for d in raw_dims {
        let DexValue::Int(n) = d else {
            return Ok(None);
        };
        let Ok(n) = usize::try_from(n) else {
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/NegativeArraySizeException;"),
            )));
        };
        dims.push(n);
    }
    Ok(alloc_multidim_array(call, &component, &dims).map(DexExecutionResult::Value))
}

fn modifier_flag(call: &FrameworkCall<'_>, flag: u32) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    reflection::modifier_has_flag(invocation, flag).map(DexExecutionResult::Int)
}

fn modifier_is_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_VOLATILE))
}

fn modifier_is_interface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, ACC_INTERFACE))
}

fn modifier_is_abstract(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_ABSTRACT))
}

fn modifier_is_static(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_STATIC))
}

fn modifier_is_transient(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_TRANSIENT))
}

fn modifier_is_final(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_FINAL))
}

fn modifier_is_private(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_PRIVATE))
}

fn modifier_is_protected(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_PROTECTED))
}

fn record_component_without_record(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(None)
}

fn modifier_is_public(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(modifier_flag(call, JAVA_ACC_PUBLIC))
}
