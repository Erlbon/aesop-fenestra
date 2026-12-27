use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::content::context_storage_impl::context_wrapper_base_field;
use crate::framework::android::media::noop_void;
use crate::framework::prelude::value_class_descriptor;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};
use crate::guest_filesystem::PrivateStorageKind;

// cite: frameworks-base Context.java#Context
// cite: frameworks-base ContextWrapper.java#ContextWrapper
// cite: frameworks-base ClipboardManager.java#ClipboardManager
// cite: frameworks-base ComponentCallbacks.java#ComponentCallbacks
// cite: frameworks-base ComponentCallbacks2.java#ComponentCallbacks2
// cite: frameworks-base DialogInterface.java#DialogInterface, OnClickListener, OnCancelListener, OnDismissListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/DialogInterface;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base DialogInterface.java#dismiss, cancel
            MethodSpec {
                name: "dismiss",
                proto: "()V",
                handler: dialog_interface_dismiss,
            },
            MethodSpec {
                name: "cancel",
                proto: "()V",
                handler: dialog_interface_cancel,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/DialogInterface$OnClickListener;",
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
        descriptor: "Landroid/content/DialogInterface$OnCancelListener;",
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
        descriptor: "Landroid/content/DialogInterface$OnDismissListener;",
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
        descriptor: "Landroid/content/ComponentCallbacks;",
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
        descriptor: "Landroid/content/ComponentCallbacks2;",
        superclass: None,
        interfaces: &["Landroid/content/ComponentCallbacks;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/Context;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Context.java#setTheme
            MethodSpec {
                name: "setTheme",
                proto: "(I)V",
                handler: set_theme,
            },
            // cite: frameworks-base Context.java#getTheme
            MethodSpec {
                name: "getTheme",
                proto: "()Landroid/content/res/Resources$Theme;",
                handler: get_theme,
            },
            // cite: frameworks-base Context.java#getApplicationContext
            MethodSpec {
                name: "getApplicationContext",
                proto: "()Landroid/content/Context;",
                handler: get_application_context,
            },
            // cite: frameworks-base Context.java#getCacheDir
            MethodSpec {
                name: "getCacheDir",
                proto: "()Ljava/io/File;",
                handler: get_cache_dir,
            },
            // cite: frameworks-base ContextImpl.java#deleteFile
            MethodSpec {
                name: "deleteFile",
                proto: "(Ljava/lang/String;)Z",
                handler: delete_file,
            },
            // cite: frameworks-base Context.java#openFileInput
            MethodSpec {
                name: "openFileInput",
                proto: "(Ljava/lang/String;)Ljava/io/FileInputStream;",
                handler: open_file_input,
            },
            // cite: frameworks-base Context.java#getFilesDir
            MethodSpec {
                name: "getFilesDir",
                proto: "()Ljava/io/File;",
                handler: get_files_dir,
            },
            // cite: frameworks-base Context.java#getExternalFilesDirs
            MethodSpec {
                name: "getExternalFilesDirs",
                proto: "(Ljava/lang/String;)[Ljava/io/File;",
                handler: get_external_files_dirs,
            },
            // cite: frameworks-base Context.java#getDataDir
            MethodSpec {
                name: "getDataDir",
                proto: "()Ljava/io/File;",
                handler: get_data_dir,
            },
            // cite: frameworks-base Context.java#getNoBackupFilesDir
            MethodSpec {
                name: "getNoBackupFilesDir",
                proto: "()Ljava/io/File;",
                handler: get_no_backup_files_dir,
            },
            // cite: frameworks-base Context.java#getCodeCacheDir
            MethodSpec {
                name: "getCodeCacheDir",
                proto: "()Ljava/io/File;",
                handler: get_code_cache_dir,
            },
            // cite: frameworks-base ContextImpl.java#getSharedPreferencesPath
            MethodSpec {
                name: "getSharedPreferencesPath",
                proto: "(Ljava/lang/String;)Ljava/io/File;",
                handler: get_shared_preferences_path,
            },
            // cite: frameworks-base Context.java#createDeviceProtectedStorageContext
            MethodSpec {
                name: "createDeviceProtectedStorageContext",
                proto: "()Landroid/content/Context;",
                handler: create_device_protected_storage_context,
            },
            // cite: frameworks-base Context.java#createCredentialProtectedStorageContext
            MethodSpec {
                name: "createCredentialProtectedStorageContext",
                proto: "()Landroid/content/Context;",
                handler: create_credential_protected_storage_context,
            },
            // cite: frameworks-base ContextWrapper.java#isUiContext
            // cite: frameworks-base ContextImpl.java#isUiContext, CONTEXT_TYPE_ACTIVITY
            MethodSpec {
                name: "isUiContext",
                proto: "()Z",
                handler: is_ui_context,
            },
            // cite: frameworks-base ContextWrapper.java#getDisplay
            // cite: frameworks-base ContextImpl.java#getDisplay, isAssociatedWithDisplay
            MethodSpec {
                name: "getDisplay",
                proto: "()Landroid/view/Display;",
                handler: get_display,
            },
            // cite: frameworks-base Context.java#isDeviceProtectedStorage
            MethodSpec {
                name: "isDeviceProtectedStorage",
                proto: "()Z",
                handler: is_device_protected_storage,
            },
            // cite: frameworks-base Context.java#isCredentialProtectedStorage
            MethodSpec {
                name: "isCredentialProtectedStorage",
                proto: "()Z",
                handler: is_credential_protected_storage,
            },
            // cite: frameworks-base Context.java#getDatabasePath
            MethodSpec {
                name: "getDatabasePath",
                proto: "(Ljava/lang/String;)Ljava/io/File;",
                handler: get_database_path,
            },
            // cite: frameworks-base Context.java#registerComponentCallbacks
            MethodSpec {
                name: "registerComponentCallbacks",
                proto: "(Landroid/content/ComponentCallbacks;)V",
                handler: register_component_callbacks,
            },
            // cite: frameworks-base Context.java#unregisterComponentCallbacks
            MethodSpec {
                name: "unregisterComponentCallbacks",
                proto: "(Landroid/content/ComponentCallbacks;)V",
                handler: unregister_component_callbacks,
            },
            // cite: frameworks-base Context.java#unregisterReceiver
            MethodSpec {
                name: "unregisterReceiver",
                proto: "(Landroid/content/BroadcastReceiver;)V",
                handler: super::broadcast::unregister_receiver,
            },
            // cite: frameworks-base Context.java#registerReceiver
            MethodSpec {
                name: "registerReceiver",
                proto: "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;)Landroid/content/Intent;",
                handler: super::broadcast::register_receiver,
            },
            MethodSpec {
                name: "registerReceiver",
                proto: "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;I)Landroid/content/Intent;",
                handler: super::broadcast::register_receiver,
            },
            MethodSpec {
                name: "registerReceiver",
                proto: "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;Ljava/lang/String;Landroid/os/Handler;)Landroid/content/Intent;",
                handler: super::broadcast::register_receiver,
            },
            MethodSpec {
                name: "registerReceiver",
                proto: "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;Ljava/lang/String;Landroid/os/Handler;I)Landroid/content/Intent;",
                handler: super::broadcast::register_receiver,
            },
            // cite: frameworks-base Context.java#getSharedPreferences
            MethodSpec {
                name: "getSharedPreferences",
                proto: "(Ljava/lang/String;I)Landroid/content/SharedPreferences;",
                handler: get_shared_preferences,
            },
            // cite: frameworks-base Context.java#getString
            MethodSpec {
                name: "getString",
                proto: "(I)Ljava/lang/String;",
                handler: get_string,
            },
            MethodSpec {
                name: "getString",
                proto: "(I[Ljava/lang/Object;)Ljava/lang/String;",
                handler: get_formatted_string,
            },
            // cite: frameworks-base Context.java#getText
            MethodSpec {
                name: "getText",
                proto: "(I)Ljava/lang/CharSequence;",
                handler: get_text,
            },
            // cite: frameworks-base Context.java#getDrawable
            MethodSpec {
                name: "getDrawable",
                proto: "(I)Landroid/graphics/drawable/Drawable;",
                handler: get_drawable,
            },
            // cite: frameworks-base Context.java#getColor, getColorStateList
            MethodSpec {
                name: "getColor",
                proto: "(I)I",
                handler: get_color,
            },
            MethodSpec {
                name: "getColorStateList",
                proto: "(I)Landroid/content/res/ColorStateList;",
                handler: get_color_state_list,
            },
            // cite: frameworks-base ContextImpl.java#getMainExecutor
            MethodSpec {
                name: "getMainExecutor",
                proto: "()Ljava/util/concurrent/Executor;",
                handler: get_main_executor,
            },
            // cite: frameworks-base Context.java#getResources
            MethodSpec {
                name: "getResources",
                proto: "()Landroid/content/res/Resources;",
                handler: get_resources,
            },
            // cite: frameworks-base Context.java#isRestricted
            MethodSpec {
                name: "isRestricted",
                proto: "()Z",
                handler: return_zero,
            },
            // cite: frameworks-base Context.java#getDeviceId, DEVICE_ID_DEFAULT
            MethodSpec {
                name: "getDeviceId",
                proto: "()I",
                handler: return_zero,
            },
            // cite: frameworks-base Context.java#registerDeviceIdChangeListener
            MethodSpec {
                name: "registerDeviceIdChangeListener",
                proto: "(Ljava/util/concurrent/Executor;Ljava/util/function/IntConsumer;)V",
                handler: noop_void,
            },
            // cite: frameworks-base Context.java#unregisterDeviceIdChangeListener
            MethodSpec {
                name: "unregisterDeviceIdChangeListener",
                proto: "(Ljava/util/function/IntConsumer;)V",
                handler: noop_void,
            },
            // cite: frameworks-base Context.java#getAssets
            MethodSpec {
                name: "getAssets",
                proto: "()Landroid/content/res/AssetManager;",
                handler: get_assets,
            },
            // cite: frameworks-base Context.java#getContentResolver
            MethodSpec {
                name: "getContentResolver",
                proto: "()Landroid/content/ContentResolver;",
                handler: get_content_resolver,
            },
            // cite: frameworks-base Context.java#getApplicationInfo
            MethodSpec {
                name: "getApplicationInfo",
                proto: "()Landroid/content/pm/ApplicationInfo;",
                handler: get_application_info,
            },
            // cite: frameworks-base Context.java#getSystemService, getSystemServiceName
            MethodSpec {
                name: "getSystemService",
                proto: "(Ljava/lang/String;)Ljava/lang/Object;",
                handler: get_system_service,
            },
            MethodSpec {
                name: "getSystemService",
                proto: "(Ljava/lang/Class;)Ljava/lang/Object;",
                handler: get_system_service_by_class,
            },
            MethodSpec {
                name: "getSystemServiceName",
                proto: "(Ljava/lang/Class;)Ljava/lang/String;",
                handler: get_system_service_name,
            },
            // cite: frameworks-base Context.java#obtainStyledAttributes
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "([I)Landroid/content/res/TypedArray;",
                handler: obtain_styled_attributes,
            },
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "(I[I)Landroid/content/res/TypedArray;",
                handler: obtain_styled_attributes_for_style,
            },
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "(Landroid/util/AttributeSet;[I)Landroid/content/res/TypedArray;",
                handler: obtain_attribute_set_styled_attributes,
            },
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "(Landroid/util/AttributeSet;[III)Landroid/content/res/TypedArray;",
                handler: obtain_attribute_set_styled_attributes,
            },
            // cite: frameworks-base ContextImpl.java#createConfigurationContext
            MethodSpec {
                name: "createConfigurationContext",
                proto: "(Landroid/content/res/Configuration;)Landroid/content/Context;",
                handler: create_configuration_context,
            },
            // cite: frameworks-base Context.java#getPackageName
            MethodSpec {
                name: "getPackageName",
                proto: "()Ljava/lang/String;",
                handler: get_package_name,
            },
            // cite: frameworks-base Context.java#getPackageCodePath
            MethodSpec {
                name: "getPackageCodePath",
                proto: "()Ljava/lang/String;",
                handler: get_package_code_path,
            },
            // cite: frameworks-base ContextImpl.java#checkPermission, checkSelfPermission
            MethodSpec {
                name: "checkPermission",
                proto: "(Ljava/lang/String;II)I",
                handler: check_permission,
            },
            // cite: frameworks-base ContextImpl.java#checkCallingOrSelfPermission
            MethodSpec {
                name: "checkCallingOrSelfPermission",
                proto: "(Ljava/lang/String;)I",
                handler: check_self_permission,
            },
            MethodSpec {
                name: "checkSelfPermission",
                proto: "(Ljava/lang/String;)I",
                handler: check_self_permission,
            },
            // cite: frameworks-base Context.java#getPackageManager
            MethodSpec {
                name: "getPackageManager",
                proto: "()Landroid/content/pm/PackageManager;",
                handler: get_package_manager,
            },
            // cite: frameworks-base ContextImpl.java#getClassLoader
            MethodSpec {
                name: "getClassLoader",
                proto: "()Ljava/lang/ClassLoader;",
                handler: get_class_loader,
            },
            // cite: frameworks-base ContextImpl.java#getAttributionTag
            MethodSpec {
                name: "getAttributionTag",
                proto: "()Ljava/lang/String;",
                handler: get_attribution_tag,
            },
            // cite: frameworks-base Context.java#getMainLooper
            MethodSpec {
                name: "getMainLooper",
                proto: "()Landroid/os/Looper;",
                handler: get_main_looper,
            },
            // cite: frameworks-base ContextImpl.java#bindServiceCommon, unbindService, startService, startForegroundService, stopService
            MethodSpec {
                name: "bindService",
                proto: "(Landroid/content/Intent;Landroid/content/ServiceConnection;I)Z",
                handler: crate::framework::android::app::service::context_bind_service,
            },
            MethodSpec {
                name: "unbindService",
                proto: "(Landroid/content/ServiceConnection;)V",
                handler: crate::framework::android::app::service::context_unbind_service,
            },
            MethodSpec {
                name: "startService",
                proto: "(Landroid/content/Intent;)Landroid/content/ComponentName;",
                handler: crate::framework::android::app::service::context_start_service,
            },
            MethodSpec {
                name: "startForegroundService",
                proto: "(Landroid/content/Intent;)Landroid/content/ComponentName;",
                handler: crate::framework::android::app::service::context_start_service,
            },
            MethodSpec {
                name: "stopService",
                proto: "(Landroid/content/Intent;)Z",
                handler: crate::framework::android::app::service::context_stop_service,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/ContextWrapper;",
        superclass: Some("Landroid/content/Context;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ContextWrapper.java#ContextWrapper
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: context_wrapper_init,
            },
            // cite: frameworks-base ContextWrapper.java#getBaseContext
            MethodSpec {
                name: "getBaseContext",
                proto: "()Landroid/content/Context;",
                handler: get_base_context,
            },
        ],
    },
];

fn dialog_interface_dismiss(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .dialog_dismiss_runtime_view(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn dialog_interface_cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .dialog_cancel_runtime_view(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn set_theme(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .activity_set_theme(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_theme(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .context_get_theme(call.invocation())
        .map(DexExecutionResult::Value))
}

fn get_application_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().application_value(),
    )))
}

fn get_cache_dir(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_private_directory_file(invocation, "cache")
        .map(DexExecutionResult::Value))
}

fn get_files_dir(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_private_directory_file(invocation, "files")
        .map(DexExecutionResult::Value))
}

fn get_no_backup_files_dir(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_private_directory_file(invocation, "no_backup")
        .map(DexExecutionResult::Value))
}

fn get_code_cache_dir(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_private_directory_file(invocation, "code_cache")
        .map(DexExecutionResult::Value))
}

fn get_external_files_dirs(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_external_files_dirs(invocation)
        .map(DexExecutionResult::Value))
}

fn get_data_dir(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_data_dir_file(invocation)
        .map(DexExecutionResult::Value))
}

fn get_shared_preferences_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().context_shared_preferences_path_file(invocation))
}

fn context_receiver<'a>(call: &FrameworkCall<'a>) -> Option<&'a DexValue> {
    let args = call.args()?;
    if args.len() != 1 && args.len() != 2 {
        return None;
    }
    let context = args.first()?;
    call.value_is_object_like(context).then_some(context)
}

fn create_device_protected_storage_context(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(context) = context_receiver(call) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .create_private_storage_context(context, PrivateStorageKind::DeviceProtected)
        .map(DexExecutionResult::Value))
}

fn create_credential_protected_storage_context(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(context) = context_receiver(call) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .create_private_storage_context(context, PrivateStorageKind::CredentialProtected)
        .map(DexExecutionResult::Value))
}

fn wraps_an_activity(call: &FrameworkCall<'_>) -> bool {
    let mut context = context_receiver(call).cloned();
    while let Some(class) = context.as_ref().and_then(value_class_descriptor) {
        if call.vm().is_activity_class(class) {
            return true;
        }
        context = context.and_then(|wrapper| {
            call.vm()
                .read_stored_instance_field(&wrapper, &context_wrapper_base_field())
        });
    }
    false
}

fn is_ui_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(i32::from(wraps_an_activity(
        call,
    )))))
}

fn get_display(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if !wraps_an_activity(call) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/UnsupportedOperationException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        "Landroid/view/Display;.bootstrap".into(),
    ))))
}

fn is_device_protected_storage(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(context) = context_receiver(call) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_is_private_storage(context, PrivateStorageKind::DeviceProtected)
        .map(DexExecutionResult::Int))
}

fn is_credential_protected_storage(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(context) = context_receiver(call) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_is_private_storage(context, PrivateStorageKind::CredentialProtected)
        .map(DexExecutionResult::Int))
}

fn delete_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().context_delete_file(invocation))
}

fn open_file_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm().context_open_file_input(invocation, call.depth())
}

fn get_database_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().context_database_path_file(invocation))
}

fn register_component_callbacks(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }

    let context_key = call.value_identity_key(&args[0]);
    let callback = args[1].clone();
    let callback_key = call.value_identity_key(&callback);
    let mut app = call.app_mut();
    let callbacks = app.component_callbacks.entry(context_key).or_default();

    if !callbacks
        .iter()
        .any(|registered| call.value_identity_key(registered) == callback_key)
    {
        callbacks.push(callback);
    }

    Ok(Some(DexExecutionResult::Void))
}

fn unregister_component_callbacks(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }

    let context_key = call.value_identity_key(&args[0]);
    let callback_key = call.value_identity_key(&args[1]);
    let mut app = call.app_mut();
    let Some(callbacks) = app.component_callbacks.get_mut(&context_key) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    callbacks.retain(|callback| call.value_identity_key(callback) != callback_key);
    if callbacks.is_empty() {
        app.component_callbacks.remove(&context_key);
    }

    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ContextImpl.java#getSharedPreferencesPath, makeFilename
fn get_shared_preferences(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(
        invocation.arguments.get(1),
        Some(DexValue::String(name)) if name.contains('/')
    ) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(call
        .vm()
        .shared_preferences_reference(invocation)
        .map(DexExecutionResult::Value))
}

fn get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().context_string_resource(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "string"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_formatted_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call
        .vm()
        .context_formatted_string_resource(invocation, call.depth() + 1)
    {
        Ok(Some(result)) => Ok(Some(result)),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "string"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().context_string_resource(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_for_request(invocation, "text"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(resource_id) = args[1] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.vm().drawable_resource_value(resource_id as u32),
    )))
}

fn get_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_color(invocation) {
        Ok(Some(result)) => Ok(Some(result)),
        Ok(None) => Ok(None),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

// cite: frameworks-base Context.java#getColorStateList
fn get_color_state_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let color = match call.vm().resources_get_color(invocation) {
        Ok(Some(DexExecutionResult::Int(color))) => color,
        Ok(Some(DexExecutionResult::Throw(exc))) => {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
        Ok(Some(_)) | Ok(None) => return Ok(None),
        Err(error) => {
            return Ok(Some(DexExecutionResult::Throw(
                call.vm().resource_not_found_exception(error),
            )));
        }
    };
    let csl_invocation = crate::dex_interpreter::DexInvocation {
        arguments: smallvec::smallvec![DexValue::Int(color)],
        ..invocation.clone()
    };
    Ok(call
        .vm()
        .color_state_list_value_of(&csl_invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base ActivityThread.java#mExecutor, getExecutor
fn get_main_executor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let vm = call.vm();
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/app/ActivityThread;".to_owned(),
        name: "mExecutor".to_owned(),
        type_descriptor: "Ljava/util/concurrent/Executor;".to_owned(),
    };
    if let Some(executor) = vm.read_stored_static_field(&field) {
        return Ok(Some(DexExecutionResult::Value(executor)));
    }
    let looper = DexValue::Reference(Rc::from("Landroid/os/Looper;:main"));
    let handler = vm.create_handler_for_looper(looper);
    let executor = vm.new_java_object(
        "Landroid/os/HandlerExecutor;",
        &["Landroid/os/Handler;"],
        &[handler],
        call.depth(),
    )?;
    vm.write_static_field(&field, executor.clone());
    Ok(Some(DexExecutionResult::Value(executor)))
}

fn get_resources(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/Resources;.bootstrap"),
    ))))
}

// cite: frameworks-base Context.java#getAssets
fn get_assets(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/AssetManager;.bootstrap"),
    ))))
}

fn get_content_resolver(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/ContentResolver;.bootstrap"),
    ))))
}

// cite: frameworks-base ContextImpl.java#getApplicationInfo
fn get_application_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let info = crate::framework::android::content::pm::build_application_info(call.vm(), true);
    Ok(Some(DexExecutionResult::Value(info)))
}

fn get_system_service(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_system_service_for_name(invocation)
        .map(DexExecutionResult::Value))
}

fn get_system_service_by_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_system_service_for_class(invocation)
        .map(DexExecutionResult::Value))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base Context.java#getSystemServiceName
fn get_system_service_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, class_value]) = call.args() else {
        return Ok(None);
    };
    let Some(class_descriptor) =
        crate::framework::prelude::class_reference_descriptor_from_value(class_value)
    else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let name = crate::framework::android::content::res::impls::system_service_name_for_class(
        class_descriptor,
    );
    Ok(Some(DexExecutionResult::Value(match name {
        Some(service_name) => DexValue::String(Rc::from(service_name)),
        None => DexValue::Null,
    })))
}

fn obtain_styled_attributes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_obtain_styled_attributes(invocation)
        .map(DexExecutionResult::Value))
}

fn obtain_styled_attributes_for_style(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_obtain_styled_attributes_for_style(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Context.java#obtainStyledAttributes
// cite: frameworks-base Resources.java#obtainStyledAttributes
pub(crate) fn obtain_attribute_set_styled_attributes(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 3 | 5) {
        return Ok(None);
    }
    if !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    match &args[1] {
        DexValue::Null | DexValue::Int(0) | DexValue::Object(_) | DexValue::Reference(_) => {}
        _ => return Ok(None),
    }
    if !call.value_is_object_like(&args[2]) {
        return Ok(None);
    }
    let (def_style_attr, def_style_res, has_def_style_args) = if args.len() == 5 {
        let (DexValue::Int(attr), DexValue::Int(res)) = (&args[3], &args[4]) else {
            return Ok(None);
        };
        (*attr, *res, true)
    } else {
        (0, 0, false)
    };
    let receiver = args[0].clone();
    let attrs = args[1].clone();
    let styleable = args[2].clone();
    Ok(call
        .vm()
        .obtain_attribute_set_styled_attributes(
            &receiver,
            &attrs,
            &styleable,
            def_style_attr,
            def_style_res,
            has_def_style_args,
        )
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base ContextImpl.java#createConfigurationContext
fn create_configuration_context(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, override_config]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let (receiver, override_config) = (receiver.clone(), override_config.clone());
    if matches!(override_config, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let ui_mode_field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/content/res/Configuration;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "uiMode".to_owned(),
    };
    if let Some(DexValue::Int(ui_mode)) = call.read_field(&override_config, &ui_mode_field) {
        if (ui_mode & 0x30) != 0 {
            let mut resources = call.resources_mut();
            let base = resources
                .current_ui_mode
                .unwrap_or_else(|| call.vm().config().android_configuration_ui_mode());
            resources.current_ui_mode = Some((base & !0x30) | (ui_mode & 0x30));
            resources.explicit_ui_mode_override = true;
            drop(resources);
            call.vm().write_bootstrap_configuration_fields();
        }
    }
    let wrapped = call.alloc_object("Landroid/view/ContextThemeWrapper;");
    call.write_field(
        &wrapped,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/content/ContextWrapper;".to_owned(),
            type_descriptor: "Landroid/content/Context;".to_owned(),
            name: "mBase".to_owned(),
        },
        receiver,
    );
    call.write_field(
        &wrapped,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/view/ContextThemeWrapper;".to_owned(),
            type_descriptor: "Landroid/content/res/Configuration;".to_owned(),
            name: "mOverrideConfiguration".to_owned(),
        },
        override_config,
    );
    Ok(Some(DexExecutionResult::Value(wrapped)))
}

fn get_package_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        call.vm().bootstrap_process_name(),
    )))))
}

// cite: frameworks-base ContextImpl.java#getPackageCodePath
fn get_package_code_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let pkg = call.vm().bootstrap_process_name();
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        format!("/data/app/{pkg}/base.apk"),
    )))))
}

// cite: frameworks-base ContextWrapper.java#ContextWrapper
fn context_wrapper_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, base]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let base = base.clone();
    call.write_field(
        &receiver,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/content/ContextWrapper;".to_owned(),
            name: "mBase".to_owned(),
            type_descriptor: "Landroid/content/Context;".to_owned(),
        },
        base,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn check_permission(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_check_permission(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base ContextImpl.java#checkSelfPermission
fn check_self_permission(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(invocation.arguments.get(1), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(call
        .vm()
        .context_check_self_permission(invocation)
        .map(DexExecutionResult::Int))
}

fn get_package_manager(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/pm/PackageManager;.bootstrap"),
    ))))
}

fn get_attribution_tag(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn get_class_loader(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljava/lang/ClassLoader;.app"),
    ))))
}

fn get_main_looper(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/os/Looper;:main"),
    ))))
}

fn get_base_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .context_wrapper_base_context(invocation)
        .map(DexExecutionResult::Value))
}
