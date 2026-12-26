use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::os::bundle::bundle_class_loader_field;
use crate::framework::android::view::impls::helpers::intent_target_class_field;
use crate::framework::android::view::impls::helpers::{intent_action_field, intent_data_uri_field};
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const CREATOR: &str = "Landroid/os/Parcelable$Creator;";
const INTENT_CREATOR: &str = "Landroid/content/Intent$1;";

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
        // cite: frameworks-base Intent.java#CREATOR
        static_fields: &[StaticFieldSpec {
            name: "CREATOR",
            type_descriptor: CREATOR,
            value: StaticFieldValue::Dynamic(intent_creator),
        }],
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
                proto: "(Landroid/content/Intent;)V",
                handler: init_copy,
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
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;)Landroid/content/Intent;",
                handler: put_object_extra,
            },
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;[I)Landroid/content/Intent;",
                handler: put_object_extra,
            },
            MethodSpec {
                name: "putExtra",
                proto: "(Ljava/lang/String;[Ljava/lang/String;)Landroid/content/Intent;",
                handler: put_object_extra,
            },
            // cite: frameworks-base Intent.java#removeExtra
            MethodSpec {
                name: "removeExtra",
                proto: "(Ljava/lang/String;)V",
                handler: remove_extra,
            },
            // cite: frameworks-base Intent.java#setExtrasClassLoader
            MethodSpec {
                name: "setExtrasClassLoader",
                proto: "(Ljava/lang/ClassLoader;)V",
                handler: set_extras_class_loader,
            },
            // cite: frameworks-base Intent.java#makeMainActivity, makeRestartActivityTask
            MethodSpec {
                name: "makeMainActivity",
                proto: "(Landroid/content/ComponentName;)Landroid/content/Intent;",
                handler: make_main_activity,
            },
            MethodSpec {
                name: "makeRestartActivityTask",
                proto: "(Landroid/content/ComponentName;)Landroid/content/Intent;",
                handler: make_main_activity,
            },
            // cite: frameworks-base Intent.java#resolveActivity
            MethodSpec {
                name: "resolveActivity",
                proto: "(Landroid/content/pm/PackageManager;)Landroid/content/ComponentName;",
                handler: resolve_activity,
            },
            // cite: frameworks-base Intent.java#writeToParcel
            MethodSpec {
                name: "writeToParcel",
                proto: "(Landroid/os/Parcel;I)V",
                handler: write_to_parcel,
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
                handler: get_typed_extra,
            },
            // cite: frameworks-base Intent.java#getStringArrayListExtra
            MethodSpec {
                name: "getStringArrayListExtra",
                proto: "(Ljava/lang/String;)Ljava/util/ArrayList;",
                handler: get_typed_extra,
            },
            // cite: frameworks-base Intent.java#getBundleExtra, getIntArrayExtra, getStringArrayExtra
            MethodSpec {
                name: "getBundleExtra",
                proto: "(Ljava/lang/String;)Landroid/os/Bundle;",
                handler: get_typed_extra,
            },
            MethodSpec {
                name: "getIntArrayExtra",
                proto: "(Ljava/lang/String;)[I",
                handler: get_typed_extra,
            },
            MethodSpec {
                name: "getStringArrayExtra",
                proto: "(Ljava/lang/String;)[Ljava/lang/String;",
                handler: get_typed_extra,
            },
            // cite: frameworks-base Intent.java#getParcelableExtra
            MethodSpec {
                name: "getParcelableExtra",
                proto: "(Ljava/lang/String;)Landroid/os/Parcelable;",
                handler: get_typed_extra,
            },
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
                name: "setClassName",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                handler: intent_set_package_class_name,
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
        descriptor: INTENT_CREATOR,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[CREATOR],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: frameworks-base Intent.java#createFromParcel, newArray
        methods: &[
            MethodSpec {
                name: "createFromParcel",
                proto: "(Landroid/os/Parcel;)Ljava/lang/Object;",
                handler: create_from_parcel,
            },
            MethodSpec {
                name: "newArray",
                proto: "(I)[Ljava/lang/Object;",
                handler: new_array,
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

pub(super) fn descriptor_to_dotted_name(descriptor: &str) -> String {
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
    Ok(Some(DexExecutionResult::Value(
        call.vm().intent_component(receiver),
    )))
}

// cite: frameworks-base Intent.java#setComponent
fn intent_set_component(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, component]) = call.args() else {
        return Ok(None);
    };
    call.vm().set_intent_component(receiver, component);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base Intent.java#setClassName
fn intent_set_package_class_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::String(package), DexValue::String(class_name)]) = call.args()
    else {
        return Ok(None);
    };
    let component = allocate_component_name(call.vm(), package, class_name);
    call.vm().set_intent_component(receiver, &component);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base Intent.java#makeMainActivity, makeRestartActivityTask, ACTION_MAIN, CATEGORY_LAUNCHER, FLAG_ACTIVITY_NEW_TASK, FLAG_ACTIVITY_CLEAR_TASK
fn make_main_activity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const NEW_TASK_AND_CLEAR_TASK: i32 = 0x1000_0000 | 0x0000_8000;
    let Some([component]) = call.args() else {
        return Ok(None);
    };
    let intent = call.alloc_object("Landroid/content/Intent;");
    let action = DexValue::String("android.intent.action.MAIN".into());
    call.write_field(&intent, &intent_action_field(), action);
    call.vm().set_intent_component(&intent, component);
    let category = DexValue::String("android.intent.category.LAUNCHER".into());
    let categories = call.alloc_filled_array("[Ljava/lang/String;", vec![category]);
    call.write_field(&intent, &intent_categories_field(), categories);
    if call.method().name == "makeRestartActivityTask" {
        let flags = DexValue::Int(NEW_TASK_AND_CLEAR_TASK);
        call.write_field(&intent, &intent_flags_field(), flags);
    }
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base Intent.java#resolveActivity
// cite: frameworks-base PackageManager.java#MATCH_DEFAULT_ONLY
fn resolve_activity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const MATCH_DEFAULT_ONLY: i32 = 0x0001_0000;
    let Some([intent, package_manager]) = call.args() else {
        return Ok(None);
    };
    let component = call.vm().intent_component(intent);
    if !matches!(component, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(component)));
    }
    let info = export!(call.vm().try_java_method(
        package_manager,
        "resolveActivity",
        &["Landroid/content/Intent;", "I"],
        "Landroid/content/pm/ResolveInfo;",
        &[intent.clone(), DexValue::Int(MATCH_DEFAULT_ONLY)],
        call.depth() + 1
    ));
    Ok(matches!(info, DexValue::Null).then_some(DexExecutionResult::Value(info)))
}

// cite: frameworks-base Intent.java#Intent, COPY_MODE_ALL
fn init_copy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, original @ (DexValue::Object(_) | DexValue::Reference(_))]) = call.args()
    else {
        return Ok(None);
    };
    for field in [
        intent_action_field(),
        intent_data_uri_field(),
        intent_type_field(),
        intent_package_field(),
        intent_component_field(),
        intent_target_class_field(),
        intent_categories_field(),
        intent_flags_field(),
    ] {
        if let Some(value) = call.read_field(original, &field) {
            call.write_field(intent, &field, value);
        }
    }
    if let Some(extras) = intent_extras(call, original) {
        let extras = call.vm().copied_bundle(&extras);
        call.write_field(intent, &intent_extras_field(), extras);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn write_to_parcel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, parcel, _flags]) = call.args() else {
        return Ok(None);
    };
    export!(call.vm().write_intent(parcel, intent, call.depth() + 1));
    Ok(Some(DexExecutionResult::Void))
}

fn intent_creator(_context: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(
        format!("{INTENT_CREATOR}:CREATOR").into(),
    ))
}

fn create_from_parcel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_creator, parcel]) = call.args() else {
        return Ok(None);
    };
    let intent = export!(call.vm().read_intent(parcel, call.depth() + 1));
    Ok(Some(DexExecutionResult::Value(intent)))
}

fn new_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_creator, DexValue::Int(size)]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .allocate_array("[Landroid/content/Intent;".to_owned(), *size)
        .map(DexExecutionResult::Value))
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

pub(super) fn intent_extras_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mExtras".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
    }
}

pub(super) fn intent_type_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mType".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

pub(super) fn intent_categories_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mCategories".to_owned(),
        type_descriptor: "[Ljava/lang/String;".to_owned(),
    }
}

pub(crate) fn intent_package_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "mPackage".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

fn intent_extras(call: &FrameworkCall<'_>, intent: &DexValue) -> Option<DexValue> {
    call.read_field(intent, &intent_extras_field())
        .filter(|extras| !matches!(extras, DexValue::Null))
}

fn ensure_intent_extras_bundle(call: &mut FrameworkCall<'_>, intent: &DexValue) -> DexValue {
    if let Some(bundle) = intent_extras(call, intent) {
        return bundle;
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
    let bundle = intent_extras(call, intent)?;
    let key = (call.value_identity_key(&bundle), name);
    call.collections().bundle_entries.get(&key).cloned()
}

// cite: frameworks-base Intent.java#getExtras
fn get_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(intent) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        intent_extras(call, intent)
            .map_or(DexValue::Null, |extras| call.vm().copied_bundle(&extras)),
    )))
}

// cite: frameworks-base Intent.java#removeExtra
fn remove_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(extras) = intent_extras(call, intent) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let owner = call.value_identity_key(&extras);
    let is_empty = {
        let mut collections = call.collections_mut();
        if let Some(name) = intent_extra_key(call, name_arg) {
            collections.bundle_entries.remove(&(owner.clone(), name));
        }
        !collections
            .bundle_entries
            .keys()
            .any(|(bundle, _)| *bundle == owner)
    };
    if is_empty {
        call.write_field(intent, &intent_extras_field(), DexValue::Null);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Intent.java#setExtrasClassLoader
fn set_extras_class_loader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, loader]) = call.args() else {
        return Ok(None);
    };
    if let Some(extras) = intent_extras(call, intent) {
        call.write_field(&extras, &bundle_class_loader_field(), loader.clone());
    }
    Ok(Some(DexExecutionResult::Void))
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

// cite: frameworks-base Intent.java#getIntegerArrayListExtra, getStringArrayListExtra, getBundleExtra, getIntArrayExtra, getStringArrayExtra, getParcelableExtra
// cite: frameworks-base BaseBundle.java#getStringArray, getIntArray
fn get_typed_extra(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([intent, name_arg]) = call.args() else {
        return Ok(None);
    };
    let value = read_intent_extra(call, intent, name_arg)
        .filter(|value| {
            call.value_class_descriptor(value).is_some_and(|class| {
                call.vm()
                    .descriptor_matches_type(class, &call.method().proto.return_type)
            })
        })
        .unwrap_or(DexValue::Null);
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
    call.write_field(&intent, &intent_type_field(), mime_type);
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
        call.read_field(receiver, &intent_type_field())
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
