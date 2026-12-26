use crate::framework::reachability::{holds, Pass};
use std::collections::HashMap;

use crate::dex_interpreter::DexValue;
use crate::framework::model::{DexAdapterRows, DexRuntimeViewRoot};

use super::ObjectMap;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AdapterItemClick {
    pub(crate) list_view: DexValue,
    pub(crate) position: i32,
    pub(crate) adapter_view_id: i32,
}

pub(crate) const ADAPTER_ITEM_CLICK_ID_BASE: i32 = 0x6F00_0000;
const ADAPTER_ITEM_CLICK_ID_MAX: i32 = 0x6FFF_FFFF;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TraversalRequest {
    pub(crate) layout_requested: bool,
    pub(crate) draw_requested: bool,
}

pub(crate) struct IncludedLayout {
    pub(crate) activity: Option<String>,
    pub(crate) tree_root: String,
    pub(crate) instance_id: Option<u64>,
}

pub(crate) struct ViewState {
    // cite: frameworks-base View.java#measure, requestLayout, mMeasureCache
    pub(crate) view_measure_caches: ObjectMap<Vec<(u64, u64)>>,
    // cite: frameworks-base RelativeLayout.java#addRule, mRules
    pub(crate) relative_layout_rules: HashMap<(String, i32), i32>,
    pub(crate) view_tags: HashMap<(String, i32), DexValue>,
    pub(crate) view_click_listeners: HashMap<String, DexValue>,
    pub(crate) view_text_watchers: HashMap<String, Vec<DexValue>>,
    pub(crate) view_attach_state_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_layout_change_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_tree_global_layout_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_tree_draw_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_tree_pre_draw_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_tree_scroll_changed_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_tree_window_focus_change_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_tree_touch_mode_change_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) view_declared_on_click_handlers: HashMap<String, String>,
    pub(crate) view_group_children: ObjectMap<Vec<DexValue>>,
    pub(crate) view_parents: ObjectMap<DexValue>,
    pub(crate) adapter_bound_view: HashMap<String, DexValue>,
    pub(crate) adapter_rows: HashMap<i32, DexAdapterRows>,
    pub(crate) adapter_item_clicks: HashMap<i32, AdapterItemClick>,
    pub(crate) next_adapter_item_click_id: i32,
    pub(crate) adapter_item_click_listeners: HashMap<(String, i32), DexValue>,
    pub(crate) adapter_item_long_click_listeners: HashMap<(String, i32), DexValue>,
    // cite: frameworks-base View.java#setOnClickListener
    pub(crate) dynamic_view_click_targets: HashMap<i32, DexValue>,
    pub(crate) focused_view: Option<DexValue>,
    pub(crate) back_invoked_callbacks: HashMap<String, Vec<(i32, DexValue)>>,
    pub(crate) accessibility_state_change_listeners: HashMap<String, Vec<DexValue>>,
    pub(crate) accessibility_touch_exploration_state_change_listeners:
        HashMap<String, Vec<DexValue>>,
    pub(crate) runtime_view_roots: Vec<DexRuntimeViewRoot>,
    pub(crate) layout_managed_views: Vec<DexRuntimeViewRoot>,
    pub(crate) traversal_request: TraversalRequest,
    pub(crate) window_visible_frame: Option<(i32, i32)>,
    pub(crate) inflated_view_children: HashMap<(String, i32), DexValue>,
    pub(crate) inflated_layout_roots: HashMap<i32, Option<String>>,
    pub(crate) activity_layout_instances: HashMap<(String, i32), u64>,
    pub(crate) included_layouts: HashMap<i32, Vec<IncludedLayout>>,
    pub(crate) next_layout_instance_id: u64,
    pub(crate) layout_root_descriptors: HashMap<i32, Option<String>>,
    pub(crate) view_lookup_ids: Vec<i32>,
}

impl ViewState {
    pub(crate) fn new() -> Self {
        Self {
            view_measure_caches: ObjectMap::default(),
            relative_layout_rules: HashMap::new(),
            view_tags: HashMap::new(),
            view_click_listeners: HashMap::new(),
            view_text_watchers: HashMap::new(),
            view_attach_state_listeners: HashMap::new(),
            view_layout_change_listeners: HashMap::new(),
            view_tree_global_layout_listeners: HashMap::new(),
            view_tree_draw_listeners: HashMap::new(),
            view_tree_pre_draw_listeners: HashMap::new(),
            view_tree_scroll_changed_listeners: HashMap::new(),
            view_tree_window_focus_change_listeners: HashMap::new(),
            view_tree_touch_mode_change_listeners: HashMap::new(),
            view_declared_on_click_handlers: HashMap::new(),
            view_group_children: ObjectMap::default(),
            view_parents: ObjectMap::default(),
            adapter_bound_view: HashMap::new(),
            adapter_rows: HashMap::new(),
            adapter_item_clicks: HashMap::new(),
            next_adapter_item_click_id: ADAPTER_ITEM_CLICK_ID_BASE,
            adapter_item_click_listeners: HashMap::new(),
            adapter_item_long_click_listeners: HashMap::new(),
            dynamic_view_click_targets: HashMap::new(),
            focused_view: None,
            back_invoked_callbacks: HashMap::new(),
            accessibility_state_change_listeners: HashMap::new(),
            accessibility_touch_exploration_state_change_listeners: HashMap::new(),
            runtime_view_roots: Vec::new(),
            layout_managed_views: Vec::new(),
            traversal_request: TraversalRequest::default(),
            window_visible_frame: None,
            inflated_view_children: HashMap::new(),
            inflated_layout_roots: HashMap::new(),
            activity_layout_instances: HashMap::new(),
            included_layouts: HashMap::new(),
            next_layout_instance_id: 1,
            layout_root_descriptors: HashMap::new(),
            view_lookup_ids: Vec::new(),
        }
    }

    pub(crate) fn allocate_adapter_item_click_id(&mut self) -> i32 {
        let id = self.next_adapter_item_click_id;
        self.next_adapter_item_click_id = if id >= ADAPTER_ITEM_CLICK_ID_MAX {
            ADAPTER_ITEM_CLICK_ID_BASE
        } else {
            id + 1
        };
        id
    }

    pub(crate) fn allocate_layout_instance_id(&mut self) -> u64 {
        let id = self.next_layout_instance_id;
        self.next_layout_instance_id += 1;
        id
    }

    pub(crate) fn request_layout_traversal(&mut self) {
        self.traversal_request.layout_requested = true;
        self.traversal_request.draw_requested = true;
    }

    pub(crate) fn request_draw_traversal(&mut self) {
        self.traversal_request.draw_requested = true;
    }

    pub(crate) fn take_traversal_request(&mut self) -> Option<TraversalRequest> {
        let request = self.traversal_request;
        self.traversal_request = TraversalRequest::default();
        (request.layout_requested || request.draw_requested).then_some(request)
    }
}

holds!(AdapterItemClick { list_view; position, adapter_view_id });
holds!(DexRuntimeViewRoot { view_key; class_descriptor });

impl ViewState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            view_measure_caches,
            relative_layout_rules,
            view_tags,
            view_click_listeners,
            view_text_watchers,
            view_attach_state_listeners,
            view_layout_change_listeners,
            view_tree_global_layout_listeners,
            view_tree_draw_listeners,
            view_tree_pre_draw_listeners,
            view_tree_scroll_changed_listeners,
            view_tree_window_focus_change_listeners,
            view_tree_touch_mode_change_listeners,
            view_declared_on_click_handlers,
            view_group_children,
            view_parents,
            adapter_bound_view,
            adapter_rows: _,
            adapter_item_clicks,
            next_adapter_item_click_id: _,
            adapter_item_click_listeners,
            adapter_item_long_click_listeners,
            dynamic_view_click_targets,
            focused_view,
            back_invoked_callbacks,
            accessibility_state_change_listeners,
            accessibility_touch_exploration_state_change_listeners,
            runtime_view_roots,
            layout_managed_views,
            traversal_request: _,
            window_visible_frame: _,
            inflated_view_children,
            inflated_layout_roots: _,
            activity_layout_instances: _,
            included_layouts: _,
            next_layout_instance_id: _,
            layout_root_descriptors: _,
            view_lookup_ids: _,
        } = self;
        pass.owned_plain_objects(view_measure_caches);
        pass.owned_plain(relative_layout_rules);
        pass.owned(view_tags);
        pass.owned(view_click_listeners);
        pass.owned(view_text_watchers);
        pass.owned(view_attach_state_listeners);
        pass.owned(view_layout_change_listeners);
        pass.owned(view_tree_global_layout_listeners);
        pass.owned(view_tree_draw_listeners);
        pass.owned(view_tree_pre_draw_listeners);
        pass.owned(view_tree_scroll_changed_listeners);
        pass.owned(view_tree_window_focus_change_listeners);
        pass.owned(view_tree_touch_mode_change_listeners);
        pass.owned_plain(view_declared_on_click_handlers);
        pass.owned_objects(view_group_children);
        pass.owned_objects(view_parents);
        pass.owned(adapter_bound_view);
        pass.weak(adapter_item_clicks, |click| &click.list_view);
        pass.owned(adapter_item_click_listeners);
        pass.owned(adapter_item_long_click_listeners);
        pass.weak(dynamic_view_click_targets, |view| view);
        pass.roots(focused_view);
        pass.owned(back_invoked_callbacks);
        pass.owned(accessibility_state_change_listeners);
        pass.owned(accessibility_touch_exploration_state_change_listeners);
        pass.roots(runtime_view_roots);
        pass.roots(layout_managed_views);
        pass.owned(inflated_view_children);
    }
}
