pub(crate) mod info;
pub(crate) mod installer;
mod meta_data;
pub(crate) mod signature;

use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::content::intent::{
    allocate_component_name, component_name_class_field, component_name_package_field,
    intent_component_field, intent_flags_field, intent_package_field,
};
use crate::framework::android::content::res::impls::bitmap_drawable_resource_id_field;
use crate::framework::android::view::impls::helpers::intent_action_field;
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::install::InstalledPackageArtifact;

use signature::new_signature;

// cite: frameworks-base PackageManager.java#GET_SIGNATURES, GET_SIGNING_CERTIFICATES
const GET_SIGNATURES: i32 = 0x0000_0040;
const GET_SIGNING_CERTIFICATES: i32 = 0x0800_0000;
const INTENT_ACTION_MAIN: &str = "android.intent.action.MAIN";
const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

// cite: frameworks-base FeatureInfo.java#name
const DEVICE_FEATURES: &[&str] = &["android.hardware.touchscreen"];

fn default_null(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn feature_info_name_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/pm/FeatureInfo;".to_owned(),
        name: "name".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

use info::build_installed_application_info;
pub(crate) use info::{build_application_info, build_provider_info};

// cite: frameworks-base PackageManager.java#PackageManager, NameNotFoundException, PackageInfoFlags, GET_META_DATA
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base PackageManager.java#GET_META_DATA, GET_PROVIDERS, GET_SERVICES
            StaticFieldSpec {
                name: "GET_SERVICES",
                type_descriptor: "I",
                value: StaticFieldValue::Int(4),
            },
            StaticFieldSpec {
                name: "GET_PROVIDERS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(8),
            },
            StaticFieldSpec {
                name: "GET_META_DATA",
                type_descriptor: "I",
                value: StaticFieldValue::Int(128),
            },
            // cite: frameworks-base PackageManager.java#COMPONENT_ENABLED_STATE_DEFAULT, COMPONENT_ENABLED_STATE_ENABLED, COMPONENT_ENABLED_STATE_DISABLED, COMPONENT_ENABLED_STATE_DISABLED_USER, DONT_KILL_APP
            StaticFieldSpec {
                name: "COMPONENT_ENABLED_STATE_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "COMPONENT_ENABLED_STATE_ENABLED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "COMPONENT_ENABLED_STATE_DISABLED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "COMPONENT_ENABLED_STATE_DISABLED_USER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
            StaticFieldSpec {
                name: "DONT_KILL_APP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PackageManager.java#isInstantApp
            MethodSpec {
                name: "isInstantApp",
                proto: "()Z",
                handler: is_instant_app,
            },
            // cite: frameworks-base PackageManager.java#hasSystemFeature
            MethodSpec {
                name: "hasSystemFeature",
                proto: "(Ljava/lang/String;)Z",
                handler: has_system_feature,
            },
            MethodSpec {
                name: "getPackageInstaller",
                proto: "()Landroid/content/pm/PackageInstaller;",
                handler: installer::get_package_installer,
            },
            MethodSpec {
                name: "getSystemAvailableFeatures",
                proto: "()[Landroid/content/pm/FeatureInfo;",
                handler: get_system_available_features,
            },
            // cite: frameworks-base ApplicationPackageManager.java#checkPermission
            MethodSpec {
                name: "checkPermission",
                proto: "(Ljava/lang/String;Ljava/lang/String;)I",
                handler: check_permission,
            },
            // cite: frameworks-base PackageManager.java#getActivityInfo
            MethodSpec {
                name: "getActivityInfo",
                proto: "(Landroid/content/ComponentName;I)Landroid/content/pm/ActivityInfo;",
                handler: get_activity_info,
            },
            // cite: frameworks-base PackageManager.java#getReceiverInfo
            MethodSpec {
                name: "getReceiverInfo",
                proto: "(Landroid/content/ComponentName;I)Landroid/content/pm/ActivityInfo;",
                handler: get_receiver_info,
            },
            // cite: frameworks-base PackageManager.java#getServiceInfo
            MethodSpec {
                name: "getServiceInfo",
                proto: "(Landroid/content/ComponentName;I)Landroid/content/pm/ServiceInfo;",
                handler: get_service_info,
            },
            // cite: frameworks-base PackageManager.java#getProviderInfo
            MethodSpec {
                name: "getProviderInfo",
                proto: "(Landroid/content/ComponentName;I)Landroid/content/pm/ProviderInfo;",
                handler: get_provider_info,
            },
            // cite: frameworks-base PackageManager.java#resolveContentProvider
            MethodSpec {
                name: "resolveContentProvider",
                proto: "(Ljava/lang/String;I)Landroid/content/pm/ProviderInfo;",
                handler: resolve_content_provider,
            },
            // cite: frameworks-base PackageManager.java#getApplicationInfo
            MethodSpec {
                name: "getApplicationInfo",
                proto: "(Ljava/lang/String;I)Landroid/content/pm/ApplicationInfo;",
                handler: get_application_info,
            },
            // cite: frameworks-base PackageManager.java#resolveActivity
            MethodSpec {
                name: "resolveActivity",
                proto: "(Landroid/content/Intent;I)Landroid/content/pm/ResolveInfo;",
                handler: resolve_activity,
            },
            // cite: frameworks-base PackageManager.java#resolveService
            MethodSpec {
                name: "resolveService",
                proto: "(Landroid/content/Intent;I)Landroid/content/pm/ResolveInfo;",
                handler: resolve_activity,
            },
            // cite: frameworks-base PackageManager.java#queryIntentServices
            MethodSpec {
                name: "queryIntentServices",
                proto: "(Landroid/content/Intent;I)Ljava/util/List;",
                handler: query_empty_list,
            },
            // cite: frameworks-base PackageManager.java#queryBroadcastReceivers
            MethodSpec {
                name: "queryBroadcastReceivers",
                proto: "(Landroid/content/Intent;I)Ljava/util/List;",
                handler: query_empty_list,
            },
            // cite: frameworks-base PackageManager.java#getPackageInfo
            MethodSpec {
                name: "getPackageInfo",
                proto: "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
                handler: get_package_info,
            },
            MethodSpec {
                name: "getPackageInfo",
                proto: "(Ljava/lang/String;Landroid/content/pm/PackageManager$PackageInfoFlags;)Landroid/content/pm/PackageInfo;",
                handler: get_package_info,
            },
            // cite: frameworks-base PackageManager.java#getInstalledPackages
            MethodSpec {
                name: "getInstalledPackages",
                proto: "(I)Ljava/util/List;",
                handler: get_installed_packages,
            },
            // cite: frameworks-base PackageManager.java#isDefaultApplicationIcon
            MethodSpec {
                name: "isDefaultApplicationIcon",
                proto: "(Landroid/graphics/drawable/Drawable;)Z",
                handler: is_default_application_icon,
            },
            // cite: frameworks-base PackageManager.java#getPackagesForUid
            MethodSpec {
                name: "getPackagesForUid",
                proto: "(I)[Ljava/lang/String;",
                handler: get_packages_for_uid,
            },
            // cite: frameworks-base PackageManager.java#getInstallerPackageName
            MethodSpec {
                name: "getInstallerPackageName",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: return_null,
            },
            // cite: frameworks-base ApplicationPackageManager.java#getInstallSourceInfo
            MethodSpec {
                name: "getInstallSourceInfo",
                proto: "(Ljava/lang/String;)Landroid/content/pm/InstallSourceInfo;",
                handler: get_install_source_info,
            },
            // cite: frameworks-base ApplicationPackageManager.java#getLaunchIntentForPackage
            MethodSpec {
                name: "getLaunchIntentForPackage",
                proto: "(Ljava/lang/String;)Landroid/content/Intent;",
                handler: get_launch_intent_for_package,
            },
            // cite: frameworks-base PackageManager.java#setComponentEnabledSetting
            MethodSpec {
                name: "setComponentEnabledSetting",
                proto: "(Landroid/content/ComponentName;II)V",
                handler: set_component_enabled_setting,
            },
            // cite: frameworks-base PackageManager.java#getComponentEnabledSetting
            MethodSpec {
                name: "getComponentEnabledSetting",
                proto: "(Landroid/content/ComponentName;)I",
                handler: get_component_enabled_setting,
            },
            // cite: frameworks-base PackageManager.java#getApplicationLabel
            MethodSpec {
                name: "getApplicationLabel",
                proto: "(Landroid/content/pm/ApplicationInfo;)Ljava/lang/CharSequence;",
                handler: get_application_label,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/FeatureInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[InstanceFieldSpec {
            name: "name",
            type_descriptor: "Ljava/lang/String;",
            default: default_null,
            writable: true,
        }],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageManager$NameNotFoundException;",
        superclass: Some("Landroid/util/AndroidException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    // cite: frameworks-base InstallSourceInfo.java#InstallSourceInfo
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/InstallSourceInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getInstallingPackageName",
                proto: "()Ljava/lang/String;",
                handler: return_null,
            },
            MethodSpec {
                name: "getInitiatingPackageName",
                proto: "()Ljava/lang/String;",
                handler: return_null,
            },
            MethodSpec {
                name: "getOriginatingPackageName",
                proto: "()Ljava/lang/String;",
                handler: return_null,
            },
            MethodSpec {
                name: "getUpdateOwnerPackageName",
                proto: "()Ljava/lang/String;",
                handler: return_null,
            },
        ],
    },
    // cite: frameworks-base PackageManager.java#PackageInfoFlags, of
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageManager$PackageInfoFlags;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "of",
            proto: "(J)Landroid/content/pm/PackageManager$PackageInfoFlags;",
            handler: package_info_flags_of,
        }],
    },
];

fn component_key(call: &FrameworkCall<'_>, component: &DexValue) -> Option<String> {
    let package = call
        .read_field(component, &component_name_package_field())
        .and_then(|value| call.vm().string_text(&value))?;
    let class = call
        .read_field(component, &component_name_class_field())
        .and_then(|value| call.vm().string_text(&value))?;
    Some(format!("{package}/{class}"))
}

// cite: frameworks-base ApplicationPackageManager.java#setComponentEnabledSetting
fn set_component_enabled_setting(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_pm, component, DexValue::Int(state), DexValue::Int(_flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(key) = component_key(call, component) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    call.app_mut()
        .component_enabled_settings
        .insert(key, *state);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ApplicationPackageManager.java#getComponentEnabledSetting
fn get_component_enabled_setting(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_pm, component]) = call.args() else {
        return Ok(None);
    };
    let Some(key) = component_key(call, component) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    let state = call
        .app()
        .component_enabled_settings
        .get(&key)
        .copied()
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(state)))
}

fn check_permission(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .package_manager_check_permission(invocation)
        .map(DexExecutionResult::Int))
}

fn get_activity_info(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/pm/ActivityInfo;.bootstrap"),
    ))))
}

// cite: frameworks-base PackageManager.java#getServiceInfo, GET_META_DATA
fn get_service_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let services = call.vm().manifest_services().to_vec();
    component_info(call, &services, "Landroid/content/pm/ServiceInfo;")
}

// cite: frameworks-base PackageManager.java#getReceiverInfo, GET_META_DATA
fn get_receiver_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let receivers = call.vm().manifest_receivers().to_vec();
    component_info(call, &receivers, "Landroid/content/pm/ActivityInfo;")
}

fn component_info(
    call: &mut FrameworkCall<'_>,
    components: &[crate::manifest::Service],
    info_class: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some([_pm, component, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let include_meta_data = (*flags & 128) != 0;
    let class_name = call
        .read_field(component, &component_name_class_field())
        .and_then(|value| call.vm().string_text(&value));
    let Some(class_name) = class_name else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let Some(component) = components
        .iter()
        .find(|component| component.name == class_name)
    else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let info = call.alloc_object(info_class);
    info::write_package_item_fields(
        call.vm(),
        &info,
        call.vm().package_name().unwrap_or_default(),
        &component.name,
        &component.meta_data,
        include_meta_data,
    );
    Ok(Some(DexExecutionResult::Value(info)))
}

// cite: frameworks-base PackageManager.java#getProviderInfo, GET_META_DATA
fn get_provider_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_pm, component, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let flags = *flags;
    let class_name = call
        .read_field(component, &component_name_class_field())
        .and_then(|value| call.vm().string_text(&value));
    let Some(class_name) = class_name else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let matched = call
        .vm()
        .manifest_providers()
        .iter()
        .find(|provider| provider.name == class_name)
        .cloned();
    let Some(provider) = matched else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    Ok(Some(DexExecutionResult::Value(provider_info_with_flags(
        call.vm(),
        &provider,
        flags,
    ))))
}

// cite: frameworks-base PackageManager.java#resolveContentProvider, GET_META_DATA
fn resolve_content_provider(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_pm, authority_arg, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let flags = *flags;
    let Some(authority) = call.vm().string_text(authority_arg) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let match_disabled = (flags & 0x200) != 0;
    let matched = call
        .vm()
        .manifest_providers()
        .iter()
        .find(|provider| {
            (match_disabled || provider.is_enabled())
                && provider
                    .authorities
                    .as_deref()
                    .is_some_and(|auths| auths.split(';').any(|entry| entry == authority))
        })
        .cloned();
    let Some(provider) = matched else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    Ok(Some(DexExecutionResult::Value(provider_info_with_flags(
        call.vm(),
        &provider,
        flags,
    ))))
}

fn provider_info_with_flags(
    vm: &dyn crate::framework::vm::FrameworkVm,
    provider: &crate::manifest::Provider,
    flags: i32,
) -> DexValue {
    let info = build_provider_info(vm, provider);
    if (flags & 128) == 0 {
        vm.write_stored_instance_field(
            &info,
            &DexFieldId {
                class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
                name: "metaData".to_owned(),
                type_descriptor: "Landroid/os/Bundle;".to_owned(),
            },
            DexValue::Null,
        );
    }
    info
}

// cite: frameworks-base PackageManager.java#getApplicationInfo, GET_META_DATA
fn get_application_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_pm, pkg_arg, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let include_meta_data = (*flags & 128) != 0;
    let Some(pkg_name) = call.vm().string_text(pkg_arg) else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    if call.vm().package_name() == Some(pkg_name.as_str()) {
        let info = build_application_info(call.vm(), include_meta_data);
        return Ok(Some(DexExecutionResult::Value(info)));
    }
    let installed = installed_packages_now(call)
        .into_iter()
        .find(|artifact| artifact.package_name == pkg_name);
    let Some(installed) = installed else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let info = build_installed_application_info(call.vm(), &installed, include_meta_data)?;
    Ok(Some(DexExecutionResult::Value(info)))
}

// cite: frameworks-base PackageManager.java#isDefaultApplicationIcon
fn is_default_application_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const SYM_DEF_APP_ICON: i32 = 0x0108_0093;
    let source = call
        .arg(1)
        .and_then(|icon| call.read_field(icon, &bitmap_drawable_resource_id_field()));
    Ok(Some(DexExecutionResult::Int(i32::from(
        source == Some(DexValue::Int(SYM_DEF_APP_ICON)),
    ))))
}

// cite: frameworks-base PackageManager.java#resolveActivity
fn resolve_activity(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base ApplicationPackageManager.java#getInstallSourceInfo
fn get_install_source_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(pkg_arg) = call.arg(1) else {
        return Ok(None);
    };
    let pkg_name = call.vm().string_text(pkg_arg);
    let known = pkg_name.is_some_and(|pkg_name| {
        call.vm().package_name() == Some(pkg_name.as_str())
            || installed_packages_now(call)
                .iter()
                .any(|artifact| artifact.package_name == pkg_name)
    });
    Ok(Some(if known {
        DexExecutionResult::Value(call.alloc_object("Landroid/content/pm/InstallSourceInfo;"))
    } else {
        DexExecutionResult::Throw(
            call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;"),
        )
    }))
}

// cite: frameworks-base PackageManager.java#getPackageInfo
fn get_package_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(pkg_arg) = call.arg(1) else {
        return Ok(None);
    };
    let Some(pkg_name) = call.vm().string_text(pkg_arg) else {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let is_own_package = call.vm().package_name() == Some(pkg_name.as_str());
    let installed = installed_packages_now(call)
        .into_iter()
        .find(|artifact| artifact.package_name == pkg_name);
    if !is_own_package && installed.is_none() {
        let ex = call.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let flags = match call.arg(2) {
        Some(DexValue::Int(flags)) => Some(*flags),
        _ => None,
    };
    let Some(flags) = flags.or(is_own_package.then_some(0)) else {
        return Ok(None);
    };
    if flags & GET_SIGNING_CERTIFICATES != 0 {
        return Ok(None);
    }

    let info = call.alloc_object("Landroid/content/pm/PackageInfo;");
    let app_info = match &installed {
        Some(installed) if !is_own_package => {
            build_installed_application_info(call.vm(), installed, flags & 128 != 0)?
        }
        _ => build_application_info(call.vm(), true),
    };
    call.write_field(
        &info,
        &package_info_field("applicationInfo", "Landroid/content/pm/ApplicationInfo;"),
        app_info,
    );
    if let Some(installed) = installed {
        write_installed_package_info(call, &info, &installed, flags)?;
    }
    Ok(Some(DexExecutionResult::Value(info)))
}

fn package_info_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageInfo;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

fn installed_packages_now(call: &mut FrameworkCall<'_>) -> Vec<InstalledPackageArtifact> {
    let session_installed = call.app().session_installed_packages.clone();
    let mut packages: Vec<InstalledPackageArtifact> = call
        .vm()
        .installed_packages()
        .iter()
        .filter(|artifact| {
            !session_installed
                .iter()
                .any(|fresh| fresh.package_name == artifact.package_name)
        })
        .cloned()
        .collect();
    packages.extend(session_installed);
    packages
}

// cite: frameworks-base ApplicationPackageManager.java#getLaunchIntentForPackage
// cite: frameworks-base Intent.java#ACTION_MAIN, FLAG_ACTIVITY_NEW_TASK
fn get_launch_intent_for_package(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(name_arg) = call.arg(1) else {
        return Ok(None);
    };
    let Some(package_name) = call.vm().string_text(name_arg) else {
        return Ok(None);
    };
    if call.vm().package_name() == Some(package_name.as_str()) {
        return Ok(None);
    }
    let Some(installed) = installed_packages_now(call)
        .into_iter()
        .find(|artifact| artifact.package_name == package_name)
    else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let intent = call.alloc_object("Landroid/content/Intent;");
    call.write_field(
        &intent,
        &intent_action_field(),
        DexValue::String(Rc::from(INTENT_ACTION_MAIN)),
    );
    call.write_field(
        &intent,
        &intent_package_field(),
        DexValue::String(Rc::from(package_name.as_str())),
    );
    call.write_field(
        &intent,
        &intent_flags_field(),
        DexValue::Int(FLAG_ACTIVITY_NEW_TASK),
    );
    let component = allocate_component_name(call.vm(), &package_name, &installed.launch_activity);
    call.write_field(&intent, &intent_component_field(), component);
    Ok(Some(DexExecutionResult::Value(intent)))
}

// cite: frameworks-base PackageManager.java#getInstalledPackages
fn get_installed_packages(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(flags)) = call.arg(1) else {
        return Ok(None);
    };
    let flags = *flags;
    let mut infos = Vec::new();
    for installed in installed_packages_now(call) {
        let info = call.alloc_object("Landroid/content/pm/PackageInfo;");
        write_installed_package_info(call, &info, &installed, flags)?;
        infos.push(info);
    }
    let list = call.vm().new_array_list(infos, call.depth())?;
    Ok(Some(DexExecutionResult::Value(list)))
}

fn write_installed_package_info(
    call: &mut FrameworkCall<'_>,
    info: &DexValue,
    installed: &InstalledPackageArtifact,
    flags: i32,
) -> Result<()> {
    call.write_field(
        info,
        &package_info_field("packageName", "Ljava/lang/String;"),
        DexValue::String(Rc::from(installed.package_name.as_str())),
    );
    if let Some(version_name) = &installed.version_name {
        call.write_field(
            info,
            &package_info_field("versionName", "Ljava/lang/String;"),
            DexValue::String(Rc::from(version_name.as_str())),
        );
    }
    if let Some(version_code) = installed
        .version_code
        .as_deref()
        .and_then(|text| text.parse::<i64>().ok())
    {
        call.write_field(
            info,
            &package_info_field("versionCode", "I"),
            DexValue::Int(version_code as i32),
        );
        call.write_field(
            info,
            &package_info_field("versionCodeMajor", "I"),
            DexValue::Int((version_code >> 32) as i32),
        );
    }
    if flags & GET_SIGNATURES != 0 {
        let signer = crate::apk_signature::read_signer(&installed.source_apk)?;
        if let Some(signer) = signer {
            let signature = new_signature(call, &signer.certificate);
            let signatures =
                call.alloc_filled_array("[Landroid/content/pm/Signature;", vec![signature]);
            call.write_field(
                info,
                &package_info_field("signatures", "[Landroid/content/pm/Signature;"),
                signatures,
            );
        }
    }
    Ok(())
}

// cite: frameworks-base PackageManager.java#getPackagesForUid
fn get_packages_for_uid(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(uid)) = call.arg(1) else {
        return Ok(None);
    };
    let uid = *uid;
    let own_name = call.vm().package_name().map(str::to_owned);
    let mut names: Vec<String> = call
        .vm()
        .installed_packages()
        .iter()
        .filter(|artifact| i64::from(uid) == artifact.uid.map_or(-1, i64::from))
        .map(|artifact| artifact.package_name.clone())
        .collect();
    if let Some(own_name) = own_name {
        if !names.contains(&own_name) && call.vm().process_uid() == uid {
            names.push(own_name);
        }
    }
    if names.is_empty() {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let array = call.alloc_filled_array(
        "[Ljava/lang/String;",
        names
            .iter()
            .map(|name| DexValue::String(Rc::from(name.as_str())))
            .collect(),
    );
    Ok(Some(DexExecutionResult::Value(array)))
}

fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn query_empty_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let list = call.vm().new_array_list(Vec::new(), call.depth())?;
    Ok(Some(DexExecutionResult::Value(list)))
}

// cite: frameworks-base PackageManager.java#getSystemAvailableFeatures, hasSystemFeature
fn get_system_available_features(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let infos = DEVICE_FEATURES
        .iter()
        .map(|name| {
            let info = call.alloc_object("Landroid/content/pm/FeatureInfo;");
            call.write_field(
                &info,
                &feature_info_name_field(),
                DexValue::String(Rc::from(*name)),
            );
            info
        })
        .collect();
    let features = call.alloc_filled_array("[Landroid/content/pm/FeatureInfo;", infos);
    Ok(Some(DexExecutionResult::Value(features)))
}

// cite: frameworks-base PackageManager.java#hasSystemFeature
fn is_instant_app(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn has_system_feature(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(name)) = call.arg(1) else {
        return Ok(None);
    };
    let available = DEVICE_FEATURES.contains(&name.as_ref());
    Ok(Some(DexExecutionResult::Int(i32::from(available))))
}

// cite: frameworks-base PackageManager.java#getApplicationLabel
fn get_application_label(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let label = call.vm().bootstrap_process_name();
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        label,
    )))))
}

// cite: frameworks-base PackageManager.java#PackageInfoFlags, of
fn package_info_flags_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let flags = call.alloc_object("Landroid/content/pm/PackageManager$PackageInfoFlags;");
    Ok(Some(DexExecutionResult::Value(flags)))
}
