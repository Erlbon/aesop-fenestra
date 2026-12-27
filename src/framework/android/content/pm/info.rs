use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::util::display_metrics::BOOTSTRAP_DISPLAY_DENSITY;
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_FINAL, ACC_PUBLIC,
};

use super::installed_packages_now;
use super::meta_data::build_meta_data_bundle;
use crate::install::InstalledPackageArtifact;

// cite: frameworks-base PackageItemInfo.java#PackageItemInfo
// cite: frameworks-base ComponentInfo.java#ComponentInfo
// cite: frameworks-base ApplicationInfo.java#ApplicationInfo, sourceDir, publicSourceDir, dataDir
// cite: frameworks-base PackageInfo.java#PackageInfo
// cite: frameworks-base ActivityInfo.java#ActivityInfo
// cite: frameworks-base ProviderInfo.java#ProviderInfo
// cite: frameworks-base ServiceInfo.java#ServiceInfo
// cite: frameworks-base ResolveInfo.java#ResolveInfo
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/ResolveInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[InstanceFieldSpec {
            name: "activityInfo",
            type_descriptor: "Landroid/content/pm/ActivityInfo;",
            default: default_null,
            writable: true,
        }],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageItemInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "name",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "packageName",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "metaData",
                type_descriptor: "Landroid/os/Bundle;",
                default: default_null,
                writable: true,
            },
        ],
        methods: &[
            // cite: frameworks-base PackageItemInfo.java#loadXmlMetaData
            MethodSpec {
                name: "loadXmlMetaData",
                proto: "(Landroid/content/pm/PackageManager;Ljava/lang/String;)Landroid/content/res/XmlResourceParser;",
                handler: load_xml_meta_data,
            },
            // cite: frameworks-base PackageItemInfo.java#loadUnbadgedIcon
            MethodSpec {
                name: "loadUnbadgedIcon",
                proto: "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;",
                handler: load_unbadged_icon,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/ComponentInfo;",
        superclass: Some("Landroid/content/pm/PackageItemInfo;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "applicationInfo",
                type_descriptor: "Landroid/content/pm/ApplicationInfo;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "enabled",
                type_descriptor: "Z",
                default: default_one,
                writable: true,
            },
            InstanceFieldSpec {
                name: "exported",
                type_descriptor: "Z",
                default: default_zero,
                writable: true,
            },
        ],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/ApplicationInfo;",
        superclass: Some("Landroid/content/pm/PackageItemInfo;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "sourceDir",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "uid",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "publicSourceDir",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "dataDir",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
        ],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "applicationInfo",
                type_descriptor: "Landroid/content/pm/ApplicationInfo;",
                default: package_info_application_info,
                writable: true,
            },
            InstanceFieldSpec {
                name: "packageName",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "versionCode",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "versionCodeMajor",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "versionName",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "signatures",
                type_descriptor: "[Landroid/content/pm/Signature;",
                default: default_null,
                writable: true,
            },
        ],
        methods: &[
            // cite: frameworks-base PackageInfo.java#getLongVersionCode, composeLongVersionCode
            MethodSpec {
                name: "getLongVersionCode",
                proto: "()J",
                handler: get_long_version_code,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/ActivityInfo;",
        superclass: Some("Landroid/content/pm/ComponentInfo;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "parentActivityName",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "metaData",
                type_descriptor: "Landroid/os/Bundle;",
                default: default_null,
                writable: true,
            },
        ],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/ProviderInfo;",
        superclass: Some("Landroid/content/pm/ComponentInfo;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "authority",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "readPermission",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "writePermission",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "initOrder",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            // cite: frameworks-base ProviderInfo.java#grantUriPermissions
            InstanceFieldSpec {
                name: "grantUriPermissions",
                type_descriptor: "Z",
                default: default_zero,
                writable: true,
            },
        ],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/ServiceInfo;",
        superclass: Some("Landroid/content/pm/ComponentInfo;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[InstanceFieldSpec {
            name: "permission",
            type_descriptor: "Ljava/lang/String;",
            default: default_null,
            writable: true,
        }],
        methods: &[],
    },
];

// cite: frameworks-base PackageInfo.java#getLongVersionCode, composeLongVersionCode
fn get_long_version_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let field = |name: &str| DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageInfo;".to_owned(),
        name: name.to_owned(),
        type_descriptor: "I".to_owned(),
    };
    let int_field = |name: &str| match call.read_field(&receiver, &field(name)) {
        Some(DexValue::Int(value)) => Some(value),
        _ => None,
    };
    let (Some(major), Some(minor)) = (int_field("versionCodeMajor"), int_field("versionCode"))
    else {
        return Ok(None);
    };
    let value = (i64::from(major) << 32) | (i64::from(minor) & 0xffff_ffff);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(value))))
}

fn default_zero(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

// cite: frameworks-base ApplicationPackageManager.java#loadUnbadgedItemIcon
// cite: frameworks-base dimens.xml#app_icon_size
fn load_unbadged_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const APP_ICON_SIZE_DP: f32 = 48.0;
    let package_name_field = DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
        name: "packageName".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    };
    let package_name = call
        .arg(0)
        .and_then(|info| call.read_field(info, &package_name_field))
        .and_then(|name| call.vm().string_text(&name));
    let installed = installed_packages_now(call)
        .into_iter()
        .find(|installed| Some(&installed.package_name) == package_name.as_ref());
    let Some(installed) = installed else {
        return Ok(None);
    };
    let pixels = (APP_ICON_SIZE_DP * BOOTSTRAP_DISPLAY_DENSITY).round() as u32;
    let icon = crate::app_icon::render_launcher_icon(&installed.source_apk, pixels)?;
    Ok(call
        .vm()
        .bitmap_drawable_of_encoded_image(icon.encode_png()?)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base PackageItemInfo.java#loadXmlMetaData
fn load_xml_meta_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _pm, name_arg]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let Some(meta_key) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let meta_field = DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
        name: "metaData".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
    };
    let Some(meta_bundle) = call.read_field(&receiver, &meta_field) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    if matches!(meta_bundle, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let bundle_key = call.value_identity_key(&meta_bundle);
    let res_id = match call
        .collections()
        .bundle_entries
        .get(&(bundle_key, meta_key))
    {
        Some(DexValue::Int(id)) if *id != 0 => *id,
        Some(DexValue::Reference(reference)) => reference
            .strip_prefix("Ljava/lang/Integer;:")
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|&id| id != 0)
            .unwrap_or(0),
        _ => 0,
    };
    if res_id == 0 {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let parser = call
        .vm()
        .resources_get_xml_by_id(res_id)
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(parser)))
}

fn default_one(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(1))
}

fn default_null(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn package_info_application_info(
    _ctx: &FrameworkFieldContext<'_>,
    _object: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Landroid/content/pm/PackageInfo;.applicationInfo:Landroid/content/pm/ApplicationInfo;",
    )))
}

pub(crate) fn write_package_item_fields(
    vm: &dyn FrameworkVm,
    target: &DexValue,
    package_name: &str,
    name: &str,
    meta_data: &[crate::manifest::MetaDataEntry],
    include_meta_data: bool,
) {
    vm.write_stored_instance_field(
        target,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
            name: "name".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
        },
        DexValue::String(Rc::from(name)),
    );
    vm.write_stored_instance_field(
        target,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
            name: "packageName".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
        },
        DexValue::String(Rc::from(package_name)),
    );
    if include_meta_data {
        let bundle = build_meta_data_bundle(vm, meta_data);
        vm.write_stored_instance_field(
            target,
            &DexFieldId {
                class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
                name: "metaData".to_owned(),
                type_descriptor: "Landroid/os/Bundle;".to_owned(),
            },
            bundle,
        );
    }
}

pub(crate) fn build_application_info(vm: &dyn FrameworkVm, include_meta_data: bool) -> DexValue {
    use crate::guest_filesystem::PrivateStorageKind;

    let pkg_name = vm.package_name().unwrap_or("app").to_owned();
    let info = vm.allocate_object("Landroid/content/pm/ApplicationInfo;".to_owned());
    let meta = vm.manifest_application_meta_data().to_vec();
    write_package_item_fields(vm, &info, &pkg_name, &pkg_name, &meta, include_meta_data);
    let (ce_dir, de_dir) = match vm.guest_filesystem() {
        Some(fs) => (
            fs.private_guest_path(PrivateStorageKind::CredentialProtected, ""),
            fs.private_guest_path(PrivateStorageKind::DeviceProtected, ""),
        ),
        None => private_data_directories(&pkg_name),
    };
    write_application_fields(vm, &info, &pkg_name, vm.process_uid(), ce_dir, de_dir);
    info
}

fn private_data_directories(package_name: &str) -> (String, String) {
    (
        format!("/data/user/0/{package_name}"),
        format!("/data/user_de/0/{package_name}"),
    )
}

// cite: frameworks-base ApplicationInfo.java#ApplicationInfo, uid, sourceDir, publicSourceDir, dataDir, credentialProtectedDataDir, deviceProtectedDataDir
fn write_application_fields(
    vm: &dyn FrameworkVm,
    info: &DexValue,
    package_name: &str,
    uid: i32,
    ce_dir: String,
    de_dir: String,
) {
    let source_dir = format!("/data/app/{package_name}/base.apk");
    let texts = [
        ("sourceDir", source_dir.clone()),
        ("publicSourceDir", source_dir),
        ("dataDir", ce_dir.clone()),
        ("credentialProtectedDataDir", ce_dir),
        ("deviceProtectedDataDir", de_dir),
    ];
    let field = |name: &str, type_descriptor: &str| DexFieldId {
        class_descriptor: "Landroid/content/pm/ApplicationInfo;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    };
    vm.write_stored_instance_field(info, &field("uid", "I"), DexValue::Int(uid));
    for (name, value) in texts {
        let value = DexValue::String(value.into());
        vm.write_stored_instance_field(info, &field(name, "Ljava/lang/String;"), value);
    }
}

// cite: frameworks-base PackageManager.java#getApplicationInfo, GET_META_DATA
pub(crate) fn build_installed_application_info(
    vm: &dyn FrameworkVm,
    installed: &InstalledPackageArtifact,
    include_meta_data: bool,
) -> Result<DexValue> {
    let info = vm.allocate_object("Landroid/content/pm/ApplicationInfo;".to_owned());
    let package_name = &installed.package_name;
    let meta_data = if include_meta_data {
        let metadata = crate::package_info::read_apk_metadata(&installed.source_apk)?;
        metadata.manifest.application_meta_data
    } else {
        Vec::new()
    };
    write_package_item_fields(
        vm,
        &info,
        package_name,
        package_name,
        &meta_data,
        include_meta_data,
    );
    let (ce_dir, de_dir) = private_data_directories(package_name);
    let uid = installed.uid.map_or(0, |uid| uid as i32);
    write_application_fields(vm, &info, package_name, uid, ce_dir, de_dir);
    Ok(info)
}

// cite: frameworks-base ProviderInfo.java#ProviderInfo, authority, initOrder, grantUriPermissions
pub(crate) fn build_provider_info(
    vm: &dyn FrameworkVm,
    provider: &crate::manifest::Provider,
) -> DexValue {
    let info = vm.allocate_object("Landroid/content/pm/ProviderInfo;".to_owned());
    let package_name = vm.package_name().unwrap_or_default();
    let (name, meta_data) = (&provider.name, &provider.meta_data);
    write_package_item_fields(vm, &info, package_name, name, meta_data, true);
    let app_info = build_application_info(vm, true);
    vm.write_stored_instance_field(
        &info,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/ComponentInfo;".to_owned(),
            name: "applicationInfo".to_owned(),
            type_descriptor: "Landroid/content/pm/ApplicationInfo;".to_owned(),
        },
        app_info,
    );
    vm.write_stored_instance_field(
        &info,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/ComponentInfo;".to_owned(),
            name: "enabled".to_owned(),
            type_descriptor: "Z".to_owned(),
        },
        DexValue::Int(i32::from(provider.is_enabled())),
    );
    vm.write_stored_instance_field(
        &info,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/ComponentInfo;".to_owned(),
            name: "exported".to_owned(),
            type_descriptor: "Z".to_owned(),
        },
        DexValue::Int(i32::from(provider.exported.unwrap_or(false))),
    );
    let authority = provider
        .authorities
        .as_deref()
        .map(|s| DexValue::String(Rc::from(s)))
        .unwrap_or(DexValue::Null);
    vm.write_stored_instance_field(
        &info,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/ProviderInfo;".to_owned(),
            name: "authority".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
        },
        authority,
    );
    vm.write_stored_instance_field(
        &info,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/ProviderInfo;".to_owned(),
            name: "initOrder".to_owned(),
            type_descriptor: "I".to_owned(),
        },
        DexValue::Int(provider.init_order),
    );
    vm.write_stored_instance_field(
        &info,
        &DexFieldId {
            class_descriptor: "Landroid/content/pm/ProviderInfo;".to_owned(),
            name: "grantUriPermissions".to_owned(),
            type_descriptor: "Z".to_owned(),
        },
        DexValue::Int(i32::from(provider.grant_uri_permissions.unwrap_or(false))),
    );
    info
}
