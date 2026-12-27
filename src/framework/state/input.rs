use crate::framework::reachability::{holds, Holds, Pass};
use std::collections::HashMap;

use crate::dex_interpreter::DexValue;
use crate::input::HostCursorKind;

use super::ObjectMap;

// cite: frameworks-base MotionEvent.java#PointerCoords, PointerProperties
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MotionPointerSample {
    pub(crate) pointer_id: i32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) raw_x: f32,
    pub(crate) raw_y: f32,
    pub(crate) pressure: f32,
    pub(crate) size: f32,
    pub(crate) tool_type: i32,
    pub(crate) vscroll: f32,
    pub(crate) hscroll: f32,
}

// cite: frameworks-base MotionEvent.java#MotionEvent
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MotionEventData {
    pub(crate) action: i32,
    pub(crate) down_time: i64,
    pub(crate) event_time: i64,
    pub(crate) source: i32,
    pub(crate) device_id: i32,
    pub(crate) meta_state: i32,
    pub(crate) button_state: i32,
    pub(crate) edge_flags: i32,
    pub(crate) flags: i32,
    pub(crate) x_offset: f32,
    pub(crate) y_offset: f32,
    pub(crate) pointers: Vec<MotionPointerSample>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VelocitySample {
    pub(crate) time_ms: i64,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

// cite: frameworks-base VelocityTracker.java#VelocityTracker
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct VelocityTrackerData {
    pub(crate) samples: HashMap<i32, Vec<VelocitySample>>,
    pub(crate) velocities: HashMap<i32, (f32, f32)>,
}

// cite: frameworks-base GestureDetector.java#GestureDetector
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GestureDetectorData {
    pub(crate) listener: DexValue,
    pub(crate) double_tap_listener: Option<DexValue>,
    pub(crate) context_click_listener: Option<DexValue>,
    pub(crate) longpress_enabled: bool,
    pub(crate) down_x: f32,
    pub(crate) down_y: f32,
    pub(crate) last_x: f32,
    pub(crate) last_y: f32,
    pub(crate) down_time: i64,
    pub(crate) in_tap_region: bool,
    pub(crate) always_in_tap_region: bool,
    pub(crate) in_long_press: bool,
    pub(crate) is_double_tapping: bool,
    pub(crate) last_up_time: i64,
    pub(crate) last_down_x: f32,
    pub(crate) last_down_y: f32,
    pub(crate) down_event: Option<DexValue>,
    pub(crate) velocity_samples: Vec<VelocitySample>,
}

// cite: frameworks-base ScaleGestureDetector.java#ScaleGestureDetector
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScaleGestureDetectorData {
    pub(crate) listener: DexValue,
    pub(crate) in_progress: bool,
    pub(crate) quick_scale_enabled: bool,
    pub(crate) focus_x: f32,
    pub(crate) focus_y: f32,
    pub(crate) curr_span: f32,
    pub(crate) prev_span: f32,
    pub(crate) curr_span_x: f32,
    pub(crate) curr_span_y: f32,
    pub(crate) prev_span_x: f32,
    pub(crate) prev_span_y: f32,
    pub(crate) curr_time: i64,
    pub(crate) prev_time: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollerMode {
    Scroll,
    Fling,
}

// cite: frameworks-base Scroller.java#Scroller
// cite: frameworks-base OverScroller.java#OverScroller
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScrollerData {
    pub(crate) start_x: i32,
    pub(crate) start_y: i32,
    pub(crate) final_x: i32,
    pub(crate) final_y: i32,
    pub(crate) curr_x: i32,
    pub(crate) curr_y: i32,
    pub(crate) start_time: i64,
    pub(crate) duration: i64,
    pub(crate) finished: bool,
    pub(crate) mode: ScrollerMode,
    pub(crate) velocity_x: f32,
    pub(crate) velocity_y: f32,
    pub(crate) friction: f32,
}

// cite: frameworks-base KeyEvent.java#KeyEvent
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyEventData {
    pub(crate) action: i32,
    pub(crate) key_code: i32,
    pub(crate) repeat_count: i32,
    pub(crate) meta_state: i32,
    pub(crate) device_id: i32,
    pub(crate) scan_code: i32,
    pub(crate) flags: i32,
    pub(crate) source: i32,
    pub(crate) down_time: i64,
    pub(crate) event_time: i64,
    pub(crate) characters: Option<String>,
}

// cite: frameworks-base KeyEvent.java#DispatcherState
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct KeyDispatcherStateData {
    pub(crate) down_key_code: i32,
    pub(crate) down_target: Option<DexValue>,
    pub(crate) active_long_presses: Vec<i32>,
}

// cite: frameworks-base BaseInputConnection.java#BaseInputConnection
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BaseInputConnectionData {
    pub(crate) target_view: DexValue,
    pub(crate) full_editor: bool,
    pub(crate) batch_edit_nesting: i32,
    pub(crate) composing_start: Option<usize>,
    pub(crate) composing_end: Option<usize>,
}

// cite: frameworks-base InputMethodManager.java#InputMethodManager
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ImeState {
    pub(crate) soft_input_visible: bool,
    pub(crate) served_view: Option<DexValue>,
    pub(crate) active_connection: Option<DexValue>,
    pub(crate) selection_start: i32,
    pub(crate) selection_end: i32,
    pub(crate) candidates_start: i32,
    pub(crate) candidates_end: i32,
}

// cite: frameworks-base ClipData.java#ClipData
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClipDataRecord {
    pub(crate) label: String,
    pub(crate) mime_types: Vec<String>,
    pub(crate) items: Vec<String>,
}

// cite: frameworks-base ClipboardManager.java#ClipboardManager
#[derive(Default)]
pub(crate) struct ClipboardState {
    pub(crate) primary_clip: Option<ClipDataRecord>,
    pub(crate) clips: ObjectMap<ClipDataRecord>,
    pub(crate) clip_items: ObjectMap<String>,
    pub(crate) clip_descriptions: ObjectMap<(String, Vec<String>)>,
    pub(crate) listeners: Vec<DexValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ActivePointer {
    pub(crate) pointer_id: i32,
    pub(crate) screen_x: f32,
    pub(crate) screen_y: f32,
    pub(crate) tool_type: i32,
}

// cite: frameworks-base ViewGroup.java#TouchTarget, mFirstTouchTarget
#[derive(Clone)]
pub(crate) enum TouchTarget {
    Child(DexValue),
    ProjectedContents,
}

impl Holds for TouchTarget {
    fn held(&self, numbers: &mut Vec<u64>) {
        if let TouchTarget::Child(child) = self {
            child.held(numbers);
        }
    }
}

pub(crate) struct InputState {
    pub(crate) active_pointers: Vec<ActivePointer>,
    pub(crate) gesture_down_time: i64,
    pub(crate) captured_window_id: Option<u64>,
    pub(crate) captured_window_key: Option<String>,
    pub(crate) captured_window_origin: (i32, i32),
    pub(crate) captured_root_view: Option<DexValue>,
    pub(crate) touch_targets: ObjectMap<TouchTarget>,
    pub(crate) down_on_projected_target: bool,
    pub(crate) hover_window_id: Option<u64>,
    pub(crate) hover_window_key: Option<String>,
    pub(crate) active_cursor: HostCursorKind,
    pub(crate) motion_events: ObjectMap<MotionEventData>,
    pub(crate) velocity_trackers: ObjectMap<VelocityTrackerData>,
    pub(crate) gesture_detectors: ObjectMap<GestureDetectorData>,
    pub(crate) scale_gesture_detectors: ObjectMap<ScaleGestureDetectorData>,
    pub(crate) scrollers: ObjectMap<ScrollerData>,
    pub(crate) view_scroll_offsets: ObjectMap<(i32, i32)>,
    pub(crate) key_events: ObjectMap<KeyEventData>,
    pub(crate) key_dispatcher_states: ObjectMap<KeyDispatcherStateData>,
    pub(crate) input_connections: ObjectMap<BaseInputConnectionData>,
    pub(crate) ime: ImeState,
    pub(crate) clipboard: ClipboardState,
}

impl InputState {
    pub(crate) fn new() -> Self {
        Self {
            active_pointers: Vec::new(),
            gesture_down_time: 0,
            captured_window_id: None,
            captured_window_key: None,
            captured_window_origin: (0, 0),
            captured_root_view: None,
            touch_targets: ObjectMap::default(),
            down_on_projected_target: false,
            hover_window_id: None,
            hover_window_key: None,
            active_cursor: HostCursorKind::Default,
            motion_events: ObjectMap::default(),
            velocity_trackers: ObjectMap::default(),
            gesture_detectors: ObjectMap::default(),
            scale_gesture_detectors: ObjectMap::default(),
            scrollers: ObjectMap::default(),
            view_scroll_offsets: ObjectMap::default(),
            key_events: ObjectMap::default(),
            key_dispatcher_states: ObjectMap::default(),
            input_connections: ObjectMap::default(),
            ime: ImeState::default(),
            clipboard: ClipboardState::default(),
        }
    }

    pub(crate) fn clear_pointer_capture(&mut self) {
        self.active_pointers.clear();
        self.captured_window_id = None;
        self.captured_window_key = None;
        self.captured_window_origin = (0, 0);
        self.captured_root_view = None;
    }
}

holds!(GestureDetectorData {
    listener, double_tap_listener, context_click_listener, down_event;
    longpress_enabled, down_x, down_y, last_x, last_y, down_time, in_tap_region,
    always_in_tap_region, in_long_press, is_double_tapping, last_up_time, last_down_x,
    last_down_y, velocity_samples,
});
holds!(ScaleGestureDetectorData {
    listener;
    in_progress, quick_scale_enabled, focus_x, focus_y, curr_span, prev_span, curr_span_x,
    curr_span_y, prev_span_x, prev_span_y, curr_time, prev_time,
});
holds!(KeyDispatcherStateData { down_target; down_key_code, active_long_presses });
holds!(BaseInputConnectionData {
    target_view;
    full_editor, batch_edit_nesting, composing_start, composing_end,
});
holds!(ImeState {
    served_view, active_connection;
    soft_input_visible, selection_start, selection_end, candidates_start, candidates_end,
});

impl InputState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            active_pointers: _,
            gesture_down_time: _,
            captured_window_id: _,
            captured_window_key,
            captured_window_origin: _,
            captured_root_view,
            touch_targets,
            down_on_projected_target: _,
            hover_window_id: _,
            hover_window_key,
            active_cursor: _,
            motion_events,
            velocity_trackers,
            gesture_detectors,
            scale_gesture_detectors,
            scrollers,
            view_scroll_offsets,
            key_events,
            key_dispatcher_states,
            input_connections,
            ime,
            clipboard:
                ClipboardState {
                    primary_clip: _,
                    clips,
                    clip_items,
                    clip_descriptions,
                    listeners,
                },
        } = self;
        pass.roots(captured_window_key);
        pass.roots(captured_root_view);
        pass.roots(hover_window_key);
        pass.owned_objects(touch_targets);
        pass.owned_plain_objects(motion_events);
        pass.owned_plain_objects(velocity_trackers);
        pass.owned_objects(gesture_detectors);
        pass.owned_objects(scale_gesture_detectors);
        pass.owned_plain_objects(scrollers);
        pass.owned_plain_objects(view_scroll_offsets);
        pass.owned_plain_objects(key_events);
        pass.owned_objects(key_dispatcher_states);
        pass.owned_objects(input_connections);
        pass.roots(ime);
        pass.owned_plain_objects(clips);
        pass.owned_plain_objects(clip_items);
        pass.owned_plain_objects(clip_descriptions);
        pass.roots(listeners);
    }
}
