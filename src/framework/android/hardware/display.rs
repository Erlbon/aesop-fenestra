use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Display.java#DEFAULT_DISPLAY
const DEFAULT_DISPLAY: i32 = 0;

// cite: frameworks-base DisplayManager.java#DisplayManager
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/hardware/display/DisplayManager;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base DisplayManager.java#getDisplay
        MethodSpec {
            name: "getDisplay",
            proto: "(I)Landroid/view/Display;",
            handler: get_display,
        },
        // cite: frameworks-base DisplayManager.java#registerDisplayListener, unregisterDisplayListener
        MethodSpec {
            name: "registerDisplayListener",
            proto:
                "(Landroid/hardware/display/DisplayManager$DisplayListener;Landroid/os/Handler;)V",
            handler: display_listener_accepted,
        },
        MethodSpec {
            name: "unregisterDisplayListener",
            proto: "(Landroid/hardware/display/DisplayManager$DisplayListener;)V",
            handler: display_listener_accepted,
        },
    ],
}];

fn get_display(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(display_id)) = call.arg(1) else {
        return Ok(None);
    };
    let display = if *display_id == DEFAULT_DISPLAY {
        DexValue::Reference("Landroid/view/Display;.bootstrap".into())
    } else {
        DexValue::Null
    };
    Ok(Some(DexExecutionResult::Value(display)))
}

fn display_listener_accepted(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if !matches!(call.arg(1), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Void));
    }
    Ok(Some(DexExecutionResult::Throw(
        call.alloc_object("Ljava/lang/IllegalArgumentException;"),
    )))
}
