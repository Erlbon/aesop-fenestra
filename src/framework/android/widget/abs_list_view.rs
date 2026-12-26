use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::saved_state;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base AbsListView.java#AbsListView, OnScrollListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/AbsListView;",
        superclass: Some("Landroid/widget/AdapterView;"),
        interfaces: &["Landroid/text/TextWatcher;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base AbsListView.java#CHOICE_MODE_NONE, CHOICE_MODE_SINGLE, CHOICE_MODE_MULTIPLE, CHOICE_MODE_MULTIPLE_MODAL
            StaticFieldSpec::int("CHOICE_MODE_NONE", 0),
            StaticFieldSpec::int("CHOICE_MODE_SINGLE", 1),
            StaticFieldSpec::int("CHOICE_MODE_MULTIPLE", 2),
            StaticFieldSpec::int("CHOICE_MODE_MULTIPLE_MODAL", 3),
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AbsListView.java#AbsListView
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;II)V",
                handler: noop_void,
            },
            // cite: frameworks-base AbsListView.java#setCacheColorHint
            MethodSpec {
                name: "setCacheColorHint",
                proto: "(I)V",
                handler: set_cache_color_hint,
            },
            // cite: frameworks-base AbsListView.java#getCacheColorHint
            MethodSpec {
                name: "getCacheColorHint",
                proto: "()I",
                handler: get_cache_color_hint,
            },
            // cite: frameworks-base AbsListView.java#setOnScrollListener
            MethodSpec {
                name: "setOnScrollListener",
                proto: "(Landroid/widget/AbsListView$OnScrollListener;)V",
                handler: set_on_scroll_listener,
            },
            // cite: frameworks-base AbsListView.java#getListPaddingLeft, getListPaddingTop, getListPaddingRight, getListPaddingBottom
            MethodSpec {
                name: "getListPaddingLeft",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getListPaddingTop",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getListPaddingRight",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getListPaddingBottom",
                proto: "()I",
                handler: return_zero,
            },
            // cite: frameworks-base AbsListView.java#setAdapter
            MethodSpec {
                name: "setAdapter",
                proto: "(Landroid/widget/ListAdapter;)V",
                handler: set_adapter,
            },
            // cite: frameworks-base AdapterView.java#getAdapter
            MethodSpec {
                name: "getAdapter",
                proto: "()Landroid/widget/Adapter;",
                handler: get_adapter,
            },
            MethodSpec {
                name: "getAdapter",
                proto: "()Landroid/widget/ListAdapter;",
                handler: get_adapter,
            },
            // cite: frameworks-base AbsListView.java#setChoiceMode, getChoiceMode, setItemChecked, isItemChecked, getCheckedItemPosition, getCheckedItemPositions, clearChoices
            MethodSpec {
                name: "setChoiceMode",
                proto: "(I)V",
                handler: set_choice_mode,
            },
            MethodSpec {
                name: "getChoiceMode",
                proto: "()I",
                handler: get_choice_mode,
            },
            MethodSpec {
                name: "setItemChecked",
                proto: "(IZ)V",
                handler: set_item_checked,
            },
            MethodSpec {
                name: "isItemChecked",
                proto: "(I)Z",
                handler: is_item_checked,
            },
            MethodSpec {
                name: "getCheckedItemPosition",
                proto: "()I",
                handler: get_checked_item_position,
            },
            MethodSpec {
                name: "getCheckedItemPositions",
                proto: "()Landroid/util/SparseBooleanArray;",
                handler: get_checked_item_positions,
            },
            MethodSpec {
                name: "clearChoices",
                proto: "()V",
                handler: clear_choices,
            },
            // cite: frameworks-base AbsListView.java#onSaveInstanceState, onRestoreInstanceState
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "()Landroid/os/Parcelable;",
                handler: saved_state::save_list_view,
            },
            MethodSpec {
                name: "onRestoreInstanceState",
                proto: "(Landroid/os/Parcelable;)V",
                handler: saved_state::restore_list_view,
            },
            // cite: frameworks-base View.java#isInTouchMode
            MethodSpec {
                name: "isInTouchMode",
                proto: "()Z",
                handler: return_zero,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/AbsListView$OnScrollListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn abs_list_choice_mode_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mChoiceMode".to_owned(),
    }
}

pub(crate) fn abs_list_check_states_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        type_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "mCheckStates".to_owned(),
    }
}

fn ensure_check_states(call: &mut FrameworkCall<'_>, receiver: &DexValue) -> DexValue {
    if let Some(existing) = call.read_field(receiver, &abs_list_check_states_field()) {
        if !matches!(existing, DexValue::Null | DexValue::Int(0)) {
            return existing;
        }
    }
    let states = call.alloc_object("Landroid/util/SparseBooleanArray;");
    call.write_field(receiver, &abs_list_check_states_field(), states.clone());
    states
}

// cite: frameworks-base AbsListView.java#setChoiceMode
fn set_choice_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, mode) = (receiver.clone(), *mode);
    call.write_field(
        &receiver,
        &abs_list_choice_mode_field(),
        DexValue::Int(mode),
    );
    if mode != 0 {
        let _ = ensure_check_states(call, &receiver);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AbsListView.java#getChoiceMode
fn get_choice_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let mode = match call.read_field(receiver, &abs_list_choice_mode_field()) {
        Some(DexValue::Int(mode)) => mode,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(mode)))
}

// cite: frameworks-base AbsListView.java#setItemChecked
fn set_item_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(position), DexValue::Int(checked)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, position, checked) = (receiver.clone(), *position, *checked != 0);
    let mode = match call.read_field(&receiver, &abs_list_choice_mode_field()) {
        Some(DexValue::Int(mode)) => mode,
        _ => 0,
    };
    if mode == 0 {
        return Ok(Some(DexExecutionResult::Void));
    }
    let states = ensure_check_states(call, &receiver);
    let states_key = call.value_identity_key(&states);
    let mut collections = call.collections_mut();
    let entries = collections
        .sparse_array_entries
        .entry(states_key)
        .or_default();
    if mode == 1 {
        entries.clear();
        if checked {
            entries.push((position, DexValue::Int(1)));
        }
    } else if let Some((_, slot)) = entries.iter_mut().find(|(k, _)| *k == position) {
        *slot = DexValue::Int(i32::from(checked));
    } else {
        entries.push((position, DexValue::Int(i32::from(checked))));
        entries.sort_by_key(|(k, _)| *k);
    }
    drop(collections);
    call.vm().update_checked_row_views(&receiver);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AbsListView.java#isItemChecked
fn is_item_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(position)]) = call.args() else {
        return Ok(None);
    };
    let mode = match call.read_field(receiver, &abs_list_choice_mode_field()) {
        Some(DexValue::Int(mode)) => mode,
        _ => 0,
    };
    if mode == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let Some(states) = call.read_field(receiver, &abs_list_check_states_field()) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let states_key = call.value_identity_key(&states);
    let checked = call
        .collections()
        .sparse_array_entries
        .get(&states_key)
        .and_then(|entries| entries.iter().find(|(k, _)| *k == *position))
        .is_some_and(|(_, v)| matches!(v, DexValue::Int(n) if *n != 0));
    Ok(Some(DexExecutionResult::Int(i32::from(checked))))
}

// cite: frameworks-base AbsListView.java#getCheckedItemPosition
fn get_checked_item_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let mode = match call.read_field(receiver, &abs_list_choice_mode_field()) {
        Some(DexValue::Int(mode)) => mode,
        _ => 0,
    };
    if mode != 1 {
        return Ok(Some(DexExecutionResult::Int(-1)));
    }
    let Some(states) = call.read_field(receiver, &abs_list_check_states_field()) else {
        return Ok(Some(DexExecutionResult::Int(-1)));
    };
    let states_key = call.value_identity_key(&states);
    let pos = call
        .collections()
        .sparse_array_entries
        .get(&states_key)
        .and_then(|entries| {
            let mut active = entries
                .iter()
                .filter(|(_, v)| matches!(v, DexValue::Int(n) if *n != 0));
            let first = active.next()?;
            if active.next().is_none() {
                Some(first.0)
            } else {
                None
            }
        })
        .unwrap_or(-1);
    Ok(Some(DexExecutionResult::Int(pos)))
}

// cite: frameworks-base AbsListView.java#getCheckedItemPositions
fn get_checked_item_positions(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let mode = match call.read_field(receiver, &abs_list_choice_mode_field()) {
        Some(DexValue::Int(mode)) => mode,
        _ => 0,
    };
    if mode == 0 {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let value = call
        .read_field(receiver, &abs_list_check_states_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base AbsListView.java#clearChoices
fn clear_choices(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if let Some(states) = call.read_field(receiver, &abs_list_check_states_field()) {
        let states_key = call.value_identity_key(&states);
        if let Some(entries) = call
            .collections_mut()
            .sparse_array_entries
            .get_mut(&states_key)
        {
            entries.clear();
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn set_cache_color_hint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_abs_list_view_cache_color_hint(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_cache_color_hint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_abs_list_view_cache_color_hint(invocation)
        .map(DexExecutionResult::Int))
}

fn set_on_scroll_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_abs_list_view_scroll_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_adapter_view_adapter(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_adapter_view_adapter(invocation)
        .map(DexExecutionResult::Value))
}
