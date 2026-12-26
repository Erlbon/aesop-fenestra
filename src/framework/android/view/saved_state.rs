use crate::framework::android::widget::abs_list_view::abs_list_check_states_field;
use crate::framework::prelude::*;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_PUBLIC, ACC_STATIC,
};

const ABS_SAVED_STATE: &str = "Landroid/view/AbsSavedState;";
const BASE_SAVED_STATE: &str = "Landroid/view/View$BaseSavedState;";
const PARCELABLE: &str = "Landroid/os/Parcelable;";
const SPARSE_ARRAY: &str = "Landroid/util/SparseArray;";
const CHAR_SEQUENCE: &str = "Ljava/lang/CharSequence;";
const TEXT_SAVED_STATE: &str = "Landroid/widget/TextView$SavedState;";
const LIST_SAVED_STATE: &str = "Landroid/widget/AbsListView$SavedState;";
const NO_ID: i32 = -1;
const INVALID_POSITION: i32 = -1;

// cite: frameworks-base AbsSavedState.java#EMPTY_STATE
const EMPTY_STATE: StaticFieldSpec = StaticFieldSpec {
    name: "EMPTY_STATE",
    type_descriptor: ABS_SAVED_STATE,
    value: StaticFieldValue::Dynamic(empty_state_field),
};

const CONSTRUCTOR: MethodSpec = MethodSpec {
    name: "<init>",
    proto: "(Landroid/os/Parcelable;)V",
    handler: initialize,
};

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: frameworks-base AbsSavedState.java#AbsSavedState, getSuperState
    FrameworkClassSpec {
        descriptor: ABS_SAVED_STATE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[PARCELABLE],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[EMPTY_STATE],
        instance_fields: &[],
        methods: &[
            CONSTRUCTOR,
            MethodSpec {
                name: "getSuperState",
                proto: "()Landroid/os/Parcelable;",
                handler: get_super_state,
            },
        ],
    },
    // cite: frameworks-base View.java#BaseSavedState
    saved_state_class(BASE_SAVED_STATE, ABS_SAVED_STATE),
    // cite: frameworks-base TextView.java#SavedState
    saved_state_class(TEXT_SAVED_STATE, BASE_SAVED_STATE),
    // cite: frameworks-base AbsListView.java#SavedState
    saved_state_class(LIST_SAVED_STATE, BASE_SAVED_STATE),
    saved_state_class(CHECKED.saved_state, BASE_SAVED_STATE),
    saved_state_class(PROGRESS.saved_state, BASE_SAVED_STATE),
    saved_state_class(SELECTION.saved_state, BASE_SAVED_STATE),
    saved_state_class(SCROLL_Y.saved_state, BASE_SAVED_STATE),
    saved_state_class(SCROLL_X.saved_state, BASE_SAVED_STATE),
];

const fn saved_state_class(
    descriptor: &'static str,
    superclass: &'static str,
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[EMPTY_STATE],
        instance_fields: &[],
        methods: &[CONSTRUCTOR],
    }
}

struct SavedProperty {
    saved_state: &'static str,
    name: &'static str,
    type_descriptor: &'static str,
    getter: &'static str,
    setter: &'static str,
}

// cite: frameworks-base CompoundButton.java#SavedState, onSaveInstanceState, onRestoreInstanceState
const CHECKED: SavedProperty = SavedProperty {
    saved_state: "Landroid/widget/CompoundButton$SavedState;",
    name: "checked",
    type_descriptor: "Z",
    getter: "isChecked",
    setter: "setChecked",
};

// cite: frameworks-base ProgressBar.java#SavedState, onSaveInstanceState, onRestoreInstanceState
const PROGRESS: SavedProperty = SavedProperty {
    saved_state: "Landroid/widget/ProgressBar$SavedState;",
    name: "progress",
    type_descriptor: "I",
    getter: "getProgress",
    setter: "setProgress",
};

// cite: frameworks-base AbsSpinner.java#SavedState, onSaveInstanceState, onRestoreInstanceState
const SELECTION: SavedProperty = SavedProperty {
    saved_state: "Landroid/widget/AbsSpinner$SavedState;",
    name: "position",
    type_descriptor: "I",
    getter: "getSelectedItemPosition",
    setter: "setSelection",
};

// cite: frameworks-base ScrollView.java#SavedState, onSaveInstanceState, onRestoreInstanceState
const SCROLL_Y: SavedProperty = SavedProperty {
    saved_state: "Landroid/widget/ScrollView$SavedState;",
    name: "scrollPosition",
    type_descriptor: "I",
    getter: "getScrollY",
    setter: "setScrollY",
};

// cite: frameworks-base HorizontalScrollView.java#SavedState, onSaveInstanceState, onRestoreInstanceState
const SCROLL_X: SavedProperty = SavedProperty {
    saved_state: "Landroid/widget/HorizontalScrollView$SavedState;",
    name: "scrollOffsetFromStart",
    type_descriptor: "I",
    getter: "getScrollX",
    setter: "setScrollX",
};

impl SavedProperty {
    fn field(&self) -> DexFieldId {
        saved_field(self.saved_state, self.name, self.type_descriptor)
    }

    fn save(
        &self,
        call: &FrameworkCall<'_>,
        super_state: DexValue,
    ) -> Result<Option<DexExecutionResult>> {
        let Some([view]) = call.args() else {
            return Ok(None);
        };
        let value = call.vm().call_java_method(
            view,
            self.getter,
            &[],
            self.type_descriptor,
            &[],
            call.depth() + 1,
        )?;
        let state = new_state(call.vm(), self.saved_state, super_state);
        call.write_field(&state, &self.field(), value);
        Ok(Some(DexExecutionResult::Value(state)))
    }

    fn restore(&self, call: &FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
        let Some([view, state]) = call.args() else {
            return Ok(None);
        };
        let Some(value) = call.read_field(state, &self.field()) else {
            return Ok(None);
        };
        call.vm().call_java_method(
            view,
            self.setter,
            &[self.type_descriptor],
            "V",
            &[value],
            call.depth() + 1,
        )?;
        Ok(Some(DexExecutionResult::Void))
    }
}

fn saved_field(class_descriptor: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn super_state_field() -> DexFieldId {
    saved_field(ABS_SAVED_STATE, "mSuperState", PARCELABLE)
}

fn empty_state() -> DexValue {
    DexValue::Reference(Rc::from("Landroid/view/AbsSavedState;:EMPTY_STATE"))
}

fn empty_state_field(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(empty_state())
}

fn new_state(vm: &dyn FrameworkVm, class_descriptor: &str, super_state: DexValue) -> DexValue {
    let state = vm.allocate_object(class_descriptor.to_owned());
    if super_state != empty_state() {
        vm.write_stored_instance_field(&state, &super_state_field(), super_state);
    }
    state
}

fn initialize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([state, super_state]) = call.args() else {
        return Ok(None);
    };
    if *super_state != empty_state() {
        call.write_field(state, &super_state_field(), super_state.clone());
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_super_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([state]) = call.args() else {
        return Ok(None);
    };
    let super_state = call
        .read_field(state, &super_state_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(super_state)))
}

// cite: frameworks-base View.java#saveHierarchyState, dispatchSaveInstanceState
pub(crate) fn save_hierarchy_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    dispatch_hierarchy_state(call, "dispatchSaveInstanceState")
}

// cite: frameworks-base View.java#restoreHierarchyState, dispatchRestoreInstanceState
pub(crate) fn restore_hierarchy_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    dispatch_hierarchy_state(call, "dispatchRestoreInstanceState")
}

fn dispatch_hierarchy_state(
    call: &FrameworkCall<'_>,
    dispatcher: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some([view, container]) = call.args() else {
        return Ok(None);
    };
    let container = std::slice::from_ref(container);
    call.vm().call_java_method(
        view,
        dispatcher,
        &[SPARSE_ARRAY],
        "V",
        container,
        call.depth() + 1,
    )?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#dispatchSaveInstanceState, SAVE_DISABLED
// cite: frameworks-base ViewGroup.java#dispatchFreezeSelfOnly
pub(crate) fn dispatch_save(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view, container]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let depth = call.depth() + 1;
    let save_enabled = vm.read_stored_instance_field(view, &view_save_enabled_field());
    let id = vm.view_id_from_value(view).unwrap_or(NO_ID);
    if id == NO_ID || save_enabled == Some(DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let state = vm.call_java_method(view, "onSaveInstanceState", &[], PARCELABLE, &[], depth)?;
    if state != DexValue::Null {
        vm.call_java_method(
            container,
            "put",
            &["I", "Ljava/lang/Object;"],
            "V",
            &[DexValue::Int(id), state],
            depth,
        )?;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#dispatchRestoreInstanceState
// cite: frameworks-base ViewGroup.java#dispatchThawSelfOnly
pub(crate) fn dispatch_restore(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view, container]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let depth = call.depth() + 1;
    let id = vm.view_id_from_value(view).unwrap_or(NO_ID);
    if id == NO_ID {
        return Ok(Some(DexExecutionResult::Void));
    }
    let state = vm.call_java_method(
        container,
        "get",
        &["I"],
        "Ljava/lang/Object;",
        &[DexValue::Int(id)],
        depth,
    )?;
    if state != DexValue::Null {
        vm.call_java_method(
            view,
            "onRestoreInstanceState",
            &[PARCELABLE],
            "V",
            &[state],
            depth,
        )?;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#dispatchSaveInstanceState, PARENT_SAVE_DISABLED
pub(crate) fn dispatch_save_to_group(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    dispatch_save(call)?;
    dispatch_to_children(call, "dispatchSaveInstanceState")
}

// cite: frameworks-base ViewGroup.java#dispatchRestoreInstanceState, PARENT_SAVE_DISABLED
pub(crate) fn dispatch_restore_to_group(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    dispatch_restore(call)?;
    dispatch_to_children(call, "dispatchRestoreInstanceState")
}

fn dispatch_to_children(
    call: &FrameworkCall<'_>,
    dispatcher: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some([group, container]) = call.args() else {
        return Ok(None);
    };
    let children = call
        .view()
        .view_group_children
        .get_value(group)
        .cloned()
        .unwrap_or_default();
    for child in children {
        let from_parent = call.read_field(&child, &view_save_from_parent_enabled_field());
        if from_parent != Some(DexValue::Int(0)) {
            call.vm().call_java_method(
                &child,
                dispatcher,
                &[SPARSE_ARRAY],
                "V",
                std::slice::from_ref(container),
                call.depth() + 1,
            )?;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#onSaveInstanceState
pub(crate) fn save_view(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(empty_state())))
}

// cite: frameworks-base View.java#onRestoreInstanceState
pub(crate) fn restore_view(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn save_compound_button(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let super_state = text_state(call)?;
    CHECKED.save(call, super_state)
}

pub(crate) fn restore_compound_button(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some([view, state]) = call.args() {
        if let Some(super_state) = call.read_field(state, &super_state_field()) {
            restore_text_state(call, view, &super_state)?;
        }
    }
    CHECKED.restore(call)
}

pub(crate) fn save_progress_bar(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    PROGRESS.save(call, empty_state())
}

pub(crate) fn restore_progress_bar(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    PROGRESS.restore(call)
}

pub(crate) fn save_spinner(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    SELECTION.save(call, empty_state())
}

pub(crate) fn restore_spinner(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let position = call
        .arg(1)
        .and_then(|state| call.read_field(state, &SELECTION.field()));
    if position == Some(DexValue::Int(INVALID_POSITION)) {
        return Ok(Some(DexExecutionResult::Void));
    }
    SELECTION.restore(call)
}

pub(crate) fn save_scroll_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    SCROLL_Y.save(call, empty_state())
}

pub(crate) fn restore_scroll_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    SCROLL_Y.restore(call)
}

pub(crate) fn save_horizontal_scroll_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    SCROLL_X.save(call, empty_state())
}

pub(crate) fn restore_horizontal_scroll_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    SCROLL_X.restore(call)
}

pub(crate) fn save_text_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    text_state(call).map(|state| Some(DexExecutionResult::Value(state)))
}

pub(crate) fn restore_text_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([view, state]) = call.args() else {
        return Ok(None);
    };
    restore_text_state(call, view, state)?;
    Ok(Some(DexExecutionResult::Void))
}

fn text_field() -> DexFieldId {
    saved_field(TEXT_SAVED_STATE, "text", CHAR_SEQUENCE)
}

fn selection_fields() -> [DexFieldId; 2] {
    ["selStart", "selEnd"].map(|name| saved_field(TEXT_SAVED_STATE, name, "I"))
}

// cite: frameworks-base TextView.java#onSaveInstanceState, getFreezesText
fn text_state(call: &FrameworkCall<'_>) -> Result<DexValue> {
    let Some([view]) = call.args() else {
        return Ok(empty_state());
    };
    let vm = call.vm();
    let depth = call.depth() + 1;
    let freezes_text = vm.call_java_method(view, "getFreezesText", &[], "Z", &[], depth)?;
    if freezes_text == DexValue::Int(0) {
        return Ok(empty_state());
    }
    let text = match vm.read_stored_instance_field(view, &text_view_text_field()) {
        Some(text @ (DexValue::Object(_) | DexValue::Reference(_))) => vm.new_java_object(
            "Landroid/text/SpannableStringBuilder;",
            &[CHAR_SEQUENCE],
            &[text],
            depth,
        )?,
        Some(text @ DexValue::String(_)) => text,
        _ => DexValue::String(Rc::from("")),
    };
    let state = new_state(vm, TEXT_SAVED_STATE, empty_state());
    vm.write_stored_instance_field(&state, &text_field(), text);
    let selection = [
        text_view_selection_start_field(),
        text_view_selection_end_field(),
    ];
    for (field, saved) in selection.iter().zip(&selection_fields()) {
        if let Some(position) = vm.read_text_view_selection(view, field) {
            vm.write_stored_instance_field(&state, saved, DexValue::Int(position));
        }
    }
    Ok(state)
}

// cite: frameworks-base TextView.java#onRestoreInstanceState
fn restore_text_state(call: &FrameworkCall<'_>, view: &DexValue, state: &DexValue) -> Result<()> {
    let Some(text) = call.read_field(state, &text_field()) else {
        return Ok(());
    };
    let vm = call.vm();
    vm.call_java_method(
        view,
        "setText",
        &[CHAR_SEQUENCE],
        "V",
        &[text],
        call.depth() + 1,
    )?;
    let [start, end] = selection_fields().map(|field| call.read_field(state, &field));
    let length = vm.text_view_text_length(view).unwrap_or(0);
    if let (Some(DexValue::Int(start)), Some(DexValue::Int(end))) = (start, end) {
        if start <= length && end <= length {
            vm.write_text_view_selection(view, start, end);
        }
    }
    Ok(())
}

fn check_state_field() -> DexFieldId {
    saved_field(
        LIST_SAVED_STATE,
        "checkState",
        "Landroid/util/SparseBooleanArray;",
    )
}

// cite: frameworks-base AbsListView.java#onSaveInstanceState
pub(crate) fn save_list_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view]) = call.args() else {
        return Ok(None);
    };
    let state = new_state(call.vm(), LIST_SAVED_STATE, empty_state());
    let checked = call.read_field(view, &abs_list_check_states_field());
    if let Some(checked) = checked.filter(|checked| *checked != DexValue::Null) {
        let copy = call.vm().call_java_method(
            &checked,
            "clone",
            &[],
            "Landroid/util/SparseBooleanArray;",
            &[],
            call.depth() + 1,
        )?;
        call.write_field(&state, &check_state_field(), copy);
    }
    Ok(Some(DexExecutionResult::Value(state)))
}

// cite: frameworks-base AbsListView.java#onRestoreInstanceState
pub(crate) fn restore_list_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([view, state]) = call.args() else {
        return Ok(None);
    };
    if let Some(checked) = call.read_field(state, &check_state_field()) {
        call.write_field(view, &abs_list_check_states_field(), checked);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PhoneWindow.java#VIEWS_TAG, FOCUSED_ID_TAG
const VIEWS_TAG: &str = "android:views";
const FOCUSED_ID_TAG: &str = "android:focusedViewId";

// cite: frameworks-base PhoneWindow.java#saveHierarchyState
pub(crate) fn save_window_state(
    vm: &dyn FrameworkVm,
    content: &[DexValue],
    depth: usize,
) -> Result<DexValue> {
    let window_state = vm.new_java_object("Landroid/os/Bundle;", &[], &[], depth)?;
    let states = vm.new_java_object(SPARSE_ARRAY, &[], &[], depth)?;
    for view in content {
        vm.call_java_method(
            view,
            "saveHierarchyState",
            &[SPARSE_ARRAY],
            "V",
            std::slice::from_ref(&states),
            depth,
        )?;
    }
    vm.call_java_method(
        &window_state,
        "putSparseParcelableArray",
        &["Ljava/lang/String;", SPARSE_ARRAY],
        "V",
        &[DexValue::String(Rc::from(VIEWS_TAG)), states],
        depth,
    )?;
    let focused_id = content
        .iter()
        .find_map(|view| crate::input_dispatcher::find_focus_in_subtree(vm, view))
        .and_then(|view| vm.view_id_from_value(&view));
    if let Some(id) = focused_id.filter(|id| *id != NO_ID) {
        vm.call_java_method(
            &window_state,
            "putInt",
            &["Ljava/lang/String;", "I"],
            "V",
            &[
                DexValue::String(Rc::from(FOCUSED_ID_TAG)),
                DexValue::Int(id),
            ],
            depth,
        )?;
    }
    Ok(window_state)
}

// cite: frameworks-base PhoneWindow.java#restoreHierarchyState
pub(crate) fn restore_window_state(
    vm: &dyn FrameworkVm,
    content: &[DexValue],
    window_state: &DexValue,
    depth: usize,
) -> Result<()> {
    let states = vm.call_java_method(
        window_state,
        "getSparseParcelableArray",
        &["Ljava/lang/String;"],
        SPARSE_ARRAY,
        &[DexValue::String(Rc::from(VIEWS_TAG))],
        depth,
    )?;
    for view in content {
        vm.call_java_method(
            view,
            "restoreHierarchyState",
            &[SPARSE_ARRAY],
            "V",
            std::slice::from_ref(&states),
            depth,
        )?;
    }
    let focused_id = vm.call_java_method(
        window_state,
        "getInt",
        &["Ljava/lang/String;", "I"],
        "I",
        &[
            DexValue::String(Rc::from(FOCUSED_ID_TAG)),
            DexValue::Int(NO_ID),
        ],
        depth,
    )?;
    let focused = match focused_id {
        DexValue::Int(id) if id != NO_ID => content
            .iter()
            .find_map(|view| vm.find_view_in_subtree(view, id, 0)),
        _ => None,
    };
    if let Some(view) = focused {
        vm.call_java_method(&view, "requestFocus", &[], "Z", &[], depth)?;
    }
    Ok(())
}
