use std::rc::Rc;

use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::util::log_handler::{LOGGING_PROPERTIES, LOGGING_PROPERTIES_NAME};
use crate::framework::helpers::class_package_name;
use crate::framework::java::io::streams::byte_array_input_stream;
use crate::framework::java::lang::reflect_impl as reflection;
use crate::framework::java::lang::reflect_impl::{APP_CLASS_LOADER, BOOT_CLASS_LOADER};
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, FrameworkRegistry,
    MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

// cite: libcore Class.java#Class
// cite: libcore ClassLoader.java#ClassLoader
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Class;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/lang/reflect/GenericDeclaration;",
            "Ljava/lang/reflect/Type;",
            "Ljava/lang/reflect/AnnotatedElement;",
            "Ljava/lang/invoke/TypeDescriptor$OfField;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Class.java#getPrimitiveClass
            MethodSpec {
                name: "getPrimitiveClass",
                proto: "(Ljava/lang/String;)Ljava/lang/Class;",
                handler: get_primitive_class,
            },
            // cite: libcore Class.java#forName, newInstance
            MethodSpec {
                name: "forName",
                proto: "(Ljava/lang/String;)Ljava/lang/Class;",
                handler: for_name,
            },
            MethodSpec {
                name: "forName",
                proto: "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                handler: for_name_with_loader,
            },
            MethodSpec {
                name: "newInstance",
                proto: "()Ljava/lang/Object;",
                handler: new_instance,
            },
            // cite: libcore Class.java#toString, getName, getCanonicalName, getSimpleName, getClassLoader, getPackage
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: to_string,
            },
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: get_name,
            },
            MethodSpec {
                name: "getCanonicalName",
                proto: "()Ljava/lang/String;",
                handler: get_name,
            },
            // cite: libcore Class.java#getTypeName
            MethodSpec {
                name: "getTypeName",
                proto: "()Ljava/lang/String;",
                handler: get_type_name,
            },
            MethodSpec {
                name: "getSimpleName",
                proto: "()Ljava/lang/String;",
                handler: get_simple_name,
            },
            MethodSpec {
                name: "getClassLoader",
                proto: "()Ljava/lang/ClassLoader;",
                handler: get_class_loader,
            },
            MethodSpec {
                name: "getPackage",
                proto: "()Ljava/lang/Package;",
                handler: get_package,
            },
            // cite: libcore Class.java#getPackageName, getResourceAsStream
            MethodSpec {
                name: "getPackageName",
                proto: "()Ljava/lang/String;",
                handler: get_package_name,
            },
            MethodSpec {
                name: "getResourceAsStream",
                proto: "(Ljava/lang/String;)Ljava/io/InputStream;",
                handler: get_resource_as_stream,
            },
            // cite: libcore Class.java#getConstructors, getDeclaredConstructors, getDeclaredConstructor, getConstructor, getMethod, getDeclaredMethod, getField, getDeclaredField, getDeclaredFields, getDeclaredMethods
            MethodSpec {
                name: "getConstructors",
                proto: "()[Ljava/lang/reflect/Constructor;",
                handler: get_constructors,
            },
            MethodSpec {
                name: "getDeclaredConstructors",
                proto: "()[Ljava/lang/reflect/Constructor;",
                handler: get_declared_constructors,
            },
            MethodSpec {
                name: "getDeclaredConstructor",
                proto: "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
                handler: get_declared_constructor,
            },
            MethodSpec {
                name: "getConstructor",
                proto: "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
                handler: get_constructor,
            },
            MethodSpec {
                name: "getMethod",
                proto: "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                handler: get_method,
            },
            MethodSpec {
                name: "getDeclaredMethod",
                proto: "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                handler: get_declared_method,
            },
            MethodSpec {
                name: "getField",
                proto: "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
                handler: get_field,
            },
            MethodSpec {
                name: "getDeclaredField",
                proto: "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
                handler: get_declared_field,
            },
            MethodSpec {
                name: "getDeclaredFields",
                proto: "()[Ljava/lang/reflect/Field;",
                handler: get_declared_fields,
            },
            MethodSpec {
                name: "getDeclaredMethods",
                proto: "()[Ljava/lang/reflect/Method;",
                handler: get_declared_methods,
            },
            MethodSpec {
                name: "getMethods",
                proto: "()[Ljava/lang/reflect/Method;",
                handler: get_methods,
            },
            MethodSpec {
                name: "isEnum",
                proto: "()Z",
                handler: is_enum,
            },
            // cite: libcore Class.java#getEnumConstants, getEnumConstantsShared, getDeclaringClass
            // cite: libcore Enum.java#enumValues
            MethodSpec {
                name: "getEnumConstants",
                proto: "()[Ljava/lang/Object;",
                handler: get_enum_constants,
            },
            MethodSpec {
                name: "getEnumConstantsShared",
                proto: "()[Ljava/lang/Object;",
                handler: get_enum_constants,
            },
            MethodSpec {
                name: "getDeclaringClass",
                proto: "()Ljava/lang/Class;",
                handler: get_declaring_class,
            },
            // cite: libcore Class.java#getEnclosingClass
            MethodSpec {
                name: "getEnclosingClass",
                proto: "()Ljava/lang/Class;",
                handler: get_enclosing_class,
            },
            // cite: libcore Class.java#getEnclosingMethod
            MethodSpec {
                name: "getEnclosingMethod",
                proto: "()Ljava/lang/reflect/Method;",
                handler: get_enclosing_method,
            },
            // cite: libcore Class.java#getEnclosingConstructor
            MethodSpec {
                name: "getEnclosingConstructor",
                proto: "()Ljava/lang/reflect/Constructor;",
                handler: get_enclosing_constructor,
            },
            // cite: libcore Class.java#getDeclaredAnnotations
            MethodSpec {
                name: "getDeclaredAnnotations",
                proto: "()[Ljava/lang/annotation/Annotation;",
                handler: get_declared_annotations,
            },
            MethodSpec {
                name: "getDeclaredClasses",
                proto: "()[Ljava/lang/Class;",
                handler: get_declared_classes,
            },
            // cite: libcore Class.java#getInterfaces, getGenericInterfaces, getSuperclass, getGenericSuperclass, getComponentType
            MethodSpec {
                name: "getInterfaces",
                proto: "()[Ljava/lang/Class;",
                handler: get_interfaces,
            },
            MethodSpec {
                name: "getGenericInterfaces",
                proto: "()[Ljava/lang/reflect/Type;",
                handler: get_generic_interfaces,
            },
            MethodSpec {
                name: "getSuperclass",
                proto: "()Ljava/lang/Class;",
                handler: get_superclass,
            },
            MethodSpec {
                name: "getGenericSuperclass",
                proto: "()Ljava/lang/reflect/Type;",
                handler: get_generic_superclass,
            },
            MethodSpec {
                name: "getComponentType",
                proto: "()Ljava/lang/Class;",
                handler: get_component_type,
            },
            // cite: libcore Class.java#isAssignableFrom, cast, getModifiers, getAnnotation, isAnonymousClass, isLocalClass, isMemberClass, isArray, isPrimitive, isInterface, isInstance
            MethodSpec {
                name: "isAssignableFrom",
                proto: "(Ljava/lang/Class;)Z",
                handler: is_assignable_from,
            },
            // cite: libcore Class.java#asSubclass
            MethodSpec {
                name: "asSubclass",
                proto: "(Ljava/lang/Class;)Ljava/lang/Class;",
                handler: as_subclass,
            },
            MethodSpec {
                name: "cast",
                proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
                handler: cast,
            },
            MethodSpec {
                name: "getModifiers",
                proto: "()I",
                handler: get_modifiers,
            },
            MethodSpec {
                name: "getAnnotation",
                proto: "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
                handler: get_annotation,
            },
            MethodSpec {
                name: "isAnnotationPresent",
                proto: "(Ljava/lang/Class;)Z",
                handler: is_annotation_present,
            },
            MethodSpec {
                name: "isAnonymousClass",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "isLocalClass",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "isMemberClass",
                proto: "()Z",
                handler: is_member_class,
            },
            MethodSpec {
                name: "isArray",
                proto: "()Z",
                handler: is_array,
            },
            // cite: libcore Class.java#isSealed, getPermittedSubclasses
            MethodSpec {
                name: "isSealed",
                proto: "()Z",
                handler: is_sealed,
            },
            MethodSpec {
                name: "getPermittedSubclasses",
                proto: "()[Ljava/lang/Class;",
                handler: get_permitted_subclasses,
            },
            // cite: libcore Class.java#isRecord, getRecordComponents, getRecordAnnotationElement
            MethodSpec {
                name: "isRecord",
                proto: "()Z",
                handler: is_record,
            },
            MethodSpec {
                name: "getRecordComponents",
                proto: "()[Ljava/lang/reflect/RecordComponent;",
                handler: get_record_components,
            },
            MethodSpec {
                name: "getRecordAnnotationElement",
                proto: "(Ljava/lang/String;Ljava/lang/Class;)[Ljava/lang/Object;",
                handler: get_record_annotation_element,
            },
            MethodSpec {
                name: "isPrimitive",
                proto: "()Z",
                handler: is_primitive,
            },
            MethodSpec {
                name: "isInterface",
                proto: "()Z",
                handler: is_interface,
            },
            // cite: libcore Class.java#getTypeParameters
            MethodSpec {
                name: "getTypeParameters",
                proto: "()[Ljava/lang/reflect/TypeVariable;",
                handler: get_type_parameters,
            },
            // cite: libcore Class.java#isSynthetic, isAnnotation
            MethodSpec {
                name: "isSynthetic",
                proto: "()Z",
                handler: is_synthetic,
            },
            MethodSpec {
                name: "isAnnotation",
                proto: "()Z",
                handler: is_annotation,
            },
            MethodSpec {
                name: "isInstance",
                proto: "(Ljava/lang/Object;)Z",
                handler: is_instance,
            },
        ],
    },
    // cite: libcore Record.java#Record
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Record;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods!["<init>" "()V" => |_| Ok(Some(DexExecutionResult::Void))],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ClassLoader;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ClassLoader.java#ClassLoader, getParent
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: class_loader_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/ClassLoader;)V",
                handler: class_loader_init_with_parent,
            },
            MethodSpec {
                name: "getParent",
                proto: "()Ljava/lang/ClassLoader;",
                handler: class_loader_get_parent,
            },
            // cite: libcore ClassLoader.java#getResource, getResourceAsStream, getSystemResource, getSystemResourceAsStream
            MethodSpec {
                name: "getResource",
                proto: "(Ljava/lang/String;)Ljava/net/URL;",
                handler: class_loader_get_resource,
            },
            MethodSpec {
                name: "getResources",
                proto: "(Ljava/lang/String;)Ljava/util/Enumeration;",
                handler: class_loader_get_resources,
            },
            MethodSpec {
                name: "getResourceAsStream",
                proto: "(Ljava/lang/String;)Ljava/io/InputStream;",
                handler: class_loader_get_resource_as_stream,
            },
            MethodSpec {
                name: "getSystemResource",
                proto: "(Ljava/lang/String;)Ljava/net/URL;",
                handler: get_system_resource,
            },
            MethodSpec {
                name: "getSystemResourceAsStream",
                proto: "(Ljava/lang/String;)Ljava/io/InputStream;",
                handler: get_system_resource_as_stream,
            },
            // cite: libcore ClassLoader.java#loadClass
            MethodSpec {
                name: "loadClass",
                proto: "(Ljava/lang/String;)Ljava/lang/Class;",
                handler: load_class,
            },
            // cite: libcore ClassLoader.java#getSystemClassLoader, createSystemClassLoader
            MethodSpec {
                name: "getSystemClassLoader",
                proto: "()Ljava/lang/ClassLoader;",
                handler: get_system_class_loader,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Package;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/reflect/AnnotatedElement;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods![
            "getName" "()Ljava/lang/String;" => package_get_name,
            // cite: libcore Package.java#getSpecificationTitle, getSpecificationVersion, getSpecificationVendor, getImplementationTitle, getImplementationVersion, getImplementationVendor
            "getSpecificationTitle" "()Ljava/lang/String;" => return_null,
            "getSpecificationVersion" "()Ljava/lang/String;" => return_null,
            "getSpecificationVendor" "()Ljava/lang/String;" => return_null,
            "getImplementationTitle" "()Ljava/lang/String;" => return_null,
            "getImplementationVersion" "()Ljava/lang/String;" => return_null,
            "getImplementationVendor" "()Ljava/lang/String;" => return_null,
        ],
    },
];

fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn for_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(call.vm().class_for_name(invocation, call.depth())?))
}

fn for_name_with_loader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(
        call.vm()
            .class_for_name_with_loader(invocation, call.depth())?,
    ))
}

fn new_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(call.vm().class_new_instance(
        invocation,
        call.caller_class(),
        call.depth(),
    )?))
}

fn to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_get_name(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn get_type_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let descriptor = call
        .arg(0)
        .and_then(crate::framework::prelude::class_reference_descriptor_from_value);
    Ok(descriptor
        .and_then(crate::framework::prelude::descriptor_to_pretty_name)
        .map(|name| DexExecutionResult::Value(DexValue::String(Rc::from(name)))))
}

fn get_simple_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_get_simple_name(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn get_system_class_loader(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(system_class_loader())))
}

fn system_class_loader() -> DexValue {
    DexValue::Reference(Rc::from(APP_CLASS_LOADER))
}

fn class_loader_parent_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/ClassLoader;".to_owned(),
        type_descriptor: "Ljava/lang/ClassLoader;".to_owned(),
        name: "parent".to_owned(),
    }
}

// cite: libcore ClassLoader.java#ClassLoader, getSystemClassLoader
fn class_loader_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(loader) = call.arg(0) else {
        return Ok(None);
    };
    call.write_field(loader, &class_loader_parent_field(), system_class_loader());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ClassLoader.java#ClassLoader
fn class_loader_init_with_parent(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([loader, parent]) = call.args() else {
        return Ok(None);
    };
    call.write_field(loader, &class_loader_parent_field(), parent.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ClassLoader.java#getParent, createSystemClassLoader, BootClassLoader
pub(crate) fn class_loader_parent(call: &FrameworkCall<'_>, loader: &DexValue) -> Option<DexValue> {
    match loader {
        DexValue::Reference(name) if name.as_ref() == APP_CLASS_LOADER => {
            Some(DexValue::Reference(Rc::from(BOOT_CLASS_LOADER)))
        }
        DexValue::Reference(name) if name.as_ref() == BOOT_CLASS_LOADER => Some(DexValue::Null),
        _ => call.read_field(loader, &class_loader_parent_field()),
    }
}

// cite: libcore ClassLoader.java#getParent
fn class_loader_get_parent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|loader| class_loader_parent(call, loader))
        .map(DexExecutionResult::Value))
}

fn null_pointer_exception(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/NullPointerException;"))
}

// cite: libcore ClassLoader.java#getResource, getBootstrapResource, findResource
fn find_resource(
    call: &FrameworkCall<'_>,
    loader: &DexValue,
    name: &str,
) -> Result<Option<Option<Vec<u8>>>> {
    match loader {
        DexValue::Reference(loader) if loader.as_ref() == BOOT_CLASS_LOADER => Ok(Some(
            (name == LOGGING_PROPERTIES_NAME).then(|| LOGGING_PROPERTIES.to_vec()),
        )),
        DexValue::Reference(loader) if loader.as_ref() == APP_CLASS_LOADER => {
            let Some(apk) = call.vm().cached_apk() else {
                return Ok(Some(None));
            };
            Ok(Some(
                apk.read_optional_file(name)?.map(|bytes| bytes.to_vec()),
            ))
        }
        _ => Ok(None),
    }
}

// cite: libcore ClassLoader.java#getResourceAsStream
fn open_resource(
    call: &FrameworkCall<'_>,
    loader: &DexValue,
    name: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some(resource) = find_resource(call, loader, name)? else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(match resource {
        Some(bytes) => byte_array_input_stream(call, &bytes)?,
        None => DexValue::Null,
    })))
}

fn resource_stream(
    call: &FrameworkCall<'_>,
    loader: &DexValue,
    name: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    match call.vm().string_text(name) {
        Some(name) => open_resource(call, loader, &name),
        None => Ok(Some(null_pointer_exception(call))),
    }
}

// cite: libcore ClassLoader.java#getResource
fn resource_url(
    call: &FrameworkCall<'_>,
    loader: &DexValue,
    name: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    let Some(name) = call.vm().string_text(name) else {
        return Ok(Some(null_pointer_exception(call)));
    };
    Ok(match find_resource(call, loader, &name)? {
        Some(None) => Some(DexExecutionResult::Value(DexValue::Null)),
        _ => None,
    })
}

// cite: libcore ClassLoader.java#getResource
fn class_loader_get_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([loader, name]) = call.args() else {
        return Ok(None);
    };
    resource_url(call, loader, name)
}

// cite: libcore ClassLoader.java#getResources
fn class_loader_get_resources(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const COLLECTIONS: &str = "Ljava/util/Collections;";
    const ENUMERATION: &str = "Ljava/util/Enumeration;";
    let Some([loader, name]) = call.args() else {
        return Ok(None);
    };
    match resource_url(call, loader, name)? {
        Some(DexExecutionResult::Value(DexValue::Null)) => {
            let (vm, depth) = (call.vm(), call.depth());
            vm.call_java_static(
                COLLECTIONS,
                "emptyEnumeration",
                &[],
                ENUMERATION,
                &[],
                depth,
            )
            .map(|none| Some(DexExecutionResult::Value(none)))
        }
        thrown_or_missing => Ok(thrown_or_missing),
    }
}

// cite: libcore ClassLoader.java#getResourceAsStream
fn class_loader_get_resource_as_stream(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([loader, name]) = call.args() else {
        return Ok(None);
    };
    resource_stream(call, loader, name)
}

// cite: libcore ClassLoader.java#getSystemResource
fn get_system_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(name) = call.arg(0) else {
        return Ok(None);
    };
    resource_url(call, &system_class_loader(), name)
}

// cite: libcore ClassLoader.java#getSystemResourceAsStream
fn get_system_resource_as_stream(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(name) = call.arg(0) else {
        return Ok(None);
    };
    resource_stream(call, &system_class_loader(), name)
}

// cite: libcore Class.java#getPackageName
fn get_package_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .invocation()
        .and_then(reflection::class_reference_descriptor)
        .map(|class| {
            DexExecutionResult::Value(DexValue::String(Rc::from(class_package_name(class))))
        }))
}

// cite: libcore Class.java#getResourceAsStream, resolveName
fn get_resource_as_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([class, name]) = call.args() else {
        return Ok(None);
    };
    let Some(class) = reflection::class_reference_descriptor_from_value(class) else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name) else {
        return Ok(Some(null_pointer_exception(call)));
    };
    let package = class_package_name(class);
    let resolved = match name.strip_prefix('/') {
        Some(absolute) => absolute.to_owned(),
        None if package.is_empty() => name.to_string(),
        None => format!("{}/{name}", package.replace('.', "/")),
    };
    let loader = match call.vm().class_loader_of(class) {
        Some(DexValue::Null) => system_class_loader(),
        Some(loader) => loader,
        None => return Ok(None),
    };
    open_resource(call, &loader, &resolved)
}

fn get_class_loader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_class_loader(invocation)
        .map(DexExecutionResult::Value))
}

fn get_package(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_get_package(invocation).map(DexExecutionResult::Value))
}

fn get_constructors(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_constructors(invocation, true)
        .map(DexExecutionResult::Value))
}

// cite: libcore Class.java#getDeclaredConstructors
fn get_declared_constructors(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_constructors(invocation, false)
        .map(DexExecutionResult::Value))
}

fn get_constructor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_get_constructor(invocation, true))
}

fn get_declared_constructor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_get_constructor(invocation, false))
}

fn get_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_get_method_reference(invocation, false))
}

fn get_declared_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_get_method_reference(invocation, true))
}

fn get_field(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_get_field(invocation).map(DexExecutionResult::Value))
}

fn get_declared_field(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_get_declared_field(invocation))
}

fn get_declared_fields(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_declared_fields(invocation)
        .map(DexExecutionResult::Value))
}

fn get_declared_methods(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_methods(invocation, true)
        .map(DexExecutionResult::Value))
}

fn get_methods(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_methods(invocation, false)
        .map(DexExecutionResult::Value))
}

// cite: libcore Class.java#isEnum; art mirror/class.h#IsEnum (ACC_ENUM on a direct subclass of Enum)
fn is_enum(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_is_enum(invocation)
        .map(DexExecutionResult::Int))
}

pub(crate) fn enum_constant_reference(descriptor: &str, name: &str) -> DexValue {
    DexValue::Reference(Rc::from(format!("{descriptor}.{name}")))
}

// cite: libcore Class.java#getEnumConstants, getEnumConstantsShared
// cite: libcore Enum.java#getSharedConstants
fn get_enum_constants(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().class_is_enum(invocation) {
        Some(1) => {}
        Some(_) => return Ok(Some(DexExecutionResult::Value(DexValue::Null))),
        None => return Ok(None),
    }
    let Some(descriptor) = reflection::class_reference_descriptor(invocation).map(str::to_owned)
    else {
        return Ok(None);
    };
    let values = DexMethodId {
        class_descriptor: descriptor.clone(),
        name: "values".to_owned(),
        proto: DexProto {
            shorty: "L".to_owned(),
            return_type: format!("[{descriptor}"),
            parameters: Vec::new(),
        },
    };
    let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&descriptor, &values)?
    else {
        return Ok(FrameworkRegistry::global()
            .enum_constants(&descriptor)
            .map(|names| {
                let constants = names
                    .iter()
                    .map(|name| enum_constant_reference(&descriptor, name))
                    .collect();
                DexExecutionResult::Value(
                    call.alloc_filled_array(&format!("[{descriptor}"), constants),
                )
            }));
    };
    let depth = call.depth() + 1;
    Ok(Some(call.vm().execute_method(
        None,
        &resolved,
        Some(&[]),
        depth,
    )?))
}

fn get_declaring_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_declaring_class(invocation)
        .map(DexExecutionResult::Value))
}

fn get_enclosing_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_enclosing_class(invocation)
        .map(DexExecutionResult::Value))
}

fn get_enclosing_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_enclosing_method(invocation)
        .map(DexExecutionResult::Value))
}

fn get_enclosing_constructor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_enclosing_constructor(invocation)
        .map(DexExecutionResult::Value))
}

fn get_declared_annotations(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_declared_annotations(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore Class.java#getDeclaredClasses; art dex_file_annotations.cc#GetDeclaredClasses
fn get_declared_classes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_declared_classes(invocation)
        .map(DexExecutionResult::Value))
}

fn get_interfaces(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_interfaces(invocation)
        .map(DexExecutionResult::Value))
}

fn get_generic_interfaces(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_generic_interfaces(invocation)
        .map(DexExecutionResult::Value))
}

fn get_superclass(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_superclass(invocation)
        .map(DexExecutionResult::Value))
}

fn get_generic_superclass(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_generic_superclass(invocation)
        .map(DexExecutionResult::Value))
}

fn get_component_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_get_component_type(invocation).map(DexExecutionResult::Value))
}

fn is_assignable_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_is_assignable_from(invocation)
        .map(DexExecutionResult::Int))
}

fn as_subclass(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [class, superclass] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let class = class.clone();
    let assignable = crate::dex_interpreter::DexInvocation {
        arguments: smallvec::smallvec![superclass.clone(), class.clone()],
        ..invocation.clone()
    };
    Ok(match call.vm().class_is_assignable_from(&assignable) {
        Some(0) => Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        )),
        Some(_) => Some(DexExecutionResult::Value(class)),
        None => None,
    })
}

fn cast(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_cast(invocation))
}

fn get_modifiers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_modifiers(invocation)
        .map(DexExecutionResult::Int))
}

fn get_annotation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_annotation(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore Class.java#isAnnotationPresent
fn is_annotation_present(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_annotation(invocation)
        .map(|annotation| {
            DexExecutionResult::Int(i32::from(!matches!(annotation, DexValue::Null)))
        }))
}

fn is_member_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_is_member_class(invocation).map(DexExecutionResult::Int))
}

fn is_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_is_array(invocation).map(DexExecutionResult::Int))
}

// cite: libcore Class.java#getPermittedSubclasses
// cite: art dex_file_annotations.cc#GetPermittedSubclasses
fn declares_permitted_subclasses(call: &FrameworkCall<'_>) -> Option<bool> {
    let descriptor =
        crate::framework::prelude::class_reference_descriptor_from_value(call.arg(0)?)?;
    call.vm()
        .class_has_annotation(descriptor, "Ldalvik/annotation/PermittedSubclasses;")
}

fn is_sealed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok((declares_permitted_subclasses(call) == Some(false)).then_some(DexExecutionResult::Int(0)))
}

fn get_permitted_subclasses(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok((declares_permitted_subclasses(call) == Some(false))
        .then_some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: libcore Class.java#isRecord
// cite: art class_linker.cc#VerifyRecordClass
fn declares_record(call: &FrameworkCall<'_>) -> Option<bool> {
    let descriptor =
        crate::framework::prelude::class_reference_descriptor_from_value(call.arg(0)?)?;
    let extends_record =
        call.vm().superclass_descriptor(descriptor).as_deref() == Some("Ljava/lang/Record;");
    let marked = call
        .vm()
        .class_has_annotation(descriptor, "Ldalvik/annotation/Record;")?;
    Some(extends_record && marked)
}

fn is_record(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(declares_record(call).map(|record| DexExecutionResult::Int(i32::from(record))))
}

// cite: libcore Class.java#getRecordComponents
fn get_record_components(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(is_record), Some(class)) = (declares_record(call), call.arg(0)) else {
        return Ok(None);
    };
    let components = if is_record {
        call.vm().call_java_static(
            "Llibcore/reflect/RecordComponents;",
            "of",
            &["Ljava/lang/Class;"],
            "[Ljava/lang/reflect/RecordComponent;",
            std::slice::from_ref(class),
            call.depth(),
        )?
    } else {
        DexValue::Null
    };
    Ok(Some(DexExecutionResult::Value(components)))
}

fn get_record_annotation_element(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([class, name, array_class]) = call.args() else {
        return Ok(None);
    };
    let descriptor = crate::framework::prelude::class_reference_descriptor_from_value;
    let (Some(class), DexValue::String(name), Some(array)) =
        (descriptor(class), name, descriptor(array_class))
    else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .record_annotation_element(class, name, array)
        .map(DexExecutionResult::Value))
}

fn is_primitive(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::class_is_primitive(invocation).map(DexExecutionResult::Int))
}

fn is_interface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_is_interface(invocation)
        .map(DexExecutionResult::Int))
}

fn is_synthetic(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_is_synthetic(invocation)
        .map(DexExecutionResult::Int))
}

fn get_type_parameters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_get_type_parameters(invocation)
        .map(DexExecutionResult::Value))
}

fn is_annotation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_is_annotation(invocation)
        .map(DexExecutionResult::Int))
}

fn is_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .class_is_instance(invocation)
        .map(DexExecutionResult::Int))
}

fn load_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().class_loader_load_class(invocation))
}

fn package_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::package_get_name(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn get_primitive_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let name = call.arg(0).and_then(|name| call.vm().string_text(name));
    let descriptor = name.and_then(|name| {
        Some(match &*name {
            "boolean" => "Z",
            "byte" => "B",
            "char" => "C",
            "short" => "S",
            "int" => "I",
            "long" => "J",
            "float" => "F",
            "double" => "D",
            "void" => "V",
            _ => return None,
        })
    });
    Ok(descriptor.map(|descriptor| {
        let class = format!("Ljava/lang/Class;:{descriptor}");
        DexExecutionResult::Value(DexValue::Reference(class.into()))
    }))
}
