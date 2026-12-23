use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_PUBLIC,
};

// cite: frameworks-base ActionBar.java#ActionBar
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/app/ActionBar;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: Some(FrameworkNewInstanceKind::Abstract),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base ActionBar.java#setDisplayHomeAsUpEnabled
        MethodSpec {
            name: "setDisplayHomeAsUpEnabled",
            proto: "(Z)V",
            handler: set_display_home_as_up_enabled,
        },
        // cite: frameworks-base ActionBar.java#setHomeButtonEnabled, setDisplayShowHomeEnabled, setDisplayShowTitleEnabled, setDisplayUseLogoEnabled, show, hide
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
        // cite: frameworks-base ActionBar.java#setTitle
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
        // cite: frameworks-base ActionBar.java#setSubtitle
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
}];

pub(crate) fn set_display_home_as_up_enabled(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let enabled = matches!(call.arg(1), Some(DexValue::Int(value)) if *value != 0);
    call.app_mut().action_bar_home_as_up = enabled;
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn mark_present(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    call.app_mut().action_bar_present = true;
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn set_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let result = set_activity_title(call)?;
    if call.arg(1).is_some() && matches!(result, Some(DexExecutionResult::Void)) {
        call.app_mut().action_bar_present = true;
    }
    Ok(result)
}

pub(crate) fn set_activity_title(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(value) = call.arg(1) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let title = match call.vm().action_bar_title_argument(value) {
        Ok(title) => title,
        Err(error) => {
            return Ok(Some(DexExecutionResult::Throw(
                call.vm().resource_not_found_exception(error),
            )));
        }
    };
    if let Some(title) = title {
        call.app_mut().action_bar_title = Some(title);
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn get_action_bar_shared(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    call.app_mut().action_bar_present = true;
    if call.app().action_bar_title.is_none() {
        if let Some(class_descriptor) = call
            .arg(0)
            .and_then(|value| call.value_class_descriptor(value))
            .map(str::to_owned)
        {
            match call.vm().resolve_activity_title(&class_descriptor) {
                Ok(Some(title)) => {
                    call.app_mut().action_bar_title = Some(title);
                }
                Ok(None) => {}
                Err(error) => {
                    return Ok(Some(DexExecutionResult::Throw(
                        call.vm().resource_not_found_exception(error),
                    )));
                }
            }
        }
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/app/ActionBar;.instance"),
    ))))
}
