use std::collections::{HashMap, HashSet, VecDeque};

use crate::dex_interpreter::DexValue;
use crate::framework::model::{DexAdapterRows, DexHostAction, DexPreferenceKind};

use super::AdapterItemClick;

pub(crate) struct AppState {
    pub(crate) activity_stack: Vec<RuntimeActivity>,
    pub(crate) finished_object_ranges: Vec<(u64, u64)>,
    pub(crate) activity_receiver: Option<DexValue>,
    pub(crate) application_instance: Option<DexValue>,
    pub(crate) activity_lifecycle_callbacks: HashMap<String, Vec<DexValue>>,
    pub(crate) component_callbacks: HashMap<String, Vec<DexValue>>,
    pub(crate) intent_filter_actions: HashMap<String, Vec<String>>,
    pub(crate) intent_filter_data_schemes: HashMap<String, Vec<String>>,
    pub(crate) registered_receivers: Vec<RegisteredReceiver>,
    pub(crate) installer_sessions: HashMap<i32, InstallerSession>,
    pub(crate) session_installed_packages: Vec<crate::install::InstalledPackageArtifact>,
    pub(crate) next_installer_session_id: i32,
    pub(crate) system_properties: HashMap<String, String>,
    pub(crate) fragment_managers: HashMap<String, FragmentManagerState>,
    pub(crate) open_fragment_transactions: HashMap<String, FragmentTransactionDraft>,
    pub(crate) content_layouts: Vec<i32>,
    pub(crate) inflated_layouts: Vec<i32>,
    pub(crate) dialog_content_layouts: Vec<i32>,
    pub(crate) decor_action_bar: Option<bool>,
    pub(crate) action_bar_title: Option<String>,
    pub(crate) action_bar_nav_icon: Option<i32>,
    pub(crate) action_bar_nav_click: Option<DexValue>,
    pub(crate) action_bar_overflow_open: bool,
    pub(crate) action_bar_present: bool,
    pub(crate) action_bar_home_as_up: bool,
    pub(crate) options_menu: Vec<RuntimeMenuItem>,
    pub(crate) menus: HashMap<String, RuntimeMenu>,
    pub(crate) active_menu_overlays: Vec<RuntimeMenuOverlay>,
    pub(crate) active_dialog_overlays: Vec<RuntimeDialogOverlay>,
    pub(crate) inflated_preferences: Vec<InflatedPreference>,
    pub(crate) host_actions: Vec<DexHostAction>,
    pub(crate) services: HashMap<String, RuntimeService>,
    pub(crate) service_bindings: Vec<(String, String)>,
    pub(crate) package_vms: HashMap<String, std::rc::Rc<dyn crate::framework::vm::FrameworkVm>>,
    pub(crate) remote_service_bindings: Vec<String>,
    pub(crate) next_service_start_id: i32,
    pub(crate) notification_channels: HashMap<String, DexValue>,
    pub(crate) notifications: HashMap<(Option<String>, i32), DexValue>,
    pub(crate) pending_intents: HashMap<PendingIntentKey, PendingIntentRecord>,
    pub(crate) remote_views_actions: HashMap<String, Vec<RemoteViewAction>>,
    pub(crate) executor_workers: HashMap<String, Vec<DexValue>>,
    pub(crate) busy_executor_workers: HashSet<String>,
    pub(crate) shutdown_executors: HashSet<String>,
    pub(crate) remote_callback_lists: HashMap<String, RemoteCallbackListEntry>,
    pub(crate) component_enabled_settings: HashMap<String, i32>,
}

#[derive(Debug, Clone)]
pub(crate) struct RegisteredReceiver {
    pub(crate) receiver_key: String,
    pub(crate) receiver: DexValue,
    pub(crate) filter_key: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct InstallerSession {
    pub(crate) staged_guest_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RemoteCallbackListEntry {
    pub(crate) callbacks: Vec<(String, DexValue, DexValue)>,
    pub(crate) active_broadcast: Option<Vec<(DexValue, DexValue)>>,
    pub(crate) killed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PendingIntentKey {
    pub(crate) target_type: &'static str,
    pub(crate) request_code: i32,
    pub(crate) action: Option<String>,
    pub(crate) component: Option<String>,
    pub(crate) data: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingIntentRecord {
    pub(crate) instance: DexValue,
    pub(crate) intent: DexValue,
    pub(crate) flags: i32,
    pub(crate) options: Option<DexValue>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) enum RemoteViewAction {
    SetTextViewText(i32, DexValue),
    SetChronometer(i32, i64, DexValue, bool),
    SetImageViewResource(i32, i32),
    SetImageViewBitmap(i32, DexValue),
    SetOnClickPendingIntent(i32, DexValue),
    SetViewVisibility(i32, i32),
    SetTextColor(i32, i32),
    SetContentDescription(i32, DexValue),
    SetInt(i32, String, i32),
    SetBoolean(i32, String, bool),
    SetString(i32, String, DexValue),
    SetCharSequence(i32, String, DexValue),
}

#[derive(Debug, Clone)]
pub(crate) struct RuntimeService {
    pub(crate) instance: DexValue,
    pub(crate) binder: Option<DexValue>,
    pub(crate) started: bool,
    pub(crate) last_start_id: Option<i32>,
}

impl AppState {
    pub(crate) fn new() -> Self {
        Self {
            activity_stack: Vec::new(),
            finished_object_ranges: Vec::new(),
            activity_receiver: None,
            application_instance: None,
            activity_lifecycle_callbacks: HashMap::new(),
            component_callbacks: HashMap::new(),
            intent_filter_actions: HashMap::new(),
            intent_filter_data_schemes: HashMap::new(),
            registered_receivers: Vec::new(),
            installer_sessions: HashMap::new(),
            session_installed_packages: Vec::new(),
            next_installer_session_id: 1,
            system_properties: HashMap::new(),
            fragment_managers: HashMap::new(),
            open_fragment_transactions: HashMap::new(),
            content_layouts: Vec::new(),
            inflated_layouts: Vec::new(),
            dialog_content_layouts: Vec::new(),
            decor_action_bar: None,
            action_bar_title: None,
            action_bar_nav_icon: None,
            action_bar_nav_click: None,
            action_bar_overflow_open: false,
            action_bar_present: false,
            action_bar_home_as_up: false,
            options_menu: Vec::new(),
            menus: HashMap::new(),
            active_menu_overlays: Vec::new(),
            active_dialog_overlays: Vec::new(),
            inflated_preferences: Vec::new(),
            host_actions: Vec::new(),
            services: HashMap::new(),
            service_bindings: Vec::new(),
            package_vms: HashMap::new(),
            remote_service_bindings: Vec::new(),
            next_service_start_id: 1,
            notification_channels: HashMap::new(),
            notifications: HashMap::new(),
            pending_intents: HashMap::new(),
            remote_views_actions: HashMap::new(),
            executor_workers: HashMap::new(),
            busy_executor_workers: HashSet::new(),
            shutdown_executors: HashSet::new(),
            remote_callback_lists: HashMap::new(),
            component_enabled_settings: HashMap::new(),
        }
    }
}

// cite: frameworks-base Fragment.java#INITIALIZING, CREATED, ACTIVITY_CREATED, STOPPED, STARTED, RESUMED
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum FragmentState {
    #[default]
    Initializing = 0,
    Created = 1,
    ActivityCreated = 2,
    Stopped = 3,
    Started = 4,
    Resumed = 5,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ManagedFragment {
    pub(crate) key: String,
    pub(crate) value: DexValue,
    pub(crate) state: FragmentState,
    pub(crate) added: bool,
    pub(crate) container_id: Option<i32>,
    pub(crate) tag: Option<String>,
    pub(crate) view: Option<DexValue>,
    pub(crate) replace_container: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FragmentOp {
    Add {
        container_id: Option<i32>,
        fragment: DexValue,
        tag: Option<String>,
    },
    Replace {
        container_id: Option<i32>,
        fragment: DexValue,
        tag: Option<String>,
    },
    Remove {
        fragment: DexValue,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FragmentTransactionDraft {
    pub(crate) manager_key: String,
    pub(crate) ops: Vec<FragmentOp>,
    pub(crate) back_stack_name: Option<Option<String>>,
    pub(crate) committed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FragmentTransactionRecord {
    pub(crate) ops: Vec<FragmentOp>,
    pub(crate) back_stack_name: Option<Option<String>>,
    pub(crate) back_stack_id: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PendingFragmentAction {
    Commit(FragmentTransactionRecord),
    PopBackStack {
        name: Option<String>,
        id: Option<i32>,
        flags: i32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FragmentBackStackOpUndo {
    pub(crate) added_fragment_key: Option<String>,
    pub(crate) container_id: Option<i32>,
    pub(crate) removed_fragment_keys: Vec<String>,
    pub(crate) previous_children: Vec<DexValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FragmentBackStackEntry {
    pub(crate) id: i32,
    pub(crate) name: Option<String>,
    pub(crate) ops: Vec<FragmentBackStackOpUndo>,
}

// cite: frameworks-base FragmentManager.java#mCurState, mAdded, mPendingActions, mBackStack
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct FragmentManagerState {
    pub(crate) cur_state: FragmentState,
    pub(crate) fragments: Vec<ManagedFragment>,
    pub(crate) pending_actions: VecDeque<PendingFragmentAction>,
    pub(crate) back_stack: Vec<FragmentBackStackEntry>,
    pub(crate) back_stack_listeners: Vec<DexValue>,
    pub(crate) next_back_stack_id: i32,
    pub(crate) executing_actions: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeMenu {
    pub(crate) resource_id: i32,
    pub(crate) items: Vec<RuntimeMenuItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeMenuItem {
    pub(crate) item_id: i32,
    pub(crate) title: String,
    pub(crate) enabled: bool,
    pub(crate) visible: bool,
    pub(crate) on_click: Option<String>,
    pub(crate) icon_resource: Option<i32>,
    pub(crate) show_as_action: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InflatedPreference {
    pub(crate) key: Option<String>,
    pub(crate) title: String,
    pub(crate) summary: Option<String>,
    pub(crate) icon_resource_id: Option<u32>,
    pub(crate) class_descriptor: String,
    pub(crate) kind: DexPreferenceKind,
    pub(crate) depth: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuntimeMenuOverlay {
    pub(crate) popup_key: String,
    pub(crate) anchor_view_id: Option<i32>,
    pub(crate) list_view: DexValue,
    pub(crate) items: Vec<RuntimeMenuOverlayItem>,
    pub(crate) menu_item_click_listener: Option<DexValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeMenuOverlayItem {
    pub(crate) item_id: i32,
    pub(crate) title: String,
    pub(crate) enabled: bool,
    pub(crate) position: i32,
    pub(crate) on_click: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuntimeDialogOverlay {
    pub(crate) dialog_key: String,
    pub(crate) title: Option<String>,
    pub(crate) content_layouts: Vec<i32>,
    pub(crate) items: Vec<RuntimeDialogItem>,
    pub(crate) buttons: Vec<RuntimeDialogButton>,
    pub(crate) input_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuntimeDialogItem {
    pub(crate) text: String,
    pub(crate) enabled: bool,
    pub(crate) selected: bool,
    pub(crate) action: RuntimeDialogItemAction,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RuntimeDialogItemAction {
    None,
    ListPreferenceValue {
        preference_key: String,
        value: String,
    },
    DialogInterfaceClick {
        dialog: DexValue,
        listener: DexValue,
        which: i32,
    },
    SpinnerSelection {
        spinner: DexValue,
        position: i32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuntimeDialogButton {
    pub(crate) text: String,
    pub(crate) enabled: bool,
    pub(crate) action: RuntimeDialogButtonAction,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RuntimeDialogButtonAction {
    Dismiss,
    CommitEditTextPreference {
        preference_key: String,
    },
    DialogInterfaceClick {
        dialog: DexValue,
        listener: DexValue,
        which: i32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuntimeActivity {
    pub(crate) class_descriptor: String,
    pub(crate) receiver: DexValue,
    pub(crate) method_signature: String,
    pub(crate) result: String,
    pub(crate) object_start: u64,
    pub(crate) content_layout_start: usize,
    pub(crate) inflated_layout_start: usize,
    pub(crate) initial_inflated_layout_end: usize,
    pub(crate) dialog_content_layout_start: usize,
    pub(crate) runtime_view_root_start: usize,
    pub(crate) layout_managed_view_start: usize,
    pub(crate) view_lookup_start: usize,
    pub(crate) saved_chrome: Option<SavedActivityChrome>,
    pub(crate) result_target: Option<(DexValue, i32)>,
    pub(crate) result_code: i32,
    pub(crate) result_intent: Option<DexValue>,
    // cite: frameworks-base ActivityThread.java#performLaunchActivity
    pub(crate) adapter_rows_snapshot: HashMap<i32, DexAdapterRows>,
    pub(crate) adapter_item_clicks_snapshot: HashMap<i32, AdapterItemClick>,
    pub(crate) content_view_children_snapshot: Vec<DexValue>,
    pub(crate) fragment_state: FragmentState,
    pub(crate) fragment_manager: Option<DexValue>,
    pub(crate) support_fragment_manager: Option<DexValue>,
    pub(crate) attached_fragment_managers: Vec<String>,
    pub(crate) needs_recreate: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SavedActivityChrome {
    pub(crate) action_bar_title: Option<String>,
    pub(crate) action_bar_nav_icon: Option<i32>,
    pub(crate) action_bar_nav_click: Option<DexValue>,
    pub(crate) action_bar_present: bool,
    pub(crate) action_bar_home_as_up: bool,
    pub(crate) options_menu: Vec<RuntimeMenuItem>,
    pub(crate) inflated_preferences: Vec<InflatedPreference>,
}
