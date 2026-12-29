use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::text::date_format::{format_epoch_millis, is_24_hour};
use crate::framework::android::view::impls::helpers::text_view_text_field;
use crate::framework::java::util::time_zone::local_millis;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: frameworks-base TextClock.java#TextClock, setFormat12Hour, setFormat24Hour
    FrameworkClassSpec {
        descriptor: "Landroid/widget/TextClock;",
        superclass: Some("Landroid/widget/TextView;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: init,
            },
            MethodSpec {
                name: "setFormat12Hour",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_format_12_hour,
            },
            MethodSpec {
                name: "setFormat24Hour",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_format_24_hour,
            },
        ],
    },
    // cite: frameworks-base TextClock.java#mTicker, onTimeChanged
    FrameworkClassSpec {
        descriptor: "Landroid/widget/TextClock$Ticker;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Runnable;"],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "run",
            proto: "()V",
            handler: tick,
        }],
    },
];

fn field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/TextClock;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

fn format_field(name: &str) -> DexFieldId {
    field(name, "Ljava/lang/CharSequence;")
}

// cite: frameworks-base TextClock.java#chooseFormat
// cite: frameworks-base DateFormat.java#is24HourFormat
fn chosen_format(call: &FrameworkCall<'_>, clock: &DexValue) -> String {
    let (names, default) = if is_24_hour() {
        (["mFormat24", "mFormat12"], "HH:mm")
    } else {
        (["mFormat12", "mFormat24"], "h:mm a")
    };
    names
        .iter()
        .find_map(|name| {
            let value = call.read_field(clock, &format_field(name))?;
            call.char_sequence_text(&value)
        })
        .unwrap_or_else(|| default.to_owned())
}

// cite: frameworks-base TextClock.java#createTime, onTimeChanged
fn update_text(call: &mut FrameworkCall<'_>, clock: &DexValue) {
    let now = call
        .vm()
        .boot_wall_clock_millis()
        .saturating_add(call.vm().main_thread_uptime_millis());
    let now = local_millis(call, now).unwrap_or(now);
    let text = format_epoch_millis(&chosen_format(call, clock), now);
    call.write_field(
        clock,
        &text_view_text_field(),
        DexValue::String(std::rc::Rc::from(text)),
    );
}

// cite: frameworks-base TextClock.java#mTicker, hasSeconds
fn schedule_tick(call: &mut FrameworkCall<'_>, ticker: DexValue, clock: &DexValue) {
    let period = if chosen_format(call, clock).contains('s') {
        1_000
    } else {
        60_000
    };
    let now = call
        .vm()
        .boot_wall_clock_millis()
        .saturating_add(call.vm().main_thread_uptime_millis());
    let key = call.value_identity_key(&ticker);
    call.vm()
        .vm_post_handler_runnable(key, ticker, period - now.rem_euclid(period), false);
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([clock, context]) = call.args() else {
        return Ok(None);
    };
    let (clock, context) = (clock.clone(), context.clone());
    call.write_field(
        &clock,
        &DexFieldId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: "mContext".to_owned(),
            type_descriptor: "Landroid/content/Context;".to_owned(),
        },
        context,
    );
    update_text(call, &clock);
    let ticker = call.alloc_object("Landroid/widget/TextClock$Ticker;");
    call.write_field(
        &ticker,
        &field("mClock", "Landroid/widget/TextClock;"),
        clock.clone(),
    );
    call.write_field(
        &clock,
        &field("mTicker", "Ljava/lang/Runnable;"),
        ticker.clone(),
    );
    schedule_tick(call, ticker, &clock);
    Ok(Some(DexExecutionResult::Void))
}

fn set_format(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some([clock, format]) = call.args() else {
        return Ok(None);
    };
    let (clock, format) = (clock.clone(), format.clone());
    call.write_field(&clock, &format_field(name), format);
    update_text(call, &clock);
    if let Some(ticker) = call.read_field(&clock, &field("mTicker", "Ljava/lang/Runnable;")) {
        let key = call.value_identity_key(&ticker);
        call.vm().remove_handler_runnables(&key, None);
        schedule_tick(call, ticker, &clock);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_format_12_hour(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_format(call, "mFormat12")
}

fn set_format_24_hour(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_format(call, "mFormat24")
}

fn tick(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([ticker]) = call.args() else {
        return Ok(None);
    };
    let ticker = ticker.clone();
    let Some(clock) = call.read_field(&ticker, &field("mClock", "Landroid/widget/TextClock;"))
    else {
        return Ok(None);
    };
    update_text(call, &clock);
    schedule_tick(call, ticker, &clock);
    Ok(Some(DexExecutionResult::Void))
}
