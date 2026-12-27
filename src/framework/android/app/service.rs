use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::content::intent::{
    allocate_component_name, component_name_class_field, component_name_package_field,
    intent_component_field,
};
use crate::framework::android::os::binder_proxy::new_proxy;
use crate::framework::android::view::impls::helpers::{
    intent_action_field, intent_target_class_field,
};
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::state::RuntimeService;
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base Service.java#Service, START_STICKY, START_NOT_STICKY, START_REDELIVER_INTENT, STOP_FOREGROUND_REMOVE, STOP_FOREGROUND_DETACH, onCreate, onStartCommand, onBind, onUnbind, onDestroy, startForeground, stopForeground, stopSelf, getApplication
// cite: frameworks-base ServiceConnection.java#ServiceConnection, onServiceConnected, onServiceDisconnected
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/app/Service;",
        superclass: Some("Landroid/content/ContextWrapper;"),
        interfaces: &["Landroid/content/ComponentCallbacks2;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "START_STICKY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "START_NOT_STICKY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "START_REDELIVER_INTENT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
            StaticFieldSpec {
                name: "STOP_FOREGROUND_REMOVE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "STOP_FOREGROUND_DETACH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onCreate",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onStartCommand",
                proto: "(Landroid/content/Intent;II)I",
                handler: return_start_sticky,
            },
            MethodSpec {
                name: "onBind",
                proto: "(Landroid/content/Intent;)Landroid/os/IBinder;",
                handler: return_null,
            },
            MethodSpec {
                name: "onUnbind",
                proto: "(Landroid/content/Intent;)Z",
                handler: return_false,
            },
            MethodSpec {
                name: "onDestroy",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "startForeground",
                proto: "(ILandroid/app/Notification;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "startForeground",
                proto: "(ILandroid/app/Notification;I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "stopForeground",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "stopForeground",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "stopSelf",
                proto: "()V",
                handler: service_stop_self,
            },
            MethodSpec {
                name: "stopSelf",
                proto: "(I)V",
                handler: service_stop_self,
            },
            MethodSpec {
                name: "getApplication",
                proto: "()Landroid/app/Application;",
                handler: service_get_application,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/ServiceConnection;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_start_sticky(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn return_false(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base Service.java#getApplication
fn service_get_application(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let app = call
        .vm()
        .framework()
        .app
        .borrow()
        .application_instance
        .clone()
        .unwrap_or_else(|| call.vm().application_value());
    Ok(Some(DexExecutionResult::Value(app)))
}

// cite: frameworks-base Service.java#stopSelf
fn service_stop_self(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let requested_start_id = match call.arg(1) {
        Some(DexValue::Int(id)) => Some(*id),
        _ => None,
    };
    let Some(descriptor) = call.value_class_descriptor(&receiver).map(str::to_owned) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let should_stop = {
        let mut app = call.vm().framework().app.borrow_mut();
        let Some(service) = app.services.get_mut(&descriptor) else {
            return Ok(Some(DexExecutionResult::Void));
        };
        if let Some(id) = requested_start_id {
            if service.last_start_id != Some(id) {
                return Ok(Some(DexExecutionResult::Void));
            }
        }
        service.started = false;
        !app.service_bindings.iter().any(|(_, d)| d == &descriptor)
    };
    if should_stop {
        if let Some(exc) = destroy_service_if_present(call.vm(), &descriptor, call.depth() + 1)? {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn resolve_intent_service_descriptor(vm: &dyn FrameworkVm, intent: &DexValue) -> Option<String> {
    if let Some(component) = vm.read_stored_instance_field(intent, &intent_component_field()) {
        if matches!(component, DexValue::Null) {
            return None;
        }
        if let Some(DexValue::String(cls_name)) =
            vm.read_stored_instance_field(&component, &component_name_class_field())
        {
            if !cls_name.is_empty() {
                return Some(format!("L{};", cls_name.replace('.', "/")));
            }
        }
        return None;
    }
    if let Some(target_class) = vm.read_stored_instance_field(intent, &intent_target_class_field())
    {
        if let Some(descriptor) = class_reference_descriptor_from_value(&target_class) {
            return Some(descriptor.to_owned());
        }
    }
    None
}

fn descriptor_to_java_class_name(descriptor: &str) -> String {
    descriptor
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .unwrap_or(descriptor)
        .replace('/', ".")
}

fn service_class_exists(vm: &dyn FrameworkVm, service_descriptor: &str) -> Result<bool> {
    let init_method = DexMethodId {
        class_descriptor: service_descriptor.to_owned(),
        name: "<init>".to_owned(),
        proto: DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    Ok(vm
        .resolve_exact_method_in_class_hierarchy(service_descriptor, &init_method)?
        .is_some())
}

pub(crate) enum ServiceCreateResult {
    Ready(DexValue),
    NotFound,
    Thrown(DexValue),
}

// cite: frameworks-base ActivityThread.java#handleCreateService
pub(crate) fn ensure_service_instance(
    vm: &dyn FrameworkVm,
    context: &DexValue,
    service_descriptor: &str,
    depth: usize,
) -> Result<ServiceCreateResult> {
    if let Some(existing) = vm
        .framework()
        .app
        .borrow()
        .services
        .get(service_descriptor)
        .map(|service| service.instance.clone())
    {
        return Ok(ServiceCreateResult::Ready(existing));
    }

    if !service_class_exists(vm, service_descriptor)? {
        return Ok(ServiceCreateResult::NotFound);
    }

    let instance = vm.allocate_object(service_descriptor.to_owned());
    let init_method = DexMethodId {
        class_descriptor: service_descriptor.to_owned(),
        name: "<init>".to_owned(),
        proto: DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    if let Some(resolved_init) =
        vm.resolve_exact_method_in_class_hierarchy(service_descriptor, &init_method)?
    {
        if let DexExecutionResult::Throw(exc) =
            vm.execute_method(None, &resolved_init, Some(&[instance.clone()]), depth)?
        {
            return Ok(ServiceCreateResult::Thrown(exc));
        }
    }

    let base_context = vm
        .framework()
        .app
        .borrow()
        .application_instance
        .clone()
        .unwrap_or_else(|| context.clone());
    let attach_base = DexMethodId {
        class_descriptor: service_descriptor.to_owned(),
        name: "attachBaseContext".to_owned(),
        proto: DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    if let Some(resolved_attach) =
        vm.resolve_exact_method_in_class_hierarchy(service_descriptor, &attach_base)?
    {
        if let DexExecutionResult::Throw(exc) = vm.execute_method(
            None,
            &resolved_attach,
            Some(&[instance.clone(), base_context.clone()]),
            depth,
        )? {
            return Ok(ServiceCreateResult::Thrown(exc));
        }
    }
    let _ = vm.write_stored_instance_field(
        &instance,
        &DexFieldId {
            class_descriptor: "Landroid/content/ContextWrapper;".to_owned(),
            name: "mBase".to_owned(),
            type_descriptor: "Landroid/content/Context;".to_owned(),
        },
        base_context,
    );

    let on_create = DexMethodId {
        class_descriptor: service_descriptor.to_owned(),
        name: "onCreate".to_owned(),
        proto: DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    if let Some(resolved_create) =
        vm.resolve_exact_method_in_class_hierarchy(service_descriptor, &on_create)?
    {
        if let DexExecutionResult::Throw(exc) =
            vm.execute_method(None, &resolved_create, Some(&[instance.clone()]), depth)?
        {
            return Ok(ServiceCreateResult::Thrown(exc));
        }
    }

    vm.framework().app.borrow_mut().services.insert(
        service_descriptor.to_owned(),
        RuntimeService {
            instance: instance.clone(),
            binder: None,
            started: false,
            last_start_id: None,
        },
    );

    Ok(ServiceCreateResult::Ready(instance))
}

// cite: frameworks-base ContextImpl.java#bindServiceCommon
// cite: frameworks-base ActivityThread.java#handleBindService
// cite: frameworks-base ServiceConnection.java#onServiceConnected
pub(crate) fn context_bind_service(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([context, intent, conn, flags_arg]) = call.args() else {
        return Ok(None);
    };
    if matches!(conn, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let flags = match flags_arg {
        DexValue::Int(v) => *v,
        _ => 0,
    };
    let auto_create = (flags & 1) != 0;
    let context = context.clone();
    let intent = intent.clone();
    let conn = conn.clone();
    let Some(service_descriptor) = resolve_intent_service_descriptor(call.vm(), &intent) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };

    let depth = call.depth() + 1;
    let own_package = call.vm().package_name().map(str::to_owned);
    let target_package = intent_component_package(call.vm(), &intent)
        .filter(|package| own_package.as_deref() != Some(package.as_str()))
        .filter(|package| call.vm().installed_package(package).is_some());
    if let Some(package) = target_package {
        return bind_remote_service(
            call,
            &conn,
            &package,
            &service_descriptor,
            auto_create,
            depth,
        );
    }

    if !service_class_exists(call.vm(), &service_descriptor)? {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let binder = match obtain_service_binder(
        call.vm(),
        &context,
        &intent,
        &service_descriptor,
        auto_create,
        depth,
    )? {
        ServiceBinder::Missing => return Ok(Some(DexExecutionResult::Int(0))),
        ServiceBinder::Thrown(exc) => return Ok(Some(DexExecutionResult::Throw(exc))),
        ServiceBinder::Deferred => DexValue::Null,
        ServiceBinder::Bound(binder) => binder,
    };

    let conn_key = call.value_identity_key(&conn);
    call.vm()
        .framework()
        .app
        .borrow_mut()
        .service_bindings
        .push((conn_key, service_descriptor.clone()));

    if !matches!(binder, DexValue::Null) {
        let pkg = call.vm().bootstrap_process_name();
        if let Some(exc) =
            deliver_service_connected(call, &conn, &pkg, &service_descriptor, binder, depth)?
        {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }

    Ok(Some(DexExecutionResult::Int(1)))
}

pub(crate) enum ServiceBindOutcome {
    NoSuchService,
    Thrown(String),
    NoBinder,
    Bound {
        binder: DexValue,
        binder_class: Option<String>,
        interface_descriptor: Option<String>,
    },
}

// cite: frameworks-base ContextImpl.java#bindServiceCommon
// cite: frameworks-base ActivityThread.java#handleBindService
pub(crate) fn bind_service_by_name(
    vm: &dyn FrameworkVm,
    package: &str,
    class_name: &str,
    action: &str,
) -> Result<ServiceBindOutcome> {
    if !vm
        .manifest_services()
        .iter()
        .any(|service| service.name == class_name)
    {
        return Ok(ServiceBindOutcome::NoSuchService);
    }
    let service_descriptor = crate::framework::helpers::normalize_class_name(class_name);
    let intent = vm.allocate_object("Landroid/content/Intent;".to_owned());
    let component = allocate_component_name(vm, package, class_name);
    let _ = vm.write_stored_instance_field(&intent, &intent_component_field(), component);
    let _ = vm.write_stored_instance_field(
        &intent,
        &intent_action_field(),
        DexValue::String(std::rc::Rc::from(action)),
    );
    let context = vm.application_value();
    let outcome = match obtain_service_binder(vm, &context, &intent, &service_descriptor, true, 0)?
    {
        ServiceBinder::Missing => ServiceBindOutcome::NoSuchService,
        ServiceBinder::Thrown(exception) => ServiceBindOutcome::Thrown(
            crate::framework::helpers::value_class_descriptor(&exception)
                .unwrap_or("unknown")
                .to_owned(),
        ),
        ServiceBinder::Deferred => ServiceBindOutcome::NoBinder,
        ServiceBinder::Bound(DexValue::Null) => ServiceBindOutcome::NoBinder,
        ServiceBinder::Bound(binder) => ServiceBindOutcome::Bound {
            binder_class: crate::framework::helpers::value_class_descriptor(&binder)
                .map(str::to_owned),
            interface_descriptor: vm
                .framework()
                .parcel
                .borrow()
                .binders
                .get_value(&binder)
                .and_then(|state| state.descriptor.as_deref().map(str::to_owned)),
            binder,
        },
    };
    Ok(outcome)
}

enum ServiceBinder {
    Missing,
    Thrown(DexValue),
    Deferred,
    Bound(DexValue),
}

fn obtain_service_binder(
    vm: &dyn FrameworkVm,
    context: &DexValue,
    intent: &DexValue,
    service_descriptor: &str,
    auto_create: bool,
    depth: usize,
) -> Result<ServiceBinder> {
    let existing = vm
        .framework()
        .app
        .borrow()
        .services
        .get(service_descriptor)
        .map(|s| s.instance.clone());
    let service = match existing {
        Some(instance) => instance,
        None if !auto_create => return Ok(ServiceBinder::Deferred),
        None => match ensure_service_instance(vm, context, service_descriptor, depth)? {
            ServiceCreateResult::Ready(instance) => instance,
            ServiceCreateResult::NotFound => return Ok(ServiceBinder::Missing),
            ServiceCreateResult::Thrown(exc) => return Ok(ServiceBinder::Thrown(exc)),
        },
    };
    let existing_binder = vm
        .framework()
        .app
        .borrow()
        .services
        .get(service_descriptor)
        .and_then(|s| s.binder.clone());
    if let Some(binder) = existing_binder {
        return Ok(ServiceBinder::Bound(binder));
    }

    let on_bind = DexMethodId {
        class_descriptor: service_descriptor.to_owned(),
        name: "onBind".to_owned(),
        proto: DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/os/IBinder;".to_owned(),
            parameters: vec!["Landroid/content/Intent;".to_owned()],
        },
    };
    let bound = if let Some(resolved_bind) =
        vm.resolve_exact_method_in_class_hierarchy(service_descriptor, &on_bind)?
    {
        match vm.execute_method(
            None,
            &resolved_bind,
            Some(&[service, intent.clone()]),
            depth,
        )? {
            DexExecutionResult::Value(DexValue::Int(0)) => DexValue::Null,
            DexExecutionResult::Value(v) => v,
            DexExecutionResult::Throw(exc) => return Ok(ServiceBinder::Thrown(exc)),
            _ => DexValue::Null,
        }
    } else {
        DexValue::Null
    };
    if let Some(entry) = vm
        .framework()
        .app
        .borrow_mut()
        .services
        .get_mut(service_descriptor)
    {
        entry.binder = Some(bound.clone());
    }
    Ok(ServiceBinder::Bound(bound))
}

// cite: frameworks-base ServiceConnection.java#onServiceConnected
fn deliver_service_connected(
    call: &mut FrameworkCall<'_>,
    conn: &DexValue,
    package: &str,
    service_descriptor: &str,
    binder: DexValue,
    depth: usize,
) -> Result<Option<DexValue>> {
    let Some(conn_desc) = call.value_class_descriptor(conn).map(str::to_owned) else {
        return Ok(None);
    };
    let cls_name = descriptor_to_java_class_name(service_descriptor);
    let component = allocate_component_name(call.vm(), package, &cls_name);
    let on_connected = DexMethodId {
        class_descriptor: conn_desc.clone(),
        name: "onServiceConnected".to_owned(),
        proto: DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/ComponentName;".to_owned(),
                "Landroid/os/IBinder;".to_owned(),
            ],
        },
    };
    let Some(resolved_connected) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&conn_desc, &on_connected)?
    else {
        return Ok(None);
    };
    match call.vm().execute_method(
        None,
        &resolved_connected,
        Some(&[conn.clone(), component, binder]),
        depth,
    )? {
        DexExecutionResult::Throw(exc) => Ok(Some(exc)),
        _ => Ok(None),
    }
}

fn intent_component_package(vm: &dyn FrameworkVm, intent: &DexValue) -> Option<String> {
    let component = vm.read_stored_instance_field(intent, &intent_component_field())?;
    match vm.read_stored_instance_field(&component, &component_name_package_field())? {
        DexValue::String(package) if !package.is_empty() => Some(package.to_string()),
        _ => None,
    }
}

// cite: frameworks-native ProcessState.cpp#getStrongProxyForHandle
fn bind_remote_service(
    call: &mut FrameworkCall<'_>,
    conn: &DexValue,
    package: &str,
    service_descriptor: &str,
    auto_create: bool,
    depth: usize,
) -> Result<Option<DexExecutionResult>> {
    let known_vm = call
        .vm()
        .framework()
        .app
        .borrow()
        .package_vms
        .get(package)
        .cloned();
    let service_vm = match known_vm {
        Some(vm) => vm,
        None => {
            let Some(vm) = call.vm().start_package_vm(package)? else {
                return Ok(Some(DexExecutionResult::Int(0)));
            };
            call.vm()
                .framework()
                .app
                .borrow_mut()
                .package_vms
                .insert(package.to_owned(), vm.clone());
            vm
        }
    };
    let class_name = descriptor_to_java_class_name(service_descriptor);
    if !service_vm
        .manifest_services()
        .iter()
        .any(|service| service.name == class_name)
    {
        return Ok(Some(DexExecutionResult::Int(0)));
    }

    let service_intent = service_vm.allocate_object("Landroid/content/Intent;".to_owned());
    let component = allocate_component_name(&*service_vm, package, &class_name);
    let _ = service_vm.write_stored_instance_field(
        &service_intent,
        &intent_component_field(),
        component,
    );
    let service_context = service_vm.application_value();
    let binder = match obtain_service_binder(
        &*service_vm,
        &service_context,
        &service_intent,
        service_descriptor,
        auto_create,
        depth,
    )? {
        ServiceBinder::Missing => return Ok(Some(DexExecutionResult::Int(0))),
        ServiceBinder::Thrown(exc) => return Ok(Some(DexExecutionResult::Throw(exc))),
        ServiceBinder::Deferred => DexValue::Null,
        ServiceBinder::Bound(binder) => binder,
    };

    let conn_key = call.value_identity_key(conn);
    call.vm()
        .framework()
        .app
        .borrow_mut()
        .remote_service_bindings
        .push(conn_key);
    if matches!(binder, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Int(1)));
    }

    let hub = call.parcel().hub.clone();
    let handle = hub.handle_for(&service_vm, &binder);
    let proxy = new_proxy(call.vm(), handle);
    if let Some(exc) =
        deliver_service_connected(call, conn, package, service_descriptor, proxy, depth)?
    {
        return Ok(Some(DexExecutionResult::Throw(exc)));
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base ContextImpl.java#unbindService
// cite: frameworks-base Service.java#onUnbind
pub(crate) fn context_unbind_service(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, conn]) = call.args() else {
        return Ok(None);
    };
    if matches!(conn, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let conn_key = call.value_identity_key(conn);
    let unbound_services: Vec<String> = {
        let mut app = call.vm().framework().app.borrow_mut();
        let mut matched = Vec::new();
        app.service_bindings.retain(|(key, desc)| {
            if key == &conn_key {
                matched.push(desc.clone());
                false
            } else {
                true
            }
        });
        matched
    };
    if unbound_services.is_empty() {
        let mut app = call.vm().framework().app.borrow_mut();
        if let Some(index) = app
            .remote_service_bindings
            .iter()
            .position(|key| key == &conn_key)
        {
            app.remote_service_bindings.remove(index);
            return Ok(Some(DexExecutionResult::Void));
        }
        drop(app);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let depth = call.depth() + 1;
    for service_descriptor in unbound_services {
        let still_bound = call
            .vm()
            .framework()
            .app
            .borrow()
            .service_bindings
            .iter()
            .any(|(_, desc)| desc == &service_descriptor);
        if still_bound {
            continue;
        }
        let service_state = {
            let mut app = call.vm().framework().app.borrow_mut();
            if let Some(service) = app.services.get_mut(&service_descriptor) {
                service.binder = None;
                Some((service.instance.clone(), service.started))
            } else {
                None
            }
        };
        if let Some((instance, started)) = service_state {
            let on_unbind = DexMethodId {
                class_descriptor: service_descriptor.clone(),
                name: "onUnbind".to_owned(),
                proto: DexProto {
                    shorty: "ZL".to_owned(),
                    return_type: "Z".to_owned(),
                    parameters: vec!["Landroid/content/Intent;".to_owned()],
                },
            };
            if let Some(resolved_unbind) = call
                .vm()
                .resolve_exact_method_in_class_hierarchy(&service_descriptor, &on_unbind)?
            {
                let empty_intent = call.alloc_object("Landroid/content/Intent;");
                if let DexExecutionResult::Throw(exc) = call.vm().execute_method(
                    None,
                    &resolved_unbind,
                    Some(&[instance, empty_intent]),
                    depth,
                )? {
                    return Ok(Some(DexExecutionResult::Throw(exc)));
                }
            }
            if !started {
                if let Some(exc) =
                    destroy_service_if_present(call.vm(), &service_descriptor, depth)?
                {
                    return Ok(Some(DexExecutionResult::Throw(exc)));
                }
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ContextImpl.java#startService, startForegroundService
// cite: frameworks-base Service.java#onStartCommand
pub(crate) fn context_start_service(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([context, intent]) = call.args() else {
        return Ok(None);
    };
    let context = context.clone();
    let intent = intent.clone();
    let Some(service_descriptor) = resolve_intent_service_descriptor(call.vm(), &intent) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let depth = call.depth() + 1;
    let service = match ensure_service_instance(call.vm(), &context, &service_descriptor, depth)? {
        ServiceCreateResult::Ready(instance) => instance,
        ServiceCreateResult::NotFound => {
            return Ok(Some(DexExecutionResult::Value(DexValue::Null)))
        }
        ServiceCreateResult::Thrown(exc) => return Ok(Some(DexExecutionResult::Throw(exc))),
    };
    let start_id = {
        let mut app = call.vm().framework().app.borrow_mut();
        let id = app.next_service_start_id;
        app.next_service_start_id = id.saturating_add(1);
        if let Some(entry) = app.services.get_mut(&service_descriptor) {
            entry.started = true;
            entry.last_start_id = Some(id);
        }
        id
    };
    let on_start = DexMethodId {
        class_descriptor: service_descriptor.clone(),
        name: "onStartCommand".to_owned(),
        proto: DexProto {
            shorty: "ILII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Landroid/content/Intent;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    if let Some(resolved_start) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&service_descriptor, &on_start)?
    {
        if let DexExecutionResult::Throw(exc) = call.vm().execute_method(
            None,
            &resolved_start,
            Some(&[service, intent, DexValue::Int(0), DexValue::Int(start_id)]),
            depth,
        )? {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    let pkg = call.vm().bootstrap_process_name();
    let cls_name = descriptor_to_java_class_name(&service_descriptor);
    let component = allocate_component_name(call.vm(), &pkg, &cls_name);
    Ok(Some(DexExecutionResult::Value(component)))
}

// cite: frameworks-base ContextImpl.java#stopService
pub(crate) fn context_stop_service(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, intent]) = call.args() else {
        return Ok(None);
    };
    let Some(service_descriptor) = resolve_intent_service_descriptor(call.vm(), intent) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let (existed, should_destroy) = {
        let mut app = call.vm().framework().app.borrow_mut();
        let Some(service) = app.services.get_mut(&service_descriptor) else {
            return Ok(Some(DexExecutionResult::Int(0)));
        };
        service.started = false;
        let bound = app
            .service_bindings
            .iter()
            .any(|(_, desc)| desc == &service_descriptor);
        (true, !bound)
    };
    if should_destroy {
        if let Some(exc) =
            destroy_service_if_present(call.vm(), &service_descriptor, call.depth() + 1)?
        {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Int(i32::from(existed))))
}

pub(crate) fn destroy_service_if_present(
    vm: &dyn FrameworkVm,
    service_descriptor: &str,
    depth: usize,
) -> Result<Option<DexValue>> {
    let removed = vm
        .framework()
        .app
        .borrow_mut()
        .services
        .remove(service_descriptor);
    let Some(service) = removed else {
        return Ok(None);
    };
    // cite: frameworks-base ActivityThread.java#handleStopService
    vm.framework()
        .app
        .borrow_mut()
        .stopped_services
        .push(service.instance.clone());
    let on_destroy = DexMethodId {
        class_descriptor: service_descriptor.to_owned(),
        name: "onDestroy".to_owned(),
        proto: DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    if let Some(resolved) =
        vm.resolve_exact_method_in_class_hierarchy(service_descriptor, &on_destroy)?
    {
        if let DexExecutionResult::Throw(exc) =
            vm.execute_method(None, &resolved, Some(&[service.instance]), depth)?
        {
            return Ok(Some(exc));
        }
    }
    Ok(None)
}
