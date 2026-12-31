use crate::framework::reachability::{holds, Pass};
use std::collections::HashMap;

use crate::dex_interpreter::DexValue;

// cite: frameworks-base WindowManager.java#LayoutParams
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowLayoutParams {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) gravity: i32,
    pub(crate) window_type: i32,
    pub(crate) flags: i32,
    pub(crate) soft_input_mode: i32,
    pub(crate) dim_amount: f32,
    pub(crate) alpha: f32,
    pub(crate) format: i32,
    pub(crate) horizontal_margin: f32,
    pub(crate) vertical_margin: f32,
    pub(crate) horizontal_weight: f32,
    pub(crate) vertical_weight: f32,
    pub(crate) window_animations: i32,
    pub(crate) token_key: Option<String>,
    pub(crate) title: String,
}

impl Default for WindowLayoutParams {
    // cite: frameworks-base WindowManager.java#LayoutParams, alpha, dimAmount
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: -1,
            height: -1,
            gravity: 0,
            window_type: 2,
            flags: 0,
            soft_input_mode: 0,
            dim_amount: 1.0,
            alpha: 1.0,
            format: -1,
            horizontal_margin: 0.0,
            vertical_margin: 0.0,
            horizontal_weight: 0.0,
            vertical_weight: 0.0,
            window_animations: 0,
            token_key: None,
            title: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowKind {
    Activity,
    Dialog,
    Popup,
    Toast,
    ApplicationSubPanel,
    ApplicationOverlay,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WindowRect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl WindowRect {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn contains_point(&self, px: i32, py: i32) -> bool {
        let right = self
            .x
            .saturating_add(i32::try_from(self.width).unwrap_or(i32::MAX));
        let bottom = self
            .y
            .saturating_add(i32::try_from(self.height).unwrap_or(i32::MAX));
        px >= self.x && px < right && py >= self.y && py < bottom
    }
}

// cite: frameworks-base PopupWindow.java#showAsDropDown, showAtLocation, findDropDownPosition
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowPopupAnchor {
    pub(crate) anchor_view_id: Option<i32>,
    pub(crate) x_offset: i32,
    pub(crate) y_offset: i32,
    pub(crate) gravity: i32,
    pub(crate) is_dropdown: bool,
    pub(crate) overlap_anchor: bool,
}

// cite: frameworks-base Toast.java#LENGTH_SHORT, LENGTH_LONG
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowToastContent {
    pub(crate) text: String,
    pub(crate) duration_ms: u64,
    pub(crate) shown_at_nanos: i64,
}

// cite: frameworks-base WindowOnBackInvokedDispatcher.java#WindowOnBackInvokedDispatcher
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowBackEntry {
    pub(crate) priority: i32,
    pub(crate) callback: DexValue,
}

// cite: frameworks-base WindowOnBackInvokedDispatcher.java#registerOnBackInvokedCallback, unregisterOnBackInvokedCallback, getTopCallback
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WindowBackDispatcherState {
    pub(crate) entries: Vec<WindowBackEntry>,
}

// cite: frameworks-base WindowManagerGlobal.java#mViews, mParams, mRoots
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowRecord {
    pub(crate) id: u64,
    pub(crate) key: String,
    pub(crate) token_key: String,
    pub(crate) parent_token_key: Option<String>,
    pub(crate) owner_activity_key: Option<String>,
    pub(crate) kind: WindowKind,
    pub(crate) layout_params: WindowLayoutParams,
    pub(crate) resolved_frame: WindowRect,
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
    pub(crate) focused_view: Option<DexValue>,
    pub(crate) back_dispatcher: WindowBackDispatcherState,
    pub(crate) scroll_offsets: HashMap<String, (f32, f32)>,
    pub(crate) visible: bool,
    pub(crate) has_window_focus: bool,
}

// cite: frameworks-base WindowManagerGlobal.java#WindowManagerGlobal
pub(crate) struct WindowManagerState {
    pub(crate) next_window_id: u64,
    pub(crate) windows: Vec<WindowRecord>,
    pub(crate) display_width: u32,
    pub(crate) display_height: u32,
    // cite: frameworks-base WindowInsetsController.java#setSystemBarsAppearance, setSystemBarsBehavior, show, hide
    pub(crate) system_bars_appearance: i32,
    pub(crate) system_bars_behavior: i32,
    pub(crate) hidden_insets_types: i32,
    pub(crate) status_bar_color: i32,
    pub(crate) navigation_bar_color: i32,
    pub(crate) decor_fits_system_windows: bool,
    pub(crate) missing_functions: Vec<String>,
    pub(crate) missing_note_due: bool,
}

impl WindowManagerState {
    pub(crate) fn new() -> Self {
        Self {
            next_window_id: 1,
            windows: Vec::new(),
            display_width: 0,
            display_height: 0,
            system_bars_appearance: 0,
            system_bars_behavior: 1,
            hidden_insets_types: 0,
            status_bar_color: 0,
            navigation_bar_color: 0,
            decor_fits_system_windows: true,
            missing_functions: Vec::new(),
            missing_note_due: false,
        }
    }
}

holds!(WindowBackEntry { callback; priority });
holds!(WindowBackDispatcherState { entries; });
holds!(WindowRecord {
    key, token_key, parent_token_key, owner_activity_key, root_view, root_view_key, dialog_obj,
    popup_obj, focused_view, back_dispatcher;
    id, kind, layout_params, resolved_frame, measured_size, root_class_descriptor, popup_anchor,
    toast_content, cancel_on_touch_outside, cancelable, scroll_offsets, visible, has_window_focus,
});

impl WindowManagerState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            next_window_id: _,
            windows,
            display_width: _,
            display_height: _,
            system_bars_appearance: _,
            system_bars_behavior: _,
            hidden_insets_types: _,
            status_bar_color: _,
            navigation_bar_color: _,
            decor_fits_system_windows: _,
            missing_functions: _,
            missing_note_due: _,
        } = self;
        pass.roots(windows);
        for window in windows {
            pass.owned_plain(&mut window.scroll_offsets);
        }
    }
}
