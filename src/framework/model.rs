use std::collections::BTreeMap;
use std::sync::Arc;

use crate::resource_table::ResourceTable;

#[derive(Debug, Clone, PartialEq)]
pub struct DexActivityStart {
    pub class_descriptor: String,
    pub method_signature: String,
    pub result: String,
    pub view_snapshot: DexViewSnapshot,
    pub resources: Option<Arc<ResourceTable>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DexUiPumpResult {
    pub dispatched: usize,
    pub view_snapshot_changed: bool,
    pub pending_non_frame_work: bool,
    pub pending_main_work: bool,
    pub work_budget_exhausted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DexHostAction {
    OpenBrowser { url: String },
    LaunchPackage { package_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeActivityStart {
    pub(crate) class_descriptor: String,
    pub(crate) method_signature: String,
    pub(crate) result: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DexViewSnapshot {
    pub content_layouts: Vec<i32>,
    pub inflated_layouts: Vec<i32>,
    pub theme_styles: Vec<DexThemeStyle>,
    pub resource_sdk_version: u16,
    pub resource_ui_mode: i32,
    pub resource_display_width: u16,
    pub resource_display_height: u16,
    pub runtime_view_roots: Vec<DexRuntimeViewRoot>,
    pub runtime_canvas_frames: Vec<DexRuntimeCanvasFrame>,
    pub view_lookup_ids: Vec<i32>,
    pub view_texts: Vec<DexViewText>,
    pub view_text_cursors: Vec<DexViewTextCursor>,
    pub view_images: Vec<DexViewImage>,
    pub view_visibilities: Vec<DexViewVisibility>,
    pub transparent_view_ids: Vec<i32>,
    pub view_ids_to_place: Vec<i32>,
    pub app_placed_children: Vec<(i32, Vec<(i32, [i32; 4])>)>,
    pub surface_view_ids: Vec<i32>,
    pub window_wraps_content: bool,
    pub view_enabled_states: Vec<DexViewEnabled>,
    pub view_checked_states: Vec<DexViewChecked>,
    pub click_listeners: Vec<DexViewClickListener>,
    pub declared_on_click_handlers: Vec<DexDeclaredOnClickHandler>,
    pub adapter_rows: Vec<DexAdapterRows>,
    pub dynamic_children: Vec<DexDynamicViewGroup>,
    pub container_layouts: Vec<(u32, i32)>,
    pub activity_overlays: Vec<DexActivityOverlay>,
    pub dialog_overlays: Vec<DexDialogOverlay>,
    pub windows: Vec<DexWindowSnapshot>,
    pub action_bar_title: Option<String>,
    pub action_bar_nav_icon: Option<u32>,
    pub action_bar_overflow_open: bool,
    pub action_bar_present: bool,
    pub action_bar_home_as_up: bool,
    pub options_menu: Vec<DexMenuItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexMenuItem {
    pub item_id: i32,
    pub title: String,
    pub icon_resource: Option<u32>,
    pub icon_tint: Option<u32>,
    pub show_as_action: i32,
    pub enabled: bool,
    pub check_mark: Option<DexMenuCheckMark>,
}

impl DexMenuItem {
    // cite: frameworks-base MenuItem.java#SHOW_AS_ACTION_IF_ROOM, SHOW_AS_ACTION_ALWAYS
    pub fn shows_in_action_bar(&self) -> bool {
        const SHOW_AS_ACTION_IF_ROOM_OR_ALWAYS: i32 = 0x3;
        self.show_as_action & SHOW_AS_ACTION_IF_ROOM_OR_ALWAYS != 0 && self.icon_resource.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DexMenuCheckMark {
    pub is_exclusive: bool,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexAdapterRows {
    pub adapter_view_id: i32,
    pub item_layout_id: i32,
    pub rows: Vec<DexAdapterRow>,
}

// cite: frameworks-base ViewGroup.java#addView
#[derive(Debug, Clone, PartialEq)]
pub struct DexDynamicViewGroup {
    pub container_view_id: u32,
    pub container_tag_name: String,
    pub flows: Vec<DexFlow>,
    pub children: Vec<DexDynamicView>,
}

// cite: androidx ConstraintHelper.java#setReferencedIds, getReferencedIds
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexFlow {
    pub view_id: u32,
    pub children: Vec<usize>,
    pub margins: [Option<i32>; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct DexDynamicView {
    pub tag_name: String,
    pub text: Option<String>,
    pub background_color: Option<u32>,
    pub drawable_resource_id: Option<u32>,
    pub visibility: i32,
    // cite: frameworks-base View.java#setMinimumWidth, setMinimumHeight
    pub explicit_width: Option<u32>,
    pub explicit_height: Option<u32>,
    // cite: frameworks-base View.java#setOnClickListener
    pub click_id: Option<i32>,
    pub children: Vec<DexDynamicView>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DexAdapterRow {
    pub click_id: i32,
    pub place: Option<[i32; 4]>,
    pub click_targets: BTreeMap<i32, i32>,
    pub layout_id: Option<i32>,
    pub background_color: Option<u32>,
    pub views: DexViewFields,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DexThemeStyle {
    pub resource_id: u32,
    pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexRuntimeViewRoot {
    pub view_key: String,
    pub class_descriptor: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DexRuntimeCanvasFrame {
    pub root_view_key: String,
    pub class_descriptor: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub ops: Vec<DexRuntimeCanvasOp>,
}

pub use crate::ui::{
    ActivityRuntimeCanvasBlendMode as DexRuntimeCanvasBlendMode,
    ActivityRuntimeCanvasClipOp as DexRuntimeCanvasClipOp,
    ActivityRuntimeCanvasColorFilter as DexRuntimeCanvasColorFilter,
    ActivityRuntimeCanvasOp as DexRuntimeCanvasOp,
    ActivityRuntimeCanvasPaint as DexRuntimeCanvasPaint,
    ActivityRuntimeCanvasPaintStyle as DexRuntimeCanvasPaintStyle,
    ActivityRuntimeCanvasShadow as DexRuntimeCanvasShadow,
    ActivityRuntimeCanvasStrokeCap as DexRuntimeCanvasStrokeCap,
    ActivityRuntimeCanvasStrokeJoin as DexRuntimeCanvasStrokeJoin,
    ActivityRuntimeCanvasTextAlign as DexRuntimeCanvasTextAlign,
};
#[cfg(test)]
pub use crate::ui::{
    ActivityRuntimeCanvasPathBooleanOp as DexRuntimeCanvasPathBooleanOp,
    ActivityRuntimeCanvasPathOp as DexRuntimeCanvasPathOp,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewText {
    pub view_id: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewTextCursor {
    pub view_id: i32,
    pub selection_start: i32,
    pub selection_end: i32,
    pub cursor_visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewImage {
    pub view_id: i32,
    pub drawable_resource_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewVisibility {
    pub view_id: i32,
    pub visibility: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewEnabled {
    pub view_id: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewChecked {
    pub view_id: i32,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexViewClickListener {
    pub view_id: i32,
    pub listener: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexDeclaredOnClickHandler {
    pub view_id: i32,
    pub method_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexPreferenceSnapshot {
    pub runtime_key: String,
    pub key: Option<String>,
    pub title: String,
    pub summary: Option<String>,
    pub icon_resource_id: Option<u32>,
    pub class_descriptor: String,
    pub kind: DexPreferenceKind,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DexPreferenceKind {
    Category,
    Switch {
        checked: bool,
    },
    List {
        value: Option<String>,
        entries: Vec<String>,
        entry_values: Vec<String>,
    },
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexActivityOverlay {
    pub anchor_view_id: Option<i32>,
    pub items: Vec<DexActivityOverlayItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexActivityOverlayItem {
    pub item_id: i32,
    pub text: String,
    pub enabled: bool,
    pub check_mark: Option<DexMenuCheckMark>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DexViewFields {
    pub texts: Vec<DexViewText>,
    pub images: Vec<DexViewImage>,
    pub visibilities: Vec<DexViewVisibility>,
    pub enabled_states: Vec<DexViewEnabled>,
    pub checked_states: Vec<DexViewChecked>,
    pub click_listeners: Vec<DexViewClickListener>,
    pub container_layouts: Vec<(u32, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexDialogOverlay {
    pub title: Option<String>,
    pub message: Option<String>,
    pub content_layouts: Vec<i32>,
    pub items: Vec<DexDialogItem>,
    pub buttons: Vec<DexDialogButton>,
    pub view_fields: Option<DexViewFields>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexDialogItem {
    pub text: String,
    pub enabled: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DexDialogButton {
    pub text: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DexWindowKind {
    Activity,
    Dialog,
    Popup,
    Toast,
    ApplicationSubPanel,
    ApplicationOverlay,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DexWindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DexWindowSnapshot {
    pub id: u64,
    pub key: String,
    pub kind: DexWindowKind,
    pub window_type: i32,
    pub flags: i32,
    pub gravity: i32,
    pub dim_amount: Option<f32>,
    pub alpha: f32,
    pub frame: DexWindowRect,
    pub root_view_key: Option<String>,
    pub toast_text: Option<String>,
    pub anchor_view_id: Option<i32>,
    pub has_window_focus: bool,
    pub cancel_on_touch_outside: bool,
    pub cancelable: bool,
}
