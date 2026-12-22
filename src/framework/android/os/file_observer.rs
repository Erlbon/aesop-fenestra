use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_ABSTRACT, ACC_PUBLIC,
};

const OBSERVER: &str = "Landroid/os/FileObserver;";
const ALL_EVENTS: i32 =
    0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x40 | 0x80 | 0x100 | 0x200 | 0x400 | 0x800;

// cite: frameworks-base FileObserver.java#FileObserver, ALL_EVENTS, ACCESS, MODIFY, ATTRIB, CLOSE_WRITE, CLOSE_NOWRITE, OPEN, MOVED_FROM, MOVED_TO, CREATE, DELETE, DELETE_SELF, MOVE_SELF
// cite: frameworks-base FileObserver.java#startWatching, stopWatching, onEvent
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: OBSERVER,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[
        StaticFieldSpec::int("ACCESS", 0x1),
        StaticFieldSpec::int("MODIFY", 0x2),
        StaticFieldSpec::int("ATTRIB", 0x4),
        StaticFieldSpec::int("CLOSE_WRITE", 0x8),
        StaticFieldSpec::int("CLOSE_NOWRITE", 0x10),
        StaticFieldSpec::int("OPEN", 0x20),
        StaticFieldSpec::int("MOVED_FROM", 0x40),
        StaticFieldSpec::int("MOVED_TO", 0x80),
        StaticFieldSpec::int("CREATE", 0x100),
        StaticFieldSpec::int("DELETE", 0x200),
        StaticFieldSpec::int("DELETE_SELF", 0x400),
        StaticFieldSpec::int("MOVE_SELF", 0x800),
        StaticFieldSpec::int("ALL_EVENTS", ALL_EVENTS),
    ],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/String;)V",
            handler: init_default_mask,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/io/File;)V",
            handler: init_default_mask,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/util/List;)V",
            handler: init_default_mask,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/String;I)V",
            handler: init_with_mask,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/io/File;I)V",
            handler: init_with_mask,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/util/List;I)V",
            handler: init_with_mask,
        },
        MethodSpec {
            name: "startWatching",
            proto: "()V",
            handler: start_watching,
        },
        MethodSpec {
            name: "stopWatching",
            proto: "()V",
            handler: stop_watching,
        },
    ],
}];

fn mask_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: OBSERVER.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mMask".to_owned(),
    }
}

// cite: frameworks-base FileObserver.java#FileObserver
fn init_default_mask(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(observer) = call.arg(0) else {
        return Ok(None);
    };
    call.write_field(observer, &mask_field(), DexValue::Int(ALL_EVENTS));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base FileObserver.java#FileObserver
fn init_with_mask(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(observer), Some(mask)) = (call.arg(0), call.arg(2)) else {
        return Ok(None);
    };
    call.write_field(observer, &mask_field(), mask.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base FileObserver.java#startWatching
fn start_watching(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(None)
}

// cite: frameworks-base FileObserver.java#stopWatching
fn stop_watching(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
