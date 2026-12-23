use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::abstract_method;
use crate::framework::java::lang::thread::thread_group_of;
use crate::framework::javax::net::ssl::values::field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

const OBJECT: &str = "Ljava/lang/Object;";
const STRING: &str = "Ljava/lang/String;";
const PERMISSION: &str = "Ljava/security/Permission;";
const PERMISSIONS: &str = "Ljava/security/Permissions;";
const CODE_SOURCE: &str = "Ljava/security/CodeSource;";
const URL: &str = "Ljava/net/URL;";

const fn security_class(
    descriptor: &'static str,
    superclass: &'static str,
    interfaces: &'static [&'static str],
    modifiers: u32,
    methods: &'static [MethodSpec],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces,
        modifiers,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods,
    }
}

// cite: libcore Guard.java#Guard
// cite: libcore Permission.java#Permission
// cite: libcore BasicPermission.java#BasicPermission
// cite: libcore RuntimePermission.java#RuntimePermission
// cite: libcore PermissionCollection.java#PermissionCollection
// cite: libcore Permissions.java#Permissions
// cite: libcore CodeSource.java#CodeSource
// cite: libcore ProtectionDomain.java#ProtectionDomain
// cite: libcore SecurityManager.java#SecurityManager
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/security/Guard;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore Guard.java#checkGuard
        methods: &[MethodSpec {
            name: "checkGuard",
            proto: "(Ljava/lang/Object;)V",
            handler: abstract_method,
        }],
    },
    security_class(
        PERMISSION,
        OBJECT,
        &["Ljava/security/Guard;", "Ljava/io/Serializable;"],
        ACC_PUBLIC | ACC_ABSTRACT,
        PERMISSION_METHODS,
    ),
    security_class(
        "Ljava/security/BasicPermission;",
        PERMISSION,
        &["Ljava/io/Serializable;"],
        ACC_PUBLIC | ACC_ABSTRACT,
        BASIC_PERMISSION_METHODS,
    ),
    security_class(
        "Ljava/lang/RuntimePermission;",
        "Ljava/security/BasicPermission;",
        &[],
        ACC_PUBLIC | ACC_FINAL,
        // cite: libcore RuntimePermission.java#RuntimePermission
        &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: init_basic_permission,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Ljava/lang/String;)V",
                handler: init_basic_permission,
            },
        ],
    ),
    security_class(
        "Ljava/security/PermissionCollection;",
        OBJECT,
        &["Ljava/io/Serializable;"],
        ACC_PUBLIC | ACC_ABSTRACT,
        PERMISSION_COLLECTION_METHODS,
    ),
    security_class(
        PERMISSIONS,
        "Ljava/security/PermissionCollection;",
        &["Ljava/io/Serializable;"],
        ACC_PUBLIC | ACC_FINAL,
        PERMISSIONS_METHODS,
    ),
    security_class(
        CODE_SOURCE,
        OBJECT,
        &["Ljava/io/Serializable;"],
        ACC_PUBLIC,
        CODE_SOURCE_METHODS,
    ),
    security_class(
        "Ljava/security/ProtectionDomain;",
        OBJECT,
        &[],
        ACC_PUBLIC,
        PROTECTION_DOMAIN_METHODS,
    ),
    security_class(
        "Ljava/lang/SecurityManager;",
        OBJECT,
        &[],
        ACC_PUBLIC,
        SECURITY_MANAGER_METHODS,
    ),
];

// cite: libcore Permission.java#Permission, checkGuard, implies, getName, getActions, newPermissionCollection
const PERMISSION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: init_permission,
    },
    MethodSpec {
        name: "checkGuard",
        proto: "(Ljava/lang/Object;)V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "implies",
        proto: "(Ljava/security/Permission;)Z",
        handler: abstract_method,
    },
    MethodSpec {
        name: "getName",
        proto: "()Ljava/lang/String;",
        handler: get_permission_name,
    },
    MethodSpec {
        name: "getActions",
        proto: "()Ljava/lang/String;",
        handler: abstract_method,
    },
    MethodSpec {
        name: "newPermissionCollection",
        proto: "()Ljava/security/PermissionCollection;",
        handler: new_permission_collection,
    },
];

// cite: libcore BasicPermission.java#BasicPermission, implies, getActions
const BASIC_PERMISSION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: init_basic_permission,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;Ljava/lang/String;)V",
        handler: init_basic_permission,
    },
    MethodSpec {
        name: "implies",
        proto: "(Ljava/security/Permission;)Z",
        handler: return_true,
    },
    MethodSpec {
        name: "getActions",
        proto: "()Ljava/lang/String;",
        handler: return_empty_string,
    },
];

// cite: libcore PermissionCollection.java#add, implies, elements, setReadOnly, isReadOnly
const PERMISSION_COLLECTION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/security/Permission;)V",
        handler: abstract_method,
    },
    MethodSpec {
        name: "implies",
        proto: "(Ljava/security/Permission;)Z",
        handler: abstract_method,
    },
    MethodSpec {
        name: "elements",
        proto: "()Ljava/util/Enumeration;",
        handler: abstract_method,
    },
    MethodSpec {
        name: "setReadOnly",
        proto: "()V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "isReadOnly",
        proto: "()Z",
        handler: return_true,
    },
];

// cite: libcore Permissions.java#Permissions, add, implies, elements
const PERMISSIONS_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/security/Permission;)V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "implies",
        proto: "(Ljava/security/Permission;)Z",
        handler: return_true,
    },
    MethodSpec {
        name: "elements",
        proto: "()Ljava/util/Enumeration;",
        handler: return_null,
    },
];

// cite: libcore CodeSource.java#CodeSource, getLocation, getCertificates, getCodeSigners, implies
const CODE_SOURCE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/net/URL;[Ljava/security/cert/Certificate;)V",
        handler: init_code_source,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/net/URL;[Ljava/security/CodeSigner;)V",
        handler: init_code_source,
    },
    MethodSpec {
        name: "getLocation",
        proto: "()Ljava/net/URL;",
        handler: get_location,
    },
    MethodSpec {
        name: "getCertificates",
        proto: "()[Ljava/security/cert/Certificate;",
        handler: return_null,
    },
    MethodSpec {
        name: "getCodeSigners",
        proto: "()[Ljava/security/CodeSigner;",
        handler: return_null,
    },
    MethodSpec {
        name: "implies",
        proto: "(Ljava/security/CodeSource;)Z",
        handler: return_true,
    },
];

// cite: libcore ProtectionDomain.java#ProtectionDomain, getCodeSource, getClassLoader, getPermissions, implies
const PROTECTION_DOMAIN_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/security/CodeSource;Ljava/security/PermissionCollection;)V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "getCodeSource",
        proto: "()Ljava/security/CodeSource;",
        handler: return_null,
    },
    MethodSpec {
        name: "getClassLoader",
        proto: "()Ljava/lang/ClassLoader;",
        handler: return_null,
    },
    MethodSpec {
        name: "getPermissions",
        proto: "()Ljava/security/PermissionCollection;",
        handler: return_null,
    },
    MethodSpec {
        name: "implies",
        proto: "(Ljava/security/Permission;)Z",
        handler: return_true,
    },
];

// cite: libcore SecurityManager.java#SecurityManager, checkAccess, checkPermission, getThreadGroup
const SECURITY_MANAGER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "checkAccess",
        proto: "(Ljava/lang/Thread;)V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "checkPermission",
        proto: "(Ljava/security/Permission;)V",
        handler: do_nothing,
    },
    MethodSpec {
        name: "getThreadGroup",
        proto: "()Ljava/lang/ThreadGroup;",
        handler: get_thread_group,
    },
];

pub(crate) fn do_nothing(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_true(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

pub(crate) fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn return_empty_string(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        "",
    )))))
}

// cite: libcore Permission.java#Permission
fn init_permission(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([permission, name]) = call.args() else {
        return Ok(None);
    };
    call.write_field(permission, &field(PERMISSION, "name", STRING), name.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore BasicPermission.java#BasicPermission
fn init_basic_permission(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(permission) = call.arg(0) else {
        return Ok(None);
    };
    call.write_field(
        permission,
        &field(PERMISSION, "name", STRING),
        DexValue::String(Rc::from("")),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Permission.java#getName
fn get_permission_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|permission| call.read_field(permission, &field(PERMISSION, "name", STRING)))
        .map(DexExecutionResult::Value))
}

// cite: libcore Permission.java#newPermissionCollection
fn new_permission_collection(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object(PERMISSIONS),
    )))
}

// cite: libcore CodeSource.java#CodeSource
fn init_code_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(source), Some(location)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    call.write_field(
        source,
        &field(CODE_SOURCE, "location", URL),
        location.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore CodeSource.java#getLocation
fn get_location(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|source| call.read_field(source, &field(CODE_SOURCE, "location", URL)))
        .map(DexExecutionResult::Value))
}

// cite: libcore SecurityManager.java#getThreadGroup
fn get_thread_group(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let current = call.vm().current_guest_thread();
    Ok(Some(DexExecutionResult::Value(thread_group_of(
        call, &current,
    ))))
}
