use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::{FenestraError, Result};
use crate::framework::android::service::dreams::active_dream;
use crate::framework::android::view::impls::helpers::{
    horizontal_scroll_view_scroll_x_field, runtime_view_root_value, view_enabled_field,
    view_reference, view_scroll_y_field, view_visibility_field,
};
use crate::framework::android::view::key_event::{
    allocate_key_event, KEYCODE_A, KEYCODE_BACK, KEYCODE_C, KEYCODE_DEL, KEYCODE_DPAD_CENTER,
    KEYCODE_DPAD_DOWN, KEYCODE_DPAD_LEFT, KEYCODE_DPAD_RIGHT, KEYCODE_DPAD_UP, KEYCODE_ENTER,
    KEYCODE_FORWARD_DEL, KEYCODE_MENU, KEYCODE_MOVE_END, KEYCODE_MOVE_HOME, KEYCODE_NUMPAD_ENTER,
    KEYCODE_TAB, KEYCODE_V, KEYCODE_X, KEY_ACTION_DOWN, KEY_ACTION_UP, META_ALT_MASK,
    META_CTRL_MASK, META_META_MASK, META_SHIFT_MASK, SOURCE_KEYBOARD,
};
use crate::framework::constants::ANDROID_CONTENT_VIEW_ID;
use crate::framework::helpers::{
    dex_value_is_object_like, map_identity_key, value_class_descriptor,
};
use crate::framework::state::{
    ActivePointer, KeyEventData, MotionEventData, MotionPointerSample, TouchTarget, WindowKind,
};
use crate::framework::vm::FrameworkVm;
use crate::input::{
    HostCursorKind, HostInputEvent, InputDispatchOutcome, InputKey, PointerToolType,
};
use crate::trace;

// cite: frameworks-base MotionEvent.java#INVALID_POINTER_ID, ACTION_MASK, ACTION_POINTER_INDEX_MASK, ACTION_POINTER_INDEX_SHIFT, ACTION_DOWN, ACTION_UP, ACTION_MOVE, ACTION_CANCEL, ACTION_OUTSIDE, ACTION_POINTER_DOWN, ACTION_POINTER_UP, ACTION_HOVER_MOVE, ACTION_SCROLL, ACTION_HOVER_ENTER, ACTION_HOVER_EXIT
pub(crate) const INVALID_POINTER_ID: i32 = -1;
pub(crate) const ACTION_MASK: i32 = 0xff;
pub(crate) const ACTION_POINTER_INDEX_MASK: i32 = 0xff00;
pub(crate) const ACTION_POINTER_INDEX_SHIFT: i32 = 8;
pub(crate) const ACTION_DOWN: i32 = 0;
pub(crate) const ACTION_UP: i32 = 1;
pub(crate) const ACTION_MOVE: i32 = 2;
pub(crate) const ACTION_CANCEL: i32 = 3;
pub(crate) const ACTION_OUTSIDE: i32 = 4;
pub(crate) const ACTION_POINTER_DOWN: i32 = 5;
pub(crate) const ACTION_POINTER_UP: i32 = 6;
pub(crate) const ACTION_HOVER_MOVE: i32 = 7;
pub(crate) const ACTION_SCROLL: i32 = 8;
pub(crate) const ACTION_HOVER_ENTER: i32 = 9;
pub(crate) const ACTION_HOVER_EXIT: i32 = 10;

// cite: frameworks-base MotionEvent.java#AXIS_X, AXIS_Y, AXIS_PRESSURE, AXIS_SIZE, AXIS_ORIENTATION, AXIS_VSCROLL, AXIS_HSCROLL
pub(crate) const AXIS_X: i32 = 0;
pub(crate) const AXIS_Y: i32 = 1;
pub(crate) const AXIS_PRESSURE: i32 = 2;
pub(crate) const AXIS_SIZE: i32 = 3;
pub(crate) const AXIS_ORIENTATION: i32 = 8;
pub(crate) const AXIS_VSCROLL: i32 = 9;
pub(crate) const AXIS_HSCROLL: i32 = 10;

// cite: frameworks-base MotionEvent.java#BUTTON_PRIMARY, BUTTON_SECONDARY, BUTTON_TERTIARY, BUTTON_BACK, BUTTON_FORWARD
pub(crate) const BUTTON_PRIMARY: i32 = 1 << 0;
pub(crate) const BUTTON_SECONDARY: i32 = 1 << 1;
pub(crate) const BUTTON_TERTIARY: i32 = 1 << 2;
pub(crate) const BUTTON_BACK: i32 = 1 << 3;
pub(crate) const BUTTON_FORWARD: i32 = 1 << 4;

// cite: frameworks-base MotionEvent.java#TOOL_TYPE_UNKNOWN, TOOL_TYPE_FINGER, TOOL_TYPE_STYLUS, TOOL_TYPE_MOUSE, TOOL_TYPE_ERASER
pub(crate) const TOOL_TYPE_UNKNOWN: i32 = 0;
pub(crate) const TOOL_TYPE_FINGER: i32 = 1;
pub(crate) const TOOL_TYPE_STYLUS: i32 = 2;
pub(crate) const TOOL_TYPE_MOUSE: i32 = 3;
pub(crate) const TOOL_TYPE_ERASER: i32 = 4;

// cite: frameworks-base InputDevice.java#SOURCE_TOUCHSCREEN, SOURCE_MOUSE
pub(crate) const SOURCE_TOUCHSCREEN: i32 = 0x0000_1002;
pub(crate) const SOURCE_MOUSE: i32 = 0x0000_2002;

// cite: frameworks-base ViewConfiguration.java#DEFAULT_LONG_PRESS_TIMEOUT
pub(crate) const LONG_PRESS_TIMEOUT_MILLIS: i64 = 400;

// cite: frameworks-base View.java#CheckForLongPress
pub(crate) const CHECK_FOR_LONG_PRESS: &str = "Landroid/view/View$CheckForLongPress;";

fn motion_field(name: &str, ty: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        type_descriptor: ty.to_owned(),
        name: name.to_owned(),
    }
}

fn view_field(name: &str, ty: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: ty.to_owned(),
        name: name.to_owned(),
    }
}

// cite: frameworks-base MotionEvent.java#obtain
pub(crate) fn allocate_motion_event(vm: &dyn FrameworkVm, data: MotionEventData) -> DexValue {
    let event = vm.allocate_object("Landroid/view/MotionEvent;".to_owned());
    let key = map_identity_key(&event);
    let primary = data.pointers.first();
    let x = primary.map(|p| p.x + data.x_offset).unwrap_or(0.0);
    let y = primary.map(|p| p.y + data.y_offset).unwrap_or(0.0);
    let pressure = primary.map(|p| p.pressure).unwrap_or(0.0);

    vm.write_stored_instance_field(
        &event,
        &motion_field("action", "I"),
        DexValue::Int(data.action),
    );
    vm.write_stored_instance_field(
        &event,
        &motion_field("metaState", "I"),
        DexValue::Int(data.meta_state),
    );
    vm.write_stored_instance_field(
        &event,
        &motion_field("downTime", "J"),
        DexValue::Long(data.down_time),
    );
    vm.write_stored_instance_field(
        &event,
        &motion_field("eventTime", "J"),
        DexValue::Long(data.event_time),
    );
    vm.write_stored_instance_field(&event, &motion_field("x", "F"), DexValue::Float(x));
    vm.write_stored_instance_field(&event, &motion_field("y", "F"), DexValue::Float(y));
    vm.write_stored_instance_field(
        &event,
        &motion_field("pressure", "F"),
        DexValue::Float(pressure),
    );
    vm.write_stored_instance_field(
        &event,
        &motion_field("source", "I"),
        DexValue::Int(data.source),
    );

    vm.framework()
        .input
        .borrow_mut()
        .motion_events
        .insert(key, data);
    event
}

pub(crate) fn read_motion_event_data(
    vm: &dyn FrameworkVm,
    event: &DexValue,
) -> Option<MotionEventData> {
    if !dex_value_is_object_like(event) {
        return None;
    }
    let key = map_identity_key(event);
    if let Some(data) = vm
        .framework()
        .input
        .borrow()
        .motion_events
        .get(&key)
        .cloned()
    {
        return Some(data);
    }

    let action = match vm.read_stored_instance_field(event, &motion_field("action", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => return None,
    };
    let x = match vm.read_stored_instance_field(event, &motion_field("x", "F")) {
        Some(DexValue::Float(v)) => v,
        _ => 0.0,
    };
    let y = match vm.read_stored_instance_field(event, &motion_field("y", "F")) {
        Some(DexValue::Float(v)) => v,
        _ => 0.0,
    };
    let down_time = match vm.read_stored_instance_field(event, &motion_field("downTime", "J")) {
        Some(DexValue::Long(v)) => v,
        _ => 0,
    };
    let event_time = match vm.read_stored_instance_field(event, &motion_field("eventTime", "J")) {
        Some(DexValue::Long(v)) => v,
        _ => 0,
    };
    let meta_state = match vm.read_stored_instance_field(event, &motion_field("metaState", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    let pressure = match vm.read_stored_instance_field(event, &motion_field("pressure", "F")) {
        Some(DexValue::Float(v)) => v,
        _ => 1.0,
    };
    let source = match vm.read_stored_instance_field(event, &motion_field("source", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => SOURCE_TOUCHSCREEN,
    };

    Some(MotionEventData {
        action,
        down_time,
        event_time,
        source,
        device_id: 0,
        meta_state,
        button_state: 0,
        edge_flags: 0,
        flags: 0,
        x_offset: 0.0,
        y_offset: 0.0,
        pointers: vec![MotionPointerSample {
            pointer_id: 0,
            x,
            y,
            raw_x: x,
            raw_y: y,
            pressure,
            size: 1.0,
            tool_type: TOOL_TYPE_FINGER,
            vscroll: 0.0,
            hscroll: 0.0,
        }],
    })
}

pub(crate) fn update_motion_event_data(
    vm: &dyn FrameworkVm,
    event: &DexValue,
    mutate: impl FnOnce(&mut MotionEventData),
) -> Option<()> {
    let mut data = read_motion_event_data(vm, event)?;
    mutate(&mut data);
    let primary = data.pointers.first();
    let x = primary.map(|p| p.x + data.x_offset).unwrap_or(0.0);
    let y = primary.map(|p| p.y + data.y_offset).unwrap_or(0.0);
    vm.write_stored_instance_field(
        event,
        &motion_field("action", "I"),
        DexValue::Int(data.action),
    );
    vm.write_stored_instance_field(event, &motion_field("x", "F"), DexValue::Float(x));
    vm.write_stored_instance_field(event, &motion_field("y", "F"), DexValue::Float(y));
    vm.write_stored_instance_field(
        event,
        &motion_field("source", "I"),
        DexValue::Int(data.source),
    );
    let key = map_identity_key(event);
    vm.framework()
        .input
        .borrow_mut()
        .motion_events
        .insert(key, data);
    Some(())
}

// cite: frameworks-base ViewRootImpl.java#processPointerEvent, processGenericMotionEvent
pub(crate) fn dispatch_host_input(
    vm: &dyn FrameworkVm,
    event: &HostInputEvent,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    match event {
        HostInputEvent::PointerDown {
            pointer_id,
            x,
            y,
            button_state,
            tool_type,
            modifiers,
            on_projected_target,
        } => dispatch_pointer_down(
            vm,
            *pointer_id,
            *x,
            *y,
            *button_state,
            *tool_type,
            *modifiers,
            *on_projected_target,
            depth,
        ),
        HostInputEvent::PointerMove {
            pointer_id,
            x,
            y,
            button_state,
            tool_type,
            modifiers,
        } => dispatch_pointer_move(
            vm,
            *pointer_id,
            *x,
            *y,
            *button_state,
            *tool_type,
            *modifiers,
            depth,
        ),
        HostInputEvent::PointerUp {
            pointer_id,
            x,
            y,
            button_state,
            tool_type,
            modifiers,
        } => dispatch_pointer_up(
            vm,
            *pointer_id,
            *x,
            *y,
            *button_state,
            *tool_type,
            *modifiers,
            depth,
        ),
        HostInputEvent::PointerCancel { pointer_id } => {
            dispatch_pointer_cancel(vm, *pointer_id, depth)
        }
        HostInputEvent::PointerHover { x, y, modifiers } => {
            dispatch_pointer_hover(vm, *x, *y, *modifiers, depth)
        }
        HostInputEvent::PointerHoverExit { x, y } => dispatch_pointer_hover_exit(vm, *x, *y, depth),
        HostInputEvent::Scroll {
            x,
            y,
            delta_x,
            delta_y,
            modifiers,
        } => dispatch_scroll_event(vm, *x, *y, *delta_x, *delta_y, *modifiers, depth),
        HostInputEvent::KeyDown {
            key_code,
            meta_state,
            repeat_count,
            characters,
        } => dispatch_host_key_event(
            vm,
            KEY_ACTION_DOWN,
            *key_code,
            *meta_state,
            *repeat_count,
            characters.as_deref(),
            depth,
        ),
        HostInputEvent::KeyUp {
            key_code,
            meta_state,
        } => dispatch_host_key_event(vm, KEY_ACTION_UP, *key_code, *meta_state, 0, None, depth),
        HostInputEvent::TextInput { text } => dispatch_host_text_input(vm, text, depth),
        HostInputEvent::Back => dispatch_back_action(vm, depth),
        HostInputEvent::WindowFocus { focused } => {
            dispatch_window_focus_changed(vm, *focused, depth)
        }
        HostInputEvent::SystemNightModeChanged { dark } => {
            let changed = vm.set_system_night_mode(*dark);
            Ok(InputDispatchOutcome {
                handled: i32::from(changed),
                cursor: HostCursorKind::Default,
            })
        }
    }
}

#[derive(Clone)]
struct OutsideWindowAction {
    kind: WindowKind,
    key: String,
    dialog_obj: Option<DexValue>,
    popup_obj: Option<DexValue>,
    root_view: Option<DexValue>,
    origin: (i32, i32),
    cancel_on_touch_outside: bool,
}

fn dispatch_pointer_down(
    vm: &dyn FrameworkVm,
    pointer_id: i32,
    screen_x: f32,
    screen_y: f32,
    button_state: i32,
    tool_type: PointerToolType,
    modifiers: i32,
    on_projected_target: bool,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let is_primary = {
        let input = vm.framework().input.borrow();
        input.active_pointers.is_empty()
    };

    let mut outside_handled = 0;
    let mut is_in_layout = false;
    if is_primary {
        let display_size = vm.display_size();
        let (hit, outside_actions, target_info) = {
            let mut window_state = vm.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            let hit = window_state.hit_test_point(screen_x.round() as i32, screen_y.round() as i32);
            let outside_actions = hit
                .watch_outside_window_ids
                .iter()
                .filter_map(|id| window_state.windows.iter().find(|w| w.id == *id))
                .map(|w| OutsideWindowAction {
                    kind: w.kind,
                    key: w.key.clone(),
                    dialog_obj: w.dialog_obj.clone(),
                    popup_obj: w.popup_obj.clone(),
                    root_view: w.root_view.clone(),
                    origin: (w.resolved_frame.x, w.resolved_frame.y),
                    cancel_on_touch_outside: w.cancel_on_touch_outside,
                })
                .collect::<Vec<_>>();
            let target_info = hit.target_window_id.and_then(|id| {
                window_state.windows.iter().find(|w| w.id == id).map(|w| {
                    (
                        w.id,
                        w.key.clone(),
                        (w.resolved_frame.x, w.resolved_frame.y),
                        w.root_view.clone(),
                    )
                })
            });
            (hit, outside_actions, target_info)
        };

        for outside in outside_actions {
            if dispatch_outside_touch(vm, &outside, screen_x, screen_y, now, depth)? != 0 {
                outside_handled = 1;
            }
        }

        if hit.blocked_by_modal_window_id.is_some() {
            return Ok(InputDispatchOutcome {
                handled: 1,
                cursor: vm.framework().input.borrow().active_cursor,
            });
        }

        let has_window_root = matches!(&target_info, Some((_, _, _, Some(_))));
        let layout_root = if has_window_root {
            None
        } else {
            vm.layout_touch_root(screen_x, screen_y)
        };
        let mut input = vm.framework().input.borrow_mut();
        input.gesture_down_time = now;
        input.down_on_projected_target = on_projected_target;
        if let Some((wid, wkey, origin, root_view)) = target_info {
            input.captured_window_id = Some(wid);
            input.captured_window_key = Some(wkey);
            input.captured_window_origin = origin;
            input.captured_root_view = root_view;
        } else {
            input.captured_window_id = None;
            input.captured_window_key = None;
            input.captured_window_origin = (0, 0);
            input.captured_root_view = None;
        }
        is_in_layout = layout_root.is_some();
        if let Some((root, origin)) = layout_root {
            input.captured_window_origin = origin;
            input.captured_root_view = Some(root);
        }
    }

    let (action, pointers, down_time, captured_root) = {
        let mut input = vm.framework().input.borrow_mut();
        let existing_idx = input
            .active_pointers
            .iter()
            .position(|p| p.pointer_id == pointer_id);
        let idx = if let Some(idx) = existing_idx {
            input.active_pointers[idx].screen_x = screen_x;
            input.active_pointers[idx].screen_y = screen_y;
            input.active_pointers[idx].tool_type = tool_type.android_code();
            idx
        } else {
            input.active_pointers.push(ActivePointer {
                pointer_id,
                screen_x,
                screen_y,
                tool_type: tool_type.android_code(),
            });
            input.active_pointers.len() - 1
        };
        let action = if input.active_pointers.len() == 1 {
            ACTION_DOWN
        } else {
            ACTION_POINTER_DOWN | ((idx as i32) << ACTION_POINTER_INDEX_SHIFT)
        };
        let origin = input.captured_window_origin;
        let samples = build_pointer_samples(&input.active_pointers, origin, 1.0);
        (
            action,
            samples,
            input.gesture_down_time,
            input.captured_root_view.clone(),
        )
    };

    let Some(root_view) = resolve_dispatch_root(vm, captured_root) else {
        vm.framework().input.borrow_mut().clear_pointer_capture();
        return Ok(InputDispatchOutcome {
            handled: outside_handled,
            cursor: vm.framework().input.borrow().active_cursor,
        });
    };

    let source = if tool_type == PointerToolType::Mouse {
        SOURCE_MOUSE
    } else {
        SOURCE_TOUCHSCREEN
    };
    let motion = allocate_motion_event(
        vm,
        MotionEventData {
            action,
            down_time,
            event_time: now,
            source,
            device_id: 0,
            meta_state: modifiers,
            button_state,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers,
        },
    );
    trace::event(
        "input",
        format!("dispatch pointer down action={action} x={screen_x:.1} y={screen_y:.1}"),
    );
    let handled = dispatch_window_touch_event(vm, &root_view, &motion, depth)?;
    // cite: frameworks-base ViewGroup.java#dispatchTouchEvent, mFirstTouchTarget
    if is_in_layout && handled == 0 {
        vm.framework().input.borrow_mut().clear_pointer_capture();
    }
    Ok(InputDispatchOutcome {
        handled: i32::from(handled != 0 || outside_handled != 0),
        cursor: vm.framework().input.borrow().active_cursor,
    })
}

fn dispatch_pointer_move(
    vm: &dyn FrameworkVm,
    pointer_id: i32,
    screen_x: f32,
    screen_y: f32,
    button_state: i32,
    tool_type: PointerToolType,
    modifiers: i32,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let (pointers, down_time, captured_root) = {
        let mut input = vm.framework().input.borrow_mut();
        let Some(ptr) = input
            .active_pointers
            .iter_mut()
            .find(|p| p.pointer_id == pointer_id)
        else {
            return Ok(InputDispatchOutcome {
                handled: 0,
                cursor: input.active_cursor,
            });
        };
        ptr.screen_x = screen_x;
        ptr.screen_y = screen_y;
        ptr.tool_type = tool_type.android_code();
        let origin = input.captured_window_origin;
        let samples = build_pointer_samples(&input.active_pointers, origin, 1.0);
        (
            samples,
            input.gesture_down_time,
            input.captured_root_view.clone(),
        )
    };

    let Some(root_view) = resolve_dispatch_root(vm, captured_root) else {
        return Ok(InputDispatchOutcome {
            handled: 0,
            cursor: vm.framework().input.borrow().active_cursor,
        });
    };

    let source = if tool_type == PointerToolType::Mouse {
        SOURCE_MOUSE
    } else {
        SOURCE_TOUCHSCREEN
    };
    let motion = allocate_motion_event(
        vm,
        MotionEventData {
            action: ACTION_MOVE,
            down_time,
            event_time: now,
            source,
            device_id: 0,
            meta_state: modifiers,
            button_state,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers,
        },
    );
    let handled = dispatch_window_touch_event(vm, &root_view, &motion, depth)?;
    Ok(InputDispatchOutcome {
        handled,
        cursor: vm.framework().input.borrow().active_cursor,
    })
}

fn dispatch_pointer_up(
    vm: &dyn FrameworkVm,
    pointer_id: i32,
    screen_x: f32,
    screen_y: f32,
    button_state: i32,
    tool_type: PointerToolType,
    modifiers: i32,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let (action, pointers, down_time, captured_root, is_final) = {
        let mut input = vm.framework().input.borrow_mut();
        let Some(idx) = input
            .active_pointers
            .iter()
            .position(|p| p.pointer_id == pointer_id)
        else {
            return Ok(InputDispatchOutcome {
                handled: 0,
                cursor: input.active_cursor,
            });
        };
        input.active_pointers[idx].screen_x = screen_x;
        input.active_pointers[idx].screen_y = screen_y;
        let is_final = input.active_pointers.len() == 1;
        let action = if is_final {
            ACTION_UP
        } else {
            ACTION_POINTER_UP | ((idx as i32) << ACTION_POINTER_INDEX_SHIFT)
        };
        let origin = input.captured_window_origin;
        let samples = build_pointer_samples(&input.active_pointers, origin, 0.0);
        let down_time = input.gesture_down_time;
        let captured_root = input.captured_root_view.clone();
        input.active_pointers.remove(idx);
        if is_final {
            input.clear_pointer_capture();
        }
        (action, samples, down_time, captured_root, is_final)
    };

    let Some(root_view) = resolve_dispatch_root(vm, captured_root) else {
        return Ok(InputDispatchOutcome {
            handled: 0,
            cursor: vm.framework().input.borrow().active_cursor,
        });
    };

    let source = if tool_type == PointerToolType::Mouse {
        SOURCE_MOUSE
    } else {
        SOURCE_TOUCHSCREEN
    };
    let motion = allocate_motion_event(
        vm,
        MotionEventData {
            action,
            down_time,
            event_time: now,
            source,
            device_id: 0,
            meta_state: modifiers,
            button_state,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers,
        },
    );
    let handled = dispatch_window_touch_event(vm, &root_view, &motion, depth)?;
    let _ = is_final;
    Ok(InputDispatchOutcome {
        handled,
        cursor: vm.framework().input.borrow().active_cursor,
    })
}

fn dispatch_pointer_cancel(
    vm: &dyn FrameworkVm,
    _pointer_id: Option<i32>,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let (pointers, down_time, captured_root) = {
        let mut input = vm.framework().input.borrow_mut();
        if input.active_pointers.is_empty() {
            input.clear_pointer_capture();
            return Ok(InputDispatchOutcome {
                handled: 0,
                cursor: input.active_cursor,
            });
        }
        let origin = input.captured_window_origin;
        let samples = build_pointer_samples(&input.active_pointers, origin, 0.0);
        let down_time = input.gesture_down_time;
        let captured_root = input.captured_root_view.clone();
        input.clear_pointer_capture();
        (samples, down_time, captured_root)
    };

    let Some(root_view) = resolve_dispatch_root(vm, captured_root) else {
        return Ok(InputDispatchOutcome {
            handled: 0,
            cursor: vm.framework().input.borrow().active_cursor,
        });
    };

    let motion = allocate_motion_event(
        vm,
        MotionEventData {
            action: ACTION_CANCEL,
            down_time,
            event_time: now,
            source: SOURCE_TOUCHSCREEN,
            device_id: 0,
            meta_state: 0,
            button_state: 0,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers,
        },
    );
    let handled = dispatch_window_touch_event(vm, &root_view, &motion, depth)?;
    Ok(InputDispatchOutcome {
        handled,
        cursor: vm.framework().input.borrow().active_cursor,
    })
}

// cite: frameworks-base ViewRootImpl.java#processPointerEvent, maybeUpdatePointerIcon
fn dispatch_pointer_hover(
    vm: &dyn FrameworkVm,
    screen_x: f32,
    screen_y: f32,
    modifiers: i32,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let display_size = vm.display_size();
    let target = {
        let mut window_state = vm.framework().window.borrow_mut();
        window_state.set_display_size(display_size.width(), display_size.height());
        let hit = window_state.hit_test_point(screen_x.round() as i32, screen_y.round() as i32);
        hit.target_window_id.and_then(|id| {
            window_state.windows.iter().find(|w| w.id == id).map(|w| {
                (
                    w.id,
                    w.key.clone(),
                    (w.resolved_frame.x, w.resolved_frame.y),
                    w.root_view.clone(),
                )
            })
        })
    };

    let prev_hover_id = vm.framework().input.borrow().hover_window_id;
    let next_hover_id = target.as_ref().map(|(id, _, _, _)| *id);
    let mut handled = 0;

    if prev_hover_id != next_hover_id {
        if let Some(prev_id) = prev_hover_id {
            let prev_root = vm
                .framework()
                .window
                .borrow()
                .windows
                .iter()
                .find(|w| w.id == prev_id)
                .and_then(|w| {
                    Some((
                        w.root_view.clone(),
                        (w.resolved_frame.x, w.resolved_frame.y),
                    ))
                });
            if let Some((root_opt, origin)) = prev_root {
                if let Some(root) = resolve_dispatch_root(vm, root_opt) {
                    let exit_event = allocate_single_motion_event(
                        vm,
                        ACTION_HOVER_EXIT,
                        screen_x,
                        screen_y,
                        origin,
                        SOURCE_MOUSE,
                        TOOL_TYPE_MOUSE,
                        modifiers,
                        0,
                        0.0,
                        0.0,
                        now,
                    );
                    handled |= dispatch_window_hover_event(vm, &root, &exit_event, depth)?;
                }
            }
        }
        {
            let mut input = vm.framework().input.borrow_mut();
            input.hover_window_id = next_hover_id;
            input.hover_window_key = target.as_ref().map(|(_, k, _, _)| k.clone());
        }
        if let Some((_, _, origin, root_opt)) = target.as_ref() {
            if let Some(root) = resolve_dispatch_root(vm, root_opt.clone()) {
                let enter_event = allocate_single_motion_event(
                    vm,
                    ACTION_HOVER_ENTER,
                    screen_x,
                    screen_y,
                    *origin,
                    SOURCE_MOUSE,
                    TOOL_TYPE_MOUSE,
                    modifiers,
                    0,
                    0.0,
                    0.0,
                    now,
                );
                handled |= dispatch_window_hover_event(vm, &root, &enter_event, depth)?;
            }
        }
    }

    let mut cursor = HostCursorKind::Default;
    if let Some((_, _, origin, root_opt)) = target {
        if let Some(root) = resolve_dispatch_root(vm, root_opt) {
            let move_event = allocate_single_motion_event(
                vm,
                ACTION_HOVER_MOVE,
                screen_x,
                screen_y,
                origin,
                SOURCE_MOUSE,
                TOOL_TYPE_MOUSE,
                modifiers,
                0,
                0.0,
                0.0,
                now,
            );
            handled |= dispatch_window_hover_event(vm, &root, &move_event, depth)?;
            cursor = resolve_cursor_for_view(vm, &root, &move_event);
        }
    }

    vm.framework().input.borrow_mut().active_cursor = cursor;
    Ok(InputDispatchOutcome { handled, cursor })
}

fn dispatch_pointer_hover_exit(
    vm: &dyn FrameworkVm,
    screen_x: f32,
    screen_y: f32,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let prev_hover_id = {
        let mut input = vm.framework().input.borrow_mut();
        input.active_cursor = HostCursorKind::Default;
        input.hover_window_key = None;
        input.hover_window_id.take()
    };
    let mut handled = 0;
    if let Some(prev_id) = prev_hover_id {
        let prev_root = vm
            .framework()
            .window
            .borrow()
            .windows
            .iter()
            .find(|w| w.id == prev_id)
            .map(|w| {
                (
                    w.root_view.clone(),
                    (w.resolved_frame.x, w.resolved_frame.y),
                )
            });
        if let Some((root_opt, origin)) = prev_root {
            if let Some(root) = resolve_dispatch_root(vm, root_opt) {
                let exit_event = allocate_single_motion_event(
                    vm,
                    ACTION_HOVER_EXIT,
                    screen_x,
                    screen_y,
                    origin,
                    SOURCE_MOUSE,
                    TOOL_TYPE_MOUSE,
                    0,
                    0,
                    0.0,
                    0.0,
                    now,
                );
                handled = dispatch_window_hover_event(vm, &root, &exit_event, depth)?;
            }
        }
    }
    Ok(InputDispatchOutcome {
        handled,
        cursor: HostCursorKind::Default,
    })
}

// cite: frameworks-base ViewRootImpl.java#processGenericMotionEvent
// cite: frameworks-base MotionEvent.java#ACTION_SCROLL, AXIS_VSCROLL, AXIS_HSCROLL
fn dispatch_scroll_event(
    vm: &dyn FrameworkVm,
    screen_x: f32,
    screen_y: f32,
    delta_x: f32,
    delta_y: f32,
    modifiers: i32,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let now = vm.main_thread_uptime_millis();
    let display_size = vm.display_size();
    let target = {
        let mut window_state = vm.framework().window.borrow_mut();
        window_state.set_display_size(display_size.width(), display_size.height());
        let hit = window_state.hit_test_point(screen_x.round() as i32, screen_y.round() as i32);
        hit.target_window_id.and_then(|id| {
            window_state.windows.iter().find(|w| w.id == id).map(|w| {
                (
                    (w.resolved_frame.x, w.resolved_frame.y),
                    w.root_view.clone(),
                )
            })
        })
    };

    let (origin, root_opt) = match target {
        Some((origin, Some(root))) => (origin, Some(root)),
        _ => match vm.layout_touch_root(screen_x, screen_y) {
            Some((root, origin)) => (origin, Some(root)),
            None => (target.map_or((0, 0), |(origin, _)| origin), None),
        },
    };
    let Some(root) = resolve_dispatch_root(vm, root_opt) else {
        return Ok(InputDispatchOutcome {
            handled: 0,
            cursor: vm.framework().input.borrow().active_cursor,
        });
    };

    let scroll_event = allocate_single_motion_event(
        vm,
        ACTION_SCROLL,
        screen_x,
        screen_y,
        origin,
        SOURCE_MOUSE,
        TOOL_TYPE_MOUSE,
        modifiers,
        0,
        delta_y,
        delta_x,
        now,
    );
    let handled = match dispatch_dream_generic_motion_event(vm, &scroll_event, depth)? {
        Some(handled) => handled,
        None => dispatch_view_generic_motion_event(vm, &root, &scroll_event, depth)?,
    };
    Ok(InputDispatchOutcome {
        handled,
        cursor: vm.framework().input.borrow().active_cursor,
    })
}

// cite: frameworks-base Dialog.java#onTouchEvent
// cite: frameworks-base PopupWindow.java#onTouchEvent
fn dispatch_outside_touch(
    vm: &dyn FrameworkVm,
    outside: &OutsideWindowAction,
    screen_x: f32,
    screen_y: f32,
    now: i64,
    depth: usize,
) -> Result<i32> {
    if outside.kind == WindowKind::Dialog && outside.cancel_on_touch_outside {
        if let Some(dialog) = &outside.dialog_obj {
            let invocation = DexInvocation {
                kind: DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: smallvec::smallvec![dialog.clone()],
            };
            vm.dialog_cancel_runtime_view(&invocation, depth + 1)?;
            return Ok(1);
        }
    }
    if outside.kind == WindowKind::Popup && outside.cancel_on_touch_outside {
        if let Some(popup) = &outside.popup_obj {
            let _ = vm.dismiss_popup_window_with_callback(popup, depth)?;
            return Ok(1);
        }
        vm.framework()
            .window
            .borrow_mut()
            .remove_window(&outside.key);
        return Ok(1);
    }
    if let Some(root) = &outside.root_view {
        let motion = allocate_single_motion_event(
            vm,
            ACTION_OUTSIDE,
            screen_x,
            screen_y,
            outside.origin,
            SOURCE_TOUCHSCREEN,
            TOOL_TYPE_FINGER,
            0,
            0,
            0.0,
            0.0,
            now,
        );
        return dispatch_view_touch_event(vm, root, &motion, depth + 1);
    }
    Ok(0)
}

fn build_pointer_samples(
    pointers: &[ActivePointer],
    origin: (i32, i32),
    pressure: f32,
) -> Vec<MotionPointerSample> {
    pointers
        .iter()
        .map(|p| MotionPointerSample {
            pointer_id: p.pointer_id,
            x: p.screen_x - origin.0 as f32,
            y: p.screen_y - origin.1 as f32,
            raw_x: p.screen_x,
            raw_y: p.screen_y,
            pressure,
            size: 1.0,
            tool_type: p.tool_type,
            vscroll: 0.0,
            hscroll: 0.0,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn allocate_single_motion_event(
    vm: &dyn FrameworkVm,
    action: i32,
    screen_x: f32,
    screen_y: f32,
    origin: (i32, i32),
    source: i32,
    tool_type: i32,
    meta_state: i32,
    button_state: i32,
    vscroll: f32,
    hscroll: f32,
    now: i64,
) -> DexValue {
    allocate_motion_event(
        vm,
        MotionEventData {
            action,
            down_time: now,
            event_time: now,
            source,
            device_id: 0,
            meta_state,
            button_state,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers: vec![MotionPointerSample {
                pointer_id: 0,
                x: screen_x - origin.0 as f32,
                y: screen_y - origin.1 as f32,
                raw_x: screen_x,
                raw_y: screen_y,
                pressure: 0.0,
                size: 1.0,
                tool_type,
                vscroll,
                hscroll,
            }],
        },
    )
}

pub(crate) fn resolve_dispatch_root(
    vm: &dyn FrameworkVm,
    preferred: Option<DexValue>,
) -> Option<DexValue> {
    if let Some(view) = preferred {
        if dex_value_is_object_like(&view) {
            return Some(view);
        }
    }
    let root = vm
        .framework()
        .view
        .borrow()
        .runtime_view_roots
        .last()
        .cloned();
    match root {
        Some(root) => runtime_view_root_value(&root),
        // cite: frameworks-base PhoneWindow.java#ID_ANDROID_CONTENT, mContentParent
        None => active_dream(vm).map(|_| view_reference(ANDROID_CONTENT_VIEW_ID)),
    }
}

// cite: frameworks-base View.java#onResolvePointerIcon
// cite: frameworks-base PointerIcon.java#TYPE_ARROW, TYPE_HAND, TYPE_TEXT, TYPE_CROSSHAIR, TYPE_GRAB, TYPE_GRABBING
fn resolve_cursor_for_view(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
) -> HostCursorKind {
    let children = vm
        .framework()
        .view
        .borrow()
        .view_group_children
        .get(&map_identity_key(view))
        .cloned()
        .unwrap_or_default();
    for child in children.iter().rev() {
        let (inside, off_x, off_y) = child_contains_event_point(vm, view, child, event);
        if !inside {
            continue;
        }
        if off_x != 0.0 || off_y != 0.0 {
            let _ = update_motion_event_data(vm, event, |d| {
                d.x_offset -= off_x;
                d.y_offset -= off_y;
            });
        }
        let child_cursor = resolve_cursor_for_view(vm, child, event);
        if off_x != 0.0 || off_y != 0.0 {
            let _ = update_motion_event_data(vm, event, |d| {
                d.x_offset += off_x;
                d.y_offset += off_y;
            });
        }
        if child_cursor != HostCursorKind::Default {
            return child_cursor;
        }
    }

    if let Some(icon) = vm.read_stored_instance_field(
        view,
        &view_field("mPointerIcon", "Landroid/view/PointerIcon;"),
    ) {
        let icon_type_field = DexFieldId {
            class_descriptor: "Landroid/view/PointerIcon;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "mType".to_owned(),
        };
        if let Some(DexValue::Int(icon_type)) =
            vm.read_stored_instance_field(&icon, &icon_type_field)
        {
            return match icon_type {
                1002 => HostCursorKind::Pointer,
                1007 => HostCursorKind::Crosshair,
                1008 => HostCursorKind::Text,
                1020 => HostCursorKind::Grab,
                1021 => HostCursorKind::Grabbing,
                _ => HostCursorKind::Default,
            };
        }
    }
    if let Some(desc) = value_class_descriptor(view) {
        if vm.descriptor_matches_type(desc, "Landroid/widget/EditText;") {
            return HostCursorKind::Text;
        }
    }
    HostCursorKind::Default
}

fn execute_guest_motion_bool_method(
    vm: &dyn FrameworkVm,
    receiver: &DexValue,
    class_descriptor: &str,
    method_name: &str,
    event: &DexValue,
    depth: usize,
) -> Result<Option<i32>> {
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: method_name.to_owned(),
        proto: DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/MotionEvent;".to_owned()],
        },
    };
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    else {
        return Ok(None);
    };
    match vm.execute_method(
        None,
        &resolved,
        Some(&[receiver.clone(), event.clone()]),
        depth + 1,
    )? {
        DexExecutionResult::Int(value) => Ok(Some(i32::from(value != 0))),
        DexExecutionResult::Parked(execution) => {
            vm.discard_parked_execution(&execution);
            Err(FenestraError::new(format!(
                "View.{method_name} parked without a guest-thread scheduler"
            )))
        }
        other => Err(FenestraError::new(format!(
            "View.{method_name} did not return boolean\nresult: {other}"
        ))),
    }
}

fn execute_view_motion_listener(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    listener_field: &DexFieldId,
    method_name: &str,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(listener) = vm.read_stored_instance_field(view, listener_field) else {
        return Ok(0);
    };
    if !dex_value_is_object_like(&listener) {
        return Ok(0);
    }
    let Some(class_descriptor) = value_class_descriptor(&listener) else {
        return Ok(0);
    };
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: method_name.to_owned(),
        proto: DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "Landroid/view/MotionEvent;".to_owned(),
            ],
        },
    };
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    else {
        return Ok(0);
    };
    match vm.execute_method(
        None,
        &resolved,
        Some(&[listener, view.clone(), event.clone()]),
        depth + 1,
    )? {
        DexExecutionResult::Int(value) => Ok(i32::from(value != 0)),
        DexExecutionResult::Parked(execution) => {
            vm.discard_parked_execution(&execution);
            Err(FenestraError::new(format!(
                "{method_name} listener parked without a guest-thread scheduler"
            )))
        }
        other => Err(FenestraError::new(format!(
            "{method_name} listener did not return boolean\nresult: {other}"
        ))),
    }
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, buildTouchDispatchChildList
fn children_that_take_events(vm: &dyn FrameworkVm, group: &DexValue) -> Vec<DexValue> {
    let children = vm.view_group_children_in_drawing_order(group);
    if !vm.is_layout_managed(group) && !vm.is_nested_in_layout_managed_view(group) {
        return children;
    }
    children
        .into_iter()
        .flat_map(|child| {
            if vm.is_layout_managed(&child) || child_view_bounds(vm, &child).is_some() {
                vec![child]
            } else {
                children_that_take_events(vm, &child)
            }
        })
        .collect()
}

fn child_view_bounds(vm: &dyn FrameworkVm, child: &DexValue) -> Option<(i32, i32, i32, i32)> {
    let left = vm.read_view_bound(child, "left");
    let top = vm.read_view_bound(child, "top");
    let right = vm.read_view_bound(child, "right");
    let bottom = vm.read_view_bound(child, "bottom");
    if right > left && bottom > top {
        Some((left, top, right, bottom))
    } else {
        None
    }
}

// cite: frameworks-base ViewGroup.java#isTransformedTouchPointInView, dispatchTransformedTouchEvent
// cite: frameworks-base View.java#canReceivePointerEvents
fn child_contains_event_point(
    vm: &dyn FrameworkVm,
    group: &DexValue,
    child: &DexValue,
    event: &DexValue,
) -> (bool, f32, f32) {
    const VISIBLE: i32 = 0;
    let (off_x, off_y) = child_event_offset(vm, group, child);
    let is_visible = matches!(
        vm.read_stored_instance_field(child, &view_visibility_field()),
        None | Some(DexValue::Int(VISIBLE))
    );
    let Some((left, top, right, bottom)) = child_view_bounds(vm, child).filter(|_| is_visible)
    else {
        return (false, 0.0, 0.0);
    };
    let Some(data) = read_motion_event_data(vm, event) else {
        return (false, 0.0, 0.0);
    };
    let Some(primary) = data.pointers.first() else {
        return (false, 0.0, 0.0);
    };
    let x = primary.x + data.x_offset - off_x;
    let y = primary.y + data.y_offset - off_y;
    let inside = x >= 0.0 && x < (right - left) as f32 && y >= 0.0 && y < (bottom - top) as f32;
    (inside, off_x, off_y)
}

// cite: frameworks-base ViewGroup.java#dispatchTransformedTouchEvent
fn child_event_offset(vm: &dyn FrameworkVm, group: &DexValue, child: &DexValue) -> (f32, f32) {
    let [left, top, _, _] = vm.place_in_list(child);
    let scroll = |field: DexFieldId| match vm.read_stored_instance_field(group, &field) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    };
    (
        (left - scroll(horizontal_scroll_view_scroll_x_field())) as f32,
        (top - scroll(view_scroll_y_field())) as f32,
    )
}

fn dispatch_to_child(
    vm: &dyn FrameworkVm,
    child: &DexValue,
    offset: (f32, f32),
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let shift = |x: f32, y: f32| {
        update_motion_event_data(vm, event, |data| {
            data.x_offset += x;
            data.y_offset += y;
        });
    };
    shift(-offset.0, -offset.1);
    let handled = dispatch_view_touch_event(vm, child, event, depth + 1)?;
    shift(offset.0, offset.1);
    Ok(handled)
}

fn dispatch_dream_event(
    vm: &dyn FrameworkVm,
    method: &str,
    event_type: &str,
    event: &DexValue,
    depth: usize,
) -> Result<Option<i32>> {
    let Some(dream) = active_dream(vm) else {
        return Ok(None);
    };
    let arguments = std::slice::from_ref(event);
    match vm.call_java_method(&dream, method, &[event_type], "Z", arguments, depth)? {
        DexValue::Int(handled) => Ok(Some(handled)),
        other => Err(FenestraError::new(format!(
            "DreamService.{method} returned {other}, not a boolean"
        ))),
    }
}

// cite: frameworks-base DecorView.java#dispatchGenericMotionEvent
fn dispatch_dream_generic_motion_event(
    vm: &dyn FrameworkVm,
    event: &DexValue,
    depth: usize,
) -> Result<Option<i32>> {
    dispatch_dream_event(
        vm,
        "dispatchGenericMotionEvent",
        "Landroid/view/MotionEvent;",
        event,
        depth,
    )
}

// cite: frameworks-base DecorView.java#dispatchTouchEvent
pub(crate) fn dispatch_window_touch_event(
    vm: &dyn FrameworkVm,
    root: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    match dispatch_dream_event(
        vm,
        "dispatchTouchEvent",
        "Landroid/view/MotionEvent;",
        event,
        depth,
    )? {
        Some(handled) => Ok(handled),
        None => dispatch_view_touch_event(vm, root, event, depth),
    }
}

// cite: frameworks-base View.java#dispatchPointerEvent, dispatchGenericMotionEvent
fn dispatch_window_hover_event(
    vm: &dyn FrameworkVm,
    root: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    match dispatch_dream_generic_motion_event(vm, event, depth)? {
        Some(handled) => Ok(handled),
        None => dispatch_view_hover_event(vm, root, event, depth),
    }
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, onInterceptTouchEvent, requestDisallowInterceptTouchEvent
// cite: frameworks-base View.java#dispatchTouchEvent, onTouchEvent
pub(crate) fn dispatch_view_touch_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    if let Some(handled) = execute_guest_motion_bool_method(
        vm,
        view,
        class_descriptor,
        "dispatchTouchEvent",
        event,
        depth,
    )? {
        return Ok(handled);
    }

    dispatch_view_touch_event_default(vm, view, event, depth)
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, onInterceptTouchEvent, requestDisallowInterceptTouchEvent
// cite: frameworks-base View.java#dispatchTouchEvent
pub(crate) fn dispatch_view_touch_event_default(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    let Some(action) = read_motion_event_data(vm, event).map(|data| data.action) else {
        return Ok(0);
    };
    let action_masked = action & ACTION_MASK;
    let reset_touch_state = || {
        let mut input = vm.framework().input.borrow_mut();
        input.touch_targets.remove_value(view);
        drop(input);
        vm.write_stored_instance_field(view, &disallow_intercept_field(), DexValue::Int(0));
    };
    if action_masked == ACTION_DOWN {
        reset_touch_state();
    }

    let target = vm
        .framework()
        .input
        .borrow()
        .touch_targets
        .get_value(view)
        .cloned();
    let disallow_intercept = matches!(
        vm.read_stored_instance_field(view, &disallow_intercept_field()),
        Some(DexValue::Int(value)) if value != 0
    );
    let intercepted = if action_masked != ACTION_DOWN && target.is_none() {
        true
    } else if disallow_intercept {
        false
    } else {
        execute_guest_motion_bool_method(
            vm,
            view,
            class_descriptor,
            "onInterceptTouchEvent",
            event,
            depth,
        )?
        .is_some_and(|value| value != 0)
    };

    if action_masked == ACTION_DOWN && !intercepted {
        if let Some(target) = find_touch_target(vm, view, event, depth)? {
            let mut input = vm.framework().input.borrow_mut();
            input.touch_targets.insert_value(view, target);
            return Ok(1);
        }
    }

    let Some(target) = target else {
        return dispatch_touch_to_view_itself(vm, view, event, depth);
    };
    let handled = if intercepted || action_masked == ACTION_CANCEL {
        let set_action = |action| update_motion_event_data(vm, event, |data| data.action = action);
        set_action(ACTION_CANCEL);
        let handled = match &target {
            TouchTarget::Child(child) => dispatch_view_touch_event(vm, child, event, depth + 1)?,
            TouchTarget::ProjectedContents => 1,
        };
        set_action(action);
        handled
    } else {
        match &target {
            TouchTarget::Child(child) => {
                let offset = child_event_offset(vm, view, child);
                dispatch_to_child(vm, child, offset, event, depth)?
            }
            TouchTarget::ProjectedContents => i32::from(action_masked != ACTION_UP),
        }
    };
    if matches!(action_masked, ACTION_UP | ACTION_CANCEL) {
        reset_touch_state();
    } else if intercepted {
        let mut input = vm.framework().input.borrow_mut();
        input.touch_targets.remove_value(view);
    }
    Ok(handled)
}

// cite: frameworks-base ViewGroup.java#mFirstTouchTarget
pub(crate) fn a_view_holds_the_touch(vm: &dyn FrameworkVm) -> bool {
    let input = vm.framework().input.borrow();
    let Some(mut view) = input.captured_root_view.as_ref() else {
        return false;
    };
    loop {
        match input.touch_targets.get_value(view) {
            Some(TouchTarget::Child(child)) => view = child,
            Some(TouchTarget::ProjectedContents) => return false,
            None => return true,
        }
    }
}

fn disallow_intercept_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "disallowIntercept".to_owned(),
    }
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, addTouchTarget
fn find_touch_target(
    vm: &dyn FrameworkVm,
    group: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<Option<TouchTarget>> {
    for child in children_that_take_events(vm, group).iter().rev() {
        let (inside, off_x, off_y) = child_contains_event_point(vm, group, child, event);
        if inside && dispatch_to_child(vm, child, (off_x, off_y), event, depth)? != 0 {
            return Ok(Some(TouchTarget::Child(child.clone())));
        }
    }
    let lands_on_projected_target = vm.framework().input.borrow().down_on_projected_target
        && (vm.is_layout_managed(group) || vm.is_nested_in_layout_managed_view(group));
    Ok(lands_on_projected_target.then_some(TouchTarget::ProjectedContents))
}

// cite: frameworks-base View.java#dispatchTouchEvent
fn dispatch_touch_to_view_itself(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    if execute_view_motion_listener(
        vm,
        view,
        &view_field("onTouchListener", "Landroid/view/View$OnTouchListener;"),
        "onTouch",
        event,
        depth,
    )? != 0
    {
        return Ok(1);
    }

    if let Some(handled) =
        execute_guest_motion_bool_method(vm, view, class_descriptor, "onTouchEvent", event, depth)?
    {
        return Ok(handled);
    }

    builtin_view_on_touch_event(vm, view, event, depth)
}

// cite: frameworks-base View.java#onTouchEvent
// cite: frameworks-base AbsSeekBar.java#onTouchEvent, trackTouchEvent
// cite: frameworks-base TextView.java#onTouchEvent
pub(crate) fn builtin_view_on_touch_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(data) = read_motion_event_data(vm, event) else {
        return Ok(0);
    };
    let action_masked = data.action & ACTION_MASK;

    if let Some(class_descriptor) = value_class_descriptor(view) {
        if vm.descriptor_matches_type(class_descriptor, "Landroid/widget/AbsSeekBar;") {
            return handle_seek_bar_touch(vm, view, &data, action_masked, depth);
        }
        if vm.descriptor_matches_type(class_descriptor, "Landroid/widget/EditText;") {
            if action_masked == ACTION_UP {
                set_focused_view_with_callbacks(vm, Some(view.clone()), FOCUS_DOWN, depth)?;
            }
            return Ok(1);
        }
    }

    let view_key = map_identity_key(view);
    let is_clickable = vm
        .framework()
        .view
        .borrow()
        .view_click_listeners
        .contains_key(&view_key)
        || vm
            .framework()
            .view
            .borrow()
            .view_declared_on_click_handlers
            .contains_key(&view_key)
        || matches!(
            vm.read_stored_instance_field(view, &view_field("clickable", "Z")),
            Some(DexValue::Int(v)) if v != 0
        );
    let has_long_click_listener = vm
        .read_stored_instance_field(
            view,
            &view_field(
                "onLongClickListener",
                "Landroid/view/View$OnLongClickListener;",
            ),
        )
        .is_some_and(|v| dex_value_is_object_like(&v));
    let is_long_clickable = has_long_click_listener
        || matches!(
            vm.read_stored_instance_field(view, &view_field("longClickable", "Z")),
            Some(DexValue::Int(v)) if v != 0
        );

    if !is_clickable && !is_long_clickable {
        return Ok(0);
    }
    if matches!(
        vm.read_stored_instance_field(view, &view_enabled_field()),
        Some(DexValue::Int(0))
    ) {
        return Ok(1);
    }

    match action_masked {
        ACTION_DOWN => {
            vm.write_stored_instance_field(view, &view_field("pressed", "Z"), DexValue::Int(1));
            vm.write_stored_instance_field(view, &performed_long_press_field(), DexValue::Int(0));
            if is_long_clickable {
                check_for_long_click(vm, view);
            }
            Ok(1)
        }
        ACTION_UP => {
            let was_pressed = view_flag(vm, view, &view_field("pressed", "Z"));
            let was_long_pressed = view_flag(vm, view, &performed_long_press_field());
            vm.write_stored_instance_field(view, &view_field("pressed", "Z"), DexValue::Int(0));
            remove_long_press_check(vm, view);
            if is_clickable && was_pressed && !was_long_pressed {
                let invocation = DexInvocation {
                    kind: DexInvokeKind::Virtual,
                    range: false,
                    method_index: 0,
                    argument_registers: Default::default(),
                    arguments: smallvec::smallvec![view.clone()],
                };
                let _ = vm.perform_view_click(&invocation, depth + 1)?;
            }
            Ok(1)
        }
        ACTION_CANCEL => {
            vm.write_stored_instance_field(view, &view_field("pressed", "Z"), DexValue::Int(0));
            remove_long_press_check(vm, view);
            Ok(1)
        }
        ACTION_MOVE => {
            if !view_contains_event_point(vm, view, &data) {
                vm.write_stored_instance_field(view, &view_field("pressed", "Z"), DexValue::Int(0));
                remove_long_press_check(vm, view);
            }
            Ok(1)
        }
        _ => Ok(0),
    }
}

fn view_flag(vm: &dyn FrameworkVm, view: &DexValue, field: &DexFieldId) -> bool {
    matches!(vm.read_stored_instance_field(view, field), Some(DexValue::Int(value)) if value != 0)
}

// cite: frameworks-base View.java#mHasPerformedLongPress
fn performed_long_press_field() -> DexFieldId {
    view_field("hasPerformedLongPress", "Z")
}

fn long_press_view_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: CHECK_FOR_LONG_PRESS.to_owned(),
        type_descriptor: "Landroid/view/View;".to_owned(),
        name: "this$0".to_owned(),
    }
}

fn long_press_handler_key(view: &DexValue) -> String {
    format!("long press:{}", map_identity_key(view))
}

// cite: frameworks-base View.java#checkForLongClick, postDelayed
fn check_for_long_click(vm: &dyn FrameworkVm, view: &DexValue) {
    let check = vm.allocate_object(CHECK_FOR_LONG_PRESS.to_owned());
    vm.write_stored_instance_field(&check, &long_press_view_field(), view.clone());
    let key = long_press_handler_key(view);
    vm.vm_post_handler_runnable(key, check, LONG_PRESS_TIMEOUT_MILLIS, false);
}

// cite: frameworks-base View.java#removeLongPressCallback
fn remove_long_press_check(vm: &dyn FrameworkVm, view: &DexValue) {
    vm.remove_handler_runnables(&long_press_handler_key(view), None);
}

// cite: frameworks-base View.java#CheckForLongPress, performLongClick
pub(crate) fn run_long_press_check(
    vm: &dyn FrameworkVm,
    check: &DexValue,
    depth: usize,
) -> Result<()> {
    let Some(view) = vm.read_stored_instance_field(check, &long_press_view_field()) else {
        return Ok(());
    };
    let is_attached = vm.view_value_is_attached_to_window(&view);
    if is_attached
        && view_flag(vm, &view, &view_field("pressed", "Z"))
        && perform_view_long_click(vm, &view, depth)? != 0
    {
        vm.write_stored_instance_field(&view, &performed_long_press_field(), DexValue::Int(1));
    }
    Ok(())
}

// cite: frameworks-base View.java#pointInView
// cite: frameworks-base ViewConfiguration.java#TOUCH_SLOP
fn view_contains_event_point(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    data: &MotionEventData,
) -> bool {
    const TOUCH_SLOP: f32 = 8.0;
    let Some((left, top, right, bottom)) = child_view_bounds(vm, view) else {
        return true;
    };
    data.pointers.first().is_none_or(|pointer| {
        let x = pointer.x + data.x_offset;
        let y = pointer.y + data.y_offset;
        x >= -TOUCH_SLOP
            && y >= -TOUCH_SLOP
            && x < (right - left) as f32 + TOUCH_SLOP
            && y < (bottom - top) as f32 + TOUCH_SLOP
    })
}

// cite: frameworks-base AbsSeekBar.java#onTouchEvent, trackTouchEvent
// cite: frameworks-base SeekBar.java#onProgressRefresh, onStartTrackingTouch, onStopTrackingTouch
fn handle_seek_bar_touch(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    data: &MotionEventData,
    action_masked: i32,
    depth: usize,
) -> Result<i32> {
    let width =
        (vm.read_view_bound(view, "right") - vm.read_view_bound(view, "left")).max(1) as f32;
    let max_field = DexFieldId {
        class_descriptor: "Landroid/widget/ProgressBar;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mMax".to_owned(),
    };
    let progress_field = DexFieldId {
        class_descriptor: "Landroid/widget/ProgressBar;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mProgress".to_owned(),
    };
    let max_val = match vm.read_stored_instance_field(view, &max_field) {
        Some(DexValue::Int(v)) if v > 0 => v,
        _ => 100,
    };
    let local_x = data
        .pointers
        .first()
        .map(|p| p.x + data.x_offset)
        .unwrap_or(0.0);
    let ratio = (local_x / width).clamp(0.0, 1.0);
    let new_progress = (ratio * max_val as f32).round() as i32;

    let listener = vm.read_stored_instance_field(
        view,
        &DexFieldId {
            class_descriptor: "Landroid/widget/SeekBar;".to_owned(),
            type_descriptor: "Landroid/widget/SeekBar$OnSeekBarChangeListener;".to_owned(),
            name: "mOnSeekBarChangeListener".to_owned(),
        },
    );

    match action_masked {
        ACTION_DOWN => {
            vm.write_stored_instance_field(view, &view_field("pressed", "Z"), DexValue::Int(1));
            vm.write_stored_instance_field(view, &progress_field, DexValue::Int(new_progress));
            invoke_seek_bar_tracking(vm, listener.as_ref(), view, "onStartTrackingTouch", depth)?;
            invoke_seek_bar_progress(vm, listener.as_ref(), view, new_progress, depth)?;
            vm.framework().view.borrow_mut().request_draw_traversal();
            Ok(1)
        }
        ACTION_MOVE => {
            vm.write_stored_instance_field(view, &progress_field, DexValue::Int(new_progress));
            invoke_seek_bar_progress(vm, listener.as_ref(), view, new_progress, depth)?;
            vm.framework().view.borrow_mut().request_draw_traversal();
            Ok(1)
        }
        ACTION_UP | ACTION_CANCEL => {
            vm.write_stored_instance_field(view, &view_field("pressed", "Z"), DexValue::Int(0));
            if action_masked == ACTION_UP {
                vm.write_stored_instance_field(view, &progress_field, DexValue::Int(new_progress));
                invoke_seek_bar_progress(vm, listener.as_ref(), view, new_progress, depth)?;
            }
            invoke_seek_bar_tracking(vm, listener.as_ref(), view, "onStopTrackingTouch", depth)?;
            vm.framework().view.borrow_mut().request_draw_traversal();
            Ok(1)
        }
        _ => Ok(0),
    }
}

fn invoke_seek_bar_tracking(
    vm: &dyn FrameworkVm,
    listener: Option<&DexValue>,
    seek_bar: &DexValue,
    method_name: &str,
    depth: usize,
) -> Result<()> {
    let Some(listener) = listener.filter(|v| dex_value_is_object_like(v)) else {
        return Ok(());
    };
    let Some(desc) = value_class_descriptor(listener) else {
        return Ok(());
    };
    let method = DexMethodId {
        class_descriptor: desc.to_owned(),
        name: method_name.to_owned(),
        proto: DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/widget/SeekBar;".to_owned()],
        },
    };
    if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(desc, &method)? {
        let _ = vm.execute_method(
            None,
            &resolved,
            Some(&[listener.clone(), seek_bar.clone()]),
            depth + 1,
        )?;
    }
    Ok(())
}

fn invoke_seek_bar_progress(
    vm: &dyn FrameworkVm,
    listener: Option<&DexValue>,
    seek_bar: &DexValue,
    progress: i32,
    depth: usize,
) -> Result<()> {
    let Some(listener) = listener.filter(|v| dex_value_is_object_like(v)) else {
        return Ok(());
    };
    let Some(desc) = value_class_descriptor(listener) else {
        return Ok(());
    };
    let method = DexMethodId {
        class_descriptor: desc.to_owned(),
        name: "onProgressChanged".to_owned(),
        proto: DexProto {
            shorty: "VLIZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/widget/SeekBar;".to_owned(),
                "I".to_owned(),
                "Z".to_owned(),
            ],
        },
    };
    if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(desc, &method)? {
        let _ = vm.execute_method(
            None,
            &resolved,
            Some(&[
                listener.clone(),
                seek_bar.clone(),
                DexValue::Int(progress),
                DexValue::Int(1),
            ]),
            depth + 1,
        )?;
    }
    Ok(())
}

// cite: frameworks-base View.java#performLongClick
pub(crate) fn perform_view_long_click(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(listener) = vm.read_stored_instance_field(
        view,
        &view_field(
            "onLongClickListener",
            "Landroid/view/View$OnLongClickListener;",
        ),
    ) else {
        return Ok(0);
    };
    if !dex_value_is_object_like(&listener) {
        return Ok(0);
    }
    let Some(class_descriptor) = value_class_descriptor(&listener) else {
        return Ok(0);
    };
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: "onLongClick".to_owned(),
        proto: DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    else {
        return Ok(0);
    };
    match vm.execute_method(None, &resolved, Some(&[listener, view.clone()]), depth + 1)? {
        DexExecutionResult::Int(value) => Ok(i32::from(value != 0)),
        DexExecutionResult::Parked(execution) => {
            vm.discard_parked_execution(&execution);
            Err(FenestraError::new(
                "OnLongClickListener.onLongClick parked without a guest-thread scheduler",
            ))
        }
        other => Err(FenestraError::new(format!(
            "OnLongClickListener.onLongClick did not return boolean\nresult: {other}"
        ))),
    }
}

// cite: frameworks-base ViewGroup.java#dispatchHoverEvent
// cite: frameworks-base View.java#dispatchHoverEvent, onHoverEvent
pub(crate) fn dispatch_view_hover_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    if let Some(handled) = execute_guest_motion_bool_method(
        vm,
        view,
        class_descriptor,
        "dispatchHoverEvent",
        event,
        depth,
    )? {
        return Ok(handled);
    }

    dispatch_view_hover_event_default(vm, view, event, depth)
}

// cite: frameworks-base ViewGroup.java#dispatchHoverEvent
// cite: frameworks-base View.java#dispatchHoverEvent
pub(crate) fn dispatch_view_hover_event_default(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    let children = vm
        .framework()
        .view
        .borrow()
        .view_group_children
        .get(&map_identity_key(view))
        .cloned()
        .unwrap_or_default();
    for child in children.iter().rev() {
        let (inside, off_x, off_y) = child_contains_event_point(vm, view, child, event);
        if !inside {
            continue;
        }
        if off_x != 0.0 || off_y != 0.0 {
            let _ = update_motion_event_data(vm, event, |d| {
                d.x_offset -= off_x;
                d.y_offset -= off_y;
            });
        }
        let child_handled = dispatch_view_hover_event(vm, child, event, depth + 1)?;
        if off_x != 0.0 || off_y != 0.0 {
            let _ = update_motion_event_data(vm, event, |d| {
                d.x_offset += off_x;
                d.y_offset += off_y;
            });
        }
        if child_handled != 0 {
            return Ok(1);
        }
    }

    if execute_view_motion_listener(
        vm,
        view,
        &view_field("onHoverListener", "Landroid/view/View$OnHoverListener;"),
        "onHover",
        event,
        depth,
    )? != 0
    {
        return Ok(1);
    }

    if let Some(handled) =
        execute_guest_motion_bool_method(vm, view, class_descriptor, "onHoverEvent", event, depth)?
    {
        return Ok(handled);
    }

    Ok(0)
}

// cite: frameworks-base ViewGroup.java#dispatchGenericMotionEvent
// cite: frameworks-base View.java#dispatchGenericMotionEvent, onGenericMotionEvent
pub(crate) fn dispatch_view_generic_motion_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    if let Some(handled) = execute_guest_motion_bool_method(
        vm,
        view,
        class_descriptor,
        "dispatchGenericMotionEvent",
        event,
        depth,
    )? {
        return Ok(handled);
    }

    dispatch_view_generic_motion_event_default(vm, view, event, depth)
}

// cite: frameworks-base ViewGroup.java#dispatchGenericMotionEvent
// cite: frameworks-base View.java#dispatchGenericMotionEvent
pub(crate) fn dispatch_view_generic_motion_event_default(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    depth: usize,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };

    for child in children_that_take_events(vm, view).iter().rev() {
        let (inside, off_x, off_y) = child_contains_event_point(vm, view, child, event);
        if !inside {
            continue;
        }
        if off_x != 0.0 || off_y != 0.0 {
            let _ = update_motion_event_data(vm, event, |d| {
                d.x_offset -= off_x;
                d.y_offset -= off_y;
            });
        }
        let child_handled = dispatch_view_generic_motion_event(vm, child, event, depth + 1)?;
        if off_x != 0.0 || off_y != 0.0 {
            let _ = update_motion_event_data(vm, event, |d| {
                d.x_offset += off_x;
                d.y_offset += off_y;
            });
        }
        if child_handled != 0 {
            return Ok(1);
        }
    }

    if execute_view_motion_listener(
        vm,
        view,
        &view_field(
            "onGenericMotionListener",
            "Landroid/view/View$OnGenericMotionListener;",
        ),
        "onGenericMotion",
        event,
        depth,
    )? != 0
    {
        return Ok(1);
    }

    if let Some(handled) = execute_guest_motion_bool_method(
        vm,
        view,
        class_descriptor,
        "onGenericMotionEvent",
        event,
        depth,
    )? {
        return Ok(handled);
    }

    builtin_view_on_generic_motion_event(vm, view, event)
}

// cite: frameworks-base ScrollView.java#onGenericMotionEvent
pub(crate) fn builtin_view_on_generic_motion_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
) -> Result<i32> {
    let Some(class_descriptor) = value_class_descriptor(view) else {
        return Ok(0);
    };
    if vm.descriptor_matches_type(class_descriptor, "Landroid/widget/ScrollView;")
        || vm.descriptor_matches_type(class_descriptor, "Landroid/widget/HorizontalScrollView;")
    {
        if let Some(data) = read_motion_event_data(vm, event) {
            if (data.action & ACTION_MASK) == ACTION_SCROLL {
                if let Some(primary) = data.pointers.first() {
                    let dx = (-primary.hscroll * 64.0).round() as i32;
                    let dy = (-primary.vscroll * 64.0).round() as i32;
                    if dx != 0 || dy != 0 {
                        let key = map_identity_key(view);
                        let mut input = vm.framework().input.borrow_mut();
                        let entry = input.view_scroll_offsets.entry(key).or_insert((0, 0));
                        entry.0 = entry.0.saturating_add(dx).max(0);
                        entry.1 = entry.1.saturating_add(dy).max(0);
                        vm.framework().view.borrow_mut().request_draw_traversal();
                        return Ok(1);
                    }
                }
            }
        }
    }

    Ok(0)
}

// cite: frameworks-base View.java#FOCUS_BACKWARD, FOCUS_FORWARD, FOCUS_LEFT, FOCUS_UP, FOCUS_RIGHT, FOCUS_DOWN
pub(crate) const FOCUS_BACKWARD: i32 = 1;
pub(crate) const FOCUS_FORWARD: i32 = 2;
pub(crate) const FOCUS_LEFT: i32 = 17;
pub(crate) const FOCUS_UP: i32 = 33;
pub(crate) const FOCUS_RIGHT: i32 = 66;
pub(crate) const FOCUS_DOWN: i32 = 130;

// cite: frameworks-base ViewGroup.java#FOCUS_BLOCK_DESCENDANTS
const FOCUS_BLOCK_DESCENDANTS: i32 = 0x60000;

// cite: frameworks-base ViewRootImpl.java#processKeyEvent, performFocusNavigation
fn dispatch_host_key_event(
    vm: &dyn FrameworkVm,
    action: i32,
    key_code: i32,
    meta_state: i32,
    repeat_count: i32,
    characters: Option<&str>,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let cursor = vm.framework().input.borrow().active_cursor;
    let now = vm.main_thread_uptime_millis();
    let key_event = allocate_key_event(
        vm,
        KeyEventData {
            action,
            key_code,
            repeat_count,
            meta_state,
            device_id: -1,
            scan_code: 0,
            flags: 0,
            source: SOURCE_KEYBOARD,
            down_time: now,
            event_time: now,
            characters: characters.map(str::to_owned),
        },
    );

    let (top_root, top_focused, top_dialog) = {
        let ws = vm.framework().window.borrow();
        if let Some(w) = ws.top_focusable_window() {
            (
                w.root_view.clone(),
                w.focused_view.clone(),
                w.dialog_obj.clone(),
            )
        } else {
            (None, None, None)
        }
    };

    let focused = top_focused.or_else(|| vm.focused_view());
    let dispatch_root = resolve_dispatch_root(vm, top_root);
    let target_view = focused.clone().or_else(|| dispatch_root.clone());

    if let Some(view) = target_view.as_ref() {
        if let Some(desc) = value_class_descriptor(view) {
            if execute_guest_key_bool_method(
                vm,
                view,
                desc,
                "dispatchKeyEventPreIme",
                &key_event,
                depth,
            )? == Some(1)
            {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    }

    if let Some(dialog) = top_dialog.as_ref().filter(|d| dex_value_is_object_like(d)) {
        if let Some(desc) = value_class_descriptor(dialog) {
            if execute_guest_key_bool_method(
                vm,
                dialog,
                desc,
                "dispatchKeyEvent",
                &key_event,
                depth,
            )? == Some(1)
            {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    } else if let Some(handled) = dispatch_dream_event(
        vm,
        "dispatchKeyEvent",
        "Landroid/view/KeyEvent;",
        &key_event,
        depth,
    )? {
        // cite: frameworks-base DecorView.java#dispatchKeyEvent
        if handled != 0 || key_code == KEYCODE_BACK {
            return Ok(InputDispatchOutcome { handled, cursor });
        }
    } else if let Some(activity) = vm.active_activity_receiver() {
        if let Some(desc) = value_class_descriptor(&activity) {
            if execute_guest_key_bool_method(
                vm,
                &activity,
                desc,
                "dispatchKeyEvent",
                &key_event,
                depth,
            )? == Some(1)
            {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    }

    if let Some(view) = target_view.as_ref() {
        if dispatch_view_key_event(vm, view, &key_event, key_code, action, depth)? != 0 {
            return Ok(InputDispatchOutcome { handled: 1, cursor });
        }
    }

    let has_shortcut_mod = (meta_state & (META_CTRL_MASK | META_META_MASK)) != 0;
    if action == KEY_ACTION_DOWN && has_shortcut_mod {
        if let Some(view) = target_view.as_ref() {
            if dispatch_view_key_shortcut_event(vm, view, &key_event, key_code, depth)? != 0 {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
        if let Some(view) = focused.as_ref() {
            if handle_builtin_edit_shortcut(vm, view, key_code, depth)? != 0 {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    }

    if action == KEY_ACTION_DOWN && !has_shortcut_mod && (meta_state & META_ALT_MASK) == 0 {
        let edit_key = match key_code {
            KEYCODE_ENTER | KEYCODE_NUMPAD_ENTER => Some(("", InputKey::Enter)),
            KEYCODE_DEL => Some(("", InputKey::DeleteBackward)),
            KEYCODE_FORWARD_DEL => Some(("", InputKey::DeleteForward)),
            KEYCODE_MOVE_HOME => Some(("", InputKey::Home)),
            KEYCODE_MOVE_END => Some(("", InputKey::End)),
            KEYCODE_DPAD_LEFT if focused.as_ref().is_some_and(|v| is_editable_view(vm, v)) => {
                Some(("", InputKey::Left))
            }
            KEYCODE_DPAD_RIGHT if focused.as_ref().is_some_and(|v| is_editable_view(vm, v)) => {
                Some(("", InputKey::Right))
            }
            _ => None,
        };
        if let Some((chars, input_key)) = edit_key {
            if vm.handle_key_input(chars, input_key, depth)? != 0 {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        } else if let Some(chars) = characters {
            let printable: String = chars.chars().filter(|c| !c.is_control()).collect();
            if !printable.is_empty() && vm.handle_key_input(&printable, InputKey::Text, depth)? != 0
            {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    }

    // cite: frameworks-base Activity.java#dispatchKeyEvent, onKeyDown, onKeyUp
    // cite: frameworks-base Dialog.java#dispatchKeyEvent, onKeyDown, onKeyUp
    if key_code != KEYCODE_BACK {
        let callback_name = if action == KEY_ACTION_DOWN {
            "onKeyDown"
        } else {
            "onKeyUp"
        };
        let key_callback_target = top_dialog
            .as_ref()
            .filter(|d| dex_value_is_object_like(d))
            .cloned()
            .or_else(|| vm.active_activity_receiver());
        if let Some(target) = key_callback_target {
            if let Some(desc) = value_class_descriptor(&target) {
                if execute_guest_key_code_bool_method(
                    vm,
                    &target,
                    desc,
                    callback_name,
                    key_code,
                    &key_event,
                    depth,
                )? == Some(1)
                {
                    return Ok(InputDispatchOutcome { handled: 1, cursor });
                }
            }
        }
    }

    // cite: frameworks-base PhoneWindow.java#onKeyUp, onKeyUpPanel
    if action == KEY_ACTION_UP && key_code == KEYCODE_MENU && top_dialog.is_none() {
        let handled = i32::from(vm.toggle_options_panel(depth)?);
        return Ok(InputDispatchOutcome { handled, cursor });
    }

    if action == KEY_ACTION_DOWN {
        if key_code == KEYCODE_BACK {
            return dispatch_back_action(vm, depth);
        }
        if key_code == KEYCODE_DPAD_CENTER {
            if let Some(view) = focused.as_ref() {
                let invocation = DexInvocation {
                    kind: DexInvokeKind::Virtual,
                    range: false,
                    method_index: 0,
                    argument_registers: Default::default(),
                    arguments: smallvec::smallvec![view.clone()],
                };
                let clicked = vm.perform_view_click(&invocation, depth + 1)?;
                if clicked != 0 {
                    return Ok(InputDispatchOutcome { handled: 1, cursor });
                }
            }
        }
        let nav_direction = match key_code {
            KEYCODE_TAB => {
                if (meta_state & META_SHIFT_MASK) != 0 {
                    Some(FOCUS_BACKWARD)
                } else {
                    Some(FOCUS_FORWARD)
                }
            }
            KEYCODE_DPAD_UP => Some(FOCUS_UP),
            KEYCODE_DPAD_DOWN => Some(FOCUS_DOWN),
            KEYCODE_DPAD_LEFT => Some(FOCUS_LEFT),
            KEYCODE_DPAD_RIGHT => Some(FOCUS_RIGHT),
            _ => None,
        };
        let focus_root = dispatch_root.clone().or_else(|| {
            focused
                .as_ref()
                .map(|v| walk_to_view_root(vm, v))
                .or_else(|| {
                    Some(DexValue::Reference(std::rc::Rc::from(
                        "Lcom/android/internal/policy/DecorView;.bootstrap",
                    )))
                })
        });
        if let (Some(direction), Some(root)) = (nav_direction, focus_root.as_ref()) {
            if let Some(next) = focus_search(vm, root, focused.as_ref(), direction) {
                let _ = set_focused_view_with_callbacks(vm, Some(next), direction, depth)?;
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    }

    Ok(InputDispatchOutcome { handled: 0, cursor })
}

fn dispatch_host_text_input(
    vm: &dyn FrameworkVm,
    text: &str,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let cursor = vm.framework().input.borrow().active_cursor;
    let handled = vm.handle_key_input(text, InputKey::Text, depth)?;
    Ok(InputDispatchOutcome { handled, cursor })
}

fn is_editable_view(vm: &dyn FrameworkVm, view: &DexValue) -> bool {
    value_class_descriptor(view)
        .is_some_and(|d| vm.descriptor_matches_type(d, "Landroid/widget/EditText;"))
}

// cite: frameworks-base TextView.java#onTextContextMenuItem
fn handle_builtin_edit_shortcut(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    key_code: i32,
    depth: usize,
) -> Result<i32> {
    if !is_editable_view(vm, view) {
        return Ok(0);
    }
    let text = read_view_text_string(vm, view);
    let len = text.chars().count();
    let (sel_start, sel_end) = read_view_selection(vm, view, len);
    let lo = sel_start.min(sel_end).min(len);
    let hi = sel_start.max(sel_end).min(len);

    match key_code {
        KEYCODE_A => {
            write_view_selection(vm, view, 0, len);
            Ok(1)
        }
        KEYCODE_C => {
            if hi > lo {
                let selected: String = text.chars().skip(lo).take(hi - lo).collect();
                crate::framework::android::content::clipboard::set_primary_plain_text(
                    vm, "text", selected, depth,
                )?;
            }
            Ok(1)
        }
        KEYCODE_X => {
            if hi > lo {
                let selected: String = text.chars().skip(lo).take(hi - lo).collect();
                crate::framework::android::content::clipboard::set_primary_plain_text(
                    vm, "text", selected, depth,
                )?;
                let mut updated = String::new();
                updated.extend(text.chars().take(lo));
                updated.extend(text.chars().skip(hi));
                let _ = vm.replace_editable_text(
                    view,
                    &updated,
                    lo,
                    lo as i32,
                    (hi - lo) as i32,
                    0,
                    depth,
                )?;
            }
            Ok(1)
        }
        KEYCODE_V => {
            if let Some(clip_text) =
                crate::framework::android::content::clipboard::get_primary_plain_text(vm)
            {
                let mut updated = String::new();
                updated.extend(text.chars().take(lo));
                updated.push_str(&clip_text);
                updated.extend(text.chars().skip(hi));
                let added = clip_text.chars().count();
                let next_pos = lo + added;
                let _ = vm.replace_editable_text(
                    view,
                    &updated,
                    next_pos,
                    lo as i32,
                    (hi - lo) as i32,
                    added as i32,
                    depth,
                )?;
            }
            Ok(1)
        }
        _ => Ok(0),
    }
}

pub(crate) fn read_view_text_string(vm: &dyn FrameworkVm, view: &DexValue) -> String {
    let field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "text".to_owned(),
    };
    match vm.read_stored_instance_field(view, &field) {
        Some(DexValue::String(s)) => s.to_string(),
        _ => vm.text_view_text_string(view).unwrap_or_default(),
    }
}

fn walk_to_view_root(vm: &dyn FrameworkVm, view: &DexValue) -> DexValue {
    let view_state = vm.framework().view.borrow();
    let mut current = view.clone();
    let mut hops = 0usize;
    while hops < 64 {
        let key = map_identity_key(&current);
        let Some(parent) = view_state.view_parents.get(&key) else {
            break;
        };
        if map_identity_key(parent) == key {
            break;
        }
        current = parent.clone();
        hops += 1;
    }
    current
}

pub(crate) fn write_view_text_string(vm: &dyn FrameworkVm, view: &DexValue, text: &str) {
    let field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "text".to_owned(),
    };
    vm.write_stored_instance_field(view, &field, DexValue::String(std::rc::Rc::from(text)));
    vm.framework().view.borrow_mut().request_draw_traversal();
}

pub(crate) fn read_view_selection(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    default_len: usize,
) -> (usize, usize) {
    let start_field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "selectionStart".to_owned(),
    };
    let end_field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "selectionEnd".to_owned(),
    };
    let start = match vm.read_stored_instance_field(view, &start_field) {
        Some(DexValue::Int(v)) if v >= 0 => (v as usize).min(default_len),
        _ => default_len,
    };
    let end = match vm.read_stored_instance_field(view, &end_field) {
        Some(DexValue::Int(v)) if v >= 0 => (v as usize).min(default_len),
        _ => start,
    };
    (start, end)
}

pub(crate) fn write_view_selection(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    start: usize,
    end: usize,
) {
    let start_field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "selectionStart".to_owned(),
    };
    let end_field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "selectionEnd".to_owned(),
    };
    vm.write_stored_instance_field(view, &start_field, DexValue::Int(start as i32));
    vm.write_stored_instance_field(view, &end_field, DexValue::Int(end as i32));
}

fn execute_guest_key_bool_method(
    vm: &dyn FrameworkVm,
    receiver: &DexValue,
    class_descriptor: &str,
    method_name: &str,
    event: &DexValue,
    depth: usize,
) -> Result<Option<i32>> {
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: method_name.to_owned(),
        proto: DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/KeyEvent;".to_owned()],
        },
    };
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    else {
        return Ok(None);
    };
    match vm.execute_method(
        None,
        &resolved,
        Some(&[receiver.clone(), event.clone()]),
        depth + 1,
    )? {
        DexExecutionResult::Int(value) => Ok(Some(i32::from(value != 0))),
        DexExecutionResult::Parked(execution) => {
            vm.discard_parked_execution(&execution);
            Ok(Some(0))
        }
        _ => Ok(Some(0)),
    }
}

fn execute_guest_key_code_bool_method(
    vm: &dyn FrameworkVm,
    receiver: &DexValue,
    class_descriptor: &str,
    method_name: &str,
    key_code: i32,
    event: &DexValue,
    depth: usize,
) -> Result<Option<i32>> {
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: method_name.to_owned(),
        proto: DexProto {
            shorty: "ZIL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/view/KeyEvent;".to_owned()],
        },
    };
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    else {
        return Ok(None);
    };
    match vm.execute_method(
        None,
        &resolved,
        Some(&[receiver.clone(), DexValue::Int(key_code), event.clone()]),
        depth + 1,
    )? {
        DexExecutionResult::Int(value) => Ok(Some(i32::from(value != 0))),
        DexExecutionResult::Parked(execution) => {
            vm.discard_parked_execution(&execution);
            Ok(Some(0))
        }
        _ => Ok(Some(0)),
    }
}

// cite: frameworks-base View.java#dispatchKeyEvent, onKeyDown, onKeyUp
pub(crate) fn dispatch_view_key_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    key_code: i32,
    action: i32,
    depth: usize,
) -> Result<i32> {
    let Some(desc) = value_class_descriptor(view) else {
        return Ok(0);
    };
    if let Some(handled) =
        execute_guest_key_bool_method(vm, view, desc, "dispatchKeyEvent", event, depth)?
    {
        return Ok(handled);
    }
    dispatch_view_key_event_default(vm, view, event, key_code, action, depth)
}

// cite: frameworks-base View.java#dispatchKeyEvent
pub(crate) fn dispatch_view_key_event_default(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    key_code: i32,
    action: i32,
    depth: usize,
) -> Result<i32> {
    if let Some(listener) = vm.read_stored_instance_field(
        view,
        &view_field("onKeyListener", "Landroid/view/View$OnKeyListener;"),
    ) {
        if dex_value_is_object_like(&listener) {
            if let Some(l_desc) = value_class_descriptor(&listener) {
                let method = DexMethodId {
                    class_descriptor: l_desc.to_owned(),
                    name: "onKey".to_owned(),
                    proto: DexProto {
                        shorty: "ZLIL".to_owned(),
                        return_type: "Z".to_owned(),
                        parameters: vec![
                            "Landroid/view/View;".to_owned(),
                            "I".to_owned(),
                            "Landroid/view/KeyEvent;".to_owned(),
                        ],
                    },
                };
                if let Some(resolved) =
                    vm.resolve_exact_method_in_class_hierarchy(l_desc, &method)?
                {
                    if let DexExecutionResult::Int(v) = vm.execute_method(
                        None,
                        &resolved,
                        Some(&[
                            listener,
                            view.clone(),
                            DexValue::Int(key_code),
                            event.clone(),
                        ]),
                        depth + 1,
                    )? {
                        if v != 0 {
                            return Ok(1);
                        }
                    }
                }
            }
        }
    }

    let Some(desc) = value_class_descriptor(view) else {
        return Ok(0);
    };
    let method_name = if action == KEY_ACTION_UP {
        "onKeyUp"
    } else {
        "onKeyDown"
    };
    if let Some(handled) =
        execute_guest_key_code_bool_method(vm, view, desc, method_name, key_code, event, depth)?
    {
        return Ok(handled);
    }

    Ok(0)
}

// cite: frameworks-base View.java#dispatchKeyShortcutEvent, onKeyShortcut
pub(crate) fn dispatch_view_key_shortcut_event(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    event: &DexValue,
    key_code: i32,
    depth: usize,
) -> Result<i32> {
    let Some(desc) = value_class_descriptor(view) else {
        return Ok(0);
    };
    if let Some(handled) =
        execute_guest_key_bool_method(vm, view, desc, "dispatchKeyShortcutEvent", event, depth)?
    {
        return Ok(handled);
    }
    if let Some(handled) =
        execute_guest_key_code_bool_method(vm, view, desc, "onKeyShortcut", key_code, event, depth)?
    {
        return Ok(handled);
    }
    Ok(0)
}

// cite: frameworks-base View.java#requestFocus, clearFocus, onFocusChanged
pub(crate) fn set_focused_view_with_callbacks(
    vm: &dyn FrameworkVm,
    new_focus: Option<DexValue>,
    direction: i32,
    depth: usize,
) -> Result<bool> {
    let previous = vm.focused_view();
    let changed = vm.set_focused_view(new_focus.clone());
    if !changed {
        return Ok(false);
    }
    if let Some(prev) = previous {
        fire_focus_callbacks(vm, &prev, false, direction, depth)?;
    }
    if let Some(next) = new_focus {
        fire_focus_callbacks(vm, &next, true, direction, depth)?;
    }
    Ok(true)
}

fn fire_focus_callbacks(
    vm: &dyn FrameworkVm,
    view: &DexValue,
    has_focus: bool,
    direction: i32,
    depth: usize,
) -> Result<()> {
    let gain = i32::from(has_focus);
    if let Some(listener) = vm.read_stored_instance_field(
        view,
        &view_field(
            "onFocusChangeListener",
            "Landroid/view/View$OnFocusChangeListener;",
        ),
    ) {
        if dex_value_is_object_like(&listener) {
            if let Some(l_desc) = value_class_descriptor(&listener) {
                let method = DexMethodId {
                    class_descriptor: l_desc.to_owned(),
                    name: "onFocusChange".to_owned(),
                    proto: DexProto {
                        shorty: "VLZ".to_owned(),
                        return_type: "V".to_owned(),
                        parameters: vec!["Landroid/view/View;".to_owned(), "Z".to_owned()],
                    },
                };
                if let Some(resolved) =
                    vm.resolve_exact_method_in_class_hierarchy(l_desc, &method)?
                {
                    let _ = vm.execute_method(
                        None,
                        &resolved,
                        Some(&[listener, view.clone(), DexValue::Int(gain)]),
                        depth + 1,
                    )?;
                }
            }
        }
    }

    if let Some(desc) = value_class_descriptor(view) {
        let method = DexMethodId {
            class_descriptor: desc.to_owned(),
            name: "onFocusChanged".to_owned(),
            proto: DexProto {
                shorty: "VZIL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "Z".to_owned(),
                    "I".to_owned(),
                    "Landroid/graphics/Rect;".to_owned(),
                ],
            },
        };
        if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(desc, &method)? {
            let _ = vm.execute_method(
                None,
                &resolved,
                Some(&[
                    view.clone(),
                    DexValue::Int(gain),
                    DexValue::Int(direction),
                    DexValue::Null,
                ]),
                depth + 1,
            )?;
        }
    }

    Ok(())
}

// cite: frameworks-base View.java#onWindowFocusChanged
// cite: frameworks-base Activity.java#onWindowFocusChanged
// cite: frameworks-base Dialog.java#onWindowFocusChanged
pub(crate) fn dispatch_window_focus_changed(
    vm: &dyn FrameworkVm,
    has_focus: bool,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let cursor = vm.framework().input.borrow().active_cursor;
    let (top_root, top_focused, top_dialog) = {
        let mut ws = vm.framework().window.borrow_mut();
        if let Some(w) = ws.top_focusable_window_mut() {
            w.has_window_focus = has_focus;
            (
                w.root_view.clone(),
                w.focused_view.clone(),
                w.dialog_obj.clone(),
            )
        } else {
            (None, None, None)
        }
    };

    let invoke_window_focus = |obj: &DexValue| -> Result<()> {
        if !dex_value_is_object_like(obj) {
            return Ok(());
        }
        let Some(desc) = value_class_descriptor(obj) else {
            return Ok(());
        };
        let method = DexMethodId {
            class_descriptor: desc.to_owned(),
            name: "onWindowFocusChanged".to_owned(),
            proto: DexProto {
                shorty: "VZ".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Z".to_owned()],
            },
        };
        if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(desc, &method)? {
            let _ = vm.execute_method(
                None,
                &resolved,
                Some(&[obj.clone(), DexValue::Int(i32::from(has_focus))]),
                depth + 1,
            )?;
        }
        Ok(())
    };

    if let Some(root) = top_root.as_ref() {
        invoke_window_focus(root)?;
    }
    if let Some(focused) = top_focused.as_ref() {
        let same = top_root
            .as_ref()
            .is_some_and(|r| map_identity_key(r) == map_identity_key(focused));
        if !same {
            invoke_window_focus(focused)?;
        }
    }
    if let Some(dialog) = top_dialog.as_ref() {
        invoke_window_focus(dialog)?;
    } else if let Some(dream) = active_dream(vm) {
        invoke_window_focus(&dream)?;
    } else if let Some(activity) = vm.active_activity_receiver() {
        invoke_window_focus(&activity)?;
    }

    Ok(InputDispatchOutcome { handled: 1, cursor })
}

// cite: frameworks-base View.java#findFocus
// cite: frameworks-base ViewGroup.java#findFocus
pub(crate) fn find_focus_in_subtree(vm: &dyn FrameworkVm, view: &DexValue) -> Option<DexValue> {
    if matches!(
        vm.read_stored_instance_field(view, &view_field("focused", "Z")),
        Some(DexValue::Int(v)) if v != 0
    ) {
        return Some(view.clone());
    }
    let children = vm
        .framework()
        .view
        .borrow()
        .view_group_children
        .get(&map_identity_key(view))
        .cloned()
        .unwrap_or_default();
    for child in children {
        if let Some(found) = find_focus_in_subtree(vm, &child) {
            return Some(found);
        }
    }
    None
}

fn is_view_focusable(vm: &dyn FrameworkVm, view: &DexValue) -> bool {
    if matches!(
        vm.read_stored_instance_field(view, &view_field("visibility", "I")),
        Some(DexValue::Int(v)) if v != 0
    ) {
        return false;
    }
    if matches!(
        vm.read_stored_instance_field(view, &view_field("enabled", "Z")),
        Some(DexValue::Int(0))
    ) {
        return false;
    }
    if matches!(
        vm.read_stored_instance_field(view, &view_field("focusable", "Z")),
        Some(DexValue::Int(v)) if v != 0
    ) {
        return true;
    }
    if matches!(
        vm.read_stored_instance_field(view, &view_field("focusableInTouchMode", "Z")),
        Some(DexValue::Int(v)) if v != 0
    ) {
        return true;
    }
    is_editable_view(vm, view)
}

fn collect_focusables(vm: &dyn FrameworkVm, root: &DexValue, out: &mut Vec<DexValue>) {
    let focusability = match vm.read_stored_instance_field(
        root,
        &DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "descendantFocusability".to_owned(),
        },
    ) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    if is_view_focusable(vm, root) {
        out.push(root.clone());
    }
    if focusability == FOCUS_BLOCK_DESCENDANTS {
        return;
    }
    let children = vm
        .framework()
        .view
        .borrow()
        .view_group_children
        .get(&map_identity_key(root))
        .cloned()
        .unwrap_or_default();
    for child in children {
        collect_focusables(vm, &child, out);
    }
}

fn find_view_by_id_in_subtree(
    vm: &dyn FrameworkVm,
    root: &DexValue,
    target_id: i32,
) -> Option<DexValue> {
    if target_id <= 0 {
        return None;
    }
    if matches!(
        vm.read_stored_instance_field(root, &view_field("id", "I")),
        Some(DexValue::Int(id)) if id == target_id
    ) {
        return Some(root.clone());
    }
    let children = vm
        .framework()
        .view
        .borrow()
        .view_group_children
        .get(&map_identity_key(root))
        .cloned()
        .unwrap_or_default();
    for child in children {
        if let Some(found) = find_view_by_id_in_subtree(vm, &child, target_id) {
            return Some(found);
        }
    }
    None
}

// cite: frameworks-base FocusFinder.java#findNextFocus
// cite: frameworks-base View.java#focusSearch
pub(crate) fn focus_search(
    vm: &dyn FrameworkVm,
    root: &DexValue,
    current: Option<&DexValue>,
    direction: i32,
) -> Option<DexValue> {
    if let Some(cur) = current {
        let next_field = match direction {
            FOCUS_UP => Some("nextFocusUpId"),
            FOCUS_DOWN => Some("nextFocusDownId"),
            FOCUS_LEFT => Some("nextFocusLeftId"),
            FOCUS_RIGHT => Some("nextFocusRightId"),
            FOCUS_FORWARD => Some("nextFocusForwardId"),
            _ => None,
        };
        if let Some(field_name) = next_field {
            if let Some(DexValue::Int(next_id)) =
                vm.read_stored_instance_field(cur, &view_field(field_name, "I"))
            {
                if let Some(explicit) = find_view_by_id_in_subtree(vm, root, next_id) {
                    return Some(explicit);
                }
            }
        }
    }

    let mut focusables = Vec::new();
    collect_focusables(vm, root, &mut focusables);
    if focusables.is_empty() {
        return None;
    }
    let Some(cur) = current else {
        return focusables.into_iter().next();
    };
    let cur_key = map_identity_key(cur);
    let cur_idx = focusables
        .iter()
        .position(|v| map_identity_key(v) == cur_key);
    match direction {
        FOCUS_BACKWARD | FOCUS_UP | FOCUS_LEFT => match cur_idx {
            Some(0) => focusables.last().cloned(),
            Some(i) => focusables.get(i - 1).cloned(),
            None => focusables.last().cloned(),
        },
        _ => match cur_idx {
            Some(i) if i + 1 < focusables.len() => focusables.get(i + 1).cloned(),
            _ => focusables.first().cloned(),
        },
    }
}

fn allocate_back_key_event(vm: &dyn FrameworkVm, action: i32, flags: i32) -> DexValue {
    let now = vm.main_thread_uptime_millis();
    allocate_key_event(
        vm,
        KeyEventData {
            action,
            key_code: KEYCODE_BACK,
            repeat_count: 0,
            meta_state: 0,
            device_id: -1,
            scan_code: 0,
            flags,
            source: SOURCE_KEYBOARD,
            down_time: now,
            event_time: now,
            characters: None,
        },
    )
}

// cite: frameworks-base WindowOnBackInvokedDispatcher.java#getTopCallback, onBackInvoked
// cite: frameworks-base Activity.java#onBackPressed
// cite: frameworks-base Dialog.java#onBackPressed
// cite: frameworks-base PopupWindow.java#dispatchKeyEvent, dismiss
pub(crate) fn dispatch_back_action(
    vm: &dyn FrameworkVm,
    depth: usize,
) -> Result<InputDispatchOutcome> {
    let cursor = vm.framework().input.borrow().active_cursor;

    let top_window_kind = vm
        .framework()
        .window
        .borrow()
        .top_focusable_window()
        .map(|w| w.kind);
    // cite: frameworks-base DreamService.java#dispatchKeyEvent
    if active_dream(vm).is_some()
        && !matches!(
            top_window_kind,
            Some(WindowKind::Popup | WindowKind::Dialog)
        )
    {
        let down = dispatch_host_key_event(vm, KEY_ACTION_DOWN, KEYCODE_BACK, 0, 0, None, depth)?;
        let up = dispatch_host_key_event(vm, KEY_ACTION_UP, KEYCODE_BACK, 0, 0, None, depth)?;
        return Ok(InputDispatchOutcome {
            handled: down.handled | up.handled,
            cursor,
        });
    }
    let window_callback = vm
        .framework()
        .window
        .borrow()
        .top_back_callback_for_top_window();
    let callback_source = if window_callback.is_some() {
        "window"
    } else {
        "bootstrap"
    };
    let top_callback = window_callback.or_else(|| {
        if matches!(
            top_window_kind,
            Some(WindowKind::Popup | WindowKind::Dialog | WindowKind::ApplicationSubPanel)
        ) {
            return None;
        }
        let view = vm.framework().view.borrow();
        let list = view
            .back_invoked_callbacks
            .get("Landroid/window/OnBackInvokedDispatcher;.bootstrap")?;
        let mut best_priority = i32::MIN;
        let mut best = None;
        for (prio, cb) in list {
            if *prio >= best_priority {
                best_priority = *prio;
                best = Some(cb.clone());
            }
        }
        best
    });
    crate::trace::event(
        "ui",
        format!(
            "back dispatch top_window={top_window_kind:?} source={callback_source} back_invoked_callback={}",
            top_callback
                .as_ref()
                .and_then(value_class_descriptor)
                .unwrap_or("none")
        ),
    );

    if let Some(callback) = top_callback {
        if dex_value_is_object_like(&callback) {
            if let Some(desc) = value_class_descriptor(&callback) {
                let method = DexMethodId {
                    class_descriptor: desc.to_owned(),
                    name: "onBackInvoked".to_owned(),
                    proto: DexProto {
                        shorty: "V".to_owned(),
                        return_type: "V".to_owned(),
                        parameters: Vec::new(),
                    },
                };
                if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(desc, &method)? {
                    let _ = vm.execute_method(None, &resolved, Some(&[callback]), depth + 1)?;
                    vm.framework().view.borrow_mut().request_draw_traversal();
                    return Ok(InputDispatchOutcome { handled: 1, cursor });
                }
            }
        }
    }

    let top_window = vm
        .framework()
        .window
        .borrow()
        .top_focusable_window()
        .map(|w| {
            (
                w.key.clone(),
                w.kind,
                w.dialog_obj.clone(),
                w.popup_obj.clone(),
                w.root_view.clone(),
                w.cancelable,
            )
        });

    if let Some((window_key, kind, dialog_obj, popup_obj, root_view, cancelable)) = top_window {
        match kind {
            // cite: frameworks-base ViewRootImpl.java#processKeyEvent
            WindowKind::ApplicationSubPanel => {
                let mut handled = 0;
                if let Some(root) = root_view {
                    let class_descriptor = value_class_descriptor(&root).unwrap_or_default();
                    for action in [KEY_ACTION_DOWN, KEY_ACTION_UP] {
                        let event = allocate_back_key_event(vm, action, 0);
                        handled |= execute_guest_key_bool_method(
                            vm,
                            &root,
                            class_descriptor,
                            "dispatchKeyEvent",
                            &event,
                            depth,
                        )?
                        .unwrap_or(0);
                    }
                }
                vm.framework().view.borrow_mut().request_draw_traversal();
                return Ok(InputDispatchOutcome { handled, cursor });
            }
            WindowKind::Popup => {
                if let Some(popup) = popup_obj {
                    let _ = vm.dismiss_popup_window_with_callback(&popup, depth)?;
                } else {
                    vm.framework()
                        .window
                        .borrow_mut()
                        .remove_window(&window_key);
                    vm.framework()
                        .app
                        .borrow_mut()
                        .active_menu_overlays
                        .retain(|overlay| overlay.popup_key != window_key);
                }
                vm.framework().view.borrow_mut().request_draw_traversal();
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
            WindowKind::Dialog => {
                if let Some(dialog) = dialog_obj {
                    if let Some(desc) = value_class_descriptor(&dialog) {
                        let method = DexMethodId {
                            class_descriptor: desc.to_owned(),
                            name: "onBackPressed".to_owned(),
                            proto: DexProto {
                                shorty: "V".to_owned(),
                                return_type: "V".to_owned(),
                                parameters: Vec::new(),
                            },
                        };
                        if let Some(resolved) =
                            vm.resolve_exact_method_in_class_hierarchy(desc, &method)?
                        {
                            let _ =
                                vm.execute_method(None, &resolved, Some(&[dialog]), depth + 1)?;
                            vm.framework().view.borrow_mut().request_draw_traversal();
                            return Ok(InputDispatchOutcome { handled: 1, cursor });
                        }
                    }
                    if cancelable {
                        let invocation = DexInvocation {
                            kind: DexInvokeKind::Virtual,
                            range: false,
                            method_index: 0,
                            argument_registers: Default::default(),
                            arguments: smallvec::smallvec![dialog],
                        };
                        let _ = vm.dialog_cancel_runtime_view(&invocation, depth + 1)?;
                    }
                    return Ok(InputDispatchOutcome { handled: 1, cursor });
                }
            }
            _ => {}
        }
    }

    {
        let mut app = vm.framework().app.borrow_mut();
        if app.action_bar_overflow_open {
            app.action_bar_overflow_open = false;
            vm.framework().view.borrow_mut().request_draw_traversal();
            return Ok(InputDispatchOutcome { handled: 1, cursor });
        }
        if !app.active_menu_overlays.is_empty() {
            app.active_menu_overlays.pop();
            vm.framework().view.borrow_mut().request_draw_traversal();
            return Ok(InputDispatchOutcome { handled: 1, cursor });
        }
        if !app.active_dialog_overlays.is_empty() {
            app.active_dialog_overlays.pop();
            vm.framework().view.borrow_mut().request_draw_traversal();
            return Ok(InputDispatchOutcome { handled: 1, cursor });
        }
    }

    if let Some(activity) = vm.active_activity_receiver() {
        if let Some(desc) = value_class_descriptor(&activity) {
            let down_ev = allocate_back_key_event(vm, KEY_ACTION_DOWN, 0);
            let down_handled = execute_guest_key_code_bool_method(
                vm,
                &activity,
                desc,
                "onKeyDown",
                KEYCODE_BACK,
                &down_ev,
                depth,
            )?;
            let started_tracking =
                crate::framework::android::view::key_event::read_key_event_data(vm, &down_ev)
                    .is_some_and(|d| {
                        (d.flags & crate::framework::android::view::key_event::FLAG_START_TRACKING)
                            != 0
                    });
            if down_handled == Some(1) && !started_tracking {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
            let up_flags = if started_tracking {
                crate::framework::android::view::key_event::FLAG_TRACKING
            } else {
                0
            };
            let up_ev = allocate_back_key_event(vm, KEY_ACTION_UP, up_flags);
            if execute_guest_key_code_bool_method(
                vm,
                &activity,
                desc,
                "onKeyUp",
                KEYCODE_BACK,
                &up_ev,
                depth,
            )? == Some(1)
            {
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }

            let method = DexMethodId {
                class_descriptor: desc.to_owned(),
                name: "onBackPressed".to_owned(),
                proto: DexProto {
                    shorty: "V".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: Vec::new(),
                },
            };
            if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(desc, &method)? {
                let _ = vm.execute_method(None, &resolved, Some(&[activity]), depth + 1)?;
                vm.framework().view.borrow_mut().request_draw_traversal();
                return Ok(InputDispatchOutcome { handled: 1, cursor });
            }
        }
    }

    let handled = default_activity_on_back_pressed(vm, depth)?;
    Ok(InputDispatchOutcome { handled, cursor })
}

// cite: frameworks-base Activity.java#onBackPressed
pub(crate) fn default_activity_on_back_pressed(vm: &dyn FrameworkVm, depth: usize) -> Result<i32> {
    if vm.pop_active_activity_fragment_back_stack(depth)? {
        return Ok(1);
    }

    let can_pop_activity = vm.framework().app.borrow().activity_stack.len() > 1;
    if can_pop_activity {
        if let Some(activity) = vm.active_activity_receiver() {
            let invocation = DexInvocation {
                kind: DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: smallvec::smallvec![activity],
            };
            vm.finish_activity(&invocation, depth + 1)?;
            vm.framework().view.borrow_mut().request_draw_traversal();
            return Ok(1);
        }
    }

    Ok(0)
}
