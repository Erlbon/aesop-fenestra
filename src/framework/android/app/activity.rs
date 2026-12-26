use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::saved_state::{restore_window_state, save_window_state};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

use super::action_bar::{get_action_bar_shared, set_activity_title};

// cite: frameworks-base Activity.java#Activity
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/app/Activity;",
    superclass: Some("Landroid/view/ContextThemeWrapper;"),
    interfaces: &[
        "Landroid/view/LayoutInflater$Factory2;",
        "Landroid/view/Window$Callback;",
        "Landroid/view/KeyEvent$Callback;",
        "Landroid/view/View$OnCreateContextMenuListener;",
        "Landroid/content/ComponentCallbacks2;",
    ],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Activity.java#Activity
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onCreate, onStart, onResume
        MethodSpec {
            name: "onCreate",
            proto: "(Landroid/os/Bundle;)V",
            handler: activity_on_create,
        },
        // cite: frameworks-base Activity.java#setTitle, onTitleChanged
        MethodSpec {
            name: "setTitle",
            proto: "(Ljava/lang/CharSequence;)V",
            handler: set_activity_title,
        },
        MethodSpec {
            name: "setTitle",
            proto: "(I)V",
            handler: set_activity_title,
        },
        // cite: frameworks-base Activity.java#onNewIntent
        MethodSpec {
            name: "onNewIntent",
            proto: "(Landroid/content/Intent;)V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onUserLeaveHint, onSaveInstanceState, onRestoreInstanceState
        MethodSpec {
            name: "onUserLeaveHint",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onSaveInstanceState",
            proto: "(Landroid/os/Bundle;)V",
            handler: activity_on_save_instance_state,
        },
        MethodSpec {
            name: "onRestoreInstanceState",
            proto: "(Landroid/os/Bundle;)V",
            handler: activity_on_restore_instance_state,
        },
        // cite: frameworks-base Activity.java#onRestart
        MethodSpec {
            name: "onRestart",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onStart",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onResume",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onPostResume
        MethodSpec {
            name: "onPostResume",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onPause
        MethodSpec {
            name: "onPause",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onStop
        MethodSpec {
            name: "onStop",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onDestroy
        MethodSpec {
            name: "onDestroy",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onCreateOptionsMenu, onPrepareOptionsMenu, onOptionsItemSelected, onContextItemSelected, onOptionsMenuClosed, onContextMenuClosed
        MethodSpec {
            name: "onCreateOptionsMenu",
            proto: "(Landroid/view/Menu;)Z",
            handler: return_one,
        },
        MethodSpec {
            name: "onPrepareOptionsMenu",
            proto: "(Landroid/view/Menu;)Z",
            handler: return_one,
        },
        MethodSpec {
            name: "onOptionsItemSelected",
            proto: "(Landroid/view/MenuItem;)Z",
            handler: return_zero,
        },
        MethodSpec {
            name: "onContextItemSelected",
            proto: "(Landroid/view/MenuItem;)Z",
            handler: return_zero,
        },
        MethodSpec {
            name: "onOptionsMenuClosed",
            proto: "(Landroid/view/Menu;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onContextMenuClosed",
            proto: "(Landroid/view/Menu;)V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onContentChanged, onCreatePanelView, onCreatePanelMenu, onPreparePanel, onMenuItemSelected, onMenuOpened, onPanelClosed, onWindowAttributesChanged, onWindowFocusChanged, onAttachedToWindow, onDetachedFromWindow
        MethodSpec {
            name: "onContentChanged",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onCreatePanelView",
            proto: "(I)Landroid/view/View;",
            handler: return_null,
        },
        MethodSpec {
            name: "onCreatePanelMenu",
            proto: "(ILandroid/view/Menu;)Z",
            handler: activity_on_create_panel_menu,
        },
        MethodSpec {
            name: "onPreparePanel",
            proto: "(ILandroid/view/View;Landroid/view/Menu;)Z",
            handler: activity_on_prepare_panel,
        },
        MethodSpec {
            name: "onMenuItemSelected",
            proto: "(ILandroid/view/MenuItem;)Z",
            handler: activity_on_menu_item_selected,
        },
        MethodSpec {
            name: "onMenuOpened",
            proto: "(ILandroid/view/Menu;)Z",
            handler: return_one,
        },
        MethodSpec {
            name: "onPanelClosed",
            proto: "(ILandroid/view/Menu;)V",
            handler: activity_on_panel_closed,
        },
        MethodSpec {
            name: "onWindowAttributesChanged",
            proto: "(Landroid/view/WindowManager$LayoutParams;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onWindowFocusChanged",
            proto: "(Z)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onAttachedToWindow",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onDetachedFromWindow",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#invalidateOptionsMenu
        MethodSpec {
            name: "invalidateOptionsMenu",
            proto: "()V",
            handler: invalidate_options_menu,
        },
        // cite: frameworks-base Activity.java#getMenuInflater
        MethodSpec {
            name: "getMenuInflater",
            proto: "()Landroid/view/MenuInflater;",
            handler: get_menu_inflater,
        },
        // cite: frameworks-base Activity.java#getActionBar
        MethodSpec {
            name: "getActionBar",
            proto: "()Landroid/app/ActionBar;",
            handler: get_action_bar_shared,
        },
        MethodSpec {
            name: "getSupportActionBar",
            proto: "()Landroidx/appcompat/app/ActionBar;",
            handler: get_action_bar_shared,
        },
        // cite: frameworks-base Activity.java#recreate
        MethodSpec {
            name: "recreate",
            proto: "()V",
            handler: recreate,
        },
        // cite: frameworks-base Activity.java#setTheme
        MethodSpec {
            name: "setTheme",
            proto: "(I)V",
            handler: set_theme,
        },
        // cite: frameworks-base Activity.java#setRequestedOrientation, getRequestedOrientation
        MethodSpec {
            name: "setRequestedOrientation",
            proto: "(I)V",
            handler: set_requested_orientation,
        },
        MethodSpec {
            name: "getRequestedOrientation",
            proto: "()I",
            handler: get_requested_orientation,
        },
        // cite: frameworks-base Activity.java#setVolumeControlStream, getVolumeControlStream
        MethodSpec {
            name: "setVolumeControlStream",
            proto: "(I)V",
            handler: set_volume_control_stream,
        },
        MethodSpec {
            name: "getVolumeControlStream",
            proto: "()I",
            handler: get_volume_control_stream,
        },
        // cite: frameworks-base Activity.java#setShowWhenLocked, setTurnScreenOn
        MethodSpec {
            name: "setShowWhenLocked",
            proto: "(Z)V",
            handler: set_window_bool,
        },
        MethodSpec {
            name: "setTurnScreenOn",
            proto: "(Z)V",
            handler: set_window_bool,
        },
        // cite: frameworks-base Activity.java#registerActivityLifecycleCallbacks
        MethodSpec {
            name: "registerActivityLifecycleCallbacks",
            proto: "(Landroid/app/Application$ActivityLifecycleCallbacks;)V",
            handler: register_lifecycle_callbacks,
        },
        // cite: frameworks-base Activity.java#getFragmentManager
        MethodSpec {
            name: "getFragmentManager",
            proto: "()Landroid/app/FragmentManager;",
            handler: get_fragment_manager,
        },
        // cite: frameworks-base Activity.java#getWindow
        MethodSpec {
            name: "getWindow",
            proto: "()Landroid/view/Window;",
            handler: get_window,
        },
        // cite: frameworks-base Activity.java#requestWindowFeature
        MethodSpec {
            name: "requestWindowFeature",
            proto: "(I)Z",
            handler: request_window_feature,
        },
        // cite: frameworks-base Activity.java#getWindowManager
        MethodSpec {
            name: "getWindowManager",
            proto: "()Landroid/view/WindowManager;",
            handler: get_window_manager,
        },
        // cite: frameworks-base Activity.java#runOnUiThread
        MethodSpec {
            name: "runOnUiThread",
            proto: "(Ljava/lang/Runnable;)V",
            handler: run_on_ui_thread,
        },
        // cite: frameworks-base Activity.java#setContentView
        MethodSpec {
            name: "setContentView",
            proto: "(Landroid/view/View;)V",
            handler: set_content_view,
        },
        MethodSpec {
            name: "setContentView",
            proto: "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
            handler: set_content_view,
        },
        MethodSpec {
            name: "setContentView",
            proto: "(I)V",
            handler: set_content_view_res_id,
        },
        // cite: frameworks-base Activity.java#findViewById
        MethodSpec {
            name: "findViewById",
            proto: "(I)Landroid/view/View;",
            handler: find_view_by_id,
        },
        // cite: frameworks-base Activity.java#getLayoutInflater
        MethodSpec {
            name: "getLayoutInflater",
            proto: "()Landroid/view/LayoutInflater;",
            handler: get_layout_inflater,
        },
        // cite: frameworks-base Activity.java#getIntent, setIntent
        MethodSpec {
            name: "getIntent",
            proto: "()Landroid/content/Intent;",
            handler: get_intent,
        },
        MethodSpec {
            name: "setIntent",
            proto: "(Landroid/content/Intent;)V",
            handler: set_intent,
        },
        // cite: frameworks-base Activity.java#getApplication
        MethodSpec {
            name: "getApplication",
            proto: "()Landroid/app/Application;",
            handler: get_application,
        },
        // cite: frameworks-base Activity.java#getComponentName
        MethodSpec {
            name: "getComponentName",
            proto: "()Landroid/content/ComponentName;",
            handler: get_component_name,
        },
        // cite: frameworks-base Activity.java#getLocalClassName
        MethodSpec {
            name: "getLocalClassName",
            proto: "()Ljava/lang/String;",
            handler: get_local_class_name,
        },
        // cite: frameworks-base Activity.java#getPreferences
        MethodSpec {
            name: "getPreferences",
            proto: "(I)Landroid/content/SharedPreferences;",
            handler: get_preferences,
        },
        // cite: frameworks-base Activity.java#getOnBackInvokedDispatcher
        MethodSpec {
            name: "getOnBackInvokedDispatcher",
            proto: "()Landroid/window/OnBackInvokedDispatcher;",
            handler: get_on_back_invoked_dispatcher,
        },
        // cite: frameworks-base Activity.java#getResources
        MethodSpec {
            name: "getResources",
            proto: "()Landroid/content/res/Resources;",
            handler: get_resources,
        },
        // cite: frameworks-base Activity.java#getTitle
        MethodSpec {
            name: "getTitle",
            proto: "()Ljava/lang/CharSequence;",
            handler: get_title,
        },
        // cite: frameworks-base Activity.java#getLastNonConfigurationInstance
        MethodSpec {
            name: "getLastNonConfigurationInstance",
            proto: "()Ljava/lang/Object;",
            handler: return_null,
        },
        // cite: frameworks-base Activity.java#isChild
        MethodSpec {
            name: "isChild",
            proto: "()Z",
            handler: return_zero,
        },
        // cite: frameworks-base Activity.java#isFinishing
        MethodSpec {
            name: "isFinishing",
            proto: "()Z",
            handler: is_finishing,
        },
        // cite: frameworks-base Activity.java#isChangingConfigurations
        MethodSpec {
            name: "isChangingConfigurations",
            proto: "()Z",
            handler: is_changing_configurations,
        },
        // cite: frameworks-base Activity.java#onActivityResult
        MethodSpec {
            name: "onActivityResult",
            proto: "(IILandroid/content/Intent;)V",
            handler: noop_void,
        },
        // cite: frameworks-base Activity.java#onBackPressed, onNavigateUp, getParentActivityIntent
        MethodSpec {
            name: "onBackPressed",
            proto: "()V",
            handler: activity_on_back_pressed,
        },
        MethodSpec {
            name: "getParentActivityIntent",
            proto: "()Landroid/content/Intent;",
            handler: activity_get_parent_activity_intent,
        },
        MethodSpec {
            name: "onNavigateUp",
            proto: "()Z",
            handler: activity_on_navigate_up,
        },
        // cite: frameworks-base Activity.java#dispatchKeyEvent, dispatchKeyShortcutEvent, onUserInteraction, onKeyDown, onKeyUp, onKeyLongPress, onKeyMultiple
        MethodSpec {
            name: "dispatchKeyEvent",
            proto: "(Landroid/view/KeyEvent;)Z",
            handler: activity_dispatch_key_event,
        },
        MethodSpec {
            name: "dispatchKeyShortcutEvent",
            proto: "(Landroid/view/KeyEvent;)Z",
            handler: activity_dispatch_key_shortcut_event,
        },
        MethodSpec {
            name: "onUserInteraction",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onKeyDown",
            proto: "(ILandroid/view/KeyEvent;)Z",
            handler: activity_on_key_down,
        },
        MethodSpec {
            name: "onKeyUp",
            proto: "(ILandroid/view/KeyEvent;)Z",
            handler: activity_on_key_up,
        },
        MethodSpec {
            name: "onKeyLongPress",
            proto: "(ILandroid/view/KeyEvent;)Z",
            handler: return_zero,
        },
        MethodSpec {
            name: "onKeyMultiple",
            proto: "(IILandroid/view/KeyEvent;)Z",
            handler: return_zero,
        },
    ],
}];

// cite: frameworks-base Activity.java#onCreate
fn activity_on_create(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.arg(0).cloned() {
        call.vm().dispatch_activity_fragments_state(
            &receiver,
            crate::framework::state::FragmentState::Created,
            call.depth(),
        )?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

pub(crate) fn activity_flag_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: name.to_owned(),
    }
}

fn activity_flag(call: &FrameworkCall<'_>, name: &str) -> Option<DexExecutionResult> {
    let value = call.read_field(call.arg(0)?, &activity_flag_field(name));
    Some(DexExecutionResult::Int(
        (value == Some(DexValue::Int(1))).into(),
    ))
}

fn is_finishing(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(activity_flag(call, "mFinished"))
}

fn is_changing_configurations(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(activity_flag(call, "mChangingConfigurations"))
}

fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn invalidate_options_menu(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_invalidate_options_menu(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_menu_inflater(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object("Landroid/view/MenuInflater;"),
    )))
}

// cite: frameworks-base Activity.java#recreate
fn recreate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm().recreate_activity(invocation);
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

fn set_requested_orientation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .activity_write_requested_orientation(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#setVolumeControlStream
fn set_volume_control_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(stream_type)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "volumeControlStream".to_owned(),
    };
    call.write_field(receiver, &field, DexValue::Int(*stream_type));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#getVolumeControlStream
fn get_volume_control_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "volumeControlStream".to_owned(),
    };
    let stream_type = match call.read_field(receiver, &field) {
        Some(DexValue::Int(v)) => v,
        _ => i32::MIN,
    };
    Ok(Some(DexExecutionResult::Int(stream_type)))
}

fn get_requested_orientation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .activity_read_requested_orientation(invocation)
        .map(DexExecutionResult::Int))
}

fn set_window_bool(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .activity_write_window_bool(invocation, call.method().name.as_str())
        .map(|()| DexExecutionResult::Void))
}

fn register_lifecycle_callbacks(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .register_activity_lifecycle_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#getFragmentManager
fn get_fragment_manager(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.arg(0).cloned() {
        let manager = call.vm().activity_fragment_manager(&receiver, false);
        return Ok(Some(DexExecutionResult::Value(manager)));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/app/FragmentManager;"),
    ))))
}

fn get_window(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .activity_window(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Activity.java#requestWindowFeature
fn request_window_feature(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([activity, DexValue::Int(feature_id)]) = call.args() else {
        return Ok(None);
    };
    let feature_id = *feature_id;
    if !call.value_is_object_like(activity) {
        return Ok(None);
    }
    let window = call.vm().ensure_activity_window_attached(activity);
    Ok(Some(
        crate::framework::android::view::window::request_feature(call, &window, feature_id),
    ))
}

// cite: frameworks-base Activity.java#getWindowManager
fn get_window_manager(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/WindowManagerImpl;:window"),
    ))))
}

fn run_on_ui_thread(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .activity_run_on_ui_thread(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn set_content_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .activity_set_content_view(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_content_view_res_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .record_content_view_argument_at_depth(invocation, 1, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn find_view_by_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_find_view_by_id(invocation)
        .map(DexExecutionResult::Value))
}

fn get_layout_inflater(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/LayoutInflater;.bootstrap"),
    ))))
}

// cite: frameworks-base Activity.java#getIntent, mIntent
fn get_intent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "mIntent".to_owned(),
        type_descriptor: "Landroid/content/Intent;".to_owned(),
    };
    if let Some(receiver) = call.arg(0).cloned() {
        if let Some(intent) = call.read_field(&receiver, &field) {
            return Ok(Some(DexExecutionResult::Value(intent)));
        }
        let intent = call.alloc_object("Landroid/content/Intent;");
        call.write_field(&receiver, &field, intent.clone());
        return Ok(Some(DexExecutionResult::Value(intent)));
    }
    Ok(None)
}

// cite: frameworks-base Activity.java#setIntent, mIntent
fn set_intent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, intent]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let intent = intent.clone();
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "mIntent".to_owned(),
        type_descriptor: "Landroid/content/Intent;".to_owned(),
    };
    call.write_field(&receiver, &field, intent);
    Ok(Some(DexExecutionResult::Void))
}

fn get_application(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().application_value(),
    )))
}

fn get_component_name(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/ComponentName;.bootstrap"),
    ))))
}

fn activity_local_class_name(call: &FrameworkCall<'_>, receiver: &DexValue) -> String {
    let class_name = call
        .value_class_descriptor(receiver)
        .and_then(|d| d.strip_prefix('L'))
        .and_then(|d| d.strip_suffix(';'))
        .map(|d| d.replace('/', "."))
        .unwrap_or_else(|| "Activity".to_owned());
    if let Some(pkg) = call.vm().package_name() {
        let prefix = format!("{pkg}.");
        if let Some(local) = class_name.strip_prefix(&prefix) {
            return local.to_owned();
        }
    }
    class_name
}

// cite: frameworks-base Activity.java#getLocalClassName
fn get_local_class_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let name = activity_local_class_name(call, receiver);
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        name,
    )))))
}

// cite: frameworks-base Activity.java#getPreferences
fn get_preferences(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _mode]) = call.args() else {
        return Ok(None);
    };
    let name = activity_local_class_name(call, receiver);
    Ok(call
        .vm()
        .shared_preferences_reference_for_context(receiver, &name)
        .map(DexExecutionResult::Value))
}

fn get_on_back_invoked_dispatcher(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.args().and_then(|a| a.first()) {
        if call.value_is_object_like(receiver) {
            let key = crate::framework::helpers::map_identity_key(receiver);
            if let Some(window_key) = call
                .vm()
                .framework()
                .window
                .borrow()
                .window_key_for_activity(&key)
            {
                return Ok(Some(DexExecutionResult::Value(
                    crate::framework::android::window::window_back_dispatcher_ref(&window_key),
                )));
            }
        }
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/window/OnBackInvokedDispatcher;.bootstrap"),
    ))))
}

fn activity_on_back_pressed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let _ = crate::input_dispatcher::default_activity_on_back_pressed(call.vm(), call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#getParentActivityIntent
fn activity_get_parent_activity_intent(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let receiver_key = call.value_identity_key(&receiver);
    let activity_desc = call
        .app()
        .activity_stack
        .iter()
        .rev()
        .find(|a| call.value_identity_key(&a.receiver) == receiver_key)
        .map(|a| a.class_descriptor.clone())
        .or_else(|| call.value_class_descriptor(&receiver).map(str::to_owned));
    let parent_name = activity_desc
        .as_deref()
        .and_then(|desc| call.vm().activity_parent_name(desc))
        .map(str::to_owned);
    let Some(parent_name) = parent_name else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let pkg = call.vm().bootstrap_process_name();
    let intent = call.alloc_object("Landroid/content/Intent;");
    let component = crate::framework::android::content::intent::allocate_component_name(
        call.vm(),
        &pkg,
        &parent_name,
    );
    call.write_field(
        &intent,
        &crate::framework::android::content::intent::intent_component_field(),
        component,
    );
    Ok(Some(DexExecutionResult::Value(intent)))
}

fn synthetic_virtual_invocation(arguments: Vec<DexValue>) -> crate::dex_interpreter::DexInvocation {
    crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: Default::default(),
        arguments: arguments.into(),
    }
}

// cite: frameworks-base Activity.java#onNavigateUp
fn activity_on_navigate_up(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let up_intent = if let Some(desc) = call.value_class_descriptor(&receiver).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "getParentActivityIntent".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: "Landroid/content/Intent;".to_owned(),
                parameters: Vec::new(),
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let depth = call.depth();
            match call.vm().execute_method(
                None,
                &resolved,
                Some(std::slice::from_ref(&receiver)),
                depth + 1,
            )? {
                DexExecutionResult::Value(v) => v,
                other => return Ok(Some(other)),
            }
        } else {
            match activity_get_parent_activity_intent(call)? {
                Some(DexExecutionResult::Value(v)) => v,
                _ => DexValue::Null,
            }
        }
    } else {
        DexValue::Null
    };
    if matches!(up_intent, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let finish_invocation = synthetic_virtual_invocation(vec![receiver]);
    call.vm()
        .finish_activity(&finish_invocation, call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Int(1)))
}

fn invoke_activity_virtual_void(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    name: &str,
    parameters: Vec<String>,
    arguments: Vec<DexValue>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(desc) = call.value_class_descriptor(receiver).map(str::to_owned) {
        let shorty = format!("V{}", "L".repeat(parameters.len()));
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: "V".to_owned(),
                parameters,
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let depth = call.depth();
            let res = call
                .vm()
                .execute_method(None, &resolved, Some(&arguments), depth + 1)?;
            return Ok(Some(res));
        }
    }
    Ok(None)
}

// cite: frameworks-base Activity.java#onPanelClosed
fn activity_on_panel_closed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const FEATURE_OPTIONS_PANEL: i32 = 0;
    const FEATURE_CONTEXT_MENU: i32 = 6;
    let Some([receiver, DexValue::Int(feature_id), menu]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let feature_id = *feature_id;
    let menu = menu.clone();
    let target = match feature_id {
        FEATURE_OPTIONS_PANEL => Some("onOptionsMenuClosed"),
        FEATURE_CONTEXT_MENU => Some("onContextMenuClosed"),
        _ => None,
    };
    if let Some(method_name) = target {
        if let Some(res) = invoke_activity_virtual_void(
            call,
            &receiver,
            method_name,
            vec!["Landroid/view/Menu;".to_owned()],
            vec![receiver.clone(), menu],
        )? {
            if !matches!(res, DexExecutionResult::Void) {
                return Ok(Some(res));
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#WINDOW_HIERARCHY_TAG
const WINDOW_HIERARCHY_TAG: &str = "android:viewHierarchyState";

// cite: frameworks-base Activity.java#onSaveInstanceState
fn activity_on_save_instance_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([activity, state]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let depth = call.depth() + 1;
    let window_state = save_window_state(vm, &vm.activity_content_children(activity), depth)?;
    vm.call_java_method(
        state,
        "putBundle",
        &["Ljava/lang/String;", "Landroid/os/Bundle;"],
        "V",
        &[
            DexValue::String(Rc::from(WINDOW_HIERARCHY_TAG)),
            window_state,
        ],
        depth,
    )?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#onRestoreInstanceState
fn activity_on_restore_instance_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([activity, state]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let depth = call.depth() + 1;
    let window_state = vm.call_java_method(
        state,
        "getBundle",
        &["Ljava/lang/String;"],
        "Landroid/os/Bundle;",
        &[DexValue::String(Rc::from(WINDOW_HIERARCHY_TAG))],
        depth,
    )?;
    if window_state != DexValue::Null {
        let content = vm.activity_content_children(activity);
        restore_window_state(vm, &content, &window_state, depth)?;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Activity.java#dispatchKeyEvent
fn activity_dispatch_key_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    use crate::framework::android::view::key_event::read_key_event_data;
    const ACTION_DOWN: i32 = 0;
    const ACTION_UP: i32 = 1;
    let Some([receiver, event]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let event = event.clone();
    if let Some(res) = invoke_activity_virtual_void(
        call,
        &receiver,
        "onUserInteraction",
        Vec::new(),
        vec![receiver.clone()],
    )? {
        if !matches!(res, DexExecutionResult::Void) {
            return Ok(Some(res));
        }
    }
    if matches!(event, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let window = call.vm().ensure_activity_window_attached(&receiver);
    let super_dispatch = crate::dex::DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "superDispatchKeyEvent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/KeyEvent;".to_owned()],
        },
    };
    let super_inv = synthetic_virtual_invocation(vec![window, event.clone()]);
    if let Some(res) = call
        .vm()
        .invoke_builtin_method(&super_dispatch, Some(&super_inv))
    {
        match res {
            DexExecutionResult::Int(0) => {}
            other => return Ok(Some(other)),
        }
    }
    let Some(data) = read_key_event_data(call.vm(), &event) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let callback_name = match data.action {
        ACTION_DOWN => "onKeyDown",
        ACTION_UP => "onKeyUp",
        _ => return Ok(Some(DexExecutionResult::Int(0))),
    };
    let res = invoke_activity_virtual_bool(
        call,
        &receiver,
        callback_name,
        vec!["I".to_owned(), "Landroid/view/KeyEvent;".to_owned()],
        vec![receiver.clone(), DexValue::Int(data.key_code), event],
        0,
    )?;
    Ok(Some(res))
}

// cite: frameworks-base Activity.java#dispatchKeyShortcutEvent
fn activity_dispatch_key_shortcut_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, event]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let event = event.clone();
    if let Some(res) = invoke_activity_virtual_void(
        call,
        &receiver,
        "onUserInteraction",
        Vec::new(),
        vec![receiver.clone()],
    )? {
        if !matches!(res, DexExecutionResult::Void) {
            return Ok(Some(res));
        }
    }
    if matches!(event, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let window = call.vm().ensure_activity_window_attached(&receiver);
    let super_dispatch = crate::dex::DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "superDispatchKeyShortcutEvent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/KeyEvent;".to_owned()],
        },
    };
    let super_inv = synthetic_virtual_invocation(vec![window, event]);
    if let Some(res) = call
        .vm()
        .invoke_builtin_method(&super_dispatch, Some(&super_inv))
    {
        return Ok(Some(res));
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn invoke_activity_virtual_bool(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    name: &str,
    parameters: Vec<String>,
    arguments: Vec<DexValue>,
    default_value: i32,
) -> Result<DexExecutionResult> {
    if let Some(desc) = call.value_class_descriptor(receiver).map(str::to_owned) {
        let shorty = format!("Z{}", "L".repeat(parameters.len()));
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: "Z".to_owned(),
                parameters,
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let depth = call.depth();
            return call
                .vm()
                .execute_method(None, &resolved, Some(&arguments), depth + 1);
        }
    }
    Ok(DexExecutionResult::Int(default_value))
}

enum MenuItemIdOutcome {
    Id(Option<i32>),
    Propagate(DexExecutionResult),
}

fn menu_item_id(call: &mut FrameworkCall<'_>, item: &DexValue) -> Result<MenuItemIdOutcome> {
    if let DexValue::Reference(reference) = item {
        if let Some(item_id) = reference
            .strip_prefix("Landroid/view/MenuItem;:option/")
            .and_then(|id| id.parse::<i32>().ok())
        {
            return Ok(MenuItemIdOutcome::Id(Some(item_id)));
        }
    }
    if let Some(desc) = call.value_class_descriptor(item).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "getItemId".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let depth = call.depth();
            return match call.vm().execute_method(
                None,
                &resolved,
                Some(std::slice::from_ref(item)),
                depth + 1,
            )? {
                DexExecutionResult::Int(item_id) => Ok(MenuItemIdOutcome::Id(Some(item_id))),
                other @ (DexExecutionResult::Throw(_) | DexExecutionResult::Parked(_)) => {
                    Ok(MenuItemIdOutcome::Propagate(other))
                }
                _ => Ok(MenuItemIdOutcome::Id(None)),
            };
        }
    }
    Ok(MenuItemIdOutcome::Id(None))
}

// cite: frameworks-base Activity.java#onCreatePanelMenu
fn activity_on_create_panel_menu(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(feature_id), menu]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let feature_id = *feature_id;
    let menu = menu.clone();
    if feature_id == 0 {
        let result = invoke_activity_virtual_bool(
            call,
            &receiver,
            "onCreateOptionsMenu",
            vec!["Landroid/view/Menu;".to_owned()],
            vec![receiver.clone(), menu],
            1,
        )?;
        return Ok(Some(result));
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base Activity.java#onPreparePanel
fn activity_on_prepare_panel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(feature_id), _view, menu]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let feature_id = *feature_id;
    let menu = menu.clone();
    if feature_id == 0 {
        let result = invoke_activity_virtual_bool(
            call,
            &receiver,
            "onPrepareOptionsMenu",
            vec!["Landroid/view/Menu;".to_owned()],
            vec![receiver.clone(), menu],
            1,
        )?;
        return Ok(Some(result));
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base Activity.java#onMenuItemSelected
fn activity_on_menu_item_selected(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    const FEATURE_OPTIONS_PANEL: i32 = 0;
    const FEATURE_CONTEXT_MENU: i32 = 6;
    const ANDROID_R_ID_HOME: i32 = 0x0102_002c;

    let Some([receiver, DexValue::Int(feature_id), item]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let feature_id = *feature_id;
    let item = item.clone();

    match feature_id {
        FEATURE_OPTIONS_PANEL => {
            let options_result = invoke_activity_virtual_bool(
                call,
                &receiver,
                "onOptionsItemSelected",
                vec!["Landroid/view/MenuItem;".to_owned()],
                vec![receiver.clone(), item.clone()],
                0,
            )?;
            match options_result {
                DexExecutionResult::Int(0) => {}
                other => return Ok(Some(other)),
            }
            let home_as_up = call.app().action_bar_home_as_up;
            if home_as_up {
                let item_id = match menu_item_id(call, &item)? {
                    MenuItemIdOutcome::Id(id) => id,
                    MenuItemIdOutcome::Propagate(res) => return Ok(Some(res)),
                };
                if item_id == Some(ANDROID_R_ID_HOME) {
                    let nav_result = invoke_activity_virtual_bool(
                        call,
                        &receiver,
                        "onNavigateUp",
                        Vec::new(),
                        vec![receiver.clone()],
                        -1,
                    )?;
                    if matches!(nav_result, DexExecutionResult::Int(-1)) {
                        return activity_on_navigate_up(call);
                    }
                    return Ok(Some(nav_result));
                }
            }
            Ok(Some(DexExecutionResult::Int(0)))
        }
        FEATURE_CONTEXT_MENU => {
            let result = invoke_activity_virtual_bool(
                call,
                &receiver,
                "onContextItemSelected",
                vec!["Landroid/view/MenuItem;".to_owned()],
                vec![receiver.clone(), item],
                0,
            )?;
            Ok(Some(result))
        }
        _ => Ok(Some(DexExecutionResult::Int(0))),
    }
}

// cite: frameworks-base Activity.java#onKeyDown
fn activity_on_key_down(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    use crate::framework::android::view::key_event::{
        update_key_event_data, FLAG_START_TRACKING, KEYCODE_BACK,
    };
    let key_code = match call.arg(1) {
        Some(DexValue::Int(code)) => *code,
        _ => return Ok(Some(DexExecutionResult::Int(0))),
    };
    if key_code == KEYCODE_BACK {
        if let Some(event) = call.arg(2).cloned() {
            let _ = update_key_event_data(call.vm(), &event, |d| {
                d.flags |= FLAG_START_TRACKING;
            });
        }
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base Activity.java#onKeyUp
fn activity_on_key_up(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    use crate::framework::android::view::key_event::{
        read_key_event_data, FLAG_CANCELED, FLAG_TRACKING, KEYCODE_BACK,
    };
    let key_code = match call.arg(1) {
        Some(DexValue::Int(code)) => *code,
        _ => return Ok(Some(DexExecutionResult::Int(0))),
    };
    if key_code == KEYCODE_BACK {
        let tracked = call
            .arg(2)
            .and_then(|event| read_key_event_data(call.vm(), event))
            .is_some_and(|d| (d.flags & FLAG_TRACKING) != 0 && (d.flags & FLAG_CANCELED) == 0);
        if tracked {
            let receiver = call.arg(0).cloned();
            if let Some(activity) = receiver {
                if let Some(desc) = call.value_class_descriptor(&activity).map(str::to_owned) {
                    let method = crate::dex::DexMethodId {
                        class_descriptor: desc.clone(),
                        name: "onBackPressed".to_owned(),
                        proto: crate::dex::DexProto {
                            shorty: "V".to_owned(),
                            return_type: "V".to_owned(),
                            parameters: Vec::new(),
                        },
                    };
                    if let Some(resolved) = call
                        .vm()
                        .resolve_exact_method_in_class_hierarchy(&desc, &method)?
                    {
                        let depth = call.depth();
                        let _ = call.vm().execute_method(
                            None,
                            &resolved,
                            Some(&[activity]),
                            depth + 1,
                        )?;
                        return Ok(Some(DexExecutionResult::Int(1)));
                    }
                }
            }
            let _ =
                crate::input_dispatcher::default_activity_on_back_pressed(call.vm(), call.depth())?;
            return Ok(Some(DexExecutionResult::Int(1)));
        }
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn get_resources(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/Resources;.bootstrap"),
    ))))
}

fn get_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let class_descriptor = call
        .arg(0)
        .and_then(|value| call.value_class_descriptor(value));
    let title = match class_descriptor {
        Some(class_descriptor) => match call.vm().resolve_activity_title(class_descriptor) {
            Ok(title) => title.unwrap_or_default(),
            Err(error) => {
                return Ok(Some(DexExecutionResult::Throw(
                    call.vm().resource_not_found_exception(error),
                )));
            }
        },
        None => String::new(),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        title,
    )))))
}
