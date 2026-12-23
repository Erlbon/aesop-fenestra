use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::{intent_action_field, intent_data_uri_field};
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base Intent.java#Intent
// cite: frameworks-base IntentFilter.java#IntentFilter
// cite: frameworks-base BroadcastReceiver.java#BroadcastReceiver
// cite: frameworks-base ComponentName.java#ComponentName
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/Intent;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;", "Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Intent.java#Intent
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/Class;)V",
                handler: init_for_class,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: init_for_action,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Landroid/net/Uri;)V",
                handler: init_for_action_and_uri,
            },
            // cite: frameworks-base Intent.java#getFlags
            MethodSpec {
                name: "getFlags",
                proto: "()I",
                handler: intent_get_flags,
            },
            // cite: frameworks-base Intent.java#putExtra, getStringExtra, getIntExtra, getBooleanExtra, getLongExtra, getSerializableExtra, hasExtra
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                handler: put_string_extra,
            },
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;I)Landroid/content/Intent;",
                handler: put_int_extra,
            },
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;J)Landroid/content/Intent;",
                handler: put_long_extra,
            },
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;Z)Landroid/content/Intent;",
                handler: put_boolean_extra,
            },
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;Ljava/io/Serializable;)Landroid/content/Intent;",
                handler: put_object_extra,
            },
            // cite: frameworks-base Intent.java#putExtra
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;",
                handler: put_object_extra,
            },
            // cite: frameworks-base Intent.java#createChooser
            MethodSpec {
                name: "createChooser",
                proto: "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                handler: create_chooser,
            },
            // cite: frameworks-base Intent.java#setType
            MethodSpec {
                name: "setType",
                proto: "(Ljava/lang/String;)Landroid/content/Intent;",
                handler: set_type,
            },
            MethodSpec {
                name: "getStringExtra",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: get_string_extra,
            },
            MethodSpec {
                name: "getIntExtra",
                proto: "(Ljava/lang/String;I)I",
                handler: get_int_extra,
            },
            MethodSpec {
                name: "getLongExtra",
                proto: "(Ljava/lang/String;J)J",
                handler: get_long_extra,
            },
            MethodSpec {
                name: "getBooleanExtra",
                proto: "(Ljava/lang/String;Z)Z",
                handler: get_boolean_extra,
            },
            MethodSpec {
                name: "getSerializableExtra",
                proto: "(Ljava/lang/String;)Ljava/io/Serializable;",
                handler: get_serializable_extra,
            },
            MethodSpec {
                name: "hasExtra",
                proto: "(Ljava/lang/String;)Z",
                handler: has_extra,
            },
            // cite: frameworks-base Intent.java#putIntegerArrayListExtra, getIntegerArrayListExtra
            MethodSpec {
                name: "putIntegerArrayListExtra",
                proto: "(Ljava/lang/String;Ljava/util/ArrayList;)Landroid/content/Intent;",
                handler: put_object_extra,
            },
            MethodSpec {
                name: "getIntegerArrayListExtra",
                proto: "(Ljava/lang/String;)Ljava/util/ArrayList;",
                handler: get_array_list_extra,
            },
            // cite: frameworks-base Intent.java#getStringArrayListExtra
            MethodSpec {
                name: "getStringArrayListExtra",
                proto: "(Ljava/lang/String;)Ljava/util/ArrayList;",
                handler: get_array_list_extra,
            },
            // cite: frameworks-base Intent.java#getParcelableExtra
            MethodSpec {
                name: "getParcelableExtra",
                proto: "(Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;",
                handler: get_parcelable_extra,
            },
            // cite: frameworks-base Intent.java#getData, setData
            MethodSpec {
                name: "getData",
                proto: "()Landroid/net/Uri;",
                handler: get_data,
            },
            MethodSpec {
                name: "setData",
                proto: "(Landroid/net/Uri;)Landroid/content/Intent;",
                handler: set_data,
            },
            // cite: frameworks-base Intent.java#setAction, getAction
            MethodSpec {
                name: "setAction",
                proto: "(Ljava/lang/String;)Landroid/content/Intent;",
                handler: set_action,
            },
            MethodSpec {
                name: "getAction",
                proto: "()Ljava/lang/String;",
                handler: get_action,
            },
            // cite: frameworks-base Intent.java#setDataAndType
            MethodSpec {
                name: "setDataAndType",
                proto: "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
                handler: set_data_and_type,
            },
            // cite: frameworks-base Intent.java#getType, mType
            MethodSpec {
                name: "getType",
                proto: "()Ljava/lang/String;",
                handler: get_type,
            },
            // cite: frameworks-base Intent.java#getExtras
            MethodSpec {
                name: "getExtras",
                proto: "()Landroid/os/Bundle;",
                handler: get_extras,
            },
            // cite: frameworks-base Intent.java#setPackage, getPackage
            MethodSpec {
                name: "setPackage",
                proto: "(Ljava/lang/String;)Landroid/content/Intent;",
                handler: set_package,
            },
            MethodSpec {
                name: "getPackage",
                proto: "()Ljava/lang/String;",
                handler: get_package,
            },
            // cite: frameworks-base Intent.java#getComponent, setComponent, setClass
            MethodSpec {
                name: "getComponent",
                proto: "()Landroid/content/ComponentName;",
                handler: intent_get_component,
            },
            MethodSpec {
                name: "setComponent",
                proto: "(Landroid/content/ComponentName;)Landroid/content/Intent;",
                handler: intent_set_component,
            },
            MethodSpec {
                name: "setClassName",
                proto: "(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;",
                handler: intent_set_class_name,
            },
            MethodSpec {
                name: "setClass",
                proto: "(Landroid/content/Context;Ljava/lang/Class;)Landroid/content/Intent;",
                handler: intent_set_class,
            },
            // cite: frameworks-base Intent.java#setFlags, addFlags
            MethodSpec {
                name: "setFlags",
                proto: "(I)Landroid/content/Intent;",
                handler: intent_set_flags,
            },
            MethodSpec {
                name: "addFlags",
                proto: "(I)Landroid/content/Intent;",
                handler: intent_add_flags,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/IntentFilter;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base IntentFilter.java#IntentFilter
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: filter_add_action,
            },
            // cite: frameworks-base IntentFilter.java#addAction
            MethodSpec {
                name: "addAction",
                proto: "(Ljava/lang/String;)V",
                handler: filter_add_action,
            },
            // cite: frameworks-base IntentFilter.java#addDataScheme
            MethodSpec {
                name: "addDataScheme",
                proto: "(Ljava/lang/String;)V",
                handler: filter_add_data_scheme,
            },
            // cite: frameworks-base IntentFilter.java#countActions
            MethodSpec {
                name: "countActions",
                proto: "()I",
                handler: filter_count_actions,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/BroadcastReceiver;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base BroadcastReceiver.java#BroadcastReceiver
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/ComponentName;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Landroid/os/Parcelable;",
            "Ljava/lang/Cloneable;",
            "Ljava/lang/Comparable;",
        ],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ComponentName.java#ComponentName
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/Class;)V",
                handler: component_name_init_context_class,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/String;)V",
                handler: component_name_init_context_string,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Ljava/lang/String;)V",
                handler: component_name_init_strings,
            },
            // cite: frameworks-base ComponentName.java#getPackageName
            MethodSpec {
                name: "getPackageName",
                proto: "()Ljava/lang/String;",
                handler: component_name_get_package,
            },
            // cite: frameworks-base ComponentName.java#getClassName
            MethodSpec {
                name: "getClassName",
                proto: "()Ljava/lang/String;",
                handler: component_name_get_class,
            },
        ],
    },
];

pub(crate) fn component_name_package_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/ComponentName;".to_owned(),
        name: "mPackage".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

pub(crate) fn component_name_class_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/ComponentName;".to_owned(),
        name: "mClass".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

fn descriptor_to_dotted_name(descriptor: &str) -> String {
    descriptor
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .unwrap_or(descriptor)
        .replace('/', ".")
}

// cite: frameworks-base ComponentName.java#ComponentName
fn component_name_init_context_class(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _context, cls]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let cls = cls.clone();
    let pkg = call.vm().package_name().unwrap_or_default().to_owned();
    let cls_name = class_reference_descriptor_from_value(&cls)
        .map(descriptor_to_dotted_name)
        .unwrap_or_default();
    call.write_field(
        &receiver,
        &component_name_package_field(),
        DexValue::String(std::rc::Rc::from(pkg)),
    );
    call.write_field(
        &receiver,
        &component_name_class_field(),
        DexValue::String(std::rc::Rc::from(cls_name)),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ComponentName.java#ComponentName
fn component_name_init_context_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _context, cls_arg]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let cls_name = call.vm().string_text(cls_arg).unwrap_or_default();
    let pkg = call.vm().package_name().unwrap_or_default().to_owned();
    call.write_field(
        &receiver,
        &component_name_package_field(),
        DexValue::String(std::rc::Rc::from(pkg)),
    );
    call.write_field(
        &receiver,
        &component_name_class_field(),
        DexValue::String(std::rc::Rc::from(cls_name)),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ComponentName.java#ComponentName
fn component_name_init_strings(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pkg_arg, cls_arg]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let pkg = call.vm().string_text(pkg_arg).unwrap_or_default();
    let cls_name = call.vm().string_text(cls_arg).unwrap_or_default();
    call.write_field(
        &receiver,
        &component_name_package_field(),
        DexValue::String(std::rc::Rc::from(pkg)),
    );
    call.write_field(
        &receiver,
        &component_name_class_field(),
        DexValue::String(std::rc::Rc::from(cls_name)),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ComponentName.java#getPackageName
fn component_name_get_package(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let value = call
        .read_field(receiver, &component_name_package_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base ComponentName.java#getClassName
fn component_name_get_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let value = call
        .read_field(receiver, &component_name_class_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

pub(crate) fn intent_component_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mComponent".to_owned(),
        type_descriptor: "Landroid/content/ComponentName;".to_owned(),
    }
}

pub(crate) fn allocate_component_name(
    vm: &dyn crate::framework::vm::FrameworkVm,
    pkg: &str,
    class_name: &str,
) -> DexValue {
    let component = vm.allocate_object("Landroid/content/ComponentName;".to_owned());
    let _ = vm.write_stored_instance_field(
        &component,
        &component_name_package_field(),
        DexValue::String(std::rc::Rc::from(pkg.to_owned())),
    );
    let _ = vm.write_stored_instance_field(
        &component,
        &component_name_class_field(),
        DexValue::String(std::rc::Rc::from(class_name.to_owned())),
    );
    component
}

pub(crate) fn intent_flags_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mFlags".to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

// cite: frameworks-base Intent.java#createChooser, ACTION_CHOOSER, EXTRA_INTENT, EXTRA_TITLE
fn create_chooser(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([target, title]) = call.args() else {
        return Ok(None);
    };
    let target = target.clone();
    let title = title.clone();
    let chooser = call.alloc_object("Landroid/content/Intent;");
    call.write_field(
        &chooser,
        &intent_action_field(),
        DexValue::String(std::rc::Rc::from("android.intent.action.CHOOSER")),
    );
    put_string_extra_value(
        call,
        &chooser,
        "android.intent.extra.INTENT".to_owned(),
        target.clone(),
    );
    if !matches!(title, DexValue::Null) {
        put_string_extra_value(
            call,
            &chooser,
            "android.intent.extra.TITLE".to_owned(),
            title,
        );
    }
    let target_flags = match call.read_field(&target, &intent_flags_field()) {
        Some(DexValue::Int(flags)) => flags,
        _ => 0,
    };
    let permission_flags = target_flags & INTENT_URI_PERMISSION_FLAGS;
    if permission_flags != 0 {
        call.write_field(
            &chooser,
            &intent_flags_field(),
            DexValue::Int(permission_flags),
        );
    }
    Ok(Some(DexExecutionResult::Value(chooser)))
}

// cite: frameworks-base Intent.java#FLAG_GRANT_READ_URI_PERMISSION, FLAG_GRANT_WRITE_URI_PERMISSION, FLAG_GRANT_PERSISTABLE_URI_PERMISSION, FLAG_GRANT_PREFIX_URI_PERMISSION
const INTENT_URI_PERMISSION_FLAGS: i32 = 0x1 | 0x2 | 0x40 | 0x80;

// cite: frameworks-base Intent.java#getFlags
fn intent_get_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let flags = match call.read_field(receiver, &intent_flags_field()) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(flags)))
}

// cite: frameworks-base Intent.java#setFlags
fn intent_set_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let flags = *flags;
    call.write_field(&receiver, &intent_flags_field(), DexValue::Int(flags));
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Intent.java#addFlags
fn intent_add_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let flags = *flags;
    let current = match call.read_field(&receiver, &intent_flags_field()) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    call.write_field(
        &receiver,
        &intent_flags_field(),
        DexValue::Int(current | flags),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Intent.java#getComponent
fn intent_get_component(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if let Some(component) = call.read_field(receiver, &intent_component_field()) {
        return Ok(Some(DexExecutionResult::Value(component)));
    }
    let target_field = crate::framework::android::view::impls::helpers::intent_target_class_field();
    if let Some(target_class) = call.read_field(receiver, &target_field) {
        if let Some(descriptor) = class_reference_descriptor_from_value(&target_class) {
            let pkg = call.vm().bootstrap_process_name();
            let cls_name = descriptor_to_dotted_name(descriptor);
            let component = allocate_component_name(call.vm(), &pkg, &cls_name);
            return Ok(Some(DexExecutionResult::Value(component)));
        }
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base Intent.java#setComponent
fn intent_set_component(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, component]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let component = component.clone();
    call.write_field(&receiver, &intent_component_field(), component.clone());
    let target_field = crate::framework::android::view::impls::helpers::intent_target_class_field();
    let target_class = if matches!(component, DexValue::Null) {
        DexValue::Null
    } else if let Some(DexValue::String(class_name)) =
        call.read_field(&component, &component_name_class_field())
    {
        let descriptor = format!("L{};", class_name.replace('.', "/"));
        DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
    } else {
        DexValue::Null
    };
    call.write_field(&receiver, &target_field, target_class);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Intent.java#setClassName
fn intent_set_class_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _context, DexValue::String(class_name)]) = call.args() else {
        return Ok(None);
    };
    let descriptor = format!("L{};", class_name.replace('.', "/"));
    let receiver = receiver.clone();
    let target_field = crate::framework::android::view::impls::helpers::intent_target_class_field();
    let target_class =
        DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")));
    call.write_field(&receiver, &target_field, target_class);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Intent.java#setClass
fn intent_set_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(receiver) = invocation.arguments.first().cloned() else {
        return Ok(None);
    };
    if call.vm().initialize_intent_for_class(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn init_for_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_intent_for_class(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_for_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_intent_for_action(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_for_action_and_uri(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_intent_for_action_and_uri(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn intent_extras_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mExtras".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
    }
}

pub(crate) fn intent_package_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mPackage".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

fn ensure_intent_extras_bundle(call: &mut FrameworkCall<'_>, intent: &DexValue) -> DexValue {
    if let Some(bundle) = call.read_field(intent, &intent_extras_field()) {
        if !matches!(bundle, DexValue::Null) {
            return bundle;
        }
    }
    let bundle = call.alloc_object("Landroid/os/Bundle;");
    call.write_field(intent, &intent_extras_field(), bundle.clone());
    bundle
}

fn intent_extra_key(call: &FrameworkCall<'_>, value: &DexValue) -> Option<String> {
    match value {
        DexValue::Null | DexValue::Int(0) => None,
        other => call.vm().string_text(other),
    }
}

fn read_intent_extra(
    call: &FrameworkCall<'_>,
    intent: &DexValue,
    name_arg: &DexValue,
) -> Option<DexValue> {
    let name = intent_extra_key(call, name_arg)?;
    let bundle = call.read_field(intent, &intent_extras_field())?;
    if matches!(bundle, DexValue::Null) {
        return None;
    }
    let key = (call.value_identity_key(&bundle), name);
    call.collections().bundle_entries.get(&key).cloned()
}

// cite: frameworks-base Intent.java#getExtras
fn get_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(intent) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(bundle) = call.read_field(&intent, &intent_extras_field()) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    if matches!(bundle, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let src_key = call.value_identity_key(&bundle);
    let copied: Vec<(String, DexValue)> = call
        .collections()
        .bundle_entries
        .iter()
        .filter(|((owner, _), _)| owner == &src_key)
        .map(|((_, k), v)| (k.clone(), v.clone()))
        .collect();
    let copy_bundle = call.alloc_object("Landroid/os/Bundle;");
    let dst_key = call.value_identity_key(&copy_bundle);
    let mut collections = call.collections_mut();
    for (k, v) in copied {
        collections.bundle_entries.insert((dst_key.clone(), k), v);
    }
    Ok(Some(DexExecutionResult::Value(copy_bundle)))
}

// cite: frameworks-base Intent.java#setPackage
fn set_package(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, pkg]) = call.args() else {
        return Ok(None);
    };
    let intent = intent.clone();
    let pkg = match pkg {
        DexValue::String(_) => pkg.clone(),
        DexValue::Null | DexValue::Int(0) => DexValue::Null,
        _ => return Ok(None),
    };
    call.write_field(&intent, &intent_package_field(), pkg);
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#getPackage
fn get_package(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(intent) = call.arg(0) else {
        return Ok(None);
    };
    let value = call
        .read_field(intent, &intent_package_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Intent.java#putExtra
fn put_string_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, val]) = call.args() else {
        return Ok(None);
    };
    let intent = intent.clone();
    let name_arg = name_arg.clone();
    let val = val.clone();
    if let Some(name) = intent_extra_key(call, &name_arg) {
        put_string_extra_value(call, &intent, name, val);
    }
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#putExtra
fn put_int_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, DexValue::Int(v)]) = call.args() else {
        return Ok(None);
    };
    let intent = intent.clone();
    let name_arg = name_arg.clone();
    let v = *v;
    if let Some(name) = intent_extra_key(call, &name_arg) {
        put_int_extra_value(call, &intent, name, v);
    }
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#putExtra
pub(crate) fn put_int_extra_value(
    call: &mut FrameworkCall<'_>,
    intent: &DexValue,
    name: String,
    value: i32,
) {
    let bundle = ensure_intent_extras_bundle(call, intent);
    let key = (call.value_identity_key(&bundle), name);
    let boxed = DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Integer;:{value}")));
    call.collections_mut().bundle_entries.insert(key, boxed);
}

// cite: frameworks-base Intent.java#putExtra
pub(crate) fn put_string_extra_value(
    call: &mut FrameworkCall<'_>,
    intent: &DexValue,
    name: String,
    value: DexValue,
) {
    let bundle = ensure_intent_extras_bundle(call, intent);
    let key = (call.value_identity_key(&bundle), name);
    call.collections_mut().bundle_entries.insert(key, value);
}

// cite: frameworks-base Intent.java#putExtra
fn put_boolean_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, DexValue::Int(v)]) = call.args() else {
        return Ok(None);
    };
    let intent = intent.clone();
    let name_arg = name_arg.clone();
    let flag = *v != 0;
    if let Some(name) = intent_extra_key(call, &name_arg) {
        let bundle = ensure_intent_extras_bundle(call, &intent);
        let key = (call.value_identity_key(&bundle), name);
        let boxed = DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Boolean;:{flag}")));
        call.collections_mut().bundle_entries.insert(key, boxed);
    }
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#putExtra
fn put_long_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (intent, name_arg, value) = match args {
        [intent, name_arg, DexValue::Long(v)] | [intent, name_arg, DexValue::Long(v), _] => {
            (intent.clone(), name_arg.clone(), *v)
        }
        _ => return Ok(None),
    };
    if let Some(name) = intent_extra_key(call, &name_arg) {
        let bundle = ensure_intent_extras_bundle(call, &intent);
        let key = (call.value_identity_key(&bundle), name);
        let boxed = DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Long;:{value}")));
        call.collections_mut().bundle_entries.insert(key, boxed);
    }
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#putExtra
fn put_object_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, val]) = call.args() else {
        return Ok(None);
    };
    let intent = intent.clone();
    let name_arg = name_arg.clone();
    let val = val.clone();
    if let Some(name) = intent_extra_key(call, &name_arg) {
        let bundle = ensure_intent_extras_bundle(call, &intent);
        let key = (call.value_identity_key(&bundle), name);
        call.collections_mut().bundle_entries.insert(key, val);
    }
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#getStringExtra
// cite: frameworks-base BaseBundle.java#getString
fn get_string_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg]) = call.args() else {
        return Ok(None);
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(v @ DexValue::String(_)) => v,
        _ => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Intent.java#getIntExtra
// cite: frameworks-base BaseBundle.java#getInt
fn get_int_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, DexValue::Int(default_value)]) = call.args() else {
        return Ok(None);
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(DexValue::Int(v)) => v,
        Some(DexValue::Reference(r)) => r
            .strip_prefix("Ljava/lang/Integer;:")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(*default_value),
        _ => *default_value,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base Intent.java#getBooleanExtra
// cite: frameworks-base BaseBundle.java#getBoolean
fn get_boolean_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, DexValue::Int(default_value)]) = call.args() else {
        return Ok(None);
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(DexValue::Reference(r)) if r.as_ref() == "Ljava/lang/Boolean;:true" => 1,
        Some(DexValue::Reference(r)) if r.as_ref() == "Ljava/lang/Boolean;:false" => 0,
        _ => i32::from(*default_value != 0),
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base Intent.java#getLongExtra
// cite: frameworks-base BaseBundle.java#getLong
fn get_long_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (intent, name_arg, default_value) = match args {
        [intent, name_arg, DexValue::Long(v)] | [intent, name_arg, DexValue::Long(v), _] => {
            (intent, name_arg, *v)
        }
        _ => return Ok(None),
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(DexValue::Long(v)) => v,
        Some(DexValue::Reference(r)) => r
            .strip_prefix("Ljava/lang/Long;:")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(default_value),
        _ => default_value,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(value))))
}

// cite: frameworks-base Intent.java#getSerializableExtra
// cite: frameworks-base Bundle.java#getSerializable
fn get_serializable_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg]) = call.args() else {
        return Ok(None);
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(v @ (DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_))) => v,
        _ => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Intent.java#getParcelableExtra
// cite: frameworks-base BaseBundle.java#getParcelable
fn get_parcelable_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg, _class]) = call.args() else {
        return Ok(None);
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(v @ (DexValue::Object(_) | DexValue::Reference(_))) => v,
        _ => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Intent.java#getIntegerArrayListExtra, getStringArrayListExtra
fn get_array_list_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg]) = call.args() else {
        return Ok(None);
    };
    let value = match read_intent_extra(call, intent, name_arg) {
        Some(v @ (DexValue::Object(_) | DexValue::Reference(_)))
            if call.value_class_descriptor(&v).is_some_and(|d| {
                call.vm()
                    .descriptor_matches_type(d, "Ljava/util/ArrayList;")
            }) =>
        {
            v
        }
        _ => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Intent.java#hasExtra
fn has_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg]) = call.args() else {
        return Ok(None);
    };
    let present = read_intent_extra(call, intent, name_arg).is_some();
    Ok(Some(DexExecutionResult::Int(i32::from(present))))
}

fn get_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .intent_data(invocation)
        .map(DexExecutionResult::Value))
}

fn set_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .set_intent_data(invocation)
        .map(DexExecutionResult::Value))
}

fn set_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .set_intent_action(invocation)
        .map(DexExecutionResult::Value))
}

fn get_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .intent_action(invocation)
        .map(DexExecutionResult::Value))
}

fn set_data_and_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .set_intent_data_and_type(invocation)
        .map(DexExecutionResult::Value))
}

fn set_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, mime_type]) = call.args() else {
        return Ok(None);
    };
    let (intent, mime_type) = (intent.clone(), mime_type.clone());
    if !matches!(mime_type, DexValue::String(_) | DexValue::Null) {
        return Ok(None);
    }
    call.write_field(&intent, &intent_data_uri_field(), DexValue::Null);
    call.write_field(
        &intent,
        &DexFieldId {
            class_descriptor: "Landroid/content/Intent;".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
            name: "mType".to_owned(),
        },
        mime_type,
    );
    Ok(Some(DexExecutionResult::Value(intent)))
}

fn get_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(
        call.read_field(
            receiver,
            &DexFieldId {
                class_descriptor: "Landroid/content/Intent;".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
                name: "mType".to_owned(),
            },
        )
        .unwrap_or(DexValue::Null),
    )))
}

fn filter_add_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_intent_filter_action(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn filter_add_data_scheme(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_intent_filter_data_scheme(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn filter_count_actions(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .intent_filter_action_count(invocation)
        .map(DexExecutionResult::Int))
}
