use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::app::pending_intent::{
    intent_sender_target_field, pending_intent_intent,
};
use crate::framework::android::content::intent::{put_int_extra_value, put_string_extra_value};
use crate::framework::android::view::impls::helpers::{
    intent_action_field, intent_data_uri_field, uri_string_field,
};
use crate::framework::state::InstallerSession;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};
use crate::install;
use crate::prefix::FenestraPrefix;

const STATUS_SUCCESS: i32 = 0;
const STATUS_FAILURE: i32 = 1;
const STATUS_FAILURE_INVALID: i32 = 4;

fn default_int(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_long(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Long(0))
}

fn default_null(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

// cite: frameworks-base PackageInstaller.java#STATUS_SUCCESS, STATUS_FAILURE, STATUS_FAILURE_INVALID, STATUS_PENDING_USER_ACTION, EXTRA_STATUS, EXTRA_STATUS_MESSAGE, EXTRA_PACKAGE_NAME, EXTRA_SESSION_ID
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageInstaller;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "STATUS_SUCCESS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATUS_SUCCESS),
            },
            StaticFieldSpec {
                name: "STATUS_FAILURE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATUS_FAILURE),
            },
            StaticFieldSpec {
                name: "STATUS_FAILURE_INVALID",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATUS_FAILURE_INVALID),
            },
            StaticFieldSpec {
                name: "STATUS_PENDING_USER_ACTION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1),
            },
            StaticFieldSpec {
                name: "EXTRA_STATUS",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("android.content.pm.extra.STATUS"),
            },
            StaticFieldSpec {
                name: "EXTRA_STATUS_MESSAGE",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("android.content.pm.extra.STATUS_MESSAGE"),
            },
            StaticFieldSpec {
                name: "EXTRA_PACKAGE_NAME",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("android.content.pm.extra.PACKAGE_NAME"),
            },
            StaticFieldSpec {
                name: "EXTRA_SESSION_ID",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("android.content.pm.extra.SESSION_ID"),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PackageInstaller.java#createSession, openSession, getMySessions
            MethodSpec {
                name: "createSession",
                proto: "(Landroid/content/pm/PackageInstaller$SessionParams;)I",
                handler: create_session,
            },
            MethodSpec {
                name: "openSession",
                proto: "(I)Landroid/content/pm/PackageInstaller$Session;",
                handler: open_session,
            },
            MethodSpec {
                name: "getMySessions",
                proto: "()Ljava/util/List;",
                handler: get_my_sessions,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageInstaller$SessionParams;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "MODE_FULL_INSTALL",
            type_descriptor: "I",
            value: StaticFieldValue::Int(1),
        }],
        instance_fields: &[
            InstanceFieldSpec {
                name: "mode",
                type_descriptor: "I",
                default: default_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "appPackageName",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "sizeBytes",
                type_descriptor: "J",
                default: default_long,
                writable: true,
            },
            InstanceFieldSpec {
                name: "installLocation",
                type_descriptor: "I",
                default: default_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "installReason",
                type_descriptor: "I",
                default: default_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "requireUserAction",
                type_descriptor: "I",
                default: default_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "packageSource",
                type_descriptor: "I",
                default: default_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "requestUpdateOwnership",
                type_descriptor: "Z",
                default: default_int,
                writable: true,
            },
        ],
        methods: &[
            // cite: frameworks-base PackageInstaller.java#SessionParams, setAppPackageName, setSize, setInstallLocation, setInstallReason, setRequireUserAction, setPackageSource, setRequestUpdateOwnership
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: params_init,
            },
            MethodSpec {
                name: "setAppPackageName",
                proto: "(Ljava/lang/String;)V",
                handler: params_set_app_package_name,
            },
            MethodSpec {
                name: "setSize",
                proto: "(J)V",
                handler: params_set_size,
            },
            MethodSpec {
                name: "setInstallLocation",
                proto: "(I)V",
                handler: params_set_install_location,
            },
            MethodSpec {
                name: "setInstallReason",
                proto: "(I)V",
                handler: params_set_install_reason,
            },
            MethodSpec {
                name: "setRequireUserAction",
                proto: "(I)V",
                handler: params_set_require_user_action,
            },
            MethodSpec {
                name: "setPackageSource",
                proto: "(I)V",
                handler: params_set_package_source,
            },
            MethodSpec {
                name: "setRequestUpdateOwnership",
                proto: "(Z)V",
                handler: params_set_request_update_ownership,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/pm/PackageInstaller$Session;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[InstanceFieldSpec {
            name: "mSessionId",
            type_descriptor: "I",
            default: default_int,
            writable: true,
        }],
        methods: &[
            // cite: frameworks-base PackageInstaller.java#Session, openWrite, fsync, commit, close, abandon
            MethodSpec {
                name: "openWrite",
                proto: "(Ljava/lang/String;JJ)Ljava/io/OutputStream;",
                handler: session_open_write,
            },
            MethodSpec {
                name: "fsync",
                proto: "(Ljava/io/OutputStream;)V",
                handler: session_fsync,
            },
            MethodSpec {
                name: "commit",
                proto: "(Landroid/content/IntentSender;)V",
                handler: session_commit,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: session_close,
            },
            MethodSpec {
                name: "abandon",
                proto: "()V",
                handler: session_abandon,
            },
        ],
    },
];

fn params_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageInstaller$SessionParams;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

fn session_id_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageInstaller$Session;".to_owned(),
        name: "mSessionId".to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn set_params_field(
    call: &mut FrameworkCall<'_>,
    name: &str,
    type_descriptor: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some([params, value]) = call.args() else {
        return Ok(None);
    };
    let (params, value) = (params.clone(), value.clone());
    call.write_field(&params, &params_field(name, type_descriptor), value);
    Ok(Some(DexExecutionResult::Void))
}

fn params_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "mode", "I")
}

fn params_set_app_package_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "appPackageName", "Ljava/lang/String;")
}

fn params_set_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([params, DexValue::Long(size), DexValue::Long(_)]) = call.args() else {
        return Ok(None);
    };
    let (params, size) = (params.clone(), *size);
    call.write_field(
        &params,
        &params_field("sizeBytes", "J"),
        DexValue::Long(size),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn params_set_install_location(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "installLocation", "I")
}

fn params_set_install_reason(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "installReason", "I")
}

fn params_set_require_user_action(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "requireUserAction", "I")
}

fn params_set_package_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "packageSource", "I")
}

fn params_set_request_update_ownership(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_params_field(call, "requestUpdateOwnership", "Z")
}

// cite: frameworks-base PackageInstaller.java#createSession
fn create_session(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if matches!(call.arg(1), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let mut app = call.app_mut();
    let id = app.next_installer_session_id;
    app.next_installer_session_id += 1;
    app.installer_sessions
        .insert(id, InstallerSession::default());
    Ok(Some(DexExecutionResult::Int(id)))
}

// cite: frameworks-base PackageInstaller.java#openSession
fn open_session(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(id)) = call.arg(1).cloned() else {
        return Ok(None);
    };
    if !call.app().installer_sessions.contains_key(&id) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/SecurityException;"),
        )));
    }
    let session = call.alloc_object("Landroid/content/pm/PackageInstaller$Session;");
    call.write_field(&session, &session_id_field(), DexValue::Int(id));
    Ok(Some(DexExecutionResult::Value(session)))
}

// cite: frameworks-base PackageInstaller.java#getMySessions
fn get_my_sessions(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let list = call.vm().call_java_static(
        "Ljava/util/Collections;",
        "emptyList",
        &[],
        "Ljava/util/List;",
        &[],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(list)))
}

fn session_id(call: &FrameworkCall<'_>) -> Option<i32> {
    match call.read_field(call.arg(0)?, &session_id_field())? {
        DexValue::Int(id) => Some(id),
        _ => None,
    }
}

// cite: frameworks-base PackageInstaller.java#openWrite
fn session_open_write(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = session_id(call) else {
        return Ok(None);
    };
    let Some(name) = call.arg(1).and_then(|value| call.vm().string_text(value)) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    if !call.app().installer_sessions.contains_key(&id) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/SecurityException;"),
        )));
    }
    let vm = call.vm();
    let Some(cache_dir) =
        vm.ensure_private_storage_directory(vm.default_private_storage(), "cache")
    else {
        return Ok(None);
    };
    let session_dir = format!("{cache_dir}/install-session-{id}");
    let Some(filesystem) = vm.guest_filesystem() else {
        return Ok(None);
    };
    if let Ok(dir) = filesystem.resolve(
        &session_dir,
        crate::external_storage::ExternalStorageAccess::Write,
        vm.external_storage_policy(),
    ) {
        let _ = dir.mkdir_all();
    }
    let staged_path = format!("{session_dir}/{name}");
    let path = DexValue::String(std::rc::Rc::from(staged_path.as_str()));
    let stream = match vm.try_new_java_object(
        "Ljava/io/FileOutputStream;",
        &["Ljava/lang/String;"],
        &[path],
        call.depth(),
    )? {
        Ok(stream) => stream,
        Err(thrown) => return Ok(Some(thrown)),
    };
    if let Some(session) = call.app_mut().installer_sessions.get_mut(&id) {
        session.staged_guest_path = Some(staged_path);
    }
    Ok(Some(DexExecutionResult::Value(stream)))
}

// cite: frameworks-base PackageInstaller.java#fsync
fn session_fsync(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PackageInstaller.java#close
fn session_close(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PackageInstaller.java#abandon
fn session_abandon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = session_id(call) else {
        return Ok(None);
    };
    call.app_mut().installer_sessions.remove(&id);
    Ok(Some(DexExecutionResult::Void))
}

enum InstallOutcome {
    Installed(String),
    Failed { status: i32, message: String },
}

// cite: frameworks-base PackageInstaller.java#commit
fn session_commit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = session_id(call) else {
        return Ok(None);
    };
    let Some(sender) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let Some(session) = call.app_mut().installer_sessions.remove(&id) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/SecurityException;"),
        )));
    };
    let outcome = match session.staged_guest_path {
        None => InstallOutcome::Failed {
            status: STATUS_FAILURE_INVALID,
            message: "Session contains no APKs".to_owned(),
        },
        Some(path) => {
            let bytes = match call.vm().read_guest_file_bytes(&path) {
                Ok(bytes) => bytes,
                Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
            };
            let installed = FenestraPrefix::default().and_then(|prefix| {
                let app = install::install_apk_bytes(&prefix, &bytes)?;
                let artifacts = install::list_installed(&prefix)?;
                Ok((app, artifacts))
            });
            discard_staged_file(call, &path);
            match installed {
                Ok((app, artifacts)) => {
                    let installed_now = &mut call.app_mut().session_installed_packages;
                    installed_now.retain(|artifact| artifact.package_name != app.package_name);
                    installed_now.extend(
                        artifacts
                            .into_iter()
                            .filter(|artifact| artifact.package_name == app.package_name),
                    );
                    InstallOutcome::Installed(app.package_name)
                }
                Err(error) => InstallOutcome::Failed {
                    status: STATUS_FAILURE,
                    message: error.to_string(),
                },
            }
        }
    };
    let Some(target) = call.read_field(&sender, &intent_sender_target_field()) else {
        return Ok(None);
    };
    let Some(intent) = pending_intent_intent(call, &target) else {
        return Ok(None);
    };
    put_int_extra_value(
        call,
        &intent,
        "android.content.pm.extra.SESSION_ID".to_owned(),
        id,
    );
    match outcome {
        InstallOutcome::Installed(package_name) => {
            let added = package_added_intent(call, &package_name);
            call.vm().post_main_thread_broadcast(added);
            put_int_extra_value(
                call,
                &intent,
                "android.content.pm.extra.STATUS".to_owned(),
                STATUS_SUCCESS,
            );
            put_string_extra_value(
                call,
                &intent,
                "android.content.pm.extra.PACKAGE_NAME".to_owned(),
                DexValue::String(Rc::from(package_name.as_str())),
            );
        }
        InstallOutcome::Failed { status, message } => {
            put_int_extra_value(
                call,
                &intent,
                "android.content.pm.extra.STATUS".to_owned(),
                status,
            );
            put_string_extra_value(
                call,
                &intent,
                "android.content.pm.extra.STATUS_MESSAGE".to_owned(),
                DexValue::String(Rc::from(message.as_str())),
            );
        }
    }
    call.vm().post_main_thread_broadcast(intent);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Intent.java#ACTION_PACKAGE_ADDED
// cite: frameworks-base Uri.java#fromParts
fn package_added_intent(call: &mut FrameworkCall<'_>, package_name: &str) -> DexValue {
    let intent = call.alloc_object("Landroid/content/Intent;");
    call.write_field(
        &intent,
        &intent_action_field(),
        DexValue::String(Rc::from("android.intent.action.PACKAGE_ADDED")),
    );
    let uri = call.alloc_object("Landroid/net/Uri;");
    call.write_field(
        &uri,
        &uri_string_field(),
        DexValue::String(Rc::from(format!("package:{package_name}").as_str())),
    );
    call.write_field(&intent, &intent_data_uri_field(), uri);
    intent
}

fn discard_staged_file(call: &FrameworkCall<'_>, guest_path: &str) {
    let vm = call.vm();
    let Some(filesystem) = vm.guest_filesystem() else {
        return;
    };
    if let Ok(path) = filesystem.resolve(
        guest_path,
        crate::external_storage::ExternalStorageAccess::Write,
        vm.external_storage_policy(),
    ) {
        let _ = path.remove();
    }
}

// cite: frameworks-base PackageManager.java#getPackageInstaller
pub(crate) fn get_package_installer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object("Landroid/content/pm/PackageInstaller;"),
    )))
}
