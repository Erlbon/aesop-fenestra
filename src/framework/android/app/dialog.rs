use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::android::app::impls::dialog_created_field;
use crate::framework::android::view::saved_state::{restore_window_state, save_window_state};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base Dialog.java#Dialog
// cite: frameworks-base AlertDialog.java#AlertDialog, Builder
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/app/Dialog;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Landroid/content/DialogInterface;",
            "Landroid/view/Window$Callback;",
        ],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Dialog.java#Dialog
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;I)V",
            handler: init_themed,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;)V",
            handler: init_default_theme,
        },
        // cite: frameworks-base Dialog.java#onCreate, onStart, onStop
        MethodSpec {
            name: "onCreate",
            proto: "(Landroid/os/Bundle;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onStart",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "onStop",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base Dialog.java#getContext, getWindow
        MethodSpec {
            name: "getContext",
            proto: "()Landroid/content/Context;",
            handler: get_context,
        },
        MethodSpec {
            name: "getWindow",
            proto: "()Landroid/view/Window;",
            handler: get_window,
        },
        // cite: frameworks-base Dialog.java#setTitle, setOwnerActivity, create, setVolumeControlStream
        MethodSpec {
            name: "setTitle",
            proto: "(Ljava/lang/CharSequence;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "setTitle",
            proto: "(I)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "setOwnerActivity",
            proto: "(Landroid/app/Activity;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "create",
            proto: "()V",
            handler: noop_void,
        },
        MethodSpec {
            name: "setVolumeControlStream",
            proto: "(I)V",
            handler: noop_void,
        },
        // cite: frameworks-base Dialog.java#setContentView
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
        // cite: frameworks-base Dialog.java#findViewById
        MethodSpec {
            name: "findViewById",
            proto: "(I)Landroid/view/View;",
            handler: find_view_by_id,
        },
        // cite: frameworks-base Dialog.java#requestWindowFeature
        MethodSpec {
            name: "requestWindowFeature",
            proto: "(I)Z",
            handler: return_one,
        },
        // cite: frameworks-base Dialog.java#setCancelable, setCanceledOnTouchOutside, setOnCancelListener, setOnDismissListener
        MethodSpec {
            name: "setCancelable",
            proto: "(Z)V",
            handler: set_cancelable,
        },
        MethodSpec {
            name: "setCanceledOnTouchOutside",
            proto: "(Z)V",
            handler: set_canceled_on_touch_outside,
        },
        MethodSpec {
            name: "setOnCancelListener",
            proto: "(Landroid/content/DialogInterface$OnCancelListener;)V",
            handler: set_on_cancel_listener,
        },
        MethodSpec {
            name: "setOnDismissListener",
            proto: "(Landroid/content/DialogInterface$OnDismissListener;)V",
            handler: set_on_dismiss_listener,
        },
        // cite: frameworks-base Dialog.java#show, dismiss, cancel, isShowing, onWindowAttributesChanged, getOnBackInvokedDispatcher, onBackPressed
        MethodSpec {
            name: "show",
            proto: "()V",
            handler: show,
        },
        MethodSpec {
            name: "dismiss",
            proto: "()V",
            handler: dismiss,
        },
        MethodSpec {
            name: "cancel",
            proto: "()V",
            handler: cancel,
        },
        MethodSpec {
            name: "onBackPressed",
            proto: "()V",
            handler: on_back_pressed,
        },
        MethodSpec {
            name: "isShowing",
            proto: "()Z",
            handler: is_showing,
        },
        // cite: frameworks-base Dialog.java#hide, onSaveInstanceState, onRestoreInstanceState
        MethodSpec {
            name: "hide",
            proto: "()V",
            handler: hide,
        },
        MethodSpec {
            name: "onSaveInstanceState",
            proto: "()Landroid/os/Bundle;",
            handler: on_save_instance_state,
        },
        MethodSpec {
            name: "onRestoreInstanceState",
            proto: "(Landroid/os/Bundle;)V",
            handler: on_restore_instance_state,
        },
        MethodSpec {
            name: "onWindowAttributesChanged",
            proto: "(Landroid/view/WindowManager$LayoutParams;)V",
            handler: on_window_attributes_changed,
        },
            MethodSpec {
                name: "getOnBackInvokedDispatcher",
                proto: "()Landroid/window/OnBackInvokedDispatcher;",
                handler: get_on_back_invoked_dispatcher,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/AlertDialog;",
        superclass: Some("Landroid/app/Dialog;"),
        interfaces: &["Landroid/content/DialogInterface;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AlertDialog.java#AlertDialog
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: init_default_theme,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;I)V",
                handler: init_themed,
            },
            // cite: frameworks-base AlertDialog.java#setMessage, setView
            MethodSpec {
                name: "setMessage",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setView",
                proto: "(Landroid/view/View;)V",
                handler: set_content_view,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/AlertDialog$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AlertDialog.java#Builder
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: builder_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;I)V",
                handler: builder_init,
            },
            // cite: frameworks-base AlertDialog.java#setTitle, setMessage, setPositiveButton, setNegativeButton, setNeutralButton, setCancelable, setOnCancelListener, setOnDismissListener, setView, create, show
            MethodSpec {
                name: "setTitle",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_title,
            },
            MethodSpec {
                name: "setTitle",
                proto: "(I)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_title_res,
            },
            MethodSpec {
                name: "setMessage",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_message,
            },
            MethodSpec {
                name: "setMessage",
                proto: "(I)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_message_res,
            },
            MethodSpec {
                name: "setPositiveButton",
                proto: "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_positive_button,
            },
            MethodSpec {
                name: "setPositiveButton",
                proto: "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_positive_button_res,
            },
            MethodSpec {
                name: "setNegativeButton",
                proto: "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_negative_button,
            },
            MethodSpec {
                name: "setNegativeButton",
                proto: "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_negative_button_res,
            },
            MethodSpec {
                name: "setNeutralButton",
                proto: "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_neutral_button,
            },
            MethodSpec {
                name: "setNeutralButton",
                proto: "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_neutral_button_res,
            },
            MethodSpec {
                name: "setCancelable",
                proto: "(Z)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_cancelable,
            },
            MethodSpec {
                name: "setOnCancelListener",
                proto: "(Landroid/content/DialogInterface$OnCancelListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_on_cancel_listener,
            },
            MethodSpec {
                name: "setOnDismissListener",
                proto: "(Landroid/content/DialogInterface$OnDismissListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_on_dismiss_listener,
            },
            MethodSpec {
                name: "setView",
                proto: "(Landroid/view/View;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_view,
            },
            // cite: frameworks-base AlertDialog.java#setIcon
            MethodSpec {
                name: "setIcon",
                proto: "(I)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_icon,
            },
            // cite: frameworks-base AlertDialog.java#setAdapter
            MethodSpec {
                name: "setAdapter",
                proto: "(Landroid/widget/ListAdapter;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;",
                handler: builder_set_adapter,
            },
            MethodSpec {
                name: "create",
                proto: "()Landroid/app/AlertDialog;",
                handler: builder_create,
            },
            MethodSpec {
                name: "show",
                proto: "()Landroid/app/AlertDialog;",
                handler: builder_show,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn init_themed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .dialog_init(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_default_theme(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 2 {
        return Ok(None);
    }
    let themed = DexInvocation {
        arguments: smallvec::smallvec![
            invocation.arguments[0].clone(),
            invocation.arguments[1].clone(),
            DexValue::Int(0),
        ],
        ..invocation.clone()
    };
    Ok(call
        .vm()
        .dialog_init(&themed)
        .map(|()| DexExecutionResult::Void))
}

fn get_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .dialog_context(invocation)
        .map(DexExecutionResult::Value))
}

fn get_window(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .dialog_window(invocation)
        .map(DexExecutionResult::Value))
}

fn set_content_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_dialog_content_view(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_content_view_res_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .dialog_set_content_view_by_resource(invocation, call.depth())?
        .map(|()| DexExecutionResult::Void))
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

fn set_cancelable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_dialog_cancelable(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_canceled_on_touch_outside(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_dialog_canceled_on_touch_outside(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_cancel_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_dialog_on_cancel_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_dismiss_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_dialog_on_dismiss_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn show(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .dialog_show_runtime_view(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn dismiss(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .dialog_dismiss_runtime_view(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    call.vm()
        .dialog_cancel_runtime_view(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn on_window_attributes_changed(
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
    let dialog_key = call.value_identity_key(&args[0]);
    let params = crate::window_manager::read_layout_params_from_vm(call.vm(), &args[1]);
    call.vm()
        .framework()
        .window
        .borrow_mut()
        .update_window_layout(&dialog_key, params, None);
    Ok(Some(DexExecutionResult::Void))
}

fn hide(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([dialog]) = call.args() else {
        return Ok(None);
    };
    call.vm().hide_dialog(dialog);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Dialog.java#DIALOG_SHOWING_TAG, DIALOG_HIERARCHY_TAG
const DIALOG_SHOWING_TAG: &str = "android:dialogShowing";
const DIALOG_HIERARCHY_TAG: &str = "android:dialogHierarchy";

fn dialog_was_created(call: &FrameworkCall<'_>, dialog: &DexValue) -> bool {
    call.read_field(dialog, &dialog_created_field()) == Some(DexValue::Int(1))
}

fn dialog_content(call: &FrameworkCall<'_>) -> Vec<DexValue> {
    call.arg(0)
        .and_then(|dialog| call.vm().dialog_stored_content_view(dialog))
        .into_iter()
        .collect()
}

// cite: frameworks-base Dialog.java#onSaveInstanceState
fn on_save_instance_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([dialog]), Some(invocation)) = (call.args(), call.invocation()) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth() + 1);
    let bundle = vm.new_java_object("Landroid/os/Bundle;", &[], &[], depth)?;
    let showing = vm.dialog_is_showing(invocation).unwrap_or(0);
    vm.call_java_method(
        &bundle,
        "putBoolean",
        &["Ljava/lang/String;", "Z"],
        "V",
        &[
            DexValue::String(Rc::from(DIALOG_SHOWING_TAG)),
            DexValue::Int(showing),
        ],
        depth,
    )?;
    if dialog_was_created(call, dialog) {
        let hierarchy = save_window_state(vm, &dialog_content(call), depth)?;
        vm.call_java_method(
            &bundle,
            "putBundle",
            &["Ljava/lang/String;", "Landroid/os/Bundle;"],
            "V",
            &[DexValue::String(Rc::from(DIALOG_HIERARCHY_TAG)), hierarchy],
            depth,
        )?;
    }
    Ok(Some(DexExecutionResult::Value(bundle)))
}

// cite: frameworks-base Dialog.java#onRestoreInstanceState, dispatchOnCreate
fn on_restore_instance_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([dialog, bundle]) = call.args() else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth() + 1);
    let hierarchy = vm.call_java_method(
        bundle,
        "getBundle",
        &["Ljava/lang/String;"],
        "Landroid/os/Bundle;",
        &[DexValue::String(Rc::from(DIALOG_HIERARCHY_TAG))],
        depth,
    )?;
    if hierarchy == DexValue::Null {
        return Ok(Some(DexExecutionResult::Void));
    }
    if !dialog_was_created(call, dialog) {
        call.write_field(dialog, &dialog_created_field(), DexValue::Int(1));
        let saved = std::slice::from_ref(bundle);
        vm.call_java_method(
            dialog,
            "onCreate",
            &["Landroid/os/Bundle;"],
            "V",
            saved,
            depth,
        )?;
    }
    restore_window_state(vm, &dialog_content(call), &hierarchy, depth)?;
    let showing = vm.call_java_method(
        bundle,
        "getBoolean",
        &["Ljava/lang/String;"],
        "Z",
        &[DexValue::String(Rc::from(DIALOG_SHOWING_TAG))],
        depth,
    )?;
    if showing == DexValue::Int(1) {
        vm.call_java_method(dialog, "show", &[], "V", &[], depth)?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn is_showing(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .dialog_is_showing(invocation)
        .map(DexExecutionResult::Int))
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
                .window_key_for_dialog(&key)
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

fn on_back_pressed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if let Some(dialog) = invocation.arguments.first() {
        let key = crate::framework::helpers::map_identity_key(dialog);
        let cancelable = call
            .vm()
            .framework()
            .window
            .borrow()
            .windows
            .iter()
            .rev()
            .find(|w| {
                w.dialog_obj
                    .as_ref()
                    .is_some_and(|d| crate::framework::helpers::map_identity_key(d) == key)
            })
            .map(|w| w.cancelable)
            .unwrap_or(true);
        if cancelable {
            call.vm()
                .dialog_cancel_runtime_view(invocation, call.depth())?;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn builder_field(name: &str, ty: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/AlertDialog$Builder;".to_owned(),
        type_descriptor: ty.to_owned(),
        name: name.to_owned(),
    }
}

fn alert_controller_field(name: &str, ty: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Lcom/android/internal/app/AlertController;".to_owned(),
        type_descriptor: ty.to_owned(),
        name: name.to_owned(),
    }
}

fn builder_resolve_string_arg(call: &FrameworkCall<'_>, idx: usize) -> Option<DexValue> {
    match call.arg(idx) {
        Some(DexValue::Int(res_id)) => call
            .vm()
            .resolve_string_resource_text(*res_id as u32)
            .ok()
            .flatten()
            .map(|s| DexValue::String(Rc::from(s))),
        Some(value) => Some(value.clone()),
        None => None,
    }
}

fn builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let (Some(builder), Some(ctx)) = (call.arg(0).cloned(), call.arg(1).cloned()) {
        call.write_field(
            &builder,
            &builder_field("mContext", "Landroid/content/Context;"),
            ctx,
        );
        call.write_field(
            &builder,
            &builder_field("mCancelable", "Z"),
            DexValue::Int(1),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

fn builder_set_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(title) = call.arg(1).cloned() {
        call.write_field(
            &builder,
            &builder_field("mTitle", "Ljava/lang/CharSequence;"),
            title,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_title_res(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(title) = builder_resolve_string_arg(call, 1) {
        call.write_field(
            &builder,
            &builder_field("mTitle", "Ljava/lang/CharSequence;"),
            title,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(msg) = call.arg(1).cloned() {
        call.write_field(
            &builder,
            &builder_field("mMessage", "Ljava/lang/CharSequence;"),
            msg,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_message_res(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(msg) = builder_resolve_string_arg(call, 1) {
        call.write_field(
            &builder,
            &builder_field("mMessage", "Ljava/lang/CharSequence;"),
            msg,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_button(
    call: &mut FrameworkCall<'_>,
    text_field: &str,
    listener_field: &str,
    resolve_res: bool,
) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let text = if resolve_res {
        builder_resolve_string_arg(call, 1)
    } else {
        call.arg(1).cloned()
    };
    if let Some(text) = text {
        call.write_field(
            &builder,
            &builder_field(text_field, "Ljava/lang/CharSequence;"),
            text,
        );
    }
    if let Some(listener) = call.arg(2).cloned() {
        call.write_field(
            &builder,
            &builder_field(
                listener_field,
                "Landroid/content/DialogInterface$OnClickListener;",
            ),
            listener,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_positive_button(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    builder_set_button(call, "mPositiveText", "mPositiveListener", false)
}

fn builder_set_positive_button_res(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    builder_set_button(call, "mPositiveText", "mPositiveListener", true)
}

fn builder_set_negative_button(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    builder_set_button(call, "mNegativeText", "mNegativeListener", false)
}

fn builder_set_negative_button_res(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    builder_set_button(call, "mNegativeText", "mNegativeListener", true)
}

fn builder_set_neutral_button(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    builder_set_button(call, "mNeutralText", "mNeutralListener", false)
}

fn builder_set_neutral_button_res(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    builder_set_button(call, "mNeutralText", "mNeutralListener", true)
}

fn builder_set_cancelable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(flag) = call.arg(1).cloned() {
        call.write_field(&builder, &builder_field("mCancelable", "Z"), flag);
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_on_cancel_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(listener) = call.arg(1).cloned() {
        call.write_field(
            &builder,
            &builder_field(
                "mOnCancelListener",
                "Landroid/content/DialogInterface$OnCancelListener;",
            ),
            listener,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_on_dismiss_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(listener) = call.arg(1).cloned() {
        call.write_field(
            &builder,
            &builder_field(
                "mOnDismissListener",
                "Landroid/content/DialogInterface$OnDismissListener;",
            ),
            listener,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_set_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(view) = call.arg(1).cloned() {
        call.write_field(
            &builder,
            &builder_field("mView", "Landroid/view/View;"),
            view,
        );
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

// cite: frameworks-base AlertDialog.java#create
fn build_alert_dialog(call: &mut FrameworkCall<'_>, builder: &DexValue) -> DexValue {
    let dialog = call.alloc_object("Landroid/app/AlertDialog;");
    let ctx = call
        .read_field(
            builder,
            &builder_field("mContext", "Landroid/content/Context;"),
        )
        .unwrap_or(DexValue::Null);
    let init_inv = DexInvocation {
        kind: DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: Default::default(),
        arguments: smallvec::smallvec![dialog.clone(), ctx, DexValue::Int(0)],
    };
    let _ = call.vm().dialog_init(&init_inv);

    let controller = call.alloc_object("Lcom/android/internal/app/AlertController;");
    if let Some(title) = call.read_field(
        builder,
        &builder_field("mTitle", "Ljava/lang/CharSequence;"),
    ) {
        call.write_field(
            &controller,
            &alert_controller_field("mTitle", "Ljava/lang/CharSequence;"),
            title,
        );
    }
    if let Some(msg) = call.read_field(
        builder,
        &builder_field("mMessage", "Ljava/lang/CharSequence;"),
    ) {
        call.write_field(
            &controller,
            &alert_controller_field("mMessage", "Ljava/lang/CharSequence;"),
            msg,
        );
    }
    for (source, destination, type_descriptor) in [
        ("mAdapter", "mAdapter", "Landroid/widget/ListAdapter;"),
        (
            "mOnClickListener",
            "mOnClickListener",
            "Landroid/content/DialogInterface$OnClickListener;",
        ),
    ] {
        if let Some(value) = call.read_field(builder, &builder_field(source, type_descriptor)) {
            call.write_field(
                &controller,
                &alert_controller_field(destination, type_descriptor),
                value,
            );
        }
    }
    for (src_text, src_listener, dst_text, dst_msg) in [
        (
            "mPositiveText",
            "mPositiveListener",
            "mButtonPositiveText",
            "mButtonPositiveMessage",
        ),
        (
            "mNegativeText",
            "mNegativeListener",
            "mButtonNegativeText",
            "mButtonNegativeMessage",
        ),
        (
            "mNeutralText",
            "mNeutralListener",
            "mButtonNeutralText",
            "mButtonNeutralMessage",
        ),
    ] {
        if let Some(text) = call.read_field(
            builder,
            &builder_field(src_text, "Ljava/lang/CharSequence;"),
        ) {
            call.write_field(
                &controller,
                &alert_controller_field(dst_text, "Ljava/lang/CharSequence;"),
                text,
            );
        }
        if let Some(listener) = call.read_field(
            builder,
            &builder_field(
                src_listener,
                "Landroid/content/DialogInterface$OnClickListener;",
            ),
        ) {
            if call.value_is_object_like(&listener) {
                let message = call.alloc_object("Landroid/os/Message;");
                call.write_field(
                    &message,
                    &DexFieldId {
                        class_descriptor: "Landroid/os/Message;".to_owned(),
                        type_descriptor: "Ljava/lang/Object;".to_owned(),
                        name: "obj".to_owned(),
                    },
                    listener,
                );
                call.write_field(
                    &controller,
                    &alert_controller_field(dst_msg, "Landroid/os/Message;"),
                    message,
                );
            }
        }
    }
    call.write_field(
        &dialog,
        &DexFieldId {
            class_descriptor: "Landroid/app/AlertDialog;".to_owned(),
            type_descriptor: "Lcom/android/internal/app/AlertController;".to_owned(),
            name: "mAlert".to_owned(),
        },
        controller,
    );

    if let Some(cancelable) = call.read_field(builder, &builder_field("mCancelable", "Z")) {
        let inv = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![dialog.clone(), cancelable],
        };
        let _ = call.vm().write_dialog_cancelable(&inv);
    }
    if let Some(listener) = call.read_field(
        builder,
        &builder_field(
            "mOnCancelListener",
            "Landroid/content/DialogInterface$OnCancelListener;",
        ),
    ) {
        let inv = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![dialog.clone(), listener],
        };
        let _ = call.vm().write_dialog_on_cancel_listener(&inv);
    }
    if let Some(listener) = call.read_field(
        builder,
        &builder_field(
            "mOnDismissListener",
            "Landroid/content/DialogInterface$OnDismissListener;",
        ),
    ) {
        let inv = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![dialog.clone(), listener],
        };
        let _ = call.vm().write_dialog_on_dismiss_listener(&inv);
    }
    if let Some(view) = call.read_field(builder, &builder_field("mView", "Landroid/view/View;")) {
        let inv = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![dialog.clone(), view],
        };
        let _ = call.vm().write_dialog_content_view(&inv);
    }
    dialog
}

// cite: frameworks-base AlertDialog.java#setIcon
fn builder_set_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, DexValue::Int(icon)]) = call.args() else {
        return Ok(None);
    };
    let (builder, icon) = (builder.clone(), *icon);
    call.write_field(
        &builder,
        &builder_field("mIconId", "I"),
        DexValue::Int(icon),
    );
    Ok(Some(DexExecutionResult::Value(builder)))
}

// cite: frameworks-base AlertDialog.java#setAdapter
fn builder_set_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, adapter, listener]) = call.args() else {
        return Ok(None);
    };
    let (builder, adapter, listener) = (builder.clone(), adapter.clone(), listener.clone());
    call.write_field(
        &builder,
        &builder_field("mAdapter", "Landroid/widget/ListAdapter;"),
        adapter,
    );
    call.write_field(
        &builder,
        &builder_field(
            "mOnClickListener",
            "Landroid/content/DialogInterface$OnClickListener;",
        ),
        listener,
    );
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn builder_create(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let dialog = build_alert_dialog(call, &builder);
    Ok(Some(DexExecutionResult::Value(dialog)))
}

fn builder_show(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let dialog = build_alert_dialog(call, &builder);
    let show_inv = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: Default::default(),
        arguments: smallvec::smallvec![dialog.clone()],
    };
    call.vm()
        .dialog_show_runtime_view(&show_inv, call.depth())?;
    Ok(Some(DexExecutionResult::Value(dialog)))
}
