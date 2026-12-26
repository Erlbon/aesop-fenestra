use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::android::app::action_bar::{
    get_action_bar_shared, mark_present, noop_void, set_display_home_as_up_enabled, set_title,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_PUBLIC,
};

// cite: androidx AppCompatActivity.java#AppCompatActivity
// cite: androidx ActionBar.java#ActionBar
// cite: androidx AppCompatDelegate.java#AppCompatDelegate
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroidx/appcompat/app/AppCompatActivity;",
        superclass: Some("Landroid/app/Activity;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx AppCompatActivity.java#getSupportActionBar, onSupportNavigateUp
            MethodSpec {
                name: "getSupportActionBar",
                proto: "()Landroidx/appcompat/app/ActionBar;",
                handler: get_action_bar_shared,
            },
            MethodSpec {
                name: "getActionBar",
                proto: "()Landroid/app/ActionBar;",
                handler: get_action_bar_shared,
            },
            MethodSpec {
                name: "onSupportNavigateUp",
                proto: "()Z",
                handler: on_support_navigate_up,
            },
            // cite: androidx FragmentActivity.java#getSupportFragmentManager
            MethodSpec {
                name: "getSupportFragmentManager",
                proto: "()Landroidx/fragment/app/FragmentManager;",
                handler: get_support_fragment_manager,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/appcompat/app/ActionBar;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx ActionBar.java#setDisplayHomeAsUpEnabled
            MethodSpec {
                name: "setDisplayHomeAsUpEnabled",
                proto: "(Z)V",
                handler: set_display_home_as_up_enabled,
            },
            // cite: androidx ActionBar.java#setHomeButtonEnabled, setDisplayShowHomeEnabled, setDisplayShowTitleEnabled, setDisplayUseLogoEnabled, show, hide
            MethodSpec {
                name: "setHomeButtonEnabled",
                proto: "(Z)V",
                handler: mark_present,
            },
            MethodSpec {
                name: "setDisplayShowHomeEnabled",
                proto: "(Z)V",
                handler: mark_present,
            },
            MethodSpec {
                name: "setDisplayShowTitleEnabled",
                proto: "(Z)V",
                handler: mark_present,
            },
            MethodSpec {
                name: "setDisplayUseLogoEnabled",
                proto: "(Z)V",
                handler: mark_present,
            },
            MethodSpec {
                name: "show",
                proto: "()V",
                handler: mark_present,
            },
            MethodSpec {
                name: "hide",
                proto: "()V",
                handler: mark_present,
            },
            // cite: androidx ActionBar.java#setTitle, setSubtitle
            MethodSpec {
                name: "setTitle",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_title,
            },
            MethodSpec {
                name: "setTitle",
                proto: "(I)V",
                handler: set_title,
            },
            MethodSpec {
                name: "setSubtitle",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setSubtitle",
                proto: "(I)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/appcompat/app/AppCompatDelegate;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx AppCompatDelegateImpl.java#installViewFactory, onCreate, onPostCreate, onStart, onStop, onPostResume, onSaveInstanceState, onDestroy
            MethodSpec {
                name: "installViewFactory",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onCreate",
                proto: "(Landroid/os/Bundle;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onPostCreate",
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
            MethodSpec {
                name: "onPostResume",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "(Landroid/os/Bundle;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onDestroy",
                proto: "()V",
                handler: noop_void,
            },
            // cite: androidx AppCompatDelegateImpl.java#setSupportActionBar, getSupportActionBar, invalidateOptionsMenu
            MethodSpec {
                name: "setSupportActionBar",
                proto: "(Landroidx/appcompat/widget/Toolbar;)V",
                handler: set_support_action_bar,
            },
            MethodSpec {
                name: "getSupportActionBar",
                proto: "()Landroidx/appcompat/app/ActionBar;",
                handler: get_action_bar_shared,
            },
            MethodSpec {
                name: "invalidateOptionsMenu",
                proto: "()V",
                handler: invalidate_options_menu,
            },
            // cite: androidx AppCompatDelegateImpl.java#getMenuInflater
            MethodSpec {
                name: "getMenuInflater",
                proto: "()Landroid/view/MenuInflater;",
                handler: get_menu_inflater,
            },
            // cite: androidx AppCompatDelegateImpl.java#setContentView
            MethodSpec {
                name: "setContentView",
                proto: "(I)V",
                handler: set_content_view,
            },
            // cite: androidx AppCompatDelegateImpl.java#findViewById
            MethodSpec {
                name: "findViewById",
                proto: "(I)Landroid/view/View;",
                handler: find_view_by_id,
            },
        ],
    },
];

fn on_support_navigate_up(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let handled =
        crate::input_dispatcher::default_activity_on_back_pressed(call.vm(), call.depth())?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

// cite: androidx FragmentActivity.java#getSupportFragmentManager
fn get_support_fragment_manager(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.arg(0).cloned() {
        let manager = call.vm().activity_fragment_manager(&receiver, true);
        return Ok(Some(DexExecutionResult::Value(manager)));
    }
    Ok(Some(DexExecutionResult::Value(
        crate::dex_interpreter::DexValue::Reference(std::rc::Rc::from(
            "Landroidx/fragment/app/FragmentManager;",
        )),
    )))
}

fn set_support_action_bar(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Err(error) = call.vm().install_support_toolbar_action_bar() {
        return Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        )));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn invalidate_options_menu(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(activity) = call.vm().active_activity_receiver() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    call.vm().post_main_thread_invalidate_options_menu(activity);
    Ok(Some(DexExecutionResult::Void))
}

fn get_menu_inflater(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object("Landroid/view/MenuInflater;"),
    )))
}

fn set_content_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .record_content_layout_at_depth(invocation, call.depth())?
        .map(|()| DexExecutionResult::Void))
}

fn find_view_by_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .appcompat_delegate_find_view_by_id(invocation)
        .map(DexExecutionResult::Value))
}
