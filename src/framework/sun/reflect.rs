use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::{class_package_name, descriptor_to_java_name};
use crate::framework::java::lang::class::class_loader_parent;
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::java::net::errors;
use crate::framework::vm::FrameworkVm;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

const PUBLIC: i32 = 0x0001;
const PRIVATE: i32 = 0x0002;
const PROTECTED: i32 = 0x0004;

const fn reflection_class(descriptor: &'static str) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore Reflection.java#getCallerClass
        methods: &[MethodSpec {
            name: "getCallerClass",
            proto: "()Ljava/lang/Class;",
            handler: get_caller_class,
        }],
    }
}

// cite: libcore Reflection.java#Reflection
// cite: libcore ReflectUtil.java#ReflectUtil
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    reflection_class("Ljdk/internal/reflect/Reflection;"),
    reflection_class("Lsun/reflect/Reflection;"),
    FrameworkClassSpec {
        descriptor: "Lsun/reflect/misc/ReflectUtil;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore ReflectUtil.java#checkPackageAccess, checkProxyPackageAccess, ensureMemberAccess, needsPackageAccessCheck
        methods: &[
            MethodSpec {
                name: "checkPackageAccess",
                proto: "(Ljava/lang/Class;)V",
                handler: check_package_access,
            },
            MethodSpec {
                name: "checkProxyPackageAccess",
                proto: "(Ljava/lang/ClassLoader;[Ljava/lang/Class;)V",
                handler: check_proxy_package_access,
            },
            MethodSpec {
                name: "ensureMemberAccess",
                proto: "(Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/Object;I)V",
                handler: ensure_member_access,
            },
            MethodSpec {
                name: "needsPackageAccessCheck",
                proto: "(Ljava/lang/ClassLoader;Ljava/lang/ClassLoader;)Z",
                handler: needs_package_access_check,
            },
        ],
    },
];

// cite: libcore Reflection.java#getCallerClass
fn get_caller_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.vm().first_app_class().map(|class| {
        DexExecutionResult::Value(DexValue::Reference(
            format!("Ljava/lang/Class;:{class}").into(),
        ))
    }))
}

// cite: libcore ReflectUtil.java#checkPackageAccess
// cite: libcore System.java#getSecurityManager
fn check_package_access(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let class = call.arg(0).and_then(class_reference_descriptor_from_value);
    Ok(Some(match class {
        Some(_) => DexExecutionResult::Void,
        None => DexExecutionResult::Throw(call.alloc_object("Ljava/lang/NullPointerException;")),
    }))
}

// cite: libcore ReflectUtil.java#checkProxyPackageAccess
// cite: libcore System.java#getSecurityManager
fn check_proxy_package_access(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ReflectUtil.java#needsPackageAccessCheck, isAncestor
fn needs_package_access_check(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([from, to]) = call.args() else {
        return Ok(None);
    };
    let needed = if !call.value_is_object_like(from) || from == to {
        false
    } else if !call.value_is_object_like(to) {
        true
    } else {
        let parent = |loader: &DexValue| class_loader_parent(call, loader);
        !std::iter::successors(parent(to), parent).any(|loader| loader == *from)
    };
    Ok(Some(DexExecutionResult::Int(i32::from(needed))))
}

// cite: libcore Reflection.java#isSubclassOf
pub(crate) fn is_subclass_of(vm: &dyn FrameworkVm, class: &str, ancestor: &str) -> bool {
    std::iter::successors(Some(class.to_owned()), |class| {
        vm.superclass_descriptor(class)
    })
    .any(|class| class == ancestor)
}

// cite: libcore Reflection.java#verifyMemberAccess, isSameClassPackage
fn member_is_accessible(
    vm: &dyn FrameworkVm,
    current: &str,
    member: &str,
    target: Option<&str>,
    modifiers: i32,
) -> bool {
    if current == member {
        return true;
    }
    let same_package = vm.class_loader_of(current) == vm.class_loader_of(member)
        && class_package_name(current) == class_package_name(member);
    if vm.class_access_flags(member) & ACC_PUBLIC == 0 && !same_package {
        return false;
    }
    if modifiers & PUBLIC != 0 {
        return true;
    }
    let protected = modifiers & PROTECTED != 0;
    let inherited = protected && is_subclass_of(vm, current, member);
    if !inherited && (modifiers & PRIVATE != 0 || !same_package) {
        return false;
    }
    !protected || same_package || is_subclass_of(vm, target.unwrap_or(member), current)
}

// cite: libcore ReflectUtil.java#ensureMemberAccess
fn ensure_member_access(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([current, member, target, DexValue::Int(modifiers)]) = call.args() else {
        return Ok(None);
    };
    let (Some(current), Some(member)) = (
        class_reference_descriptor_from_value(current),
        class_reference_descriptor_from_value(member),
    ) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/InternalError;"),
        )));
    };
    let target = call.value_class_descriptor(target);
    let vm = call.vm();
    let accessible = |modifiers: i32| member_is_accessible(vm, current, member, target, modifiers);
    let denied = if target.is_none() && modifiers & PROTECTED != 0 {
        let package_private = modifiers & !(PROTECTED | PUBLIC);
        if !accessible(package_private | PUBLIC) {
            Some(package_private | PUBLIC)
        } else if !accessible(package_private) && !is_subclass_of(vm, current, member) {
            Some(package_private)
        } else {
            None
        }
    } else {
        (!accessible(*modifiers)).then_some(*modifiers)
    };
    let Some(modifiers) = denied else {
        return Ok(Some(DexExecutionResult::Void));
    };
    // cite: libcore Reflection.java#ensureMemberAccess
    Ok(Some(errors::throw(
        call,
        "Ljava/lang/IllegalAccessException;",
        &format!(
            "Class {} can not access a member of class {} with modifiers \"{}\"",
            descriptor_to_java_name(current).unwrap_or_default(),
            descriptor_to_java_name(member).unwrap_or_default(),
            modifier_names(modifiers)
        ),
    )))
}

// cite: libcore Modifier.java#toString
fn modifier_names(modifiers: i32) -> String {
    [
        (PUBLIC, "public"),
        (PROTECTED, "protected"),
        (PRIVATE, "private"),
        (0x0400, "abstract"),
        (0x0008, "static"),
        (0x0010, "final"),
        (0x0080, "transient"),
        (0x0040, "volatile"),
        (0x0020, "synchronized"),
        (0x0100, "native"),
        (0x0800, "strictfp"),
        (0x0200, "interface"),
    ]
    .into_iter()
    .filter(|(flag, _)| modifiers & flag != 0)
    .map(|(_, name)| name)
    .collect::<Vec<_>>()
    .join(" ")
}
