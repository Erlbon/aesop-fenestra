use std::rc::Rc;

use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::{
    dex_value_is_object_like, map_identity_key, value_class_descriptor,
};
use crate::framework::state::{KeyDispatcherStateData, KeyEventData};
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC, ACC_STATIC,
};

// cite: frameworks-base KeyEvent.java#ACTION_DOWN, ACTION_UP, ACTION_MULTIPLE
pub(crate) const KEY_ACTION_DOWN: i32 = 0;
pub(crate) const KEY_ACTION_UP: i32 = 1;
pub(crate) const KEY_ACTION_MULTIPLE: i32 = 2;

// cite: frameworks-base KeyEvent.java#KEYCODE_UNKNOWN, KEYCODE_HOME, KEYCODE_BACK, KEYCODE_0, KEYCODE_DPAD_UP, KEYCODE_DPAD_DOWN, KEYCODE_DPAD_LEFT, KEYCODE_DPAD_RIGHT, KEYCODE_DPAD_CENTER, KEYCODE_VOLUME_UP, KEYCODE_VOLUME_DOWN, KEYCODE_A, KEYCODE_COMMA, KEYCODE_PERIOD, KEYCODE_ALT_LEFT, KEYCODE_ALT_RIGHT, KEYCODE_SHIFT_LEFT, KEYCODE_SHIFT_RIGHT, KEYCODE_TAB, KEYCODE_SPACE, KEYCODE_ENTER, KEYCODE_DEL, KEYCODE_GRAVE, KEYCODE_MINUS, KEYCODE_EQUALS, KEYCODE_LEFT_BRACKET, KEYCODE_RIGHT_BRACKET, KEYCODE_BACKSLASH, KEYCODE_SEMICOLON, KEYCODE_APOSTROPHE, KEYCODE_SLASH, KEYCODE_AT, KEYCODE_PLUS, KEYCODE_MENU, KEYCODE_PAGE_UP, KEYCODE_PAGE_DOWN, KEYCODE_ESCAPE, KEYCODE_FORWARD_DEL, KEYCODE_CTRL_LEFT, KEYCODE_CTRL_RIGHT, KEYCODE_CAPS_LOCK, KEYCODE_META_LEFT, KEYCODE_META_RIGHT, KEYCODE_MOVE_HOME, KEYCODE_MOVE_END, KEYCODE_INSERT, KEYCODE_F1, KEYCODE_NUMPAD_ENTER, KEYCODE_VOLUME_MUTE
pub(crate) const KEYCODE_UNKNOWN: i32 = 0;
pub(crate) const KEYCODE_HOME: i32 = 3;
pub(crate) const KEYCODE_BACK: i32 = 4;
pub(crate) const KEYCODE_0: i32 = 7;
pub(crate) const KEYCODE_1: i32 = 8;
pub(crate) const KEYCODE_2: i32 = 9;
pub(crate) const KEYCODE_3: i32 = 10;
pub(crate) const KEYCODE_4: i32 = 11;
pub(crate) const KEYCODE_5: i32 = 12;
pub(crate) const KEYCODE_6: i32 = 13;
pub(crate) const KEYCODE_7: i32 = 14;
pub(crate) const KEYCODE_8: i32 = 15;
pub(crate) const KEYCODE_9: i32 = 16;
pub(crate) const KEYCODE_DPAD_UP: i32 = 19;
pub(crate) const KEYCODE_DPAD_DOWN: i32 = 20;
pub(crate) const KEYCODE_DPAD_LEFT: i32 = 21;
pub(crate) const KEYCODE_DPAD_RIGHT: i32 = 22;
pub(crate) const KEYCODE_DPAD_CENTER: i32 = 23;
pub(crate) const KEYCODE_VOLUME_UP: i32 = 24;
pub(crate) const KEYCODE_VOLUME_DOWN: i32 = 25;
pub(crate) const KEYCODE_A: i32 = 29;
pub(crate) const KEYCODE_C: i32 = 31;
pub(crate) const KEYCODE_V: i32 = 50;
pub(crate) const KEYCODE_X: i32 = 52;
pub(crate) const KEYCODE_Z: i32 = 54;
pub(crate) const KEYCODE_COMMA: i32 = 55;
pub(crate) const KEYCODE_PERIOD: i32 = 56;
pub(crate) const KEYCODE_ALT_LEFT: i32 = 57;
pub(crate) const KEYCODE_ALT_RIGHT: i32 = 58;
pub(crate) const KEYCODE_SHIFT_LEFT: i32 = 59;
pub(crate) const KEYCODE_SHIFT_RIGHT: i32 = 60;
pub(crate) const KEYCODE_TAB: i32 = 61;
pub(crate) const KEYCODE_SPACE: i32 = 62;
pub(crate) const KEYCODE_ENTER: i32 = 66;
pub(crate) const KEYCODE_DEL: i32 = 67;
pub(crate) const KEYCODE_GRAVE: i32 = 68;
pub(crate) const KEYCODE_MINUS: i32 = 69;
pub(crate) const KEYCODE_EQUALS: i32 = 70;
pub(crate) const KEYCODE_LEFT_BRACKET: i32 = 71;
pub(crate) const KEYCODE_RIGHT_BRACKET: i32 = 72;
pub(crate) const KEYCODE_BACKSLASH: i32 = 73;
pub(crate) const KEYCODE_SEMICOLON: i32 = 74;
pub(crate) const KEYCODE_APOSTROPHE: i32 = 75;
pub(crate) const KEYCODE_SLASH: i32 = 76;
pub(crate) const KEYCODE_AT: i32 = 77;
pub(crate) const KEYCODE_PLUS: i32 = 81;
pub(crate) const KEYCODE_MENU: i32 = 82;
pub(crate) const KEYCODE_PAGE_UP: i32 = 92;
pub(crate) const KEYCODE_PAGE_DOWN: i32 = 93;
pub(crate) const KEYCODE_ESCAPE: i32 = 111;
pub(crate) const KEYCODE_FORWARD_DEL: i32 = 112;
pub(crate) const KEYCODE_CTRL_LEFT: i32 = 113;
pub(crate) const KEYCODE_CTRL_RIGHT: i32 = 114;
pub(crate) const KEYCODE_CAPS_LOCK: i32 = 115;
pub(crate) const KEYCODE_META_LEFT: i32 = 117;
pub(crate) const KEYCODE_META_RIGHT: i32 = 118;
pub(crate) const KEYCODE_MOVE_HOME: i32 = 122;
pub(crate) const KEYCODE_MOVE_END: i32 = 123;
pub(crate) const KEYCODE_INSERT: i32 = 124;
pub(crate) const KEYCODE_F1: i32 = 131;
pub(crate) const KEYCODE_F12: i32 = 142;
pub(crate) const KEYCODE_NUMPAD_ENTER: i32 = 160;
pub(crate) const KEYCODE_VOLUME_MUTE: i32 = 164;

// cite: frameworks-base KeyEvent.java#META_SHIFT_ON, META_ALT_ON, META_SYM_ON, META_FUNCTION_ON, META_ALT_LEFT_ON, META_ALT_RIGHT_ON, META_SHIFT_LEFT_ON, META_SHIFT_RIGHT_ON, META_CTRL_ON, META_CTRL_LEFT_ON, META_CTRL_RIGHT_ON, META_META_ON, META_META_LEFT_ON, META_META_RIGHT_ON, META_CAPS_LOCK_ON, META_NUM_LOCK_ON, META_SCROLL_LOCK_ON, META_SHIFT_MASK, META_ALT_MASK, META_CTRL_MASK, META_META_MASK
pub(crate) const META_SHIFT_ON: i32 = 0x1;
pub(crate) const META_ALT_ON: i32 = 0x2;
pub(crate) const META_SYM_ON: i32 = 0x4;
pub(crate) const META_FUNCTION_ON: i32 = 0x8;
pub(crate) const META_ALT_LEFT_ON: i32 = 0x10;
pub(crate) const META_ALT_RIGHT_ON: i32 = 0x20;
pub(crate) const META_SHIFT_LEFT_ON: i32 = 0x40;
pub(crate) const META_SHIFT_RIGHT_ON: i32 = 0x80;
pub(crate) const META_CTRL_ON: i32 = 0x1000;
pub(crate) const META_CTRL_LEFT_ON: i32 = 0x2000;
pub(crate) const META_CTRL_RIGHT_ON: i32 = 0x4000;
pub(crate) const META_META_ON: i32 = 0x10000;
pub(crate) const META_META_LEFT_ON: i32 = 0x20000;
pub(crate) const META_META_RIGHT_ON: i32 = 0x40000;
pub(crate) const META_CAPS_LOCK_ON: i32 = 0x100000;
pub(crate) const META_NUM_LOCK_ON: i32 = 0x200000;
pub(crate) const META_SCROLL_LOCK_ON: i32 = 0x400000;
pub(crate) const META_SHIFT_MASK: i32 = META_SHIFT_ON | META_SHIFT_LEFT_ON | META_SHIFT_RIGHT_ON;
pub(crate) const META_ALT_MASK: i32 = META_ALT_ON | META_ALT_LEFT_ON | META_ALT_RIGHT_ON;
pub(crate) const META_CTRL_MASK: i32 = META_CTRL_ON | META_CTRL_LEFT_ON | META_CTRL_RIGHT_ON;
pub(crate) const META_META_MASK: i32 = META_META_ON | META_META_LEFT_ON | META_META_RIGHT_ON;

// cite: frameworks-base KeyEvent.java#FLAG_WOKE_HERE, FLAG_SOFT_KEYBOARD, FLAG_KEEP_TOUCH_MODE, FLAG_FROM_SYSTEM, FLAG_EDITOR_ACTION, FLAG_CANCELED, FLAG_VIRTUAL_HARD_KEY, FLAG_LONG_PRESS, FLAG_CANCELED_LONG_PRESS, FLAG_TRACKING, FLAG_FALLBACK, FLAG_START_TRACKING
pub(crate) const FLAG_WOKE_HERE: i32 = 0x1;
pub(crate) const FLAG_SOFT_KEYBOARD: i32 = 0x2;
pub(crate) const FLAG_KEEP_TOUCH_MODE: i32 = 0x4;
pub(crate) const FLAG_FROM_SYSTEM: i32 = 0x8;
pub(crate) const FLAG_EDITOR_ACTION: i32 = 0x10;
pub(crate) const FLAG_CANCELED: i32 = 0x20;
pub(crate) const FLAG_VIRTUAL_HARD_KEY: i32 = 0x40;
pub(crate) const FLAG_LONG_PRESS: i32 = 0x80;
pub(crate) const FLAG_CANCELED_LONG_PRESS: i32 = 0x100;
pub(crate) const FLAG_TRACKING: i32 = 0x200;
pub(crate) const FLAG_FALLBACK: i32 = 0x400;
pub(crate) const FLAG_START_TRACKING: i32 = 0x4000_0000;

// cite: frameworks-base InputDevice.java#SOURCE_KEYBOARD
pub(crate) const SOURCE_KEYBOARD: i32 = 0x0000_0101;

// cite: frameworks-base KeyEvent.java#KeyEvent, Callback, DispatcherState
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/KeyEvent;",
        superclass: Some("Landroid/view/InputEvent;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base KeyEvent.java#ACTION_DOWN, ACTION_UP, ACTION_MULTIPLE
            StaticFieldSpec {
                name: "ACTION_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEY_ACTION_DOWN),
            },
            StaticFieldSpec {
                name: "ACTION_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEY_ACTION_UP),
            },
            StaticFieldSpec {
                name: "ACTION_MULTIPLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEY_ACTION_MULTIPLE),
            },
            // cite: frameworks-base KeyEvent.java#KEYCODE_UNKNOWN, KEYCODE_HOME, KEYCODE_BACK, KEYCODE_0, KEYCODE_DPAD_UP, KEYCODE_DPAD_DOWN, KEYCODE_DPAD_LEFT, KEYCODE_DPAD_RIGHT, KEYCODE_DPAD_CENTER, KEYCODE_VOLUME_UP, KEYCODE_VOLUME_DOWN, KEYCODE_A, KEYCODE_COMMA, KEYCODE_PERIOD, KEYCODE_ALT_LEFT, KEYCODE_ALT_RIGHT, KEYCODE_SHIFT_LEFT, KEYCODE_SHIFT_RIGHT, KEYCODE_TAB, KEYCODE_SPACE, KEYCODE_ENTER, KEYCODE_DEL, KEYCODE_GRAVE, KEYCODE_MINUS, KEYCODE_EQUALS, KEYCODE_LEFT_BRACKET, KEYCODE_RIGHT_BRACKET, KEYCODE_BACKSLASH, KEYCODE_SEMICOLON, KEYCODE_APOSTROPHE, KEYCODE_SLASH, KEYCODE_AT, KEYCODE_PLUS, KEYCODE_MENU, KEYCODE_PAGE_UP, KEYCODE_PAGE_DOWN, KEYCODE_ESCAPE, KEYCODE_FORWARD_DEL, KEYCODE_CTRL_LEFT, KEYCODE_CTRL_RIGHT, KEYCODE_CAPS_LOCK, KEYCODE_META_LEFT, KEYCODE_META_RIGHT, KEYCODE_MOVE_HOME, KEYCODE_MOVE_END, KEYCODE_INSERT, KEYCODE_F1, KEYCODE_NUMPAD_ENTER, KEYCODE_VOLUME_MUTE
            StaticFieldSpec {
                name: "KEYCODE_UNKNOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_UNKNOWN),
            },
            StaticFieldSpec {
                name: "KEYCODE_HOME",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_HOME),
            },
            StaticFieldSpec {
                name: "KEYCODE_BACK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_BACK),
            },
            StaticFieldSpec {
                name: "KEYCODE_0",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_0),
            },
            StaticFieldSpec {
                name: "KEYCODE_1",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_1),
            },
            StaticFieldSpec {
                name: "KEYCODE_2",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_2),
            },
            StaticFieldSpec {
                name: "KEYCODE_3",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_3),
            },
            StaticFieldSpec {
                name: "KEYCODE_4",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_4),
            },
            StaticFieldSpec {
                name: "KEYCODE_5",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_5),
            },
            StaticFieldSpec {
                name: "KEYCODE_6",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_6),
            },
            StaticFieldSpec {
                name: "KEYCODE_7",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_7),
            },
            StaticFieldSpec {
                name: "KEYCODE_8",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_8),
            },
            StaticFieldSpec {
                name: "KEYCODE_9",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_9),
            },
            StaticFieldSpec {
                name: "KEYCODE_DPAD_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_DPAD_UP),
            },
            StaticFieldSpec {
                name: "KEYCODE_DPAD_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_DPAD_DOWN),
            },
            StaticFieldSpec {
                name: "KEYCODE_DPAD_LEFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_DPAD_LEFT),
            },
            StaticFieldSpec {
                name: "KEYCODE_DPAD_RIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_DPAD_RIGHT),
            },
            StaticFieldSpec {
                name: "KEYCODE_DPAD_CENTER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_DPAD_CENTER),
            },
            StaticFieldSpec {
                name: "KEYCODE_VOLUME_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_VOLUME_UP),
            },
            StaticFieldSpec {
                name: "KEYCODE_VOLUME_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_VOLUME_DOWN),
            },
            StaticFieldSpec {
                name: "KEYCODE_A",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_A),
            },
            StaticFieldSpec {
                name: "KEYCODE_B",
                type_descriptor: "I",
                value: StaticFieldValue::Int(30),
            },
            StaticFieldSpec {
                name: "KEYCODE_C",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_C),
            },
            StaticFieldSpec {
                name: "KEYCODE_D",
                type_descriptor: "I",
                value: StaticFieldValue::Int(32),
            },
            StaticFieldSpec {
                name: "KEYCODE_E",
                type_descriptor: "I",
                value: StaticFieldValue::Int(33),
            },
            StaticFieldSpec {
                name: "KEYCODE_F",
                type_descriptor: "I",
                value: StaticFieldValue::Int(34),
            },
            StaticFieldSpec {
                name: "KEYCODE_G",
                type_descriptor: "I",
                value: StaticFieldValue::Int(35),
            },
            StaticFieldSpec {
                name: "KEYCODE_H",
                type_descriptor: "I",
                value: StaticFieldValue::Int(36),
            },
            StaticFieldSpec {
                name: "KEYCODE_I",
                type_descriptor: "I",
                value: StaticFieldValue::Int(37),
            },
            StaticFieldSpec {
                name: "KEYCODE_J",
                type_descriptor: "I",
                value: StaticFieldValue::Int(38),
            },
            StaticFieldSpec {
                name: "KEYCODE_K",
                type_descriptor: "I",
                value: StaticFieldValue::Int(39),
            },
            StaticFieldSpec {
                name: "KEYCODE_L",
                type_descriptor: "I",
                value: StaticFieldValue::Int(40),
            },
            StaticFieldSpec {
                name: "KEYCODE_M",
                type_descriptor: "I",
                value: StaticFieldValue::Int(41),
            },
            StaticFieldSpec {
                name: "KEYCODE_N",
                type_descriptor: "I",
                value: StaticFieldValue::Int(42),
            },
            StaticFieldSpec {
                name: "KEYCODE_O",
                type_descriptor: "I",
                value: StaticFieldValue::Int(43),
            },
            StaticFieldSpec {
                name: "KEYCODE_P",
                type_descriptor: "I",
                value: StaticFieldValue::Int(44),
            },
            StaticFieldSpec {
                name: "KEYCODE_Q",
                type_descriptor: "I",
                value: StaticFieldValue::Int(45),
            },
            StaticFieldSpec {
                name: "KEYCODE_R",
                type_descriptor: "I",
                value: StaticFieldValue::Int(46),
            },
            StaticFieldSpec {
                name: "KEYCODE_S",
                type_descriptor: "I",
                value: StaticFieldValue::Int(47),
            },
            StaticFieldSpec {
                name: "KEYCODE_T",
                type_descriptor: "I",
                value: StaticFieldValue::Int(48),
            },
            StaticFieldSpec {
                name: "KEYCODE_U",
                type_descriptor: "I",
                value: StaticFieldValue::Int(49),
            },
            StaticFieldSpec {
                name: "KEYCODE_V",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_V),
            },
            StaticFieldSpec {
                name: "KEYCODE_W",
                type_descriptor: "I",
                value: StaticFieldValue::Int(51),
            },
            StaticFieldSpec {
                name: "KEYCODE_X",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_X),
            },
            StaticFieldSpec {
                name: "KEYCODE_Y",
                type_descriptor: "I",
                value: StaticFieldValue::Int(53),
            },
            StaticFieldSpec {
                name: "KEYCODE_Z",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_Z),
            },
            StaticFieldSpec {
                name: "KEYCODE_COMMA",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_COMMA),
            },
            StaticFieldSpec {
                name: "KEYCODE_PERIOD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_PERIOD),
            },
            StaticFieldSpec {
                name: "KEYCODE_ALT_LEFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_ALT_LEFT),
            },
            StaticFieldSpec {
                name: "KEYCODE_ALT_RIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_ALT_RIGHT),
            },
            StaticFieldSpec {
                name: "KEYCODE_SHIFT_LEFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_SHIFT_LEFT),
            },
            StaticFieldSpec {
                name: "KEYCODE_SHIFT_RIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_SHIFT_RIGHT),
            },
            StaticFieldSpec {
                name: "KEYCODE_TAB",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_TAB),
            },
            StaticFieldSpec {
                name: "KEYCODE_SPACE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_SPACE),
            },
            StaticFieldSpec {
                name: "KEYCODE_ENTER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_ENTER),
            },
            StaticFieldSpec {
                name: "KEYCODE_DEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_DEL),
            },
            StaticFieldSpec {
                name: "KEYCODE_GRAVE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_GRAVE),
            },
            StaticFieldSpec {
                name: "KEYCODE_MINUS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_MINUS),
            },
            StaticFieldSpec {
                name: "KEYCODE_EQUALS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_EQUALS),
            },
            StaticFieldSpec {
                name: "KEYCODE_LEFT_BRACKET",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_LEFT_BRACKET),
            },
            StaticFieldSpec {
                name: "KEYCODE_RIGHT_BRACKET",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_RIGHT_BRACKET),
            },
            StaticFieldSpec {
                name: "KEYCODE_BACKSLASH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_BACKSLASH),
            },
            StaticFieldSpec {
                name: "KEYCODE_SEMICOLON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_SEMICOLON),
            },
            StaticFieldSpec {
                name: "KEYCODE_APOSTROPHE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_APOSTROPHE),
            },
            StaticFieldSpec {
                name: "KEYCODE_SLASH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_SLASH),
            },
            StaticFieldSpec {
                name: "KEYCODE_AT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_AT),
            },
            StaticFieldSpec {
                name: "KEYCODE_PLUS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_PLUS),
            },
            StaticFieldSpec {
                name: "KEYCODE_MENU",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_MENU),
            },
            StaticFieldSpec {
                name: "KEYCODE_PAGE_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_PAGE_UP),
            },
            StaticFieldSpec {
                name: "KEYCODE_PAGE_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_PAGE_DOWN),
            },
            StaticFieldSpec {
                name: "KEYCODE_ESCAPE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_ESCAPE),
            },
            StaticFieldSpec {
                name: "KEYCODE_FORWARD_DEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_FORWARD_DEL),
            },
            StaticFieldSpec {
                name: "KEYCODE_CTRL_LEFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_CTRL_LEFT),
            },
            StaticFieldSpec {
                name: "KEYCODE_CTRL_RIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_CTRL_RIGHT),
            },
            StaticFieldSpec {
                name: "KEYCODE_CAPS_LOCK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_CAPS_LOCK),
            },
            StaticFieldSpec {
                name: "KEYCODE_META_LEFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_META_LEFT),
            },
            StaticFieldSpec {
                name: "KEYCODE_META_RIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_META_RIGHT),
            },
            StaticFieldSpec {
                name: "KEYCODE_MOVE_HOME",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_MOVE_HOME),
            },
            StaticFieldSpec {
                name: "KEYCODE_MOVE_END",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_MOVE_END),
            },
            StaticFieldSpec {
                name: "KEYCODE_INSERT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_INSERT),
            },
            StaticFieldSpec {
                name: "KEYCODE_F1",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_F1),
            },
            StaticFieldSpec {
                name: "KEYCODE_F2",
                type_descriptor: "I",
                value: StaticFieldValue::Int(132),
            },
            StaticFieldSpec {
                name: "KEYCODE_F3",
                type_descriptor: "I",
                value: StaticFieldValue::Int(133),
            },
            StaticFieldSpec {
                name: "KEYCODE_F4",
                type_descriptor: "I",
                value: StaticFieldValue::Int(134),
            },
            StaticFieldSpec {
                name: "KEYCODE_F5",
                type_descriptor: "I",
                value: StaticFieldValue::Int(135),
            },
            StaticFieldSpec {
                name: "KEYCODE_F6",
                type_descriptor: "I",
                value: StaticFieldValue::Int(136),
            },
            StaticFieldSpec {
                name: "KEYCODE_F7",
                type_descriptor: "I",
                value: StaticFieldValue::Int(137),
            },
            StaticFieldSpec {
                name: "KEYCODE_F8",
                type_descriptor: "I",
                value: StaticFieldValue::Int(138),
            },
            StaticFieldSpec {
                name: "KEYCODE_F9",
                type_descriptor: "I",
                value: StaticFieldValue::Int(139),
            },
            StaticFieldSpec {
                name: "KEYCODE_F10",
                type_descriptor: "I",
                value: StaticFieldValue::Int(140),
            },
            StaticFieldSpec {
                name: "KEYCODE_F11",
                type_descriptor: "I",
                value: StaticFieldValue::Int(141),
            },
            StaticFieldSpec {
                name: "KEYCODE_F12",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_F12),
            },
            StaticFieldSpec {
                name: "KEYCODE_NUMPAD_ENTER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_NUMPAD_ENTER),
            },
            StaticFieldSpec {
                name: "KEYCODE_VOLUME_MUTE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(KEYCODE_VOLUME_MUTE),
            },
            // cite: frameworks-base KeyEvent.java#META_SHIFT_ON, META_ALT_ON, META_SYM_ON, META_FUNCTION_ON, META_ALT_LEFT_ON, META_ALT_RIGHT_ON, META_SHIFT_LEFT_ON, META_SHIFT_RIGHT_ON, META_CTRL_ON, META_CTRL_LEFT_ON, META_CTRL_RIGHT_ON, META_META_ON, META_META_LEFT_ON, META_META_RIGHT_ON, META_CAPS_LOCK_ON, META_NUM_LOCK_ON, META_SCROLL_LOCK_ON, META_SHIFT_MASK, META_ALT_MASK, META_CTRL_MASK, META_META_MASK
            StaticFieldSpec {
                name: "META_SHIFT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_SHIFT_ON),
            },
            StaticFieldSpec {
                name: "META_ALT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_ALT_ON),
            },
            StaticFieldSpec {
                name: "META_SYM_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_SYM_ON),
            },
            StaticFieldSpec {
                name: "META_FUNCTION_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_FUNCTION_ON),
            },
            StaticFieldSpec {
                name: "META_ALT_LEFT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_ALT_LEFT_ON),
            },
            StaticFieldSpec {
                name: "META_ALT_RIGHT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_ALT_RIGHT_ON),
            },
            StaticFieldSpec {
                name: "META_SHIFT_LEFT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_SHIFT_LEFT_ON),
            },
            StaticFieldSpec {
                name: "META_SHIFT_RIGHT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_SHIFT_RIGHT_ON),
            },
            StaticFieldSpec {
                name: "META_CTRL_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_CTRL_ON),
            },
            StaticFieldSpec {
                name: "META_CTRL_LEFT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_CTRL_LEFT_ON),
            },
            StaticFieldSpec {
                name: "META_CTRL_RIGHT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_CTRL_RIGHT_ON),
            },
            StaticFieldSpec {
                name: "META_META_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_META_ON),
            },
            StaticFieldSpec {
                name: "META_META_LEFT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_META_LEFT_ON),
            },
            StaticFieldSpec {
                name: "META_META_RIGHT_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_META_RIGHT_ON),
            },
            StaticFieldSpec {
                name: "META_CAPS_LOCK_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_CAPS_LOCK_ON),
            },
            StaticFieldSpec {
                name: "META_NUM_LOCK_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_NUM_LOCK_ON),
            },
            StaticFieldSpec {
                name: "META_SCROLL_LOCK_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_SCROLL_LOCK_ON),
            },
            StaticFieldSpec {
                name: "META_SHIFT_MASK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_SHIFT_MASK),
            },
            StaticFieldSpec {
                name: "META_ALT_MASK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_ALT_MASK),
            },
            StaticFieldSpec {
                name: "META_CTRL_MASK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_CTRL_MASK),
            },
            StaticFieldSpec {
                name: "META_META_MASK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(META_META_MASK),
            },
            // cite: frameworks-base KeyEvent.java#FLAG_WOKE_HERE, FLAG_SOFT_KEYBOARD, FLAG_KEEP_TOUCH_MODE, FLAG_FROM_SYSTEM, FLAG_EDITOR_ACTION, FLAG_CANCELED, FLAG_VIRTUAL_HARD_KEY, FLAG_LONG_PRESS, FLAG_CANCELED_LONG_PRESS, FLAG_TRACKING, FLAG_FALLBACK, FLAG_START_TRACKING
            StaticFieldSpec {
                name: "FLAG_WOKE_HERE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_WOKE_HERE),
            },
            StaticFieldSpec {
                name: "FLAG_SOFT_KEYBOARD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_SOFT_KEYBOARD),
            },
            StaticFieldSpec {
                name: "FLAG_KEEP_TOUCH_MODE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_KEEP_TOUCH_MODE),
            },
            StaticFieldSpec {
                name: "FLAG_FROM_SYSTEM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_FROM_SYSTEM),
            },
            StaticFieldSpec {
                name: "FLAG_EDITOR_ACTION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_EDITOR_ACTION),
            },
            StaticFieldSpec {
                name: "FLAG_CANCELED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_CANCELED),
            },
            StaticFieldSpec {
                name: "FLAG_VIRTUAL_HARD_KEY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_VIRTUAL_HARD_KEY),
            },
            StaticFieldSpec {
                name: "FLAG_LONG_PRESS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_LONG_PRESS),
            },
            StaticFieldSpec {
                name: "FLAG_CANCELED_LONG_PRESS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_CANCELED_LONG_PRESS),
            },
            StaticFieldSpec {
                name: "FLAG_TRACKING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_TRACKING),
            },
            StaticFieldSpec {
                name: "FLAG_FALLBACK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_FALLBACK),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base KeyEvent.java#KeyEvent
            MethodSpec {
                name: "<init>",
                proto: "(II)V",
                handler: key_event_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(JJIII)V",
                handler: key_event_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(JJIIII)V",
                handler: key_event_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(JJIIIIII)V",
                handler: key_event_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(JJIIIIIII)V",
                handler: key_event_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(JJIIIIIIII)V",
                handler: key_event_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(JLjava/lang/String;II)V",
                handler: key_event_init_chars,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/view/KeyEvent;)V",
                handler: key_event_init_copy,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/view/KeyEvent;JI)V",
                handler: key_event_init_copy_repeat,
            },
            // cite: frameworks-base KeyEvent.java#getAction, getKeyCode, getRepeatCount, getFlags, getMetaState, getDownTime, getEventTime, getSource, setSource, getDeviceId, getScanCode, getCharacters
            MethodSpec {
                name: "getAction",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getKeyCode",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getRepeatCount",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getFlags",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getMetaState",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getSource",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "setSource",
                proto: "(I)V",
                handler: key_event_set_source,
            },
            MethodSpec {
                name: "getDeviceId",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getScanCode",
                proto: "()I",
                handler: key_event_get_int,
            },
            MethodSpec {
                name: "getDownTime",
                proto: "()J",
                handler: key_event_get_down_time,
            },
            MethodSpec {
                name: "getEventTime",
                proto: "()J",
                handler: key_event_get_event_time,
            },
            MethodSpec {
                name: "getCharacters",
                proto: "()Ljava/lang/String;",
                handler: key_event_get_characters,
            },
            // cite: frameworks-base KeyEvent.java#getUnicodeChar, getDisplayLabel, getNumber
            MethodSpec {
                name: "getUnicodeChar",
                proto: "()I",
                handler: key_event_get_unicode_char,
            },
            MethodSpec {
                name: "getUnicodeChar",
                proto: "(I)I",
                handler: key_event_get_unicode_char,
            },
            MethodSpec {
                name: "getDisplayLabel",
                proto: "()C",
                handler: key_event_get_display_label,
            },
            MethodSpec {
                name: "getNumber",
                proto: "()C",
                handler: key_event_get_number,
            },
            // cite: frameworks-base KeyEvent.java#isShiftPressed, isCtrlPressed, isAltPressed, isMetaPressed, hasNoModifiers, hasModifiers
            MethodSpec {
                name: "isShiftPressed",
                proto: "()Z",
                handler: key_event_is_modifier,
            },
            MethodSpec {
                name: "isCtrlPressed",
                proto: "()Z",
                handler: key_event_is_modifier,
            },
            MethodSpec {
                name: "isAltPressed",
                proto: "()Z",
                handler: key_event_is_modifier,
            },
            MethodSpec {
                name: "isMetaPressed",
                proto: "()Z",
                handler: key_event_is_modifier,
            },
            MethodSpec {
                name: "hasNoModifiers",
                proto: "()Z",
                handler: key_event_has_no_modifiers,
            },
            MethodSpec {
                name: "hasModifiers",
                proto: "(I)Z",
                handler: key_event_has_modifiers,
            },
            // cite: frameworks-base KeyEvent.java#startTracking, isTracking, isCanceled, isLongPress, isPrintingKey, isSystem, isSystemKey, keyCodeToString, dispatch
            MethodSpec {
                name: "startTracking",
                proto: "()V",
                handler: key_event_start_tracking,
            },
            MethodSpec {
                name: "isTracking",
                proto: "()Z",
                handler: key_event_flag_check,
            },
            MethodSpec {
                name: "isCanceled",
                proto: "()Z",
                handler: key_event_flag_check,
            },
            MethodSpec {
                name: "isLongPress",
                proto: "()Z",
                handler: key_event_flag_check,
            },
            MethodSpec {
                name: "isPrintingKey",
                proto: "()Z",
                handler: key_event_is_printing_key,
            },
            MethodSpec {
                name: "isSystem",
                proto: "()Z",
                handler: key_event_is_system,
            },
            MethodSpec {
                name: "isSystemKey",
                proto: "(I)Z",
                handler: key_event_is_system_key_static,
            },
            MethodSpec {
                name: "keyCodeToString",
                proto: "(I)Ljava/lang/String;",
                handler: key_event_key_code_to_string,
            },
            MethodSpec {
                name: "dispatch",
                proto: "(Landroid/view/KeyEvent$Callback;)Z",
                handler: key_event_dispatch,
            },
            MethodSpec {
                name: "dispatch",
                proto: "(Landroid/view/KeyEvent$Callback;Landroid/view/KeyEvent$DispatcherState;Ljava/lang/Object;)Z",
                handler: key_event_dispatch,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/KeyEvent$Callback;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/KeyEvent$DispatcherState;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base KeyEvent.java#DispatcherState, reset, startTracking, isTracking, performedLongPress, handleUpEvent
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: dispatcher_state_init,
            },
            MethodSpec {
                name: "reset",
                proto: "()V",
                handler: dispatcher_state_reset,
            },
            MethodSpec {
                name: "reset",
                proto: "(Ljava/lang/Object;)V",
                handler: dispatcher_state_reset_target,
            },
            MethodSpec {
                name: "startTracking",
                proto: "(Landroid/view/KeyEvent;Ljava/lang/Object;)V",
                handler: dispatcher_state_start_tracking,
            },
            MethodSpec {
                name: "isTracking",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: dispatcher_state_is_tracking,
            },
            MethodSpec {
                name: "performedLongPress",
                proto: "(Landroid/view/KeyEvent;)V",
                handler: dispatcher_state_performed_long_press,
            },
            MethodSpec {
                name: "handleUpEvent",
                proto: "(Landroid/view/KeyEvent;)V",
                handler: dispatcher_state_handle_up_event,
            },
        ],
    },
];

fn key_field(name: &str, ty: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/KeyEvent;".to_owned(),
        type_descriptor: ty.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn store_key_event_data(vm: &dyn FrameworkVm, event: &DexValue, data: KeyEventData) {
    vm.write_stored_instance_field(event, &key_field("action", "I"), DexValue::Int(data.action));
    vm.write_stored_instance_field(
        event,
        &key_field("keyCode", "I"),
        DexValue::Int(data.key_code),
    );
    vm.write_stored_instance_field(
        event,
        &key_field("metaState", "I"),
        DexValue::Int(data.meta_state),
    );
    let key = map_identity_key(event);
    vm.framework()
        .input
        .borrow_mut()
        .key_events
        .insert(key, data);
}

pub(crate) fn allocate_key_event(vm: &dyn FrameworkVm, data: KeyEventData) -> DexValue {
    let event = vm.allocate_object("Landroid/view/KeyEvent;".to_owned());
    store_key_event_data(vm, &event, data);
    event
}

pub(crate) fn read_key_event_data(vm: &dyn FrameworkVm, event: &DexValue) -> Option<KeyEventData> {
    if !dex_value_is_object_like(event) {
        return None;
    }
    let key = map_identity_key(event);
    if let Some(data) = vm.framework().input.borrow().key_events.get(&key).cloned() {
        return Some(data);
    }
    let action = match vm.read_stored_instance_field(event, &key_field("action", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => return None,
    };
    let key_code = match vm.read_stored_instance_field(event, &key_field("keyCode", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => KEYCODE_UNKNOWN,
    };
    let meta_state = match vm.read_stored_instance_field(event, &key_field("metaState", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    Some(KeyEventData {
        action,
        key_code,
        repeat_count: 0,
        meta_state,
        device_id: 0,
        scan_code: 0,
        flags: 0,
        source: SOURCE_KEYBOARD,
        down_time: 0,
        event_time: 0,
        characters: None,
    })
}

pub(crate) fn update_key_event_data(
    vm: &dyn FrameworkVm,
    event: &DexValue,
    mutate: impl FnOnce(&mut KeyEventData),
) -> Option<()> {
    let mut data = read_key_event_data(vm, event)?;
    mutate(&mut data);
    store_key_event_data(vm, event, data);
    Some(())
}

// cite: frameworks-base KeyEvent.java#getUnicodeChar, META_CTRL_MASK, META_META_MASK
pub(crate) fn key_code_unicode_char(key_code: i32, meta_state: i32) -> i32 {
    if meta_state & (META_CTRL_MASK | META_META_MASK) != 0 {
        return 0;
    }
    let shift = (meta_state & (META_SHIFT_MASK | META_CAPS_LOCK_ON)) != 0;
    let shift_only = (meta_state & META_SHIFT_MASK) != 0;
    match key_code {
        KEYCODE_A..=KEYCODE_Z => {
            let base = b'a' + (key_code - KEYCODE_A) as u8;
            let ch = if shift {
                base.to_ascii_uppercase()
            } else {
                base
            };
            i32::from(ch)
        }
        KEYCODE_0 => i32::from(if shift_only { b')' } else { b'0' }),
        KEYCODE_1 => i32::from(if shift_only { b'!' } else { b'1' }),
        KEYCODE_2 => i32::from(if shift_only { b'@' } else { b'2' }),
        KEYCODE_3 => i32::from(if shift_only { b'#' } else { b'3' }),
        KEYCODE_4 => i32::from(if shift_only { b'$' } else { b'4' }),
        KEYCODE_5 => i32::from(if shift_only { b'%' } else { b'5' }),
        KEYCODE_6 => i32::from(if shift_only { b'^' } else { b'6' }),
        KEYCODE_7 => i32::from(if shift_only { b'&' } else { b'7' }),
        KEYCODE_8 => i32::from(if shift_only { b'*' } else { b'8' }),
        KEYCODE_9 => i32::from(if shift_only { b'(' } else { b'9' }),
        KEYCODE_SPACE => i32::from(b' '),
        KEYCODE_TAB => i32::from(b'\t'),
        KEYCODE_ENTER | KEYCODE_NUMPAD_ENTER => i32::from(b'\n'),
        KEYCODE_COMMA => i32::from(if shift_only { b'<' } else { b',' }),
        KEYCODE_PERIOD => i32::from(if shift_only { b'>' } else { b'.' }),
        KEYCODE_GRAVE => i32::from(if shift_only { b'~' } else { b'`' }),
        KEYCODE_MINUS => i32::from(if shift_only { b'_' } else { b'-' }),
        KEYCODE_EQUALS => i32::from(if shift_only { b'+' } else { b'=' }),
        KEYCODE_LEFT_BRACKET => i32::from(if shift_only { b'{' } else { b'[' }),
        KEYCODE_RIGHT_BRACKET => i32::from(if shift_only { b'}' } else { b']' }),
        KEYCODE_BACKSLASH => i32::from(if shift_only { b'|' } else { b'\\' }),
        KEYCODE_SEMICOLON => i32::from(if shift_only { b':' } else { b';' }),
        KEYCODE_APOSTROPHE => i32::from(if shift_only { b'"' } else { b'\'' }),
        KEYCODE_SLASH => i32::from(if shift_only { b'?' } else { b'/' }),
        KEYCODE_AT => i32::from(b'@'),
        KEYCODE_PLUS => i32::from(b'+'),
        _ => 0,
    }
}

// cite: frameworks-base KeyEvent.java#isSystemKey
pub(crate) fn is_system_key_code(key_code: i32) -> bool {
    matches!(
        key_code,
        KEYCODE_MENU
            | KEYCODE_HOME
            | KEYCODE_BACK
            | KEYCODE_VOLUME_UP
            | KEYCODE_VOLUME_DOWN
            | KEYCODE_VOLUME_MUTE
    )
}

// cite: frameworks-base KeyEvent.java#keyCodeToString
pub(crate) fn key_code_name(key_code: i32) -> String {
    match key_code {
        KEYCODE_UNKNOWN => "KEYCODE_UNKNOWN".to_owned(),
        KEYCODE_HOME => "KEYCODE_HOME".to_owned(),
        KEYCODE_BACK => "KEYCODE_BACK".to_owned(),
        KEYCODE_0..=KEYCODE_9 => format!("KEYCODE_{}", key_code - KEYCODE_0),
        KEYCODE_DPAD_UP => "KEYCODE_DPAD_UP".to_owned(),
        KEYCODE_DPAD_DOWN => "KEYCODE_DPAD_DOWN".to_owned(),
        KEYCODE_DPAD_LEFT => "KEYCODE_DPAD_LEFT".to_owned(),
        KEYCODE_DPAD_RIGHT => "KEYCODE_DPAD_RIGHT".to_owned(),
        KEYCODE_DPAD_CENTER => "KEYCODE_DPAD_CENTER".to_owned(),
        KEYCODE_VOLUME_UP => "KEYCODE_VOLUME_UP".to_owned(),
        KEYCODE_VOLUME_DOWN => "KEYCODE_VOLUME_DOWN".to_owned(),
        KEYCODE_A..=KEYCODE_Z => {
            let letter = (b'A' + (key_code - KEYCODE_A) as u8) as char;
            format!("KEYCODE_{letter}")
        }
        KEYCODE_COMMA => "KEYCODE_COMMA".to_owned(),
        KEYCODE_PERIOD => "KEYCODE_PERIOD".to_owned(),
        KEYCODE_ALT_LEFT => "KEYCODE_ALT_LEFT".to_owned(),
        KEYCODE_ALT_RIGHT => "KEYCODE_ALT_RIGHT".to_owned(),
        KEYCODE_SHIFT_LEFT => "KEYCODE_SHIFT_LEFT".to_owned(),
        KEYCODE_SHIFT_RIGHT => "KEYCODE_SHIFT_RIGHT".to_owned(),
        KEYCODE_TAB => "KEYCODE_TAB".to_owned(),
        KEYCODE_SPACE => "KEYCODE_SPACE".to_owned(),
        KEYCODE_ENTER => "KEYCODE_ENTER".to_owned(),
        KEYCODE_DEL => "KEYCODE_DEL".to_owned(),
        KEYCODE_GRAVE => "KEYCODE_GRAVE".to_owned(),
        KEYCODE_MINUS => "KEYCODE_MINUS".to_owned(),
        KEYCODE_EQUALS => "KEYCODE_EQUALS".to_owned(),
        KEYCODE_LEFT_BRACKET => "KEYCODE_LEFT_BRACKET".to_owned(),
        KEYCODE_RIGHT_BRACKET => "KEYCODE_RIGHT_BRACKET".to_owned(),
        KEYCODE_BACKSLASH => "KEYCODE_BACKSLASH".to_owned(),
        KEYCODE_SEMICOLON => "KEYCODE_SEMICOLON".to_owned(),
        KEYCODE_APOSTROPHE => "KEYCODE_APOSTROPHE".to_owned(),
        KEYCODE_SLASH => "KEYCODE_SLASH".to_owned(),
        KEYCODE_AT => "KEYCODE_AT".to_owned(),
        KEYCODE_PLUS => "KEYCODE_PLUS".to_owned(),
        KEYCODE_MENU => "KEYCODE_MENU".to_owned(),
        KEYCODE_PAGE_UP => "KEYCODE_PAGE_UP".to_owned(),
        KEYCODE_PAGE_DOWN => "KEYCODE_PAGE_DOWN".to_owned(),
        KEYCODE_ESCAPE => "KEYCODE_ESCAPE".to_owned(),
        KEYCODE_FORWARD_DEL => "KEYCODE_FORWARD_DEL".to_owned(),
        KEYCODE_CTRL_LEFT => "KEYCODE_CTRL_LEFT".to_owned(),
        KEYCODE_CTRL_RIGHT => "KEYCODE_CTRL_RIGHT".to_owned(),
        KEYCODE_CAPS_LOCK => "KEYCODE_CAPS_LOCK".to_owned(),
        KEYCODE_META_LEFT => "KEYCODE_META_LEFT".to_owned(),
        KEYCODE_META_RIGHT => "KEYCODE_META_RIGHT".to_owned(),
        KEYCODE_MOVE_HOME => "KEYCODE_MOVE_HOME".to_owned(),
        KEYCODE_MOVE_END => "KEYCODE_MOVE_END".to_owned(),
        KEYCODE_INSERT => "KEYCODE_INSERT".to_owned(),
        KEYCODE_F1..=KEYCODE_F12 => format!("KEYCODE_F{}", key_code - KEYCODE_F1 + 1),
        KEYCODE_NUMPAD_ENTER => "KEYCODE_NUMPAD_ENTER".to_owned(),
        KEYCODE_VOLUME_MUTE => "KEYCODE_VOLUME_MUTE".to_owned(),
        other => other.to_string(),
    }
}

fn key_event_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let Some(receiver) = args.first() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if !call.value_is_object_like(receiver) {
        return Ok(Some(DexExecutionResult::Void));
    }

    let now = call.vm().main_thread_uptime_millis();
    let data = match args {
        [_, DexValue::Int(action), DexValue::Int(code)] => KeyEventData {
            action: *action,
            key_code: *code,
            repeat_count: 0,
            meta_state: 0,
            device_id: -1,
            scan_code: 0,
            flags: 0,
            source: SOURCE_KEYBOARD,
            down_time: now,
            event_time: now,
            characters: None,
        },
        [_, DexValue::Long(down), _, DexValue::Long(event), _, DexValue::Int(action), DexValue::Int(code), DexValue::Int(repeat), rest @ ..] =>
        {
            let int_at = |idx: usize, default: i32| match rest.get(idx) {
                Some(DexValue::Int(v)) => *v,
                _ => default,
            };
            KeyEventData {
                action: *action,
                key_code: *code,
                repeat_count: *repeat,
                meta_state: int_at(0, 0),
                device_id: int_at(1, -1),
                scan_code: int_at(2, 0),
                flags: int_at(3, 0),
                source: int_at(4, SOURCE_KEYBOARD),
                down_time: *down,
                event_time: *event,
                characters: None,
            }
        }
        _ => return Ok(Some(DexExecutionResult::Void)),
    };
    store_key_event_data(call.vm(), receiver, data);
    Ok(Some(DexExecutionResult::Void))
}

fn key_event_init_chars(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 6 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let DexValue::Long(time) = args[1] else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let chars = match &args[3] {
        DexValue::String(s) => Some(s.to_string()),
        _ => None,
    };
    let DexValue::Int(device_id) = args[4] else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let DexValue::Int(flags) = args[5] else {
        return Ok(Some(DexExecutionResult::Void));
    };
    store_key_event_data(
        call.vm(),
        &args[0],
        KeyEventData {
            action: KEY_ACTION_MULTIPLE,
            key_code: KEYCODE_UNKNOWN,
            repeat_count: 0,
            meta_state: 0,
            device_id,
            scan_code: 0,
            flags,
            source: SOURCE_KEYBOARD,
            down_time: time,
            event_time: time,
            characters: chars,
        },
    );
    Ok(Some(DexExecutionResult::Void))
}

fn key_event_init_copy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if let Some(orig) = read_key_event_data(call.vm(), &args[1]) {
        store_key_event_data(call.vm(), &args[0], orig);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn key_event_init_copy_repeat(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 5 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if let (Some(mut orig), DexValue::Long(event_time), DexValue::Int(new_repeat)) =
        (read_key_event_data(call.vm(), &args[1]), &args[2], &args[4])
    {
        orig.event_time = *event_time;
        orig.repeat_count = *new_repeat;
        store_key_event_data(call.vm(), &args[0], orig);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn key_event_get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.args().and_then(|a| a.first()) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(data) = read_key_event_data(call.vm(), receiver) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let value = match call.method().name.as_str() {
        "getAction" => data.action,
        "getKeyCode" => data.key_code,
        "getRepeatCount" => data.repeat_count,
        "getFlags" => data.flags,
        "getMetaState" => data.meta_state,
        "getSource" => data.source,
        "getDeviceId" => data.device_id,
        "getScanCode" => data.scan_code,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn key_event_set_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() == 2 {
        if let DexValue::Int(source) = args[1] {
            let _ = update_key_event_data(call.vm(), &args[0], |d| d.source = source);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn key_event_get_down_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let time = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .map(|d| d.down_time)
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(time))))
}

fn key_event_get_event_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let time = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .map(|d| d.event_time)
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(time))))
}

fn key_event_get_characters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let chars = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .and_then(|d| d.characters);
    let value = match chars {
        Some(s) => DexValue::String(Rc::from(s)),
        None => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

fn key_event_get_unicode_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(data) = args
        .first()
        .and_then(|ev| read_key_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let meta = match args.get(1) {
        Some(DexValue::Int(m)) => *m,
        _ => data.meta_state,
    };
    Ok(Some(DexExecutionResult::Int(key_event_unicode_char(
        &data, meta,
    ))))
}

// cite: frameworks-base KeyEvent.java#getUnicodeChar, getCharacters
pub(crate) fn key_event_unicode_char(data: &KeyEventData, meta_state: i32) -> i32 {
    let as_pressed =
        meta_state == data.meta_state && meta_state & (META_CTRL_MASK | META_META_MASK) == 0;
    if let Some(text) = data.characters.as_deref() {
        let mut chars = text.chars();
        if let Some(first) = chars.next() {
            if data.key_code == KEYCODE_UNKNOWN
                || as_pressed && chars.next().is_none() && !first.is_control()
            {
                return first as i32;
            }
        }
    }
    key_code_unicode_char(data.key_code, meta_state)
}

fn key_event_get_display_label(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(data) = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let label = match data.key_code {
        KEYCODE_A..=KEYCODE_Z => i32::from(b'A' + (data.key_code - KEYCODE_A) as u8),
        KEYCODE_0..=KEYCODE_9 => i32::from(b'0' + (data.key_code - KEYCODE_0) as u8),
        other => key_code_unicode_char(other, 0),
    };
    Ok(Some(DexExecutionResult::Int(label)))
}

fn key_event_get_number(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(data) = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let num = match data.key_code {
        KEYCODE_0..=KEYCODE_9 => i32::from(b'0' + (data.key_code - KEYCODE_0) as u8),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(num)))
}

fn key_event_is_modifier(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(data) = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let mask = match call.method().name.as_str() {
        "isShiftPressed" => META_SHIFT_MASK,
        "isCtrlPressed" => META_CTRL_MASK,
        "isAltPressed" => META_ALT_MASK,
        "isMetaPressed" => META_META_MASK,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        (data.meta_state & mask) != 0,
    ))))
}

pub(crate) fn normalize_meta_state(meta: i32) -> i32 {
    let mut normalized = 0;
    if (meta & META_SHIFT_MASK) != 0 {
        normalized |= META_SHIFT_ON;
    }
    if (meta & META_ALT_MASK) != 0 {
        normalized |= META_ALT_ON;
    }
    if (meta & META_CTRL_MASK) != 0 {
        normalized |= META_CTRL_ON;
    }
    if (meta & META_META_MASK) != 0 {
        normalized |= META_META_ON;
    }
    if (meta & META_SYM_ON) != 0 {
        normalized |= META_SYM_ON;
    }
    if (meta & META_FUNCTION_ON) != 0 {
        normalized |= META_FUNCTION_ON;
    }
    normalized
}

fn key_event_has_no_modifiers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let meta = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .map(|d| d.meta_state)
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(i32::from(
        normalize_meta_state(meta) == 0,
    ))))
}

fn key_event_has_modifiers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let DexValue::Int(requested) = args[1] else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let meta = read_key_event_data(call.vm(), &args[0])
        .map(|d| d.meta_state)
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(i32::from(
        normalize_meta_state(meta) == normalize_meta_state(requested),
    ))))
}

fn key_event_start_tracking(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.args().and_then(|a| a.first()) {
        let _ = update_key_event_data(call.vm(), receiver, |d| {
            d.flags |= FLAG_START_TRACKING;
        });
    }
    Ok(Some(DexExecutionResult::Void))
}

fn key_event_flag_check(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let flags = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .map(|d| d.flags)
        .unwrap_or(0);
    let mask = match call.method().name.as_str() {
        "isTracking" => FLAG_TRACKING,
        "isCanceled" => FLAG_CANCELED,
        "isLongPress" => FLAG_LONG_PRESS,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        (flags & mask) != 0,
    ))))
}

fn key_event_is_printing_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let code = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .map(|d| d.key_code)
        .unwrap_or(KEYCODE_UNKNOWN);
    let ch = key_code_unicode_char(code, 0);
    let printing = ch > 0 && ch != i32::from(b'\n') && ch != i32::from(b'\t');
    Ok(Some(DexExecutionResult::Int(i32::from(printing))))
}

fn key_event_is_system(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let code = call
        .args()
        .and_then(|a| a.first())
        .and_then(|ev| read_key_event_data(call.vm(), ev))
        .map(|d| d.key_code)
        .unwrap_or(KEYCODE_UNKNOWN);
    Ok(Some(DexExecutionResult::Int(i32::from(
        is_system_key_code(code),
    ))))
}

fn key_event_is_system_key_static(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let code = match call.args().and_then(|a| a.first()) {
        Some(DexValue::Int(c)) => *c,
        _ => KEYCODE_UNKNOWN,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        is_system_key_code(code),
    ))))
}

fn key_event_key_code_to_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let code = match call.args().and_then(|a| a.first()) {
        Some(DexValue::Int(c)) => *c,
        _ => KEYCODE_UNKNOWN,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        key_code_name(code),
    )))))
}

// cite: frameworks-base KeyEvent.java#dispatch
fn key_event_dispatch(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() < 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let event = args[0].clone();
    let callback = args[1].clone();
    let state_arg = args.get(2).cloned().filter(dex_value_is_object_like);
    let target_arg = args.get(3).cloned();

    let Some(data) = read_key_event_data(call.vm(), &event) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(cb_desc) = value_class_descriptor(&callback).map(str::to_owned) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };

    let vm = call.vm();
    let depth = call.depth();

    let invoke_cb = |method_name: &str,
                     params: Vec<&str>,
                     shorty: &str,
                     call_args: Vec<DexValue>|
     -> Result<bool> {
        let method = DexMethodId {
            class_descriptor: cb_desc.clone(),
            name: method_name.to_owned(),
            proto: DexProto {
                shorty: shorty.to_owned(),
                return_type: "Z".to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(&cb_desc, &method)? else {
            return Ok(false);
        };
        match vm.execute_method(None, &resolved, Some(&call_args), depth + 1)? {
            DexExecutionResult::Int(v) => Ok(v != 0),
            _ => Ok(false),
        }
    };

    match data.action {
        KEY_ACTION_DOWN => {
            let _ = update_key_event_data(vm, &event, |d| d.flags &= !FLAG_START_TRACKING);
            let mut res = invoke_cb(
                "onKeyDown",
                vec!["I", "Landroid/view/KeyEvent;"],
                "ZIL",
                vec![
                    callback.clone(),
                    DexValue::Int(data.key_code),
                    event.clone(),
                ],
            )?;
            if let Some(state_obj) = state_arg.as_ref() {
                let updated = read_key_event_data(vm, &event).unwrap_or(data.clone());
                if res && data.repeat_count == 0 && (updated.flags & FLAG_START_TRACKING) != 0 {
                    start_tracking_in_state(vm, state_obj, &updated, target_arg);
                } else if updated.flags & FLAG_LONG_PRESS != 0
                    && is_tracking_in_state(vm, state_obj, updated.key_code)
                {
                    if invoke_cb(
                        "onKeyLongPress",
                        vec!["I", "Landroid/view/KeyEvent;"],
                        "ZIL",
                        vec![callback, DexValue::Int(updated.key_code), event.clone()],
                    )? {
                        performed_long_press_in_state(vm, state_obj, updated.key_code);
                        res = true;
                    }
                }
            }
            Ok(Some(DexExecutionResult::Int(i32::from(res))))
        }
        KEY_ACTION_UP => {
            if let Some(state_obj) = state_arg.as_ref() {
                handle_up_in_state(vm, state_obj, &event);
            }
            let res = invoke_cb(
                "onKeyUp",
                vec!["I", "Landroid/view/KeyEvent;"],
                "ZIL",
                vec![callback, DexValue::Int(data.key_code), event],
            )?;
            Ok(Some(DexExecutionResult::Int(i32::from(res))))
        }
        KEY_ACTION_MULTIPLE => {
            let res = invoke_cb(
                "onKeyMultiple",
                vec!["I", "I", "Landroid/view/KeyEvent;"],
                "ZIIL",
                vec![
                    callback,
                    DexValue::Int(data.key_code),
                    DexValue::Int(data.repeat_count),
                    event,
                ],
            )?;
            Ok(Some(DexExecutionResult::Int(i32::from(res))))
        }
        _ => Ok(Some(DexExecutionResult::Int(0))),
    }
}

fn start_tracking_in_state(
    vm: &dyn FrameworkVm,
    state_obj: &DexValue,
    data: &KeyEventData,
    target: Option<DexValue>,
) {
    let key = map_identity_key(state_obj);
    let mut input = vm.framework().input.borrow_mut();
    let entry = input
        .key_dispatcher_states
        .entry(key)
        .or_insert_with(KeyDispatcherStateData::default);
    entry.down_key_code = data.key_code;
    entry.down_target = target;
}

fn is_tracking_in_state(vm: &dyn FrameworkVm, state_obj: &DexValue, key_code: i32) -> bool {
    let key = map_identity_key(state_obj);
    vm.framework()
        .input
        .borrow()
        .key_dispatcher_states
        .get(&key)
        .is_some_and(|s| s.down_key_code == key_code && key_code != 0)
}

fn performed_long_press_in_state(vm: &dyn FrameworkVm, state_obj: &DexValue, key_code: i32) {
    let key = map_identity_key(state_obj);
    let mut input = vm.framework().input.borrow_mut();
    let entry = input
        .key_dispatcher_states
        .entry(key)
        .or_insert_with(KeyDispatcherStateData::default);
    if !entry.active_long_presses.contains(&key_code) {
        entry.active_long_presses.push(key_code);
    }
}

fn handle_up_in_state(vm: &dyn FrameworkVm, state_obj: &DexValue, event: &DexValue) {
    let Some(data) = read_key_event_data(vm, event) else {
        return;
    };
    let key = map_identity_key(state_obj);
    let (was_long_press, was_tracking) = {
        let mut input = vm.framework().input.borrow_mut();
        let Some(entry) = input.key_dispatcher_states.get_mut(&key) else {
            return;
        };
        let lp_idx = entry
            .active_long_presses
            .iter()
            .position(|&c| c == data.key_code);
        let lp = if let Some(idx) = lp_idx {
            entry.active_long_presses.remove(idx);
            true
        } else {
            false
        };
        let tracking = entry.down_key_code == data.key_code && data.key_code != 0;
        if tracking {
            entry.down_key_code = 0;
            entry.down_target = None;
        }
        (lp, tracking)
    };
    let _ = update_key_event_data(vm, event, |d| {
        if was_long_press {
            d.flags |= FLAG_CANCELED | FLAG_CANCELED_LONG_PRESS;
        }
        if was_tracking {
            d.flags |= FLAG_TRACKING;
        }
    });
}

fn dispatcher_state_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.args().and_then(|a| a.first()) {
        if call.value_is_object_like(receiver) {
            let key = map_identity_key(receiver);
            call.vm()
                .framework()
                .input
                .borrow_mut()
                .key_dispatcher_states
                .insert(key, KeyDispatcherStateData::default());
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn dispatcher_state_reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(receiver) = call.args().and_then(|a| a.first()) {
        let key = map_identity_key(receiver);
        if let Some(state) = call
            .vm()
            .framework()
            .input
            .borrow_mut()
            .key_dispatcher_states
            .get_mut(&key)
        {
            state.down_key_code = 0;
            state.down_target = None;
            state.active_long_presses.clear();
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn dispatcher_state_reset_target(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = map_identity_key(&args[0]);
    let target_key = map_identity_key(&args[1]);
    if let Some(state) = call
        .vm()
        .framework()
        .input
        .borrow_mut()
        .key_dispatcher_states
        .get_mut(&key)
    {
        if state
            .down_target
            .as_ref()
            .is_some_and(|t| map_identity_key(t) == target_key)
        {
            state.down_key_code = 0;
            state.down_target = None;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn dispatcher_state_start_tracking(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 3 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if let Some(data) = read_key_event_data(call.vm(), &args[1]) {
        start_tracking_in_state(call.vm(), &args[0], &data, Some(args[2].clone()));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn dispatcher_state_is_tracking(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let tracking = read_key_event_data(call.vm(), &args[1])
        .is_some_and(|d| is_tracking_in_state(call.vm(), &args[0], d.key_code));
    Ok(Some(DexExecutionResult::Int(i32::from(tracking))))
}

fn dispatcher_state_performed_long_press(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if let Some(data) = read_key_event_data(call.vm(), &args[1]) {
        performed_long_press_in_state(call.vm(), &args[0], data.key_code);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn dispatcher_state_handle_up_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    handle_up_in_state(call.vm(), &args[0], &args[1]);
    Ok(Some(DexExecutionResult::Void))
}
