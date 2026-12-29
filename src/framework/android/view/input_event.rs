use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::key_event::read_key_event_data;
use crate::framework::helpers::map_identity_key;
use crate::framework::state::{MotionEventData, MotionPointerSample};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};
use crate::input_dispatcher::{
    allocate_motion_event, read_motion_event_data, update_motion_event_data, ACTION_CANCEL,
    ACTION_DOWN, ACTION_HOVER_ENTER, ACTION_HOVER_EXIT, ACTION_HOVER_MOVE, ACTION_MASK,
    ACTION_MOVE, ACTION_OUTSIDE, ACTION_POINTER_DOWN, ACTION_POINTER_INDEX_MASK,
    ACTION_POINTER_INDEX_SHIFT, ACTION_POINTER_UP, ACTION_SCROLL, ACTION_UP, AXIS_HSCROLL,
    AXIS_ORIENTATION, AXIS_PRESSURE, AXIS_SIZE, AXIS_VSCROLL, AXIS_X, AXIS_Y, BUTTON_BACK,
    BUTTON_FORWARD, BUTTON_PRIMARY, BUTTON_SECONDARY, BUTTON_TERTIARY, INVALID_POINTER_ID,
    SOURCE_TOUCHSCREEN, TOOL_TYPE_ERASER, TOOL_TYPE_FINGER, TOOL_TYPE_MOUSE, TOOL_TYPE_STYLUS,
    TOOL_TYPE_UNKNOWN,
};

// cite: frameworks-base InputEvent.java#InputEvent
// cite: frameworks-base MotionEvent.java#MotionEvent
// cite: frameworks-base KeyCharacterMap.java#KeyCharacterMap
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/InputEvent;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base InputEvent.java#isFromSource
            MethodSpec {
                name: "isFromSource",
                proto: "(I)Z",
                handler: input_event_is_from_source,
            },
            // cite: frameworks-base InputEvent.java#getSource
            MethodSpec {
                name: "getSource",
                proto: "()I",
                handler: input_event_source,
            },
            // cite: frameworks-base InputEvent.java#getDeviceId
            MethodSpec {
                name: "getDeviceId",
                proto: "()I",
                handler: input_event_device_id,
            },
            // cite: frameworks-base InputEvent.java#getEventTime
            MethodSpec {
                name: "getEventTime",
                proto: "()J",
                handler: input_event_event_time,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/MotionEvent;",
        superclass: Some("Landroid/view/InputEvent;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base MotionEvent.java#INVALID_POINTER_ID, ACTION_MASK, ACTION_POINTER_INDEX_MASK, ACTION_POINTER_INDEX_SHIFT, ACTION_DOWN, ACTION_UP, ACTION_MOVE, ACTION_CANCEL, ACTION_OUTSIDE, ACTION_POINTER_DOWN, ACTION_POINTER_UP, ACTION_HOVER_MOVE, ACTION_SCROLL, ACTION_HOVER_ENTER, ACTION_HOVER_EXIT
            StaticFieldSpec {
                name: "INVALID_POINTER_ID",
                type_descriptor: "I",
                value: StaticFieldValue::Int(INVALID_POINTER_ID),
            },
            StaticFieldSpec {
                name: "ACTION_MASK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_MASK),
            },
            StaticFieldSpec {
                name: "ACTION_POINTER_INDEX_MASK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_POINTER_INDEX_MASK),
            },
            StaticFieldSpec {
                name: "ACTION_POINTER_INDEX_SHIFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_POINTER_INDEX_SHIFT),
            },
            StaticFieldSpec {
                name: "ACTION_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_DOWN),
            },
            StaticFieldSpec {
                name: "ACTION_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_UP),
            },
            StaticFieldSpec {
                name: "ACTION_MOVE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_MOVE),
            },
            StaticFieldSpec {
                name: "ACTION_CANCEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_CANCEL),
            },
            StaticFieldSpec {
                name: "ACTION_OUTSIDE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_OUTSIDE),
            },
            StaticFieldSpec {
                name: "ACTION_POINTER_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_POINTER_DOWN),
            },
            StaticFieldSpec {
                name: "ACTION_POINTER_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_POINTER_UP),
            },
            StaticFieldSpec {
                name: "ACTION_HOVER_MOVE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_HOVER_MOVE),
            },
            StaticFieldSpec {
                name: "ACTION_SCROLL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_SCROLL),
            },
            StaticFieldSpec {
                name: "ACTION_HOVER_ENTER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_HOVER_ENTER),
            },
            StaticFieldSpec {
                name: "ACTION_HOVER_EXIT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ACTION_HOVER_EXIT),
            },
            // cite: frameworks-base MotionEvent.java#AXIS_X, AXIS_Y, AXIS_PRESSURE, AXIS_SIZE, AXIS_ORIENTATION, AXIS_VSCROLL, AXIS_HSCROLL
            StaticFieldSpec {
                name: "AXIS_X",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_X),
            },
            StaticFieldSpec {
                name: "AXIS_Y",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_Y),
            },
            StaticFieldSpec {
                name: "AXIS_PRESSURE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_PRESSURE),
            },
            StaticFieldSpec {
                name: "AXIS_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_SIZE),
            },
            StaticFieldSpec {
                name: "AXIS_ORIENTATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_ORIENTATION),
            },
            StaticFieldSpec {
                name: "AXIS_VSCROLL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_VSCROLL),
            },
            StaticFieldSpec {
                name: "AXIS_HSCROLL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(AXIS_HSCROLL),
            },
            // cite: frameworks-base MotionEvent.java#BUTTON_PRIMARY, BUTTON_SECONDARY, BUTTON_TERTIARY, BUTTON_BACK, BUTTON_FORWARD
            StaticFieldSpec {
                name: "BUTTON_PRIMARY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUTTON_PRIMARY),
            },
            StaticFieldSpec {
                name: "BUTTON_SECONDARY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUTTON_SECONDARY),
            },
            StaticFieldSpec {
                name: "BUTTON_TERTIARY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUTTON_TERTIARY),
            },
            StaticFieldSpec {
                name: "BUTTON_BACK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUTTON_BACK),
            },
            StaticFieldSpec {
                name: "BUTTON_FORWARD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUTTON_FORWARD),
            },
            // cite: frameworks-base MotionEvent.java#TOOL_TYPE_UNKNOWN, TOOL_TYPE_FINGER, TOOL_TYPE_STYLUS, TOOL_TYPE_MOUSE, TOOL_TYPE_ERASER
            StaticFieldSpec {
                name: "TOOL_TYPE_UNKNOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(TOOL_TYPE_UNKNOWN),
            },
            StaticFieldSpec {
                name: "TOOL_TYPE_FINGER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(TOOL_TYPE_FINGER),
            },
            StaticFieldSpec {
                name: "TOOL_TYPE_STYLUS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(TOOL_TYPE_STYLUS),
            },
            StaticFieldSpec {
                name: "TOOL_TYPE_MOUSE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(TOOL_TYPE_MOUSE),
            },
            StaticFieldSpec {
                name: "TOOL_TYPE_ERASER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(TOOL_TYPE_ERASER),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base MotionEvent.java#getAction, setAction
            MethodSpec {
                name: "getAction",
                proto: "()I",
                handler: motion_event_action,
            },
            MethodSpec {
                name: "setAction",
                proto: "(I)V",
                handler: motion_event_set_action,
            },
            // cite: frameworks-base MotionEvent.java#getActionMasked
            MethodSpec {
                name: "getActionMasked",
                proto: "()I",
                handler: motion_event_action_masked,
            },
            // cite: frameworks-base MotionEvent.java#getActionIndex
            MethodSpec {
                name: "getActionIndex",
                proto: "()I",
                handler: motion_event_action_index,
            },
            // cite: frameworks-base MotionEvent.java#getMetaState
            MethodSpec {
                name: "getMetaState",
                proto: "()I",
                handler: motion_event_meta_state,
            },
            // cite: frameworks-base MotionEvent.java#getDownTime
            MethodSpec {
                name: "getDownTime",
                proto: "()J",
                handler: motion_event_down_time,
            },
            // cite: frameworks-base MotionEvent.java#getEventTime
            MethodSpec {
                name: "getEventTime",
                proto: "()J",
                handler: motion_event_event_time,
            },
            // cite: frameworks-base MotionEvent.java#obtain, obtainNoHistory
            MethodSpec {
                name: "obtain",
                proto: "(Landroid/view/MotionEvent;)Landroid/view/MotionEvent;",
                handler: motion_event_obtain_copy,
            },
            MethodSpec {
                name: "obtain",
                proto: "(JJIFFI)Landroid/view/MotionEvent;",
                handler: motion_event_obtain_basic,
            },
            MethodSpec {
                name: "obtain",
                proto: "(JJIFFFFIFFII)Landroid/view/MotionEvent;",
                handler: motion_event_obtain_full,
            },
            MethodSpec {
                name: "obtain",
                proto: "(JJIIFFFFIFFII)Landroid/view/MotionEvent;",
                handler: motion_event_obtain_deprecated_full,
            },
            MethodSpec {
                name: "obtainNoHistory",
                proto: "(Landroid/view/MotionEvent;)Landroid/view/MotionEvent;",
                handler: motion_event_obtain_copy,
            },
            // cite: frameworks-base MotionEvent.java#recycle
            MethodSpec {
                name: "recycle",
                proto: "()V",
                handler: motion_event_recycle,
            },
            // cite: frameworks-base MotionEvent.java#getX, getRawX
            MethodSpec {
                name: "getX",
                proto: "()F",
                handler: motion_event_x,
            },
            MethodSpec {
                name: "getX",
                proto: "(I)F",
                handler: motion_event_x,
            },
            MethodSpec {
                name: "getRawX",
                proto: "()F",
                handler: motion_event_raw_x,
            },
            MethodSpec {
                name: "getRawX",
                proto: "(I)F",
                handler: motion_event_raw_x,
            },
            // cite: frameworks-base MotionEvent.java#getY, getRawY
            MethodSpec {
                name: "getY",
                proto: "()F",
                handler: motion_event_y,
            },
            MethodSpec {
                name: "getY",
                proto: "(I)F",
                handler: motion_event_y,
            },
            MethodSpec {
                name: "getRawY",
                proto: "()F",
                handler: motion_event_raw_y,
            },
            MethodSpec {
                name: "getRawY",
                proto: "(I)F",
                handler: motion_event_raw_y,
            },
            // cite: frameworks-base MotionEvent.java#getPressure
            MethodSpec {
                name: "getPressure",
                proto: "()F",
                handler: motion_event_pressure,
            },
            MethodSpec {
                name: "getPressure",
                proto: "(I)F",
                handler: motion_event_pressure,
            },
            // cite: frameworks-base MotionEvent.java#getSize
            MethodSpec {
                name: "getSize",
                proto: "()F",
                handler: motion_event_size,
            },
            MethodSpec {
                name: "getSize",
                proto: "(I)F",
                handler: motion_event_size,
            },
            // cite: frameworks-base MotionEvent.java#getAxisValue
            MethodSpec {
                name: "getAxisValue",
                proto: "(I)F",
                handler: motion_event_axis_value,
            },
            MethodSpec {
                name: "getAxisValue",
                proto: "(II)F",
                handler: motion_event_axis_value,
            },
            // cite: frameworks-base MotionEvent.java#getPointerCount
            MethodSpec {
                name: "getPointerCount",
                proto: "()I",
                handler: motion_event_pointer_count,
            },
            // cite: frameworks-base MotionEvent.java#getPointerId, findPointerIndex
            MethodSpec {
                name: "getPointerId",
                proto: "(I)I",
                handler: motion_event_pointer_id,
            },
            MethodSpec {
                name: "findPointerIndex",
                proto: "(I)I",
                handler: motion_event_find_pointer_index,
            },
            // cite: frameworks-base MotionEvent.java#getPointerCoords
            MethodSpec {
                name: "getPointerCoords",
                proto: "(ILandroid/view/MotionEvent$PointerCoords;)V",
                handler: motion_event_pointer_coords,
            },
            // cite: frameworks-base MotionEvent.java#getToolType
            MethodSpec {
                name: "getToolType",
                proto: "(I)I",
                handler: motion_event_tool_type,
            },
            // cite: frameworks-base MotionEvent.java#getHistorySize
            MethodSpec {
                name: "getHistorySize",
                proto: "()I",
                handler: return_zero,
            },
            // cite: frameworks-base MotionEvent.java#getButtonState
            MethodSpec {
                name: "getButtonState",
                proto: "()I",
                handler: motion_event_button_state,
            },
            // cite: frameworks-base MotionEvent.java#getSource, setSource
            MethodSpec {
                name: "getSource",
                proto: "()I",
                handler: motion_event_source,
            },
            MethodSpec {
                name: "setSource",
                proto: "(I)V",
                handler: motion_event_set_source,
            },
            // cite: frameworks-base MotionEvent.java#getDeviceId, getEdgeFlags, getFlags, getClassification
            MethodSpec {
                name: "getDeviceId",
                proto: "()I",
                handler: motion_event_device_id,
            },
            MethodSpec {
                name: "getEdgeFlags",
                proto: "()I",
                handler: motion_event_edge_flags,
            },
            MethodSpec {
                name: "getFlags",
                proto: "()I",
                handler: motion_event_flags,
            },
            MethodSpec {
                name: "getClassification",
                proto: "()I",
                handler: return_zero,
            },
            // cite: frameworks-base MotionEvent.java#offsetLocation, setLocation, transform
            MethodSpec {
                name: "offsetLocation",
                proto: "(FF)V",
                handler: motion_event_offset_location,
            },
            MethodSpec {
                name: "setLocation",
                proto: "(FF)V",
                handler: motion_event_set_location,
            },
            MethodSpec {
                name: "transform",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: motion_event_transform,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/KeyCharacterMap;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base KeyCharacterMap.java#load
            MethodSpec {
                name: "load",
                proto: "(I)Landroid/view/KeyCharacterMap;",
                handler: key_character_map_load,
            },
            // cite: frameworks-base KeyCharacterMap.java#getKeyboardType
            MethodSpec {
                name: "getKeyboardType",
                proto: "()I",
                handler: key_character_map_keyboard_type,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/InputDevice;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: frameworks-base InputDevice.java#getDeviceIds
        methods: &[MethodSpec {
            name: "getDeviceIds",
            proto: "()[I",
            handler: input_device_ids,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/MotionEvent$PointerCoords;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: frameworks-base MotionEvent.java#PointerCoords
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: pointer_coords_init,
        }],
    },
];

fn input_device_ids(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[I", Vec::new()),
    )))
}

fn pointer_coords_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn arg_f32(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(v) => Some(*v),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

fn pointer_index_arg(args: &[DexValue]) -> usize {
    if args.len() >= 2 {
        match args[1] {
            DexValue::Int(i) if i >= 0 => i as usize,
            _ => 0,
        }
    } else {
        0
    }
}

fn input_event_is_from_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(source_mask) = args[1] else {
        return Ok(None);
    };
    if let Some(data) = read_motion_event_data(call.vm(), &args[0]) {
        return Ok(Some(DexExecutionResult::Int(i32::from(
            (data.source & source_mask) == source_mask,
        ))));
    }
    if let Some(data) = read_key_event_data(call.vm(), &args[0]) {
        return Ok(Some(DexExecutionResult::Int(i32::from(
            (data.source & source_mask) == source_mask,
        ))));
    }
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .input_event_is_from_source(invocation)
        .map(DexExecutionResult::Int))
}

fn input_event_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(ev) = call.args().and_then(|a| a.first()) else {
        return Ok(None);
    };
    if let Some(data) = read_key_event_data(call.vm(), ev) {
        return Ok(Some(DexExecutionResult::Int(data.source)));
    }
    motion_event_source(call)
}

fn input_event_device_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(ev) = call.args().and_then(|a| a.first()) else {
        return Ok(None);
    };
    if let Some(data) = read_key_event_data(call.vm(), ev) {
        return Ok(Some(DexExecutionResult::Int(data.device_id)));
    }
    motion_event_device_id(call)
}

fn input_event_event_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(ev) = call.args().and_then(|a| a.first()) else {
        return Ok(None);
    };
    if let Some(data) = read_key_event_data(call.vm(), ev) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Long(
            data.event_time,
        ))));
    }
    motion_event_event_time(call)
}

fn motion_event_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(data.action)))
}

fn motion_event_set_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(action) = args[1] else {
        return Ok(None);
    };
    let Some(()) = update_motion_event_data(call.vm(), &args[0], |d| d.action = action) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn motion_event_action_masked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(data.action & ACTION_MASK)))
}

fn motion_event_action_index(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        (data.action & ACTION_POINTER_INDEX_MASK) >> ACTION_POINTER_INDEX_SHIFT,
    )))
}

fn motion_event_meta_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(data.meta_state)))
}

fn motion_event_down_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        data.down_time,
    ))))
}

fn motion_event_event_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        data.event_time,
    ))))
}

fn motion_event_obtain_copy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(allocate_motion_event(
        call.vm(),
        data,
    ))))
}

// cite: frameworks-base MotionEvent.java#obtain
fn motion_event_obtain_basic(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 8 {
        return Ok(None);
    }
    let DexValue::Long(down_time) = args[0] else {
        return Ok(None);
    };
    let DexValue::Long(event_time) = args[2] else {
        return Ok(None);
    };
    let DexValue::Int(action) = args[4] else {
        return Ok(None);
    };
    let (Some(x), Some(y)) = (arg_f32(&args[5]), arg_f32(&args[6])) else {
        return Ok(None);
    };
    let DexValue::Int(meta_state) = args[7] else {
        return Ok(None);
    };
    let event = allocate_motion_event(
        call.vm(),
        MotionEventData {
            action,
            down_time,
            event_time,
            source: SOURCE_TOUCHSCREEN,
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
                pressure: 1.0,
                size: 1.0,
                tool_type: TOOL_TYPE_FINGER,
                vscroll: 0.0,
                hscroll: 0.0,
            }],
        },
    );
    Ok(Some(DexExecutionResult::Value(event)))
}

// cite: frameworks-base MotionEvent.java#obtain
fn motion_event_obtain_full(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 14 {
        return Ok(None);
    }
    let DexValue::Long(down_time) = args[0] else {
        return Ok(None);
    };
    let DexValue::Long(event_time) = args[2] else {
        return Ok(None);
    };
    let DexValue::Int(action) = args[4] else {
        return Ok(None);
    };
    let (Some(x), Some(y), Some(pressure), Some(size)) = (
        arg_f32(&args[5]),
        arg_f32(&args[6]),
        arg_f32(&args[7]),
        arg_f32(&args[8]),
    ) else {
        return Ok(None);
    };
    let DexValue::Int(meta_state) = args[9] else {
        return Ok(None);
    };
    let DexValue::Int(device_id) = args[12] else {
        return Ok(None);
    };
    let DexValue::Int(edge_flags) = args[13] else {
        return Ok(None);
    };
    let event = allocate_motion_event(
        call.vm(),
        MotionEventData {
            action,
            down_time,
            event_time,
            source: SOURCE_TOUCHSCREEN,
            device_id,
            meta_state,
            button_state: 0,
            edge_flags,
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
                size,
                tool_type: TOOL_TYPE_FINGER,
                vscroll: 0.0,
                hscroll: 0.0,
            }],
        },
    );
    Ok(Some(DexExecutionResult::Value(event)))
}

// cite: frameworks-base MotionEvent.java#obtain
fn motion_event_obtain_deprecated_full(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 15 {
        return Ok(None);
    }
    let DexValue::Long(down_time) = args[0] else {
        return Ok(None);
    };
    let DexValue::Long(event_time) = args[2] else {
        return Ok(None);
    };
    let DexValue::Int(action) = args[4] else {
        return Ok(None);
    };
    let (Some(x), Some(y), Some(pressure), Some(size)) = (
        arg_f32(&args[6]),
        arg_f32(&args[7]),
        arg_f32(&args[8]),
        arg_f32(&args[9]),
    ) else {
        return Ok(None);
    };
    let DexValue::Int(meta_state) = args[10] else {
        return Ok(None);
    };
    let DexValue::Int(device_id) = args[13] else {
        return Ok(None);
    };
    let DexValue::Int(edge_flags) = args[14] else {
        return Ok(None);
    };
    let event = allocate_motion_event(
        call.vm(),
        MotionEventData {
            action,
            down_time,
            event_time,
            source: SOURCE_TOUCHSCREEN,
            device_id,
            meta_state,
            button_state: 0,
            edge_flags,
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
                size,
                tool_type: TOOL_TYPE_FINGER,
                vscroll: 0.0,
                hscroll: 0.0,
            }],
        },
    );
    Ok(Some(DexExecutionResult::Value(event)))
}

fn motion_event_recycle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let key = map_identity_key(&args[0]);
    call.vm()
        .framework()
        .input
        .borrow_mut()
        .motion_events
        .remove(&key);
    Ok(Some(DexExecutionResult::Void))
}

fn motion_event_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    let idx = pointer_index_arg(args);
    let value = data
        .pointers
        .get(idx)
        .map(|p| p.x + data.x_offset)
        .unwrap_or(0.0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn motion_event_y(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    let idx = pointer_index_arg(args);
    let value = data
        .pointers
        .get(idx)
        .map(|p| p.y + data.y_offset)
        .unwrap_or(0.0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn motion_event_raw_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    let idx = pointer_index_arg(args);
    let value = data.pointers.get(idx).map(|p| p.raw_x).unwrap_or(0.0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn motion_event_raw_y(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    let idx = pointer_index_arg(args);
    let value = data.pointers.get(idx).map(|p| p.raw_y).unwrap_or(0.0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn motion_event_pressure(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    let idx = pointer_index_arg(args);
    let value = data.pointers.get(idx).map(|p| p.pressure).unwrap_or(0.0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn motion_event_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(None);
    };
    let idx = pointer_index_arg(args);
    let value = data.pointers.get(idx).map(|p| p.size).unwrap_or(0.0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

// cite: frameworks-base MotionEvent.java#getAxisValue
fn motion_event_axis_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() < 2 {
        return Ok(None);
    }
    let Some(data) = read_motion_event_data(call.vm(), &args[0]) else {
        return Ok(None);
    };
    let DexValue::Int(axis) = args[1] else {
        return Ok(None);
    };
    let pointer_idx = if args.len() >= 3 {
        match args[2] {
            DexValue::Int(i) if i >= 0 => i as usize,
            _ => 0,
        }
    } else {
        0
    };
    let value = match data.pointers.get(pointer_idx) {
        Some(p) => match axis {
            AXIS_X => p.x + data.x_offset,
            AXIS_Y => p.y + data.y_offset,
            AXIS_PRESSURE => p.pressure,
            AXIS_SIZE => p.size,
            AXIS_VSCROLL => p.vscroll,
            AXIS_HSCROLL => p.hscroll,
            _ => 0.0,
        },
        None => 0.0,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn motion_event_pointer_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(1)));
    };
    Ok(Some(DexExecutionResult::Int(
        data.pointers.len().max(1) as i32
    )))
}

fn motion_event_pointer_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let idx = pointer_index_arg(args);
    let id = data
        .pointers
        .get(idx)
        .map(|p| p.pointer_id)
        .unwrap_or(INVALID_POINTER_ID);
    Ok(Some(DexExecutionResult::Int(id)))
}

fn motion_event_find_pointer_index(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(pointer_id) = args[1] else {
        return Ok(None);
    };
    let Some(data) = read_motion_event_data(call.vm(), &args[0]) else {
        return Ok(Some(DexExecutionResult::Int(INVALID_POINTER_ID)));
    };
    let idx = data
        .pointers
        .iter()
        .position(|p| p.pointer_id == pointer_id)
        .map(|i| i as i32)
        .unwrap_or(INVALID_POINTER_ID);
    Ok(Some(DexExecutionResult::Int(idx)))
}

fn motion_event_pointer_coords(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([event, DexValue::Int(index), out]) = call.args() else {
        return Ok(None);
    };
    let Some(data) = read_motion_event_data(call.vm(), event) else {
        return Ok(None);
    };
    let out = out.clone();
    let Some(pointer) = usize::try_from(*index)
        .ok()
        .and_then(|index| data.pointers.get(index))
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    for (name, value) in [
        ("x", pointer.x + data.x_offset),
        ("y", pointer.y + data.y_offset),
        ("pressure", pointer.pressure),
        ("size", pointer.size),
        ("touchMajor", 0.0),
        ("touchMinor", 0.0),
        ("toolMajor", 0.0),
        ("toolMinor", 0.0),
        ("orientation", 0.0),
    ] {
        call.write_field(&out, &pointer_coords_field(name), DexValue::Float(value));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn pointer_coords_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/MotionEvent$PointerCoords;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: name.to_owned(),
    }
}

fn motion_event_tool_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(TOOL_TYPE_FINGER)));
    };
    let idx = pointer_index_arg(args);
    let tool = data
        .pointers
        .get(idx)
        .map(|p| p.tool_type)
        .unwrap_or(TOOL_TYPE_UNKNOWN);
    Ok(Some(DexExecutionResult::Int(tool)))
}

fn motion_event_button_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    Ok(Some(DexExecutionResult::Int(data.button_state)))
}

fn motion_event_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(SOURCE_TOUCHSCREEN)));
    };
    Ok(Some(DexExecutionResult::Int(data.source)))
}

fn motion_event_set_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(source) = args[1] else {
        return Ok(None);
    };
    let Some(()) = update_motion_event_data(call.vm(), &args[0], |d| d.source = source) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn motion_event_device_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    Ok(Some(DexExecutionResult::Int(data.device_id)))
}

fn motion_event_edge_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    Ok(Some(DexExecutionResult::Int(data.edge_flags)))
}

fn motion_event_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_motion_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    Ok(Some(DexExecutionResult::Int(data.flags)))
}

// cite: frameworks-base MotionEvent.java#offsetLocation
fn motion_event_offset_location(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 {
        return Ok(None);
    }
    let (Some(dx), Some(dy)) = (arg_f32(&args[1]), arg_f32(&args[2])) else {
        return Ok(None);
    };
    let Some(()) = update_motion_event_data(call.vm(), &args[0], |d| {
        d.x_offset += dx;
        d.y_offset += dy;
    }) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MotionEvent.java#setLocation
fn motion_event_set_location(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 {
        return Ok(None);
    }
    let (Some(x), Some(y)) = (arg_f32(&args[1]), arg_f32(&args[2])) else {
        return Ok(None);
    };
    let Some(()) = update_motion_event_data(call.vm(), &args[0], |d| {
        if let Some(primary) = d.pointers.first() {
            d.x_offset = x - primary.x;
            d.y_offset = y - primary.y;
        }
    }) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MotionEvent.java#transform
fn motion_event_transform(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[1]) {
        return Ok(None);
    }
    let matrix_key = map_identity_key(&args[1]);
    let values = call
        .vm()
        .framework()
        .graphics
        .borrow()
        .matrix_values
        .get(&matrix_key)
        .map(|m| m.values)
        .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    let Some(()) = update_motion_event_data(call.vm(), &args[0], |d| {
        for p in &mut d.pointers {
            let sx = p.x + d.x_offset;
            let sy = p.y + d.y_offset;
            let w = values[6] * sx + values[7] * sy + values[8];
            let inv_w = if w.abs() > 1e-6 { 1.0 / w } else { 1.0 };
            p.x = (values[0] * sx + values[1] * sy + values[2]) * inv_w;
            p.y = (values[3] * sx + values[4] * sy + values[5]) * inv_w;
        }
        d.x_offset = 0.0;
        d.y_offset = 0.0;
    }) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn key_character_map_load(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    let DexValue::Int(device_id) = args[0] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Landroid/view/KeyCharacterMap;:device:{device_id}")),
    ))))
}

fn key_character_map_keyboard_type(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(3)))
}
