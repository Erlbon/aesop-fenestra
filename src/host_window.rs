use std::rc::Rc;

use crate::error::{FenestraError, Result};
use crate::input::{HostInputEvent, InputDispatchOutcome, InputKey};

#[cfg(windows)]
pub(crate) mod composition;
mod headless;
mod layout_touch;
mod session;

pub use crate::ui::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowIcon {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockedPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl DockedPlace {
    pub fn parse(text: &str) -> Result<Self> {
        let invalid = || {
            FenestraError::new(format!(
                "--docked `{text}` is not x,y,width,height (whole numbers; width and height above 0)"
            ))
        };
        let parts: Vec<&str> = text.split(',').map(str::trim).collect();
        let [x, y, width, height] = parts.as_slice() else {
            return Err(invalid());
        };
        let place = Self {
            x: x.parse().map_err(|_| invalid())?,
            y: y.parse().map_err(|_| invalid())?,
            width: width.parse().map_err(|_| invalid())?,
            height: height.parse().map_err(|_| invalid())?,
        };
        if place.width == 0 || place.height == 0 {
            return Err(invalid());
        }
        Ok(place)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityWindowRequest {
    pub package_name: String,
    pub activity_name: String,
    pub title: String,
    pub window_icon: Option<WindowIcon>,
    pub width: u32,
    pub height: u32,
    pub detail_lines: Vec<String>,
    pub text_elements: Vec<ActivityTextElement>,
    pub runtime_canvas_frames: Vec<ActivityRuntimeCanvasFrame>,
    pub overlays: Vec<ActivityOverlay>,
    pub dialogs: Vec<ActivityDialogOverlay>,
    pub window_layers: Vec<ActivityWindowLayer>,
    pub action_bar: Option<ActivityActionBar>,
    pub frame_interval_nanos: Option<i64>,
    pub screenshots_dir: Option<crate::external_storage::ScreenshotDirectory>,
    pub window_background: Option<u32>,
    pub resource_id_names: std::sync::Arc<std::collections::BTreeMap<i32, String>>,
    pub gui_back_button: bool,
    pub back_shortcut: crate::config::BackShortcut,
    pub fullscreen: bool,
    pub docked: Option<DockedPlace>,
    pub dream: bool,
}

pub struct FrameDriveOutcome {
    pub surface: Option<ActivitySurfaceState>,
    pub wants_more_frames: bool,
    pub main_thread_idle: bool,
    pub next_wake_delay_millis: Option<i64>,
    pub session_finished: bool,
}

pub trait ActivityHostBridge {
    fn click_view_id(&self, view_id: i32) -> Result<i32>;
    fn long_click_view_id(&self, _view_id: i32) -> Result<i32> {
        Ok(0)
    }
    fn click_preference(&self, preference_key: &str) -> Result<i32>;
    fn click_touch(&self, x: u32, y: u32) -> Result<i32>;
    fn touch_hold(&self, x: u32, y: u32, hold_ms: u64) -> Result<i32>;
    fn touch_swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<i32>;
    fn dispatch_host_input(&self, _event: HostInputEvent) -> Result<InputDispatchOutcome> {
        Ok(InputDispatchOutcome::default())
    }
    fn click_dialog_button(&self, dialog_index: usize, button_index: usize) -> Result<i32>;
    fn click_dialog_item(&self, dialog_index: usize, item_index: usize) -> Result<i32>;
    fn focus_view(&self, view_id: i32) -> Result<i32>;
    fn key_input(&self, characters: &str, key: InputKey) -> Result<i32>;
    fn read_surface(&self) -> Result<ActivitySurfaceState>;
    fn set_frame_interval(&self, frame_interval_nanos: i64) -> Result<()>;
    fn drive_frame(&self, skipped_intervals: i64) -> Result<FrameDriveOutcome>;
}

#[derive(Clone)]
pub struct ActivityClickHandler {
    bridge: Rc<dyn ActivityHostBridge>,
}

impl ActivityClickHandler {
    pub fn new(bridge: Rc<dyn ActivityHostBridge>) -> Self {
        Self { bridge }
    }

    fn click_view_id(&self, view_id: i32) -> Result<i32> {
        self.bridge.click_view_id(view_id)
    }

    fn long_click_view_id(&self, view_id: i32) -> Result<i32> {
        self.bridge.long_click_view_id(view_id)
    }

    fn click_preference(&self, preference_key: &str) -> Result<i32> {
        self.bridge.click_preference(preference_key)
    }

    fn click_touch(&self, x: u32, y: u32) -> Result<i32> {
        self.bridge.click_touch(x, y)
    }

    fn touch_hold(&self, x: u32, y: u32, hold_ms: u64) -> Result<i32> {
        self.bridge.touch_hold(x, y, hold_ms)
    }

    fn touch_swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<i32> {
        self.bridge.touch_swipe(start, end, duration_ms, steps)
    }

    fn dispatch_host_input(&self, event: HostInputEvent) -> Result<InputDispatchOutcome> {
        self.bridge.dispatch_host_input(event)
    }

    fn click_dialog_button(&self, dialog_index: usize, button_index: usize) -> Result<i32> {
        self.bridge.click_dialog_button(dialog_index, button_index)
    }

    fn click_dialog_item(&self, dialog_index: usize, item_index: usize) -> Result<i32> {
        self.bridge.click_dialog_item(dialog_index, item_index)
    }

    fn focus_view(&self, view_id: i32) -> Result<i32> {
        self.bridge.focus_view(view_id)
    }

    fn key_input(&self, characters: &str, key: InputKey) -> Result<i32> {
        self.bridge.key_input(characters, key)
    }

    fn read_surface(&self) -> Result<ActivitySurfaceState> {
        self.bridge.read_surface()
    }

    fn set_frame_interval(&self, frame_interval_nanos: i64) -> Result<()> {
        self.bridge.set_frame_interval(frame_interval_nanos)
    }

    fn drive_frame(&self, skipped_intervals: i64) -> Result<FrameDriveOutcome> {
        self.bridge.drive_frame(skipped_intervals)
    }
}

impl ActivityWindowRequest {
    pub(crate) fn new(
        package_name: &str,
        activity_name: &str,
        display_size: crate::config::DisplaySize,
    ) -> Self {
        Self {
            package_name: package_name.to_owned(),
            activity_name: activity_name.to_owned(),
            title: format!("{package_name} - {activity_name}"),
            window_icon: None,
            width: display_size.width(),
            height: display_size.height(),
            detail_lines: Vec::new(),
            text_elements: Vec::new(),
            runtime_canvas_frames: Vec::new(),
            overlays: Vec::new(),
            dialogs: Vec::new(),
            window_layers: Vec::new(),
            action_bar: None,
            frame_interval_nanos: None,
            screenshots_dir: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
            gui_back_button: true,
            back_shortcut: crate::config::BackShortcut::default(),
            fullscreen: false,
            docked: None,
            dream: false,
        }
    }

    pub fn with_fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    pub fn with_docked(mut self, docked: Option<DockedPlace>) -> Self {
        self.docked = docked;
        self
    }

    pub fn with_dream(mut self, dream: bool) -> Self {
        self.dream = dream;
        self
    }

    pub fn with_title(mut self, title: String) -> Self {
        self.title = title;
        self
    }

    pub fn with_window_icon(mut self, window_icon: Option<WindowIcon>) -> Self {
        self.window_icon = window_icon;
        self
    }

    pub fn with_gui_back_button(mut self, gui_back_button: bool) -> Self {
        self.gui_back_button = gui_back_button;
        self
    }

    pub fn with_back_shortcut(mut self, back_shortcut: crate::config::BackShortcut) -> Self {
        self.back_shortcut = back_shortcut;
        self
    }

    pub fn with_resource_id_names(
        mut self,
        resource_id_names: std::sync::Arc<std::collections::BTreeMap<i32, String>>,
    ) -> Self {
        self.resource_id_names = resource_id_names;
        self
    }

    pub fn with_window_background(mut self, window_background: Option<u32>) -> Self {
        self.window_background = window_background;
        self
    }

    pub fn with_frame_interval_nanos(mut self, frame_interval_nanos: Option<i64>) -> Self {
        self.frame_interval_nanos = frame_interval_nanos;
        self
    }

    pub fn with_window_layers(mut self, window_layers: Vec<ActivityWindowLayer>) -> Self {
        self.window_layers = window_layers;
        self
    }

    pub fn with_screenshots_dir(
        mut self,
        screenshots_dir: Option<crate::external_storage::ScreenshotDirectory>,
    ) -> Self {
        self.screenshots_dir = screenshots_dir;
        self
    }

    pub fn with_action_bar(mut self, action_bar: Option<ActivityActionBar>) -> Self {
        self.action_bar = action_bar;
        self
    }

    pub fn with_detail_lines(mut self, detail_lines: Vec<String>) -> Self {
        self.detail_lines = detail_lines;
        self
    }

    pub fn with_text_elements(mut self, text_elements: Vec<ActivityTextElement>) -> Self {
        self.text_elements = text_elements;
        self
    }

    pub fn with_runtime_canvas_frames(
        mut self,
        runtime_canvas_frames: Vec<ActivityRuntimeCanvasFrame>,
    ) -> Self {
        self.runtime_canvas_frames = runtime_canvas_frames;
        self
    }
}

pub fn open_activity_window(
    request: &ActivityWindowRequest,
    click_handler: Option<ActivityClickHandler>,
) -> Result<()> {
    if headless::headless_requested()? {
        return headless::run_headless_activity_session(request, click_handler);
    }

    #[cfg(target_os = "emscripten")]
    return emscripten::open_activity_window(request, click_handler);

    #[cfg(not(target_os = "emscripten"))]
    return desktop::open_activity_window(request, click_handler);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docked_place_reads_x_y_width_height_and_allows_a_negative_position() {
        assert_eq!(
            DockedPlace::parse("0,32,367,754").unwrap(),
            DockedPlace {
                x: 0,
                y: 32,
                width: 367,
                height: 754
            }
        );
        assert_eq!(
            DockedPlace::parse("-1920, 0, 400, 800").unwrap(),
            DockedPlace {
                x: -1920,
                y: 0,
                width: 400,
                height: 800
            }
        );
    }

    #[test]
    fn docked_place_refuses_a_missing_part_a_word_and_an_empty_size() {
        assert!(DockedPlace::parse("0,32,367").is_err());
        assert!(DockedPlace::parse("0,32,367,754,1").is_err());
        assert!(DockedPlace::parse("left,32,367,754").is_err());
        assert!(DockedPlace::parse("0,32,0,754").is_err());
        assert!(DockedPlace::parse("0,32,367,0").is_err());
        assert!(DockedPlace::parse("0,32,-367,754").is_err());
    }

    #[test]
    fn ui_dump_matches_the_api36_uiautomator_hierarchy_recorded_for_open_calculator() {
        let element = ActivityTextElement {
            text: "7".to_owned(),
            kind: ActivityTextKind::Button,
            view_id: Some(0x7f0901e9),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 8,
            y: 356,
            width: 101,
            height: 101,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };
        let surface = ActivitySurfaceState {
            message: String::new(),
            text_elements: vec![element],
            runtime_canvas_frames: Vec::new(),
            overlays: Vec::new(),
            dialogs: Vec::new(),
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::from([(
                0x7f0901e9,
                "com.darkempire78.opencalculator:id/sevenButton".to_owned(),
            )])),
        };

        let dump = activity_surface_ui_dump(420, 760, "com.darkempire78.opencalculator", &surface);

        assert!(dump.starts_with(
            "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n<hierarchy rotation=\"0\">"
        ));
        assert!(dump.contains(
            "<node index=\"0\" text=\"\" resource-id=\"\" class=\"android.widget.FrameLayout\" \
             package=\"com.darkempire78.opencalculator\" content-desc=\"\" checkable=\"false\" \
             checked=\"false\" clickable=\"false\" enabled=\"true\" focusable=\"false\" \
             focused=\"false\" scrollable=\"false\" long-clickable=\"false\" password=\"false\" \
             selected=\"false\" bounds=\"[0,0][420,760]\" drawing-order=\"0\" hint=\"\">"
        ));
        assert!(dump.contains(
            "<node index=\"0\" text=\"7\" \
             resource-id=\"com.darkempire78.opencalculator:id/sevenButton\" \
             class=\"android.widget.Button\" package=\"com.darkempire78.opencalculator\" \
             content-desc=\"\" checkable=\"false\" checked=\"false\" clickable=\"true\" \
             enabled=\"true\" focusable=\"true\" focused=\"false\" scrollable=\"false\" \
             long-clickable=\"false\" password=\"false\" selected=\"false\" \
             bounds=\"[8,356][109,457]\" drawing-order=\"1\" hint=\"\"/>"
        ));
        assert!(dump.ends_with("</hierarchy>\n"));
        assert!(surface.text_elements[0].contains_host_point(58, 406));
    }

    #[test]
    fn action_bar_overflow_dropdown_is_pinned_below_the_bar_at_the_right() {
        let overlay = ActivityOverlay {
            anchor_view_id: Some(ACTION_BAR_OVERFLOW_TOGGLE_ID),
            items: vec![ActivityOverlayItem {
                item_id: 7,
                text: "Update".to_owned(),
                enabled: true,
                check_mark: None,
            }],
        };
        let frame = activity_overlay_frame(420, 760, &[], &overlay);

        assert_eq!(frame.x + frame.width, 420 - ACTIVITY_OVERLAY_MARGIN);
        assert_eq!(frame.y, ACTION_BAR_HEIGHT);
    }

    #[test]
    fn nav_anchored_menu_drops_down_below_the_bar_at_the_left() {
        let overlay = ActivityOverlay {
            anchor_view_id: Some(ANDROID_R_ID_HOME),
            items: vec![
                ActivityOverlayItem {
                    item_id: 1,
                    text: "Help".to_owned(),
                    enabled: true,
                    check_mark: None,
                },
                ActivityOverlayItem {
                    item_id: 2,
                    text: "Settings".to_owned(),
                    enabled: true,
                    check_mark: None,
                },
            ],
        };
        let frame = activity_overlay_frame(420, 760, &[], &overlay);

        assert_eq!(frame.x, ACTIVITY_OVERLAY_MARGIN);
        assert_eq!(frame.y, ACTION_BAR_HEIGHT);
    }

    #[test]
    fn builds_activity_window_request() {
        let request = ActivityWindowRequest::new(
            "com.example",
            "com.example.MainActivity",
            crate::config::DisplaySize::new(360, 800).unwrap(),
        );

        assert_eq!(request.package_name, "com.example");
        assert_eq!(request.activity_name, "com.example.MainActivity");
        assert_eq!(request.title, "com.example - com.example.MainActivity");
        assert_eq!(request.width, 360);
        assert_eq!(request.height, 800);
        assert!(request.detail_lines.is_empty());
        assert!(request.text_elements.is_empty());
        assert!(request.overlays.is_empty());
        assert!(request.dialogs.is_empty());
    }

    #[test]
    fn stores_activity_text_elements() {
        let request = ActivityWindowRequest::new(
            "com.example",
            "com.example.MainActivity",
            crate::config::DisplaySize::default(),
        )
        .with_text_elements(vec![ActivityTextElement {
            text: "Accept".to_owned(),
            kind: ActivityTextKind::Label,
            view_id: Some(2131296342),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 24,
            y: 32,
            width: 100,
            height: 24,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        }]);

        assert_eq!(
            request.text_elements,
            vec![ActivityTextElement {
                text: "Accept".to_owned(),
                kind: ActivityTextKind::Label,
                view_id: Some(2131296342),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 24,
                y: 32,
                width: 100,
                height: 24,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn stores_activity_window_detail_lines() {
        let request = ActivityWindowRequest::new(
            "com.example",
            "com.example.MainActivity",
            crate::config::DisplaySize::default(),
        )
        .with_detail_lines(vec!["line one".to_owned(), "line two".to_owned()]);

        assert_eq!(
            request.detail_lines,
            vec!["line one".to_owned(), "line two".to_owned()]
        );
    }

    #[test]
    fn stores_activity_overlays() {
        let mut request = ActivityWindowRequest::new(
            "com.example",
            "com.example.MainActivity",
            crate::config::DisplaySize::default(),
        );
        request.overlays = vec![ActivityOverlay {
            anchor_view_id: Some(2131296591),
            items: vec![ActivityOverlayItem {
                item_id: 2131296592,
                text: "Settings".to_owned(),
                enabled: true,
                check_mark: None,
            }],
        }];

        assert_eq!(
            request.overlays,
            vec![ActivityOverlay {
                anchor_view_id: Some(2131296591),
                items: vec![ActivityOverlayItem {
                    item_id: 2131296592,
                    text: "Settings".to_owned(),
                    enabled: true,
                    check_mark: None,
                }],
            }]
        );
    }

    #[test]
    fn stores_activity_surface_state() {
        let surface = ActivitySurfaceState {
            message: "active Activity".to_owned(),
            text_elements: vec![ActivityTextElement {
                text: "Settings".to_owned(),
                kind: ActivityTextKind::Label,
                view_id: Some(2131296357),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: ActivityTextAlignment::Start,
                editable: false,
                enabled: true,
                cursor: None,
                x: 8,
                y: 16,
                width: 120,
                height: 32,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            runtime_canvas_frames: Vec::new(),
            overlays: Vec::new(),
            dialogs: Vec::new(),
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
        };

        assert_eq!(surface.message, "active Activity");
        assert_eq!(surface.text_elements.len(), 1);
        assert!(surface.overlays.is_empty());
        assert!(surface.dialogs.is_empty());
    }

    #[test]
    fn overlay_item_frames_follow_anchor() {
        let elements = vec![ActivityTextElement {
            text: String::new(),
            kind: ActivityTextKind::Button,
            view_id: Some(2131296591),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 368,
            y: 8,
            width: 44,
            height: 44,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        }];
        let overlay = ActivityOverlay {
            anchor_view_id: Some(2131296591),
            items: vec![
                ActivityOverlayItem {
                    item_id: 1,
                    text: "Settings".to_owned(),
                    enabled: true,
                    check_mark: None,
                },
                ActivityOverlayItem {
                    item_id: 2,
                    text: "About".to_owned(),
                    enabled: true,
                    check_mark: None,
                },
            ],
        };
        let frames = activity_overlay_item_frames(420, 760, &elements, &overlay);

        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].frame.x, 192);
        assert_eq!(frames[0].frame.y, 56);
        assert_eq!(frames[0].frame.width, 220);
        assert_eq!(frames[0].frame.height, ACTIVITY_OVERLAY_ITEM_HEIGHT);
        assert_eq!(frames[1].frame.y, 104);
    }

    #[test]
    fn dialog_button_frames_use_dialog_bottom_edge() {
        let dialog = ActivityDialogOverlay {
            title: Some("Support Us".to_owned()),
            content_layouts: vec![2131492910],
            text_elements: Vec::new(),
            items: Vec::new(),
            item_scroll_offset: 0,
            buttons: vec![ActivityDialogButton {
                text: "Close".to_owned(),
                enabled: true,
            }],
        };
        let dialog_frame = activity_dialog_frame(420, 760, &dialog);
        let frames = activity_dialog_button_frames(420, 760, 0, &dialog);

        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].dialog_index, 0);
        assert_eq!(frames[0].button_index, 0);
        assert!(frames[0].frame.x >= dialog_frame.x);
        assert!(frames[0].frame.y >= dialog_frame.y);
        assert!(
            frames[0].frame.x.saturating_add(frames[0].frame.width)
                <= dialog_frame.x.saturating_add(dialog_frame.width)
        );
    }

    #[test]
    fn dialog_item_frames_fill_dialog_content_from_top() {
        let dialog = ActivityDialogOverlay {
            title: Some("Number of decimal places".to_owned()),
            content_layouts: Vec::new(),
            text_elements: Vec::new(),
            items: vec![
                ActivityDialogItem {
                    text: "10".to_owned(),
                    enabled: true,
                    selected: true,
                },
                ActivityDialogItem {
                    text: "50".to_owned(),
                    enabled: true,
                    selected: false,
                },
            ],
            item_scroll_offset: 0,
            buttons: Vec::new(),
        };
        let content = activity_dialog_content_rect(420, 760, &dialog);
        let frames = activity_dialog_item_frames(420, 760, 0, &dialog);

        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].dialog_index, 0);
        assert_eq!(frames[0].item_index, 0);
        assert_eq!(frames[0].item.text, "10");
        assert_eq!(frames[0].frame.x, content.x);
        assert_eq!(frames[0].frame.width, content.width);
        assert_eq!(frames[0].frame.height, ACTIVITY_DIALOG_ITEM_HEIGHT);
        assert_eq!(frames[0].frame.y, content.y);
        assert_eq!(
            frames[1].frame.y,
            frames[0].frame.y.saturating_add(frames[0].frame.height)
        );
    }

    #[test]
    fn text_element_hit_test_uses_stable_frame() {
        let element = ActivityTextElement {
            text: "7".to_owned(),
            kind: ActivityTextKind::Button,
            view_id: Some(2131296745),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 8,
            y: 101,
            width: 101,
            height: 44,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert!(element.contains_host_point(8, 101));
        assert!(element.contains_host_point(108, 144));
        assert!(!element.contains_host_point(109, 144));
        assert!(!element.contains_host_point(108, 145));
    }

    #[test]
    fn text_element_hit_test_respects_clip_rect() {
        let element = ActivityTextElement {
            text: "Language".to_owned(),
            kind: ActivityTextKind::ListItem,
            view_id: None,
            preference_key: Some("language".to_owned()),
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 24,
            y: 620,
            width: 320,
            height: 58,
            parent_clip: None,
            clip: Some(ActivityRect {
                x: 0,
                y: 28,
                width: 420,
                height: 600,
            }),
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert!(element.contains_host_point(40, 624));
        assert!(!element.contains_host_point(40, 650));
    }

    #[test]
    fn text_element_view_click_target_accepts_clickable_labels() {
        let element = ActivityTextElement {
            text: String::new(),
            kind: ActivityTextKind::Label,
            view_id: Some(2131296272),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 30,
            y: 660,
            width: 44,
            height: 44,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert_eq!(text_element_view_click_target(&element), Some(2131296272));
    }

    #[test]
    fn text_element_view_click_target_skips_background_only_elements() {
        let element = ActivityTextElement {
            text: String::new(),
            kind: ActivityTextKind::Label,
            view_id: Some(2131296519),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: Some(0xff15_1b2c),
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 0,
            y: 198,
            width: 420,
            height: 511,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert_eq!(text_element_view_click_target(&element), None);
    }

    #[test]
    fn text_element_view_click_target_skips_preference_rows() {
        let element = ActivityTextElement {
            text: "Language".to_owned(),
            kind: ActivityTextKind::ListItem,
            view_id: Some(2131296272),
            preference_key: Some("language".to_owned()),
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 30,
            y: 660,
            width: 300,
            height: 44,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert_eq!(text_element_view_click_target(&element), None);
    }

    #[test]
    fn text_element_view_click_target_accepts_view_backed_list_rows() {
        let element = ActivityTextElement {
            text: "Donate".to_owned(),
            kind: ActivityTextKind::ListItem,
            view_id: Some(2131296277),
            preference_key: None,
            accessory: None,
            image: None,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            alignment: ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 24,
            y: 560,
            width: 372,
            height: 48,
            parent_clip: None,
            clip: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        };

        assert_eq!(text_element_view_click_target(&element), Some(2131296277));
    }

    #[test]
    fn activity_surface_bound_lines_include_elements_overlays_and_dialogs() {
        let surface = ActivitySurfaceState {
            message: "activity".to_owned(),
            text_elements: vec![ActivityTextElement {
                text: "Menu".to_owned(),
                kind: ActivityTextKind::Button,
                view_id: Some(10),
                preference_key: None,
                accessory: None,
                image: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: Some(0xffef_efef),
                background_color: Some(0xff15_1b2c),
                alignment: ActivityTextAlignment::Center,
                editable: false,
                enabled: true,
                cursor: None,
                x: 8,
                y: 40,
                width: 80,
                height: 44,
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }],
            runtime_canvas_frames: Vec::new(),
            overlays: vec![ActivityOverlay {
                anchor_view_id: Some(10),
                items: vec![ActivityOverlayItem {
                    item_id: 20,
                    text: "Settings".to_owned(),
                    enabled: true,
                    check_mark: None,
                }],
            }],
            dialogs: vec![ActivityDialogOverlay {
                title: Some("About".to_owned()),
                content_layouts: vec![30],
                text_elements: vec![ActivityTextElement {
                    text: "Open source".to_owned(),
                    kind: ActivityTextKind::Label,
                    view_id: Some(31),
                    preference_key: None,
                    accessory: None,
                    image: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: ActivityTextAlignment::Start,
                    editable: false,
                    enabled: true,
                    cursor: None,
                    x: 0,
                    y: 40,
                    width: 120,
                    height: 32,
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                }],
                items: Vec::new(),
                item_scroll_offset: 0,
                buttons: vec![ActivityDialogButton {
                    text: "Close".to_owned(),
                    enabled: true,
                }],
            }],
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: None,
            resource_id_names: std::sync::Arc::new(std::collections::BTreeMap::new()),
        };

        let lines = activity_surface_bound_lines("after-click", 200, 240, &surface);

        assert!(lines
            .iter()
            .any(|line| { line.contains("after-click surface frame=200x240+0+0 elements=1") }));
        assert!(lines.iter().any(|line| {
            line.contains("element #0")
                && line.contains("id=10")
                && line.contains("frame=80x44+8+40")
                && line.contains("backgroundColor=0xff151b2c")
        }));
        assert!(lines
            .iter()
            .any(|line| { line.contains("overlay #0 anchor=10") && line.contains("items=1") }));
        assert!(lines.iter().any(|line| {
            line.contains("overlay #0 item id=20") && line.contains("\"Settings\"")
        }));
        assert!(lines.iter().any(|line| {
            line.contains("dialog #0 title=\"About\"")
                && line.contains("elements=1")
                && line.contains("buttons=1")
        }));
        assert!(lines.iter().any(|line| {
            line.contains("dialog #0 element #0")
                && line.contains("local=120x32+0+40")
                && line.contains("\"Open source\"")
        }));
        assert!(lines
            .iter()
            .any(|line| { line.contains("dialog #0 button #0") && line.contains("\"Close\"") }));
    }
}

#[cfg(not(target_os = "emscripten"))]
mod desktop;

#[cfg(target_os = "emscripten")]
mod emscripten;
