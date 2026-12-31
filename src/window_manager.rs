use std::collections::HashMap;
use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::DexValue;
use crate::framework::helpers::{dex_value_is_object_like, map_identity_key};
use crate::framework::model::{DexWindowKind, DexWindowRect, DexWindowSnapshot};
use crate::framework::state::{
    WindowBackDispatcherState, WindowKind, WindowLayoutParams, WindowManagerState,
    WindowPopupAnchor, WindowRecord, WindowRect, WindowToastContent,
};
use crate::framework::vm::FrameworkVm;

// cite: frameworks-base OnBackInvokedDispatcher.java#PRIORITY_OVERLAY, PRIORITY_DEFAULT, PRIORITY_SYSTEM
pub(crate) const BACK_PRIORITY_OVERLAY: i32 = 1_000_000;
pub(crate) const BACK_PRIORITY_DEFAULT: i32 = 0;
pub(crate) const BACK_PRIORITY_SYSTEM: i32 = -1;

// cite: frameworks-base ViewGroup.java#LayoutParams
pub(crate) const LAYOUT_PARAMS_MATCH_PARENT: i32 = -1;
pub(crate) const LAYOUT_PARAMS_WRAP_CONTENT: i32 = -2;

// cite: frameworks-base WindowManager.java#FIRST_APPLICATION_WINDOW, TYPE_BASE_APPLICATION, TYPE_APPLICATION, TYPE_APPLICATION_STARTING, TYPE_DRAWN_APPLICATION, LAST_APPLICATION_WINDOW
pub(crate) const FIRST_APPLICATION_WINDOW: i32 = 1;
pub(crate) const TYPE_BASE_APPLICATION: i32 = 1;
pub(crate) const TYPE_APPLICATION: i32 = 2;
pub(crate) const TYPE_APPLICATION_STARTING: i32 = 3;
pub(crate) const TYPE_DRAWN_APPLICATION: i32 = 4;
pub(crate) const LAST_APPLICATION_WINDOW: i32 = 99;

// cite: frameworks-base WindowManager.java#FIRST_SUB_WINDOW, TYPE_APPLICATION_PANEL, TYPE_APPLICATION_MEDIA, TYPE_APPLICATION_SUB_PANEL, TYPE_APPLICATION_ATTACHED_DIALOG, TYPE_APPLICATION_MEDIA_OVERLAY, TYPE_APPLICATION_ABOVE_SUB_PANEL, LAST_SUB_WINDOW
pub(crate) const FIRST_SUB_WINDOW: i32 = 1000;
pub(crate) const TYPE_APPLICATION_PANEL: i32 = FIRST_SUB_WINDOW;
pub(crate) const TYPE_APPLICATION_MEDIA: i32 = FIRST_SUB_WINDOW + 1;
pub(crate) const TYPE_APPLICATION_SUB_PANEL: i32 = FIRST_SUB_WINDOW + 2;
pub(crate) const TYPE_APPLICATION_ATTACHED_DIALOG: i32 = FIRST_SUB_WINDOW + 3;
pub(crate) const TYPE_APPLICATION_MEDIA_OVERLAY: i32 = FIRST_SUB_WINDOW + 4;
pub(crate) const TYPE_APPLICATION_ABOVE_SUB_PANEL: i32 = FIRST_SUB_WINDOW + 5;
pub(crate) const LAST_SUB_WINDOW: i32 = 1999;

// cite: frameworks-base WindowManager.java#FIRST_SYSTEM_WINDOW, TYPE_STATUS_BAR, TYPE_SEARCH_BAR, TYPE_PHONE, TYPE_SYSTEM_ALERT, TYPE_TOAST, TYPE_SYSTEM_OVERLAY, TYPE_PRIORITY_PHONE, TYPE_SYSTEM_DIALOG, TYPE_KEYGUARD_DIALOG, TYPE_SYSTEM_ERROR, TYPE_INPUT_METHOD, TYPE_INPUT_METHOD_DIALOG, TYPE_WALLPAPER, TYPE_NAVIGATION_BAR, TYPE_APPLICATION_OVERLAY, LAST_SYSTEM_WINDOW
pub(crate) const FIRST_SYSTEM_WINDOW: i32 = 2000;
pub(crate) const TYPE_STATUS_BAR: i32 = FIRST_SYSTEM_WINDOW;
pub(crate) const TYPE_SEARCH_BAR: i32 = FIRST_SYSTEM_WINDOW + 1;
pub(crate) const TYPE_PHONE: i32 = FIRST_SYSTEM_WINDOW + 2;
pub(crate) const TYPE_SYSTEM_ALERT: i32 = FIRST_SYSTEM_WINDOW + 3;
pub(crate) const TYPE_TOAST: i32 = FIRST_SYSTEM_WINDOW + 5;
pub(crate) const TYPE_SYSTEM_OVERLAY: i32 = FIRST_SYSTEM_WINDOW + 6;
pub(crate) const TYPE_PRIORITY_PHONE: i32 = FIRST_SYSTEM_WINDOW + 7;
pub(crate) const TYPE_SYSTEM_DIALOG: i32 = FIRST_SYSTEM_WINDOW + 8;
pub(crate) const TYPE_KEYGUARD_DIALOG: i32 = FIRST_SYSTEM_WINDOW + 9;
pub(crate) const TYPE_SYSTEM_ERROR: i32 = FIRST_SYSTEM_WINDOW + 10;
pub(crate) const TYPE_INPUT_METHOD: i32 = FIRST_SYSTEM_WINDOW + 11;
pub(crate) const TYPE_INPUT_METHOD_DIALOG: i32 = FIRST_SYSTEM_WINDOW + 12;
pub(crate) const TYPE_WALLPAPER: i32 = FIRST_SYSTEM_WINDOW + 13;
pub(crate) const TYPE_NAVIGATION_BAR: i32 = FIRST_SYSTEM_WINDOW + 19;
pub(crate) const TYPE_APPLICATION_OVERLAY: i32 = FIRST_SYSTEM_WINDOW + 38;
pub(crate) const LAST_SYSTEM_WINDOW: i32 = 2999;

// cite: frameworks-base WindowManager.java#FLAG_ALLOW_LOCK_WHILE_SCREEN_ON, FLAG_DIM_BEHIND, FLAG_BLUR_BEHIND, FLAG_NOT_FOCUSABLE, FLAG_NOT_TOUCHABLE, FLAG_NOT_TOUCH_MODAL, FLAG_KEEP_SCREEN_ON, FLAG_LAYOUT_IN_SCREEN, FLAG_LAYOUT_NO_LIMITS, FLAG_FULLSCREEN, FLAG_FORCE_NOT_FULLSCREEN, FLAG_SECURE, FLAG_SCALED, FLAG_SHOW_WHEN_LOCKED, FLAG_DISMISS_KEYGUARD, FLAG_IGNORE_CHEEK_PRESSES, FLAG_LAYOUT_INSET_DECOR, FLAG_ALT_FOCUSABLE_IM, FLAG_WATCH_OUTSIDE_TOUCH, FLAG_SHOW_WALLPAPER, FLAG_SPLIT_TOUCH, FLAG_HARDWARE_ACCELERATED, FLAG_TRANSLUCENT_STATUS, FLAG_TRANSLUCENT_NAVIGATION, FLAG_LAYOUT_ATTACHED_IN_DECOR, FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS
pub(crate) const FLAG_ALLOW_LOCK_WHILE_SCREEN_ON: i32 = 0x0000_0001;
pub(crate) const FLAG_DIM_BEHIND: i32 = 0x0000_0002;
pub(crate) const FLAG_BLUR_BEHIND: i32 = 0x0000_0004;
pub(crate) const FLAG_NOT_FOCUSABLE: i32 = 0x0000_0008;
pub(crate) const FLAG_NOT_TOUCHABLE: i32 = 0x0000_0010;
pub(crate) const FLAG_NOT_TOUCH_MODAL: i32 = 0x0000_0020;
pub(crate) const FLAG_KEEP_SCREEN_ON: i32 = 0x0000_0080;
pub(crate) const FLAG_LAYOUT_IN_SCREEN: i32 = 0x0000_0100;
pub(crate) const FLAG_LAYOUT_NO_LIMITS: i32 = 0x0000_0200;
pub(crate) const FLAG_FULLSCREEN: i32 = 0x0000_0400;
pub(crate) const FLAG_FORCE_NOT_FULLSCREEN: i32 = 0x0000_0800;
pub(crate) const FLAG_SECURE: i32 = 0x0000_2000;
pub(crate) const FLAG_SCALED: i32 = 0x0000_4000;
pub(crate) const FLAG_IGNORE_CHEEK_PRESSES: i32 = 0x0000_8000;
pub(crate) const FLAG_LAYOUT_INSET_DECOR: i32 = 0x0001_0000;
pub(crate) const FLAG_ALT_FOCUSABLE_IM: i32 = 0x0002_0000;
pub(crate) const FLAG_WATCH_OUTSIDE_TOUCH: i32 = 0x0004_0000;
pub(crate) const FLAG_SHOW_WHEN_LOCKED: i32 = 0x0008_0000;
pub(crate) const FLAG_SHOW_WALLPAPER: i32 = 0x0010_0000;
pub(crate) const FLAG_DISMISS_KEYGUARD: i32 = 0x0040_0000;
pub(crate) const FLAG_SPLIT_TOUCH: i32 = 0x0080_0000;
pub(crate) const FLAG_HARDWARE_ACCELERATED: i32 = 0x0100_0000;
pub(crate) const FLAG_TRANSLUCENT_STATUS: i32 = 0x0400_0000;
pub(crate) const FLAG_TRANSLUCENT_NAVIGATION: i32 = 0x0800_0000;
pub(crate) const FLAG_LAYOUT_ATTACHED_IN_DECOR: i32 = 0x4000_0000;
pub(crate) const FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS: i32 = -0x8000_0000_i32;

// cite: frameworks-base WindowManager.java#SOFT_INPUT_STATE_UNSPECIFIED, SOFT_INPUT_STATE_UNCHANGED, SOFT_INPUT_STATE_HIDDEN, SOFT_INPUT_STATE_ALWAYS_HIDDEN, SOFT_INPUT_STATE_VISIBLE, SOFT_INPUT_STATE_ALWAYS_VISIBLE, SOFT_INPUT_ADJUST_UNSPECIFIED, SOFT_INPUT_ADJUST_RESIZE, SOFT_INPUT_ADJUST_PAN, SOFT_INPUT_ADJUST_NOTHING, SOFT_INPUT_IS_FORWARD_NAVIGATION
pub(crate) const SOFT_INPUT_STATE_UNSPECIFIED: i32 = 0x00;
pub(crate) const SOFT_INPUT_STATE_UNCHANGED: i32 = 0x01;
pub(crate) const SOFT_INPUT_STATE_HIDDEN: i32 = 0x02;
pub(crate) const SOFT_INPUT_STATE_ALWAYS_HIDDEN: i32 = 0x03;
pub(crate) const SOFT_INPUT_STATE_VISIBLE: i32 = 0x04;
pub(crate) const SOFT_INPUT_STATE_ALWAYS_VISIBLE: i32 = 0x05;
pub(crate) const SOFT_INPUT_ADJUST_UNSPECIFIED: i32 = 0x00;
pub(crate) const SOFT_INPUT_ADJUST_RESIZE: i32 = 0x10;
pub(crate) const SOFT_INPUT_ADJUST_PAN: i32 = 0x20;
pub(crate) const SOFT_INPUT_ADJUST_NOTHING: i32 = 0x30;
pub(crate) const SOFT_INPUT_IS_FORWARD_NAVIGATION: i32 = 0x100;

// cite: frameworks-base Gravity.java#NO_GRAVITY, AXIS_SPECIFIED, AXIS_PULL_BEFORE, AXIS_PULL_AFTER, AXIS_CLIP, AXIS_X_SHIFT, AXIS_Y_SHIFT, TOP, BOTTOM, LEFT, RIGHT, CENTER_VERTICAL, FILL_VERTICAL, CENTER_HORIZONTAL, FILL_HORIZONTAL, CENTER, FILL, RELATIVE_LAYOUT_DIRECTION, START, END
pub(crate) const GRAVITY_NO_GRAVITY: i32 = 0x0000;
pub(crate) const GRAVITY_AXIS_PULL_BEFORE: i32 = 0x0002;
pub(crate) const GRAVITY_AXIS_PULL_AFTER: i32 = 0x0004;
pub(crate) const GRAVITY_AXIS_CLIP: i32 = 0x0008;
pub(crate) const GRAVITY_AXIS_X_SHIFT: i32 = 0;
pub(crate) const GRAVITY_AXIS_Y_SHIFT: i32 = 4;
pub(crate) const GRAVITY_TOP: i32 = (0x0001 | GRAVITY_AXIS_PULL_BEFORE) << GRAVITY_AXIS_Y_SHIFT;
pub(crate) const GRAVITY_BOTTOM: i32 = (0x0001 | GRAVITY_AXIS_PULL_AFTER) << GRAVITY_AXIS_Y_SHIFT;
pub(crate) const GRAVITY_LEFT: i32 = (0x0001 | GRAVITY_AXIS_PULL_BEFORE) << GRAVITY_AXIS_X_SHIFT;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const GRAVITY_RIGHT: i32 = (0x0001 | GRAVITY_AXIS_PULL_AFTER) << GRAVITY_AXIS_X_SHIFT;
pub(crate) const GRAVITY_CENTER_HORIZONTAL: i32 = 0x0001 << GRAVITY_AXIS_X_SHIFT;
pub(crate) const GRAVITY_CENTER_VERTICAL: i32 = 0x0001 << GRAVITY_AXIS_Y_SHIFT;
pub(crate) const GRAVITY_CENTER: i32 = GRAVITY_CENTER_VERTICAL | GRAVITY_CENTER_HORIZONTAL;
pub(crate) const GRAVITY_RELATIVE_LAYOUT_DIRECTION: i32 = 0x0080_0000;
pub(crate) const GRAVITY_START: i32 = GRAVITY_RELATIVE_LAYOUT_DIRECTION | GRAVITY_LEFT;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const GRAVITY_END: i32 = GRAVITY_RELATIVE_LAYOUT_DIRECTION | GRAVITY_RIGHT;

// cite: frameworks-base Toast.java#LENGTH_SHORT, LENGTH_LONG
pub(crate) const TOAST_SHORT_DURATION_MS: u64 = 2_000;
pub(crate) const TOAST_LONG_DURATION_MS: u64 = 3_500;
const MISSING_NOTE_DURATION_MS: u64 = 10_000;
const MISSING_NOTE_KEY: &str = "aesopfenestra:missing-function";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowRegistration {
    pub(crate) key: String,
    pub(crate) token_key: String,
    pub(crate) parent_token_key: Option<String>,
    pub(crate) owner_activity_key: Option<String>,
    pub(crate) kind: WindowKind,
    pub(crate) layout_params: WindowLayoutParams,
    pub(crate) measured_size: Option<(u32, u32)>,
    pub(crate) root_view: Option<DexValue>,
    pub(crate) root_view_key: Option<String>,
    pub(crate) root_class_descriptor: Option<String>,
    pub(crate) dialog_obj: Option<DexValue>,
    pub(crate) popup_obj: Option<DexValue>,
    pub(crate) popup_anchor: Option<WindowPopupAnchor>,
    pub(crate) toast_content: Option<WindowToastContent>,
    pub(crate) cancel_on_touch_outside: bool,
    pub(crate) cancelable: bool,
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowHitResult {
    pub(crate) target_window_id: Option<u64>,
    pub(crate) watch_outside_window_ids: Vec<u64>,
    pub(crate) blocked_by_modal_window_id: Option<u64>,
}

// cite: frameworks-base WindowManager.java#TYPE_BASE_APPLICATION, TYPE_APPLICATION, TYPE_APPLICATION_PANEL, TYPE_APPLICATION_SUB_PANEL, TYPE_APPLICATION_ATTACHED_DIALOG, TYPE_TOAST, TYPE_APPLICATION_OVERLAY, TYPE_INPUT_METHOD, TYPE_STATUS_BAR
pub(crate) fn window_layer_for_type(window_type: i32) -> i32 {
    match window_type {
        TYPE_WALLPAPER => 1,
        TYPE_APPLICATION_MEDIA => 2,
        TYPE_APPLICATION_MEDIA_OVERLAY => 3,
        TYPE_BASE_APPLICATION => 10,
        TYPE_APPLICATION | TYPE_DRAWN_APPLICATION => 11,
        TYPE_APPLICATION_STARTING => 12,
        t if (FIRST_APPLICATION_WINDOW..=LAST_APPLICATION_WINDOW).contains(&t) => 11,
        TYPE_APPLICATION_ATTACHED_DIALOG => 20,
        TYPE_APPLICATION_PANEL => 21,
        TYPE_APPLICATION_SUB_PANEL => 22,
        TYPE_APPLICATION_ABOVE_SUB_PANEL => 23,
        t if (FIRST_SUB_WINDOW..=LAST_SUB_WINDOW).contains(&t) => 21,
        TYPE_APPLICATION_OVERLAY | TYPE_SYSTEM_ALERT | TYPE_PHONE | TYPE_SYSTEM_DIALOG => 30,
        TYPE_TOAST => 32,
        TYPE_INPUT_METHOD => 35,
        TYPE_INPUT_METHOD_DIALOG => 36,
        TYPE_STATUS_BAR | TYPE_NAVIGATION_BAR | TYPE_SYSTEM_OVERLAY => 40,
        t if (FIRST_SYSTEM_WINDOW..=LAST_SYSTEM_WINDOW).contains(&t) => 38,
        _ => 11,
    }
}

pub(crate) fn window_kind_for_type(window_type: i32) -> WindowKind {
    match window_type {
        TYPE_BASE_APPLICATION
        | TYPE_APPLICATION
        | TYPE_APPLICATION_STARTING
        | TYPE_DRAWN_APPLICATION => WindowKind::Activity,
        TYPE_APPLICATION_ATTACHED_DIALOG
        | TYPE_SYSTEM_DIALOG
        | TYPE_KEYGUARD_DIALOG
        | TYPE_INPUT_METHOD_DIALOG => WindowKind::Dialog,
        TYPE_APPLICATION_PANEL => WindowKind::Popup,
        TYPE_APPLICATION_SUB_PANEL | TYPE_APPLICATION_ABOVE_SUB_PANEL => {
            WindowKind::ApplicationSubPanel
        }
        TYPE_TOAST => WindowKind::Toast,
        _ if (FIRST_SYSTEM_WINDOW..=LAST_SYSTEM_WINDOW).contains(&window_type) => {
            WindowKind::ApplicationOverlay
        }
        _ => WindowKind::Popup,
    }
}

// cite: frameworks-base Gravity.java#apply
// cite: frameworks-base WindowManager.java#LayoutParams, FLAG_LAYOUT_NO_LIMITS
pub(crate) fn resolve_window_frame(
    params: &WindowLayoutParams,
    display_width: u32,
    display_height: u32,
    measured_size: Option<(u32, u32)>,
    anchor_rect: Option<WindowRect>,
    popup_anchor: Option<&WindowPopupAnchor>,
) -> WindowRect {
    let container_w = display_width.max(1) as i32;
    let container_h = display_height.max(1) as i32;

    let resolved_w = match params.width {
        LAYOUT_PARAMS_MATCH_PARENT => container_w,
        LAYOUT_PARAMS_WRAP_CONTENT => measured_size
            .map(|(w, _)| w as i32)
            .unwrap_or(container_w)
            .clamp(1, container_w),
        explicit if explicit > 0 => explicit,
        _ => container_w,
    };
    let resolved_h = match params.height {
        LAYOUT_PARAMS_MATCH_PARENT => container_h,
        LAYOUT_PARAMS_WRAP_CONTENT => measured_size
            .map(|(_, h)| h as i32)
            .unwrap_or(container_h)
            .clamp(1, container_h),
        explicit if explicit > 0 => explicit,
        _ => container_h,
    };

    if let (Some(anchor), Some(popup)) = (anchor_rect, popup_anchor) {
        if popup.is_dropdown {
            // cite: frameworks-base PopupWindow.java#findDropDownPosition
            let mut x = anchor.x.saturating_add(popup.x_offset);
            let mut y = anchor
                .y
                .saturating_add(if popup.overlap_anchor {
                    0
                } else {
                    i32::try_from(anchor.height).unwrap_or(0)
                })
                .saturating_add(popup.y_offset);
            let abs_gravity = popup.gravity & !GRAVITY_RELATIVE_LAYOUT_DIRECTION;
            let h_bits = abs_gravity
                & ((GRAVITY_AXIS_PULL_BEFORE | GRAVITY_AXIS_PULL_AFTER) << GRAVITY_AXIS_X_SHIFT);
            if h_bits == (GRAVITY_AXIS_PULL_AFTER << GRAVITY_AXIS_X_SHIFT) {
                x = x.saturating_sub(resolved_w - i32::try_from(anchor.width).unwrap_or(0));
            }
            if (params.flags & FLAG_LAYOUT_NO_LIMITS) == 0 {
                if y.saturating_add(resolved_h) > container_h && anchor.y >= resolved_h {
                    y = anchor
                        .y
                        .saturating_sub(resolved_h)
                        .saturating_add(popup.y_offset);
                }
                x = x.clamp(0, container_w.saturating_sub(resolved_w).max(0));
                y = y.clamp(0, container_h.saturating_sub(resolved_h).max(0));
            }
            return WindowRect {
                x,
                y,
                width: resolved_w.max(1) as u32,
                height: resolved_h.max(1) as u32,
            };
        }
    }

    let gravity = if params.gravity == GRAVITY_NO_GRAVITY {
        GRAVITY_CENTER
    } else {
        params.gravity & !GRAVITY_RELATIVE_LAYOUT_DIRECTION
    };
    let x_adj = params
        .x
        .saturating_add((params.horizontal_margin * container_w as f32).round() as i32);
    let y_adj = params
        .y
        .saturating_add((params.vertical_margin * container_h as f32).round() as i32);

    let (mut left, mut right) = match gravity
        & ((GRAVITY_AXIS_PULL_BEFORE | GRAVITY_AXIS_PULL_AFTER) << GRAVITY_AXIS_X_SHIFT)
    {
        0 => {
            let l = ((container_w - resolved_w) / 2).saturating_add(x_adj);
            (l, l.saturating_add(resolved_w))
        }
        b if b == (GRAVITY_AXIS_PULL_BEFORE << GRAVITY_AXIS_X_SHIFT) => {
            let l = x_adj;
            (l, l.saturating_add(resolved_w))
        }
        b if b == (GRAVITY_AXIS_PULL_AFTER << GRAVITY_AXIS_X_SHIFT) => {
            let r = container_w.saturating_sub(x_adj);
            (r.saturating_sub(resolved_w), r)
        }
        _ => (x_adj, container_w.saturating_add(x_adj)),
    };

    let (mut top, mut bottom) = match gravity
        & ((GRAVITY_AXIS_PULL_BEFORE | GRAVITY_AXIS_PULL_AFTER) << GRAVITY_AXIS_Y_SHIFT)
    {
        0 => {
            let t = ((container_h - resolved_h) / 2).saturating_add(y_adj);
            (t, t.saturating_add(resolved_h))
        }
        b if b == (GRAVITY_AXIS_PULL_BEFORE << GRAVITY_AXIS_Y_SHIFT) => {
            let t = y_adj;
            (t, t.saturating_add(resolved_h))
        }
        b if b == (GRAVITY_AXIS_PULL_AFTER << GRAVITY_AXIS_Y_SHIFT) => {
            let btm = container_h.saturating_sub(y_adj);
            (btm.saturating_sub(resolved_h), btm)
        }
        _ => (y_adj, container_h.saturating_add(y_adj)),
    };

    if (gravity & (GRAVITY_AXIS_CLIP << GRAVITY_AXIS_X_SHIFT)) != 0 {
        left = left.max(0);
        right = right.min(container_w);
    }
    if (gravity & (GRAVITY_AXIS_CLIP << GRAVITY_AXIS_Y_SHIFT)) != 0 {
        top = top.max(0);
        bottom = bottom.min(container_h);
    }
    if (params.flags & FLAG_LAYOUT_NO_LIMITS) == 0
        && (resolved_w < container_w || resolved_h < container_h)
    {
        let w = (right - left).max(1);
        let h = (bottom - top).max(1);
        left = left.clamp(0, container_w.saturating_sub(w).max(0));
        top = top.clamp(0, container_h.saturating_sub(h).max(0));
        right = left.saturating_add(w);
        bottom = top.saturating_add(h);
    }

    WindowRect {
        x: left,
        y: top,
        width: (right - left).max(1) as u32,
        height: (bottom - top).max(1) as u32,
    }
}

impl WindowManagerState {
    pub(crate) fn set_display_size(&mut self, width: u32, height: u32) {
        if self.display_width == width && self.display_height == height {
            return;
        }
        self.display_width = width;
        self.display_height = height;
        self.relayout_all_windows();
    }

    pub(crate) fn note_missing_function(&mut self, name: String) {
        if !self.missing_functions.contains(&name) {
            self.missing_functions.push(name);
            self.missing_note_due = true;
        }
    }

    // cite: frameworks-base Toast.java#show
    pub(crate) fn show_missing_note(&mut self, now_nanos: i64) {
        if !std::mem::take(&mut self.missing_note_due) {
            return;
        }
        let Some(latest) = self.missing_functions.last() else {
            return;
        };
        let text = match self.missing_functions.len() - 1 {
            0 => format!("Missing in Aesop Fenestra\n{latest}"),
            earlier => format!("Missing in Aesop Fenestra (+{earlier} more)\n{latest}"),
        };
        let params = WindowLayoutParams {
            window_type: TYPE_TOAST,
            flags: FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCHABLE,
            width: LAYOUT_PARAMS_WRAP_CONTENT,
            height: LAYOUT_PARAMS_WRAP_CONTENT,
            gravity: GRAVITY_BOTTOM | GRAVITY_CENTER_HORIZONTAL,
            y: 64,
            ..WindowLayoutParams::default()
        };
        let longest = text.lines().map(|line| line.chars().count()).max();
        let width = ((longest.unwrap_or_default() as u32) * 9 + 40)
            .min(self.display_width.saturating_sub(32))
            .max(120);
        self.add_or_update_window(WindowRegistration {
            key: MISSING_NOTE_KEY.to_owned(),
            token_key: MISSING_NOTE_KEY.to_owned(),
            parent_token_key: None,
            owner_activity_key: None,
            kind: WindowKind::Toast,
            layout_params: params,
            measured_size: Some((width, 60)),
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: Some(WindowToastContent {
                text,
                duration_ms: MISSING_NOTE_DURATION_MS,
                shown_at_nanos: now_nanos,
            }),
            cancel_on_touch_outside: false,
            cancelable: false,
        });
    }

    pub(crate) fn relayout_all_windows(&mut self) {
        let dw = self.display_width;
        let dh = self.display_height;
        if dw == 0 || dh == 0 {
            return;
        }
        for window in &mut self.windows {
            window.resolved_frame = resolve_window_frame(
                &window.layout_params,
                dw,
                dh,
                window.measured_size,
                None,
                window.popup_anchor.as_ref(),
            );
        }
    }

    // cite: frameworks-base WindowManagerGlobal.java#addView
    pub(crate) fn add_or_update_window(&mut self, reg: WindowRegistration) -> u64 {
        let dw = self.display_width;
        let dh = self.display_height;
        let resolved_frame = if dw > 0 && dh > 0 {
            resolve_window_frame(
                &reg.layout_params,
                dw,
                dh,
                reg.measured_size,
                None,
                reg.popup_anchor.as_ref(),
            )
        } else {
            WindowRect {
                x: reg.layout_params.x,
                y: reg.layout_params.y,
                width: u32::try_from(reg.layout_params.width.max(0)).unwrap_or(0),
                height: u32::try_from(reg.layout_params.height.max(0)).unwrap_or(0),
            }
        };

        if let Some(existing) = self.windows.iter_mut().find(|w| w.key == reg.key) {
            let id = existing.id;
            existing.token_key = reg.token_key;
            existing.parent_token_key = reg.parent_token_key;
            existing.owner_activity_key = reg.owner_activity_key;
            existing.kind = reg.kind;
            existing.layout_params = reg.layout_params;
            existing.resolved_frame = resolved_frame;
            existing.measured_size = reg.measured_size;
            existing.root_view = reg.root_view;
            existing.root_view_key = reg.root_view_key;
            existing.root_class_descriptor = reg.root_class_descriptor;
            existing.dialog_obj = reg.dialog_obj;
            existing.popup_obj = reg.popup_obj;
            existing.popup_anchor = reg.popup_anchor;
            existing.toast_content = reg.toast_content;
            existing.cancel_on_touch_outside = reg.cancel_on_touch_outside;
            existing.cancelable = reg.cancelable;
            existing.visible = true;
            self.sort_by_z_layer();
            self.refresh_window_focus();
            return id;
        }

        let id = self.next_window_id;
        self.next_window_id = self.next_window_id.saturating_add(1);
        self.windows.push(WindowRecord {
            id,
            key: reg.key,
            token_key: reg.token_key,
            parent_token_key: reg.parent_token_key,
            owner_activity_key: reg.owner_activity_key,
            kind: reg.kind,
            layout_params: reg.layout_params,
            resolved_frame,
            measured_size: reg.measured_size,
            root_view: reg.root_view,
            root_view_key: reg.root_view_key,
            root_class_descriptor: reg.root_class_descriptor,
            dialog_obj: reg.dialog_obj,
            popup_obj: reg.popup_obj,
            popup_anchor: reg.popup_anchor,
            toast_content: reg.toast_content,
            cancel_on_touch_outside: reg.cancel_on_touch_outside,
            cancelable: reg.cancelable,
            focused_view: None,
            back_dispatcher: WindowBackDispatcherState::default(),
            scroll_offsets: HashMap::new(),
            visible: true,
            has_window_focus: false,
        });
        self.sort_by_z_layer();
        self.refresh_window_focus();
        id
    }

    // cite: frameworks-base WindowManagerGlobal.java#updateViewLayout
    pub(crate) fn update_window_layout(
        &mut self,
        key: &str,
        params: WindowLayoutParams,
        measured_size: Option<(u32, u32)>,
    ) -> bool {
        let dw = self.display_width;
        let dh = self.display_height;
        let Some(window) = self.windows.iter_mut().find(|w| w.key == key) else {
            return false;
        };
        if let Some(size) = measured_size {
            window.measured_size = Some(size);
        }
        window.layout_params = params;
        if dw > 0 && dh > 0 {
            window.resolved_frame = resolve_window_frame(
                &window.layout_params,
                dw,
                dh,
                window.measured_size,
                None,
                window.popup_anchor.as_ref(),
            );
        }
        self.sort_by_z_layer();
        self.refresh_window_focus();
        true
    }

    pub(crate) fn update_window_measured_size(
        &mut self,
        key: &str,
        width: u32,
        height: u32,
    ) -> bool {
        let dw = self.display_width;
        let dh = self.display_height;
        let Some(window) = self.windows.iter_mut().find(|w| w.key == key) else {
            return false;
        };
        window.measured_size = Some((width, height));
        if dw > 0 && dh > 0 {
            window.resolved_frame = resolve_window_frame(
                &window.layout_params,
                dw,
                dh,
                window.measured_size,
                None,
                window.popup_anchor.as_ref(),
            );
        }
        true
    }

    // cite: frameworks-base WindowManagerGlobal.java#removeView
    pub(crate) fn remove_window(&mut self, key: &str) -> Vec<WindowRecord> {
        let Some(index) = self.windows.iter().position(|w| w.key == key) else {
            return Vec::new();
        };
        let removed = self.windows.remove(index);
        let removed_token = removed.token_key.clone();
        let mut out = vec![removed];

        let mut i = 0;
        while i < self.windows.len() {
            if self.windows[i].parent_token_key.as_deref() == Some(removed_token.as_str()) {
                out.push(self.windows.remove(i));
            } else {
                i += 1;
            }
        }
        self.refresh_window_focus();
        out
    }

    // cite: frameworks-base WindowManagerGlobal.java#closeAll
    pub(crate) fn root_view_keys_for_owner(&self, owner_activity_key: &str) -> Vec<String> {
        self.windows
            .iter()
            .filter(|window| window.owner_activity_key.as_deref() == Some(owner_activity_key))
            .filter_map(|window| window.root_view_key.clone())
            .collect()
    }

    pub(crate) fn close_all_for_owner(&mut self, owner_activity_key: &str) -> Vec<WindowRecord> {
        let mut removed = Vec::new();
        let mut i = 0;
        while i < self.windows.len() {
            let matches = self.windows[i].owner_activity_key.as_deref() == Some(owner_activity_key)
                || self.windows[i].key == owner_activity_key;
            if matches {
                removed.push(self.windows.remove(i));
            } else {
                i += 1;
            }
        }
        self.refresh_window_focus();
        removed
    }

    pub(crate) fn window_by_key(&self, key: &str) -> Option<&WindowRecord> {
        self.windows.iter().find(|w| w.key == key)
    }

    pub(crate) fn window_by_key_mut(&mut self, key: &str) -> Option<&mut WindowRecord> {
        self.windows.iter_mut().find(|w| w.key == key)
    }

    // cite: frameworks-base WindowManager.java#FLAG_NOT_FOCUSABLE
    pub(crate) fn top_focusable_window(&self) -> Option<&WindowRecord> {
        self.windows
            .iter()
            .rev()
            .find(|w| w.visible && (w.layout_params.flags & FLAG_NOT_FOCUSABLE) == 0)
    }

    pub(crate) fn top_focusable_window_mut(&mut self) -> Option<&mut WindowRecord> {
        self.windows
            .iter_mut()
            .rev()
            .find(|w| w.visible && (w.layout_params.flags & FLAG_NOT_FOCUSABLE) == 0)
    }

    pub(crate) fn window_key_for_activity(&self, activity_key: &str) -> Option<String> {
        self.windows
            .iter()
            .rev()
            .find(|w| {
                w.kind == WindowKind::Activity
                    && w.owner_activity_key.as_deref() == Some(activity_key)
            })
            .map(|w| w.key.clone())
    }

    pub(crate) fn window_key_for_dialog(&self, dialog_key: &str) -> Option<String> {
        self.windows
            .iter()
            .rev()
            .find(|w| {
                w.dialog_obj
                    .as_ref()
                    .is_some_and(|d| map_identity_key(d) == dialog_key)
            })
            .map(|w| w.key.clone())
    }

    pub(crate) fn window_key_for_view(&self, view_key: &str) -> Option<String> {
        self.windows
            .iter()
            .rev()
            .find(|w| {
                w.root_view_key.as_deref() == Some(view_key)
                    || w.root_view
                        .as_ref()
                        .is_some_and(|r| map_identity_key(r) == view_key)
            })
            .map(|w| w.key.clone())
    }

    // cite: frameworks-base WindowOnBackInvokedDispatcher.java#registerOnBackInvokedCallback, registerOnBackInvokedCallbackUnchecked
    pub(crate) fn register_back_callback(
        &mut self,
        window_key: &str,
        priority: i32,
        callback: DexValue,
    ) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.key == window_key) else {
            return false;
        };
        let cb_key = map_identity_key(&callback);
        window
            .back_dispatcher
            .entries
            .retain(|entry| map_identity_key(&entry.callback) != cb_key);
        window
            .back_dispatcher
            .entries
            .push(crate::framework::state::WindowBackEntry { priority, callback });
        true
    }

    // cite: frameworks-base WindowOnBackInvokedDispatcher.java#unregisterOnBackInvokedCallback
    pub(crate) fn unregister_back_callback(
        &mut self,
        window_key: &str,
        callback: &DexValue,
    ) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.key == window_key) else {
            return false;
        };
        let cb_key = map_identity_key(callback);
        let before = window.back_dispatcher.entries.len();
        window
            .back_dispatcher
            .entries
            .retain(|entry| map_identity_key(&entry.callback) != cb_key);
        window.back_dispatcher.entries.len() != before
    }

    // cite: frameworks-base WindowOnBackInvokedDispatcher.java#getTopCallback
    pub(crate) fn top_back_callback_for_window(&self, window_key: &str) -> Option<DexValue> {
        let window = self.windows.iter().find(|w| w.key == window_key)?;
        top_callback_in_entries(&window.back_dispatcher.entries)
    }

    // cite: frameworks-base WindowOnBackInvokedDispatcher.java#getTopCallback
    pub(crate) fn top_back_callback_for_top_window(&self) -> Option<DexValue> {
        let window = self.top_focusable_window()?;
        top_callback_in_entries(&window.back_dispatcher.entries)
    }

    // cite: frameworks-base WindowManager.java#FLAG_NOT_TOUCHABLE, FLAG_NOT_TOUCH_MODAL, FLAG_WATCH_OUTSIDE_TOUCH, FLAG_NOT_FOCUSABLE
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn hit_test_point(&self, px: i32, py: i32) -> WindowHitResult {
        let mut watch_outside_window_ids = Vec::new();
        for window in self.windows.iter().rev() {
            if !window.visible {
                continue;
            }
            let flags = window.layout_params.flags;
            if (flags & FLAG_NOT_TOUCHABLE) != 0 {
                continue;
            }
            if window.resolved_frame.contains_point(px, py) {
                return WindowHitResult {
                    target_window_id: Some(window.id),
                    watch_outside_window_ids,
                    blocked_by_modal_window_id: None,
                };
            }
            if (flags & FLAG_WATCH_OUTSIDE_TOUCH) != 0 {
                watch_outside_window_ids.push(window.id);
            }
            let not_touch_modal = (flags & (FLAG_NOT_TOUCH_MODAL | FLAG_NOT_FOCUSABLE)) != 0;
            if !not_touch_modal {
                return WindowHitResult {
                    target_window_id: None,
                    watch_outside_window_ids,
                    blocked_by_modal_window_id: Some(window.id),
                };
            }
        }
        WindowHitResult {
            target_window_id: None,
            watch_outside_window_ids,
            blocked_by_modal_window_id: None,
        }
    }

    // cite: frameworks-base Toast.java#LENGTH_SHORT, LENGTH_LONG
    pub(crate) fn prune_expired_toasts(&mut self, now_nanos: i64) -> bool {
        let before = self.windows.len();
        self.windows.retain(|window| {
            let Some(toast) = &window.toast_content else {
                return true;
            };
            let elapsed_ms =
                now_nanos.saturating_sub(toast.shown_at_nanos).max(0) as u64 / 1_000_000;
            elapsed_ms < toast.duration_ms
        });
        if self.windows.len() != before {
            self.refresh_window_focus();
            true
        } else {
            false
        }
    }

    pub(crate) fn snapshot_windows(&self) -> Vec<DexWindowSnapshot> {
        self.windows
            .iter()
            .filter(|w| w.visible)
            .map(|w| DexWindowSnapshot {
                id: w.id,
                key: w.key.clone(),
                kind: match w.kind {
                    WindowKind::Activity => DexWindowKind::Activity,
                    WindowKind::Dialog => DexWindowKind::Dialog,
                    WindowKind::Popup => DexWindowKind::Popup,
                    WindowKind::Toast => DexWindowKind::Toast,
                    WindowKind::ApplicationSubPanel => DexWindowKind::ApplicationSubPanel,
                    WindowKind::ApplicationOverlay => DexWindowKind::ApplicationOverlay,
                },
                window_type: w.layout_params.window_type,
                flags: w.layout_params.flags,
                gravity: w.layout_params.gravity,
                dim_amount: if (w.layout_params.flags & FLAG_DIM_BEHIND) != 0 {
                    Some(w.layout_params.dim_amount.clamp(0.0, 1.0))
                } else {
                    None
                },
                alpha: w.layout_params.alpha.clamp(0.0, 1.0),
                frame: DexWindowRect {
                    x: w.resolved_frame.x,
                    y: w.resolved_frame.y,
                    width: w.resolved_frame.width,
                    height: w.resolved_frame.height,
                },
                root_view_key: w.root_view_key.clone(),
                toast_text: w.toast_content.as_ref().map(|t| t.text.clone()),
                anchor_view_id: w.popup_anchor.as_ref().and_then(|a| a.anchor_view_id),
                has_window_focus: w.has_window_focus,
                cancel_on_touch_outside: w.cancel_on_touch_outside,
                cancelable: w.cancelable,
            })
            .collect()
    }

    fn sort_by_z_layer(&mut self) {
        self.windows
            .sort_by_key(|w| window_layer_for_type(w.layout_params.window_type));
    }

    fn refresh_window_focus(&mut self) {
        let top_id = self.top_focusable_window().map(|w| w.id);
        for window in &mut self.windows {
            window.has_window_focus = Some(window.id) == top_id;
        }
    }
}

// cite: frameworks-base WindowOnBackInvokedDispatcher.java#getTopCallback
pub(crate) fn top_callback_in_entries(
    entries: &[crate::framework::state::WindowBackEntry],
) -> Option<DexValue> {
    let mut best_priority = i32::MIN;
    let mut best: Option<&DexValue> = None;
    for entry in entries {
        if entry.priority >= best_priority {
            best_priority = entry.priority;
            best = Some(&entry.callback);
        }
    }
    best.cloned()
}

fn lp_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn lp_float_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: name.to_owned(),
    }
}

fn vg_lp_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn lp_token_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        type_descriptor: "Landroid/os/IBinder;".to_owned(),
        name: "token".to_owned(),
    }
}

fn lp_title_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "mTitle".to_owned(),
    }
}

fn read_int_field_or(
    vm: &dyn FrameworkVm,
    obj: &DexValue,
    field: &DexFieldId,
    default: i32,
) -> i32 {
    match vm.read_stored_instance_field(obj, field) {
        Some(DexValue::Int(v)) => v,
        _ => default,
    }
}

fn read_float_field_or(
    vm: &dyn FrameworkVm,
    obj: &DexValue,
    field: &DexFieldId,
    default: f32,
) -> f32 {
    match vm.read_stored_instance_field(obj, field) {
        Some(DexValue::Float(v)) => v,
        Some(DexValue::Int(bits)) => f32::from_bits(bits as u32),
        _ => default,
    }
}

// cite: frameworks-base WindowManager.java#LayoutParams
pub(crate) fn read_layout_params_from_vm(
    vm: &dyn FrameworkVm,
    params_obj: &DexValue,
) -> WindowLayoutParams {
    let default = WindowLayoutParams::default();
    if !dex_value_is_object_like(params_obj) {
        return default;
    }

    let width = match vm.read_stored_instance_field(params_obj, &vg_lp_int_field("width")) {
        Some(DexValue::Int(v)) => v,
        _ => read_int_field_or(vm, params_obj, &lp_int_field("width"), default.width),
    };
    let height = match vm.read_stored_instance_field(params_obj, &vg_lp_int_field("height")) {
        Some(DexValue::Int(v)) => v,
        _ => read_int_field_or(vm, params_obj, &lp_int_field("height"), default.height),
    };
    let token_key = vm
        .read_stored_instance_field(params_obj, &lp_token_field())
        .filter(dex_value_is_object_like)
        .map(|v| map_identity_key(&v));
    let title = match vm.read_stored_instance_field(params_obj, &lp_title_field()) {
        Some(DexValue::String(s)) => s.to_string(),
        _ => String::new(),
    };

    WindowLayoutParams {
        x: read_int_field_or(vm, params_obj, &lp_int_field("x"), default.x),
        y: read_int_field_or(vm, params_obj, &lp_int_field("y"), default.y),
        width,
        height,
        gravity: read_int_field_or(vm, params_obj, &lp_int_field("gravity"), default.gravity),
        window_type: read_int_field_or(vm, params_obj, &lp_int_field("type"), default.window_type),
        flags: read_int_field_or(vm, params_obj, &lp_int_field("flags"), default.flags),
        soft_input_mode: read_int_field_or(
            vm,
            params_obj,
            &lp_int_field("softInputMode"),
            default.soft_input_mode,
        ),
        dim_amount: read_float_field_or(
            vm,
            params_obj,
            &lp_float_field("dimAmount"),
            default.dim_amount,
        ),
        alpha: read_float_field_or(vm, params_obj, &lp_float_field("alpha"), default.alpha),
        format: read_int_field_or(vm, params_obj, &lp_int_field("format"), default.format),
        horizontal_margin: read_float_field_or(
            vm,
            params_obj,
            &lp_float_field("horizontalMargin"),
            default.horizontal_margin,
        ),
        vertical_margin: read_float_field_or(
            vm,
            params_obj,
            &lp_float_field("verticalMargin"),
            default.vertical_margin,
        ),
        horizontal_weight: read_float_field_or(
            vm,
            params_obj,
            &lp_float_field("horizontalWeight"),
            default.horizontal_weight,
        ),
        vertical_weight: read_float_field_or(
            vm,
            params_obj,
            &lp_float_field("verticalWeight"),
            default.vertical_weight,
        ),
        window_animations: read_int_field_or(
            vm,
            params_obj,
            &lp_int_field("windowAnimations"),
            default.window_animations,
        ),
        token_key,
        title,
    }
}

// cite: frameworks-base WindowManager.java#LayoutParams
pub(crate) fn write_layout_params_to_vm(
    vm: &dyn FrameworkVm,
    params_obj: &DexValue,
    params: &WindowLayoutParams,
) -> bool {
    if !dex_value_is_object_like(params_obj) {
        return false;
    }
    let ok = vm.write_stored_instance_field(
        params_obj,
        &vg_lp_int_field("width"),
        DexValue::Int(params.width),
    ) && vm.write_stored_instance_field(
        params_obj,
        &vg_lp_int_field("height"),
        DexValue::Int(params.height),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("x"),
        DexValue::Int(params.x),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("y"),
        DexValue::Int(params.y),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("gravity"),
        DexValue::Int(params.gravity),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("type"),
        DexValue::Int(params.window_type),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("flags"),
        DexValue::Int(params.flags),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("softInputMode"),
        DexValue::Int(params.soft_input_mode),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_float_field("dimAmount"),
        DexValue::Float(params.dim_amount),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_float_field("alpha"),
        DexValue::Float(params.alpha),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("format"),
        DexValue::Int(params.format),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_float_field("horizontalMargin"),
        DexValue::Float(params.horizontal_margin),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_float_field("verticalMargin"),
        DexValue::Float(params.vertical_margin),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_float_field("horizontalWeight"),
        DexValue::Float(params.horizontal_weight),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_float_field("verticalWeight"),
        DexValue::Float(params.vertical_weight),
    ) && vm.write_stored_instance_field(
        params_obj,
        &lp_int_field("windowAnimations"),
        DexValue::Int(params.window_animations),
    );
    if !params.title.is_empty() {
        vm.write_stored_instance_field(
            params_obj,
            &lp_title_field(),
            DexValue::String(Rc::from(params.title.as_str())),
        );
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basic_reg(
        key: &str,
        owner: &str,
        kind: WindowKind,
        params: WindowLayoutParams,
    ) -> WindowRegistration {
        WindowRegistration {
            key: key.to_owned(),
            token_key: key.to_owned(),
            parent_token_key: if key == owner {
                None
            } else {
                Some(owner.to_owned())
            },
            owner_activity_key: Some(owner.to_owned()),
            kind,
            layout_params: params,
            measured_size: None,
            root_view: None,
            root_view_key: Some(key.to_owned()),
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: false,
            cancelable: false,
        }
    }

    // cite: frameworks-base WindowManager.java#TYPE_WALLPAPER, TYPE_BASE_APPLICATION, TYPE_APPLICATION_ATTACHED_DIALOG, TYPE_APPLICATION_PANEL, TYPE_APPLICATION_SUB_PANEL, TYPE_APPLICATION_OVERLAY, TYPE_TOAST, TYPE_INPUT_METHOD, TYPE_STATUS_BAR
    #[test]
    fn window_stack_maintains_aosp_z_layer_order() {
        let mut wm = WindowManagerState::new();
        wm.set_display_size(400, 800);

        let mut toast = WindowLayoutParams::default();
        toast.window_type = TYPE_TOAST;
        toast.flags = FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCHABLE;
        wm.add_or_update_window(basic_reg("toast", "act", WindowKind::Toast, toast));

        let mut act = WindowLayoutParams::default();
        act.window_type = TYPE_BASE_APPLICATION;
        wm.add_or_update_window(basic_reg("act", "act", WindowKind::Activity, act));

        let mut dialog = WindowLayoutParams::default();
        dialog.window_type = TYPE_APPLICATION_ATTACHED_DIALOG;
        wm.add_or_update_window(basic_reg("dlg", "act", WindowKind::Dialog, dialog));

        let mut panel = WindowLayoutParams::default();
        panel.window_type = TYPE_APPLICATION_PANEL;
        wm.add_or_update_window(basic_reg("popup", "act", WindowKind::Popup, panel));

        let order: Vec<&str> = wm.windows.iter().map(|w| w.key.as_str()).collect();
        assert_eq!(order, vec!["act", "dlg", "popup", "toast"]);
        assert_eq!(
            wm.top_focusable_window().map(|w| w.key.as_str()),
            Some("popup")
        );
        assert!(wm.window_by_key("popup").unwrap().has_window_focus);
        assert!(!wm.window_by_key("toast").unwrap().has_window_focus);
    }

    // cite: frameworks-base Gravity.java#apply
    // cite: frameworks-base WindowManager.java#LayoutParams, FLAG_LAYOUT_NO_LIMITS
    #[test]
    fn resolve_window_frame_honors_gravity_margins_and_limits() {
        let mut bottom_sheet = WindowLayoutParams::default();
        bottom_sheet.width = LAYOUT_PARAMS_MATCH_PARENT;
        bottom_sheet.height = 300;
        bottom_sheet.gravity = GRAVITY_BOTTOM | GRAVITY_CENTER_HORIZONTAL;
        let frame = resolve_window_frame(&bottom_sheet, 400, 800, None, None, None);
        assert_eq!(
            frame,
            WindowRect {
                x: 0,
                y: 500,
                width: 400,
                height: 300
            }
        );

        let mut top_right = WindowLayoutParams::default();
        top_right.width = 120;
        top_right.height = 80;
        top_right.gravity = GRAVITY_TOP | GRAVITY_END;
        top_right.x = 16;
        top_right.y = 24;
        let frame = resolve_window_frame(&top_right, 400, 800, None, None, None);
        assert_eq!(
            frame,
            WindowRect {
                x: 264,
                y: 24,
                width: 120,
                height: 80
            }
        );

        let mut no_limits = WindowLayoutParams::default();
        no_limits.width = 100;
        no_limits.height = 50;
        no_limits.gravity = GRAVITY_TOP | GRAVITY_LEFT;
        no_limits.x = -20;
        no_limits.y = -10;
        no_limits.flags = FLAG_LAYOUT_NO_LIMITS;
        let frame = resolve_window_frame(&no_limits, 400, 800, None, None, None);
        assert_eq!(frame.x, -20);
        assert_eq!(frame.y, -10);
    }

    // cite: frameworks-base PopupWindow.java#findDropDownPosition
    #[test]
    fn popup_dropdown_flips_above_anchor_when_bottom_clipped() {
        let mut params = WindowLayoutParams::default();
        params.width = 160;
        params.height = 200;
        let anchor = WindowRect {
            x: 20,
            y: 700,
            width: 100,
            height: 40,
        };
        let popup_anchor = WindowPopupAnchor {
            anchor_view_id: Some(1),
            x_offset: 0,
            y_offset: 0,
            gravity: GRAVITY_TOP | GRAVITY_START,
            is_dropdown: true,
            overlap_anchor: false,
        };
        let frame =
            resolve_window_frame(&params, 400, 800, None, Some(anchor), Some(&popup_anchor));
        assert_eq!(frame.y, 500);
        assert_eq!(frame.x, 20);
    }

    // cite: frameworks-base WindowManager.java#FLAG_NOT_TOUCHABLE, FLAG_NOT_TOUCH_MODAL, FLAG_WATCH_OUTSIDE_TOUCH
    #[test]
    fn hit_test_point_honors_modal_not_touchable_and_watch_outside() {
        let mut wm = WindowManagerState::new();
        wm.set_display_size(400, 800);

        let mut act = WindowLayoutParams::default();
        act.window_type = TYPE_BASE_APPLICATION;
        let act_id = wm.add_or_update_window(basic_reg("act", "act", WindowKind::Activity, act));

        let mut popup = WindowLayoutParams::default();
        popup.window_type = TYPE_APPLICATION_PANEL;
        popup.width = 100;
        popup.height = 100;
        popup.gravity = GRAVITY_TOP | GRAVITY_LEFT;
        popup.x = 50;
        popup.y = 50;
        popup.flags = FLAG_NOT_TOUCH_MODAL | FLAG_WATCH_OUTSIDE_TOUCH;
        let popup_id = wm.add_or_update_window(basic_reg("popup", "act", WindowKind::Popup, popup));

        let mut toast = WindowLayoutParams::default();
        toast.window_type = TYPE_TOAST;
        toast.flags = FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCHABLE;
        wm.add_or_update_window(basic_reg("toast", "act", WindowKind::Toast, toast));

        let inside = wm.hit_test_point(80, 80);
        assert_eq!(inside.target_window_id, Some(popup_id));
        assert!(inside.watch_outside_window_ids.is_empty());

        let outside = wm.hit_test_point(300, 300);
        assert_eq!(outside.target_window_id, Some(act_id));
        assert_eq!(outside.watch_outside_window_ids, vec![popup_id]);
        assert_eq!(outside.blocked_by_modal_window_id, None);

        let mut modal = WindowLayoutParams::default();
        modal.window_type = TYPE_APPLICATION_ATTACHED_DIALOG;
        modal.width = 200;
        modal.height = 200;
        modal.gravity = GRAVITY_CENTER;
        modal.flags = FLAG_DIM_BEHIND | FLAG_WATCH_OUTSIDE_TOUCH;
        let modal_id = wm.add_or_update_window(basic_reg("dlg", "act", WindowKind::Dialog, modal));

        let blocked = wm.hit_test_point(10, 10);
        assert_eq!(blocked.target_window_id, None);
        assert_eq!(blocked.blocked_by_modal_window_id, Some(modal_id));
        assert!(blocked.watch_outside_window_ids.contains(&modal_id));
    }

    // cite: frameworks-base WindowManagerGlobal.java#closeAll, removeView
    #[test]
    fn close_all_for_owner_and_remove_cascade_sub_windows() {
        let mut wm = WindowManagerState::new();
        wm.set_display_size(400, 800);

        let mut act = WindowLayoutParams::default();
        act.window_type = TYPE_BASE_APPLICATION;
        wm.add_or_update_window(basic_reg("act1", "act1", WindowKind::Activity, act.clone()));
        wm.add_or_update_window(basic_reg("act2", "act2", WindowKind::Activity, act));

        let mut dlg = WindowLayoutParams::default();
        dlg.window_type = TYPE_APPLICATION_ATTACHED_DIALOG;
        wm.add_or_update_window(basic_reg("dlg2", "act2", WindowKind::Dialog, dlg));

        let mut sub = WindowLayoutParams::default();
        sub.window_type = TYPE_APPLICATION_SUB_PANEL;
        let mut sub_reg = basic_reg("sub2", "act2", WindowKind::ApplicationSubPanel, sub);
        sub_reg.parent_token_key = Some("dlg2".to_owned());
        wm.add_or_update_window(sub_reg);

        let removed = wm.remove_window("dlg2");
        assert_eq!(removed.len(), 2);
        assert!(wm.window_by_key("sub2").is_none());

        let mut popup2 = WindowLayoutParams::default();
        popup2.window_type = TYPE_APPLICATION_PANEL;
        wm.add_or_update_window(basic_reg("pop2", "act2", WindowKind::Popup, popup2));

        let closed = wm.close_all_for_owner("act2");
        assert_eq!(closed.len(), 2);
        assert_eq!(wm.windows.len(), 1);
        assert_eq!(wm.windows[0].key, "act1");
    }

    // cite: frameworks-base Toast.java#LENGTH_SHORT, LENGTH_LONG
    #[test]
    fn prune_expired_toasts_honors_short_and_long_durations() {
        let mut wm = WindowManagerState::new();
        wm.set_display_size(400, 800);

        let mut p = WindowLayoutParams::default();
        p.window_type = TYPE_TOAST;
        p.flags = FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCHABLE;

        let mut short_reg = basic_reg("t_short", "act", WindowKind::Toast, p.clone());
        short_reg.toast_content = Some(WindowToastContent {
            text: "Short".to_owned(),
            duration_ms: TOAST_SHORT_DURATION_MS,
            shown_at_nanos: 1_000_000_000,
        });
        wm.add_or_update_window(short_reg);

        let mut long_reg = basic_reg("t_long", "act", WindowKind::Toast, p);
        long_reg.toast_content = Some(WindowToastContent {
            text: "Long".to_owned(),
            duration_ms: TOAST_LONG_DURATION_MS,
            shown_at_nanos: 1_000_000_000,
        });
        wm.add_or_update_window(long_reg);

        assert!(!wm.prune_expired_toasts(2_500_000_000));
        assert_eq!(wm.windows.len(), 2);

        assert!(wm.prune_expired_toasts(3_100_000_000));
        assert_eq!(wm.windows.len(), 1);
        assert_eq!(wm.windows[0].key, "t_long");

        assert!(wm.prune_expired_toasts(4_600_000_000));
        assert!(wm.windows.is_empty());
    }
}
