use std::collections::HashMap;

use crate::dex_interpreter::DexValue;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AnimatorKind {
    Value,
    Set {
        children: Vec<DexValue>,
    },
    Object {
        target: DexValue,
        property: String,
    },
    ViewProperty {
        view: DexValue,
        targets: Vec<ViewPropertyTarget>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ViewPropertyTarget {
    pub(crate) property: String,
    pub(crate) start: f32,
    pub(crate) end: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AnimatorState {
    pub(crate) kind: AnimatorKind,
    pub(crate) values: Vec<f32>,
    pub(crate) is_int: bool,
    pub(crate) colors: Vec<i32>,
    pub(crate) start_delay_millis: i64,
    pub(crate) repeat_count: i32,
    pub(crate) repeat_mode: i32,
    pub(crate) interpolator: Option<DexValue>,
    pub(crate) listeners: Vec<DexValue>,
    pub(crate) update_listeners: Vec<DexValue>,
    pub(crate) start_action: Option<DexValue>,
    pub(crate) end_action: Option<DexValue>,
    pub(crate) start_nanos: Option<i64>,
    pub(crate) running: bool,
    pub(crate) scheduled: bool,
    pub(crate) start_notified: bool,
    pub(crate) fraction: f32,
}

impl AnimatorState {
    pub(crate) fn new(kind: AnimatorKind) -> Self {
        Self {
            kind,
            values: Vec::new(),
            is_int: false,
            colors: Vec::new(),
            start_delay_millis: 0,
            repeat_count: 0,
            repeat_mode: 1,
            interpolator: None,
            listeners: Vec::new(),
            update_listeners: Vec::new(),
            start_action: None,
            end_action: None,
            start_nanos: None,
            running: false,
            scheduled: false,
            start_notified: false,
            fraction: 0.0,
        }
    }
}

pub(crate) struct AnimationState {
    pub(crate) animators: HashMap<String, AnimatorState>,
}

impl AnimationState {
    pub(crate) fn new() -> Self {
        Self {
            animators: HashMap::new(),
        }
    }
}
