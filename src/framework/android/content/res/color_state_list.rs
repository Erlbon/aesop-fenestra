use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: frameworks-base ComplexColor.java#ComplexColor
// cite: frameworks-base ColorStateList.java#ColorStateList, valueOf, getDefaultColor, getColorForState, isStateful, withAlpha
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/ComplexColor;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/ColorStateList;",
        superclass: Some("Landroid/content/res/ComplexColor;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ColorStateList.java#ColorStateList
            MethodSpec {
                name: "<init>",
                proto: "([[I[I)V",
                handler: init_states_colors,
            },
            // cite: frameworks-base ColorStateList.java#valueOf
            MethodSpec {
                name: "valueOf",
                proto: "(I)Landroid/content/res/ColorStateList;",
                handler: value_of,
            },
            // cite: frameworks-base ColorStateList.java#getDefaultColor
            MethodSpec {
                name: "getDefaultColor",
                proto: "()I",
                handler: get_default_color,
            },
            // cite: frameworks-base ColorStateList.java#getColorForState
            MethodSpec {
                name: "getColorForState",
                proto: "([II)I",
                handler: get_color_for_state,
            },
            // cite: frameworks-base ColorStateList.java#isStateful
            MethodSpec {
                name: "isStateful",
                proto: "()Z",
                handler: is_stateful,
            },
            // cite: frameworks-base ColorStateList.java#withAlpha
            MethodSpec {
                name: "withAlpha",
                proto: "(I)Landroid/content/res/ColorStateList;",
                handler: with_alpha,
            },
        ],
    },
];

fn csl_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn csl_default_color_field() -> DexFieldId {
    csl_field("defaultColor", "I")
}

// cite: frameworks-base ColorStateList.java#ColorStateList, onColorsChanged
fn init_states_colors(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, states, colors]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let states = states.clone();
    let colors = colors.clone();
    let specs_vec = call.vm().array_to_vec(&states).unwrap_or_default();
    let colors_vec = int_array_values(call, &colors).unwrap_or_default();
    let mut default_color = colors_vec.first().copied().unwrap_or(-65536);
    for (spec_val, &color) in specs_vec.iter().zip(colors_vec.iter()).rev() {
        let is_empty = int_array_values(call, spec_val).is_some_and(|spec| spec.is_empty());
        if is_empty {
            default_color = color;
            break;
        }
    }
    call.write_field(&receiver, &csl_field("mStateSpecs", "[[I"), states);
    call.write_field(&receiver, &csl_field("mColors", "[I"), colors);
    call.write_field(
        &receiver,
        &csl_default_color_field(),
        DexValue::Int(default_color),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .color_state_list_value_of(invocation)
        .map(DexExecutionResult::Value))
}

fn get_default_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .color_state_list_get_default_color(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base StateSet.java#stateSetMatches
pub(crate) fn state_set_matches(state_spec: &[i32], state_set: Option<&[i32]>) -> bool {
    let Some(state_set) = state_set else {
        return state_spec.is_empty() || state_spec[0] == 0;
    };
    for &raw_spec in state_spec {
        if raw_spec == 0 {
            return true;
        }
        let (must_match, target) = if raw_spec > 0 {
            (true, raw_spec)
        } else {
            (false, raw_spec.wrapping_neg())
        };
        let mut found = false;
        for &state in state_set {
            if state == 0 {
                if must_match {
                    return false;
                }
                break;
            }
            if state == target {
                if must_match {
                    found = true;
                    break;
                }
                return false;
            }
        }
        if must_match && !found {
            return false;
        }
    }
    true
}

fn int_array_values(call: &FrameworkCall<'_>, value: &DexValue) -> Option<Vec<i32>> {
    let items = call.vm().array_to_vec(value)?;
    let mut ints = Vec::with_capacity(items.len());
    for item in items {
        if let DexValue::Int(v) = item {
            ints.push(v);
        } else {
            ints.push(0);
        }
    }
    Some(ints)
}

// cite: frameworks-base ColorStateList.java#getColorForState
fn get_color_for_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, state_set_val, DexValue::Int(default_color)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let state_set = if matches!(state_set_val, DexValue::Null) {
        None
    } else {
        int_array_values(call, state_set_val)
    };
    let default_color = *default_color;
    color_for_state(call, &receiver, state_set, default_color)
}

// cite: frameworks-base ColorStateList.java#getColorForState
pub(crate) fn color_for_state(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    state_set: Option<Vec<i32>>,
    default_color: i32,
) -> Result<Option<DexExecutionResult>> {
    if let (Some(specs_arr), Some(colors_arr)) = (
        call.read_field(receiver, &csl_field("mStateSpecs", "[[I")),
        call.read_field(receiver, &csl_field("mColors", "[I")),
    ) {
        if let (Some(specs), Some(colors)) = (
            call.vm().array_to_vec(&specs_arr),
            int_array_values(call, &colors_arr),
        ) {
            for (spec_val, &color) in specs.iter().zip(colors.iter()) {
                if matches!(spec_val, DexValue::Null) {
                    return Ok(Some(DexExecutionResult::Throw(
                        call.alloc_object("Ljava/lang/NullPointerException;"),
                    )));
                }
                let spec_ints = int_array_values(call, spec_val).unwrap_or_default();
                if state_set_matches(&spec_ints, state_set.as_deref()) {
                    return Ok(Some(DexExecutionResult::Int(color)));
                }
            }
            return Ok(Some(DexExecutionResult::Int(default_color)));
        }
    }

    if let Some(DexValue::Int(color)) = call.read_field(receiver, &csl_default_color_field()) {
        return Ok(Some(DexExecutionResult::Int(color)));
    }
    Ok(Some(DexExecutionResult::Int(default_color)))
}

fn is_stateful(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let stateful = color_state_list_is_stateful(call, receiver);
    Ok(Some(DexExecutionResult::Int(i32::from(stateful))))
}

// cite: frameworks-base ColorStateList.java#isStateful
pub(crate) fn color_state_list_is_stateful(call: &FrameworkCall<'_>, colors: &DexValue) -> bool {
    call.read_field(colors, &csl_field("mStateSpecs", "[[I"))
        .and_then(|specs_arr| call.vm().array_to_vec(&specs_arr))
        .is_some_and(|specs| {
            specs
                .first()
                .and_then(|first| int_array_values(call, first))
                .is_some_and(|first| !first.is_empty())
        })
}

// cite: frameworks-base ColorStateList.java#withAlpha
fn with_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(alpha)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let alpha_bits = (*alpha & 0xff) << 24;
    let new_csl = call
        .vm()
        .allocate_object("Landroid/content/res/ColorStateList;".to_owned());
    let base_default = match call.read_field(&receiver, &csl_default_color_field()) {
        Some(DexValue::Int(c)) => (c & 0x00ff_ffff) | alpha_bits,
        _ => alpha_bits,
    };
    call.write_field(
        &new_csl,
        &csl_default_color_field(),
        DexValue::Int(base_default),
    );
    if let (Some(specs_arr), Some(colors_arr)) = (
        call.read_field(&receiver, &csl_field("mStateSpecs", "[[I")),
        call.read_field(&receiver, &csl_field("mColors", "[I")),
    ) {
        if let Some(colors) = int_array_values(call, &colors_arr) {
            let shifted: Vec<DexValue> = colors
                .into_iter()
                .map(|c| DexValue::Int((c & 0x00ff_ffff) | alpha_bits))
                .collect();
            let new_colors = call.vm().allocate_filled_array("[I".to_owned(), shifted);
            call.write_field(&new_csl, &csl_field("mStateSpecs", "[[I"), specs_arr);
            call.write_field(&new_csl, &csl_field("mColors", "[I"), new_colors);
        }
    }
    Ok(Some(DexExecutionResult::Value(new_csl)))
}
