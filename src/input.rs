#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputKey {
    Text,
    Enter,
    DeleteBackward,
    DeleteForward,
    Left,
    Right,
    Home,
    End,
}

// cite: frameworks-base MotionEvent.java#TOOL_TYPE_UNKNOWN, TOOL_TYPE_FINGER, TOOL_TYPE_STYLUS, TOOL_TYPE_MOUSE, TOOL_TYPE_ERASER
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerToolType {
    Unknown,
    Finger,
    Stylus,
    Mouse,
    Eraser,
}

impl PointerToolType {
    pub(crate) fn android_code(self) -> i32 {
        match self {
            Self::Unknown => 0,
            Self::Finger => 1,
            Self::Stylus => 2,
            Self::Mouse => 3,
            Self::Eraser => 4,
        }
    }
}

// cite: frameworks-base PointerIcon.java#TYPE_ARROW, TYPE_HAND, TYPE_TEXT, TYPE_CROSSHAIR, TYPE_GRAB, TYPE_GRABBING
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HostCursorKind {
    #[default]
    Default,
    Pointer,
    Text,
    Crosshair,
    Grab,
    Grabbing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostInputEvent {
    PointerDown {
        pointer_id: i32,
        x: f32,
        y: f32,
        button_state: i32,
        tool_type: PointerToolType,
        modifiers: i32,
        on_projected_target: bool,
    },
    PointerMove {
        pointer_id: i32,
        x: f32,
        y: f32,
        button_state: i32,
        tool_type: PointerToolType,
        modifiers: i32,
    },
    PointerUp {
        pointer_id: i32,
        x: f32,
        y: f32,
        button_state: i32,
        tool_type: PointerToolType,
        modifiers: i32,
    },
    PointerCancel {
        pointer_id: Option<i32>,
    },
    PointerHover {
        x: f32,
        y: f32,
        modifiers: i32,
    },
    PointerHoverExit {
        x: f32,
        y: f32,
    },
    Scroll {
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
        modifiers: i32,
    },
    KeyDown {
        key_code: i32,
        meta_state: i32,
        repeat_count: i32,
        characters: Option<String>,
    },
    KeyUp {
        key_code: i32,
        meta_state: i32,
    },
    TextInput {
        text: String,
    },
    Back,
    WindowFocus {
        focused: bool,
    },
    SystemNightModeChanged {
        dark: bool,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputDispatchOutcome {
    pub handled: i32,
    pub cursor: HostCursorKind,
}
