use std::sync::Arc;

use crate::activity_runtime::{
    settle_runtime_view_frames_extended, ActivityRuntimeWorker, LayoutRegistrationBatch,
};
use crate::android_framework;
use crate::apk::CachedApk;
use crate::dex_run;
use crate::error::{FenestraError, Result};
use crate::framework::android::service::dreams::DREAM_ACTIVITY;
use crate::host_bridge;
use crate::host_window;
use crate::input::{HostInputEvent, InputKey};
use crate::layout_render;
use crate::render_metrics;
use crate::trace;

use super::diagnostics::view_snapshot_detail_lines;

pub(super) struct ActivityHostContext {
    pub(super) activity_runtime: ActivityRuntimeWorker,
    pub(super) apk: Arc<CachedApk>,
    pub(super) package_name: String,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) view_changed_before_input: std::cell::Cell<bool>,
    pub(super) views_were_placed: std::cell::Cell<bool>,
}

impl host_window::ActivityHostBridge for ActivityHostContext {
    fn click_view_id(&self, view_id: i32) -> Result<i32> {
        self.run_work_left_by_last_input()?;
        let handled = self.activity_runtime.click_view_id(view_id)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn long_click_view_id(&self, view_id: i32) -> Result<i32> {
        let handled = self.activity_runtime.long_click_view_id(view_id)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn click_preference(&self, preference_key: &str) -> Result<i32> {
        self.run_work_left_by_last_input()?;
        let handled = self.activity_runtime.click_preference(preference_key)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn click_touch(&self, x: u32, y: u32) -> Result<i32> {
        self.run_work_left_by_last_input()?;
        let handled = self.activity_runtime.click_touch(x, y)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn touch_hold(&self, x: u32, y: u32, hold_ms: u64) -> Result<i32> {
        let handled = self.activity_runtime.touch_hold(x, y, hold_ms)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn touch_swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<i32> {
        let handled = self
            .activity_runtime
            .touch_swipe(start, end, duration_ms, steps)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn dispatch_host_input(
        &self,
        event: HostInputEvent,
    ) -> Result<crate::input::InputDispatchOutcome> {
        if matches!(
            event,
            HostInputEvent::PointerDown { .. } | HostInputEvent::KeyDown { .. }
        ) {
            self.run_work_left_by_last_input()?;
        }
        let outcome = self.activity_runtime.dispatch_host_input(event)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(outcome)
    }

    fn focus_view(&self, view_id: i32) -> Result<i32> {
        let handled = self.activity_runtime.focus_view(view_id)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn key_input(&self, characters: &str, key: InputKey) -> Result<i32> {
        self.run_work_left_by_last_input()?;
        let handled = self.activity_runtime.key_input(characters, key)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn click_dialog_button(&self, dialog_index: usize, button_index: usize) -> Result<i32> {
        self.run_work_left_by_last_input()?;
        let handled = self
            .activity_runtime
            .click_dialog_button(dialog_index, button_index)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn click_dialog_item(&self, dialog_index: usize, item_index: usize) -> Result<i32> {
        self.run_work_left_by_last_input()?;
        let handled = self
            .activity_runtime
            .click_dialog_item(dialog_index, item_index)?;
        run_pending_activity_host_actions(&self.activity_runtime)?;
        Ok(handled)
    }

    fn read_surface(&self) -> Result<host_window::ActivitySurfaceState> {
        // cite: frameworks-base ViewRootImpl.java#scheduleTraversals, doTraversal
        self.build_surface()
    }

    fn set_frame_interval(&self, frame_interval_nanos: i64) -> Result<()> {
        self.activity_runtime
            .set_frame_interval_nanos(frame_interval_nanos)
    }

    fn drive_frame(&self, skipped_intervals: i64) -> Result<host_window::FrameDriveOutcome> {
        self.activity_runtime
            .advance_frame_clock(skipped_intervals)?;

        let jank = trace::enabled("jank");
        let frame_start = (jank || render_metrics::enabled()).then(std::time::Instant::now);

        let settle_start = jank.then(std::time::Instant::now);
        let view_changed = self.settle_frame()? | self.view_changed_before_input.take();
        let settle_nanos = settle_start.map(|start| start.elapsed().as_nanos() as i64);

        let frame_status = self.activity_runtime.finish_driven_frame_status()?;
        let next_wake_delay_millis = frame_status.next_wake_delay_millis;

        let surface_start = jank.then(std::time::Instant::now);
        let surface = if view_changed && !frame_status.session_finished {
            Some(self.build_surface()?)
        } else {
            None
        };
        let surface_nanos = surface_start.map(|start| start.elapsed().as_nanos() as i64);
        let views_were_placed = self.views_were_placed.take();
        let wants_more_frames = frame_status.wants_more_frames || views_were_placed;
        let main_thread_idle = frame_status.main_thread_idle && !views_were_placed;

        if let Some(frame_start) = frame_start {
            let total = frame_start.elapsed().as_nanos() as i64;
            let frame_janked =
                (view_changed && total > FRAME_BUDGET_NANOS) || skipped_intervals > 0;
            render_metrics::record_frame(
                Some(frame_start),
                skipped_intervals,
                view_changed,
                frame_janked,
            );
            if frame_janked {
                let over = total as f64 / FRAME_BUDGET_NANOS as f64;
                if jank {
                    trace::event(
                        "jank",
                        format!(
                            "frame {:.2}ms ({over:.1}x budget) settle={:.2}ms surface={:.2}ms \
                         dropped_before={skipped_intervals}",
                            total as f64 / 1_000_000.0,
                            settle_nanos.unwrap_or(0) as f64 / 1_000_000.0,
                            surface_nanos.unwrap_or(0) as f64 / 1_000_000.0,
                        ),
                    );
                }
            }
        }

        Ok(host_window::FrameDriveOutcome {
            surface,
            wants_more_frames,
            main_thread_idle,
            next_wake_delay_millis,
            session_finished: frame_status.session_finished,
        })
    }
}

impl ActivityHostContext {
    // cite: frameworks-base Looper.java#loop
    fn run_work_left_by_last_input(&self) -> Result<()> {
        let pump = self
            .activity_runtime
            .pump_ui_thread(self.width, self.height, None, None)?;
        if pump.view_snapshot_changed {
            self.view_changed_before_input.set(true);
        }
        Ok(())
    }

    fn settle_frame(&self) -> Result<bool> {
        let _span = trace::span("ui", "refresh runtime view frames");
        let view_changed =
            settle_runtime_view_frames_extended(&self.activity_runtime, self.width, self.height)?;
        self.activity_runtime.dispatch_view_tree_draw_listeners()?;
        Ok(view_changed)
    }

    fn build_surface(&self) -> Result<host_window::ActivitySurfaceState> {
        let render_metric_start = render_metrics::start_timing();
        let _span = trace::span("render", "refresh activity surface");
        let surface_snapshot = {
            let _span = trace::span("runtime", "read refreshed activity snapshot");
            self.activity_runtime.surface_snapshot()?
        };
        let (_activity_start, layout_summary, surface) = project_activity_surface_inner(
            &self.activity_runtime,
            &self.apk,
            &self.package_name,
            self.width,
            self.height,
            surface_snapshot,
            true,
        )?;
        if self
            .activity_runtime
            .place_views(layout_summary.placed_views)?
        {
            self.views_were_placed.set(true);
        }
        render_metrics::record_surface_read_elapsed(render_metric_start);

        Ok(surface)
    }
}

pub(super) fn run_pending_activity_host_actions(
    activity_runtime: &ActivityRuntimeWorker,
) -> Result<()> {
    let actions = activity_runtime.take_host_actions()?;

    host_bridge::run_host_actions(&actions)
}

const FRAME_BUDGET_NANOS: i64 = 16_666_666;

pub(super) fn project_activity_surface(
    activity_runtime: &ActivityRuntimeWorker,
    apk: &CachedApk,
    package_name: &str,
    window_width: u32,
    window_height: u32,
    surface_snapshot: crate::activity_runtime::ActivitySurfaceSnapshot,
) -> Result<(
    dex_run::DexActivityStart,
    layout_render::LayoutRenderSummary,
    host_window::ActivitySurfaceState,
)> {
    project_activity_surface_inner(
        activity_runtime,
        apk,
        package_name,
        window_width,
        window_height,
        surface_snapshot,
        false,
    )
}

fn project_activity_surface_inner(
    activity_runtime: &ActivityRuntimeWorker,
    apk: &CachedApk,
    package_name: &str,
    window_width: u32,
    window_height: u32,
    surface_snapshot: crate::activity_runtime::ActivitySurfaceSnapshot,
    consume_canvas_frames: bool,
) -> Result<(
    dex_run::DexActivityStart,
    layout_render::LayoutRenderSummary,
    host_window::ActivitySurfaceState,
)> {
    let mut activity_start = surface_snapshot.activity_start;
    let dialog_content_layouts = surface_snapshot.dialog_content_layouts;
    let preference_snapshot = surface_snapshot.preference_snapshot;
    let dialog_overlays = &activity_start.view_snapshot.dialog_overlays;
    let activity_view_snapshot = activity_snapshot_without_dialog_layouts_cow(
        &activity_start.view_snapshot,
        dialog_overlays,
        &dialog_content_layouts,
    );
    let floating_panel =
        floating_activity_panel(apk, &activity_view_snapshot, window_width, window_height);
    let (layout_width, layout_height) = match floating_panel {
        Some(panel) => (panel.width, panel.height),
        None => (window_width, window_height),
    };
    let action_bar = if floating_panel.is_some() {
        None
    } else {
        build_activity_action_bar(apk, &activity_view_snapshot)?
    };
    // cite: frameworks-base PhoneWindow.java#generateLayout
    let content_height = if action_bar.as_ref().is_some_and(|bar| bar.is_decor) {
        layout_height.saturating_sub(host_window::ACTION_BAR_HEIGHT)
    } else {
        layout_height
    };

    let layout_summary = {
        let _span = trace::span("render", "summarize refreshed activity layouts");
        layout_render::summarize_activity_layouts(
            apk,
            &activity_view_snapshot,
            layout_width,
            content_height,
        )?
    };
    let mut text_elements = activity_text_elements(&layout_summary, layout_width, content_height);
    refresh_activity_text_elements(activity_runtime, &mut text_elements)?;
    apply_activity_image_resources(apk, &activity_view_snapshot, &mut text_elements)?;
    apply_activity_text_cursors(&activity_view_snapshot, &mut text_elements);
    expand_scrollable_text_elements(
        &mut text_elements,
        &layout_summary.scrollable_view_ids,
        content_height,
    );
    let activity_theme = layout_render::layout_theme_from_snapshot(&activity_view_snapshot);
    append_preference_text_elements(
        &mut text_elements,
        &preference_snapshot,
        Some(apk),
        &activity_theme,
        layout_width,
        content_height,
    )?;
    append_runtime_view_root_elements(
        &mut text_elements,
        &activity_view_snapshot,
        layout_width,
        content_height,
    );
    let dialogs = activity_dialog_overlays(
        apk,
        &activity_start.view_snapshot,
        dialog_overlays,
        layout_width,
        layout_height,
    )?;

    if action_bar.as_ref().is_some_and(|bar| bar.is_decor) {
        inset_elements_below_action_bar(
            &mut text_elements,
            host_window::ACTION_BAR_HEIGHT,
            layout_height,
        );
    }

    let mut overlays = activity_start
        .view_snapshot
        .activity_overlays
        .iter()
        .cloned()
        .map(activity_overlay)
        .collect::<Vec<_>>();
    if let Some(overflow) =
        action_bar_overflow_overlay(&activity_view_snapshot, action_bar.as_ref())
    {
        overlays.push(overflow);
    }

    if let Some(panel) = floating_panel {
        offset_elements_into_panel(&mut text_elements, panel);
        offset_overlays_into_panel(&mut overlays, panel);
    }

    // cite: frameworks-base ActivityTaskManagerService.java#startDreamActivity
    // cite: frameworks-base themes.xml#Theme.Dream, windowBackground
    let window_background = if activity_start.class_descriptor == DREAM_ACTIVITY {
        Some(0xff00_0000)
    } else {
        activity_window_background_color(apk, &activity_view_snapshot)
    };
    drop(activity_view_snapshot);
    let message = active_activity_message(package_name, &activity_start, &layout_summary);
    let runtime_canvas_frame_keys = activity_start
        .view_snapshot
        .runtime_canvas_frames
        .iter()
        .map(|f| f.root_view_key.clone())
        .collect::<Vec<_>>();
    let window_layers = project_window_layers(
        &activity_start.view_snapshot.windows,
        &runtime_canvas_frame_keys,
        !dialogs.is_empty(),
    );
    let runtime_canvas_frames = if consume_canvas_frames {
        take_activity_runtime_canvas_frames(&mut activity_start.view_snapshot, &text_elements)
    } else {
        activity_runtime_canvas_frames(&activity_start.view_snapshot, &text_elements)
    };
    let surface = host_window::ActivitySurfaceState {
        message,
        text_elements,
        runtime_canvas_frames,
        overlays,
        dialogs,
        window_layers,
        action_bar,
        floating_panel,
        window_background,
        resource_id_names: apk.resource_id_names()?,
    };

    Ok((activity_start, layout_summary, surface))
}

fn project_window_layers(
    windows: &[crate::framework::model::DexWindowSnapshot],
    runtime_canvas_frame_keys: &[String],
    has_xml_dialog_overlays: bool,
) -> Vec<crate::ui::ActivityWindowLayer> {
    use crate::framework::model::DexWindowKind;
    use crate::ui::{
        ActivityRect, ActivityWindowLayer, ActivityWindowLayerContent, ActivityWindowLayerKind,
    };

    windows
        .iter()
        .map(|window| {
            let kind = match window.kind {
                DexWindowKind::Activity => ActivityWindowLayerKind::Activity,
                DexWindowKind::Dialog => ActivityWindowLayerKind::Dialog,
                DexWindowKind::Popup => ActivityWindowLayerKind::Popup,
                DexWindowKind::Toast => ActivityWindowLayerKind::Toast,
                DexWindowKind::ApplicationSubPanel => ActivityWindowLayerKind::SubPanel,
                DexWindowKind::ApplicationOverlay => ActivityWindowLayerKind::Overlay,
            };
            let content = if let Some(text) = &window.toast_text {
                ActivityWindowLayerContent::Toast { text: text.clone() }
            } else if let Some(root_key) = &window.root_view_key {
                runtime_canvas_frame_keys
                    .iter()
                    .position(|k| k == root_key)
                    .map(
                        |frame_index| ActivityWindowLayerContent::RuntimeCanvasFrame {
                            frame_index,
                        },
                    )
                    .unwrap_or(ActivityWindowLayerContent::None)
            } else {
                ActivityWindowLayerContent::None
            };
            let focusable = (window.flags & crate::window_manager::FLAG_NOT_FOCUSABLE) == 0;
            let touchable = (window.flags & crate::window_manager::FLAG_NOT_TOUCHABLE) == 0;
            let modal =
                focusable && (window.flags & crate::window_manager::FLAG_NOT_TOUCH_MODAL) == 0;
            let draws_own_scrim =
                !(kind == ActivityWindowLayerKind::Dialog && has_xml_dialog_overlays);
            ActivityWindowLayer {
                window_id: window.id,
                kind,
                frame: ActivityRect {
                    x: u32::try_from(window.frame.x.max(0)).unwrap_or(0),
                    y: u32::try_from(window.frame.y.max(0)).unwrap_or(0),
                    width: window.frame.width,
                    height: window.frame.height,
                },
                dim_amount: window.dim_amount,
                alpha: window.alpha,
                focusable,
                touchable,
                modal,
                draws_own_scrim,
                content,
            }
        })
        .collect()
}

fn floating_activity_panel(
    apk: &CachedApk,
    snapshot: &dex_run::DexViewSnapshot,
    window_width: u32,
    window_height: u32,
) -> Option<host_window::ActivityRect> {
    if !layout_render::activity_is_floating(apk, snapshot) {
        return None;
    }

    let horizontal_margin = 24.min(window_width / 8);
    let vertical_margin = 72.min(window_height / 6);
    Some(host_window::ActivityRect {
        x: horizontal_margin,
        y: vertical_margin,
        width: window_width.saturating_sub(horizontal_margin * 2).max(1),
        height: window_height.saturating_sub(vertical_margin * 2).max(1),
    })
}

fn offset_elements_into_panel(
    elements: &mut [host_window::ActivityTextElement],
    panel: host_window::ActivityRect,
) {
    let offset_y = i32::try_from(panel.y).unwrap_or(i32::MAX);
    for element in elements {
        element.x = element.x.saturating_add_unsigned(panel.x);
        element.y = element.y.saturating_add(offset_y);
        for clip in [&mut element.clip, &mut element.parent_clip]
            .into_iter()
            .flatten()
        {
            clip.x = clip.x.saturating_add(panel.x);
            clip.y = clip.y.saturating_add(panel.y);
        }
    }
}

fn offset_overlays_into_panel(
    overlays: &mut [host_window::ActivityOverlay],
    _panel: host_window::ActivityRect,
) {
    let _ = overlays;
}

fn activity_snapshot_without_dialog_layouts_cow<'a>(
    snapshot: &'a dex_run::DexViewSnapshot,
    dialogs: &[dex_run::DexDialogOverlay],
    dialog_content_layouts: &[i32],
) -> std::borrow::Cow<'a, dex_run::DexViewSnapshot> {
    if dialogs
        .iter()
        .all(|dialog| dialog.content_layouts.is_empty())
        && dialog_content_layouts.is_empty()
    {
        return std::borrow::Cow::Borrowed(snapshot);
    }
    std::borrow::Cow::Owned(activity_snapshot_without_dialog_layouts(
        snapshot,
        dialogs,
        dialog_content_layouts,
    ))
}

pub(super) fn activity_snapshot_without_dialog_layouts(
    snapshot: &dex_run::DexViewSnapshot,
    dialogs: &[dex_run::DexDialogOverlay],
    dialog_content_layouts: &[i32],
) -> dex_run::DexViewSnapshot {
    let mut dialog_layouts = dialogs
        .iter()
        .flat_map(|dialog| dialog.content_layouts.iter().copied())
        .collect::<std::collections::BTreeSet<_>>();
    dialog_layouts.extend(dialog_content_layouts.iter().copied());

    if dialog_layouts.is_empty() {
        return snapshot.clone();
    }

    let mut filtered = snapshot.clone();
    filtered
        .content_layouts
        .retain(|layout_id| !dialog_layouts.contains(layout_id));
    filtered
        .inflated_layouts
        .retain(|layout_id| !dialog_layouts.contains(layout_id));
    filtered
}

pub(super) fn activity_overlay(
    overlay: dex_run::DexActivityOverlay,
) -> host_window::ActivityOverlay {
    host_window::ActivityOverlay {
        anchor_view_id: overlay.anchor_view_id,
        items: overlay
            .items
            .into_iter()
            .map(|item| host_window::ActivityOverlayItem {
                item_id: item.item_id,
                text: item.text,
                enabled: item.enabled,
                check_mark: item.check_mark.map(menu_check_mark),
            })
            .collect(),
    }
}

fn menu_check_mark(mark: dex_run::DexMenuCheckMark) -> crate::ui::ActivityMenuCheckMark {
    crate::ui::ActivityMenuCheckMark {
        is_exclusive: mark.is_exclusive,
        checked: mark.checked,
    }
}

pub(super) fn activity_dialog_overlays(
    apk: &CachedApk,
    activity_snapshot: &dex_run::DexViewSnapshot,
    dialogs: &[dex_run::DexDialogOverlay],
    window_width: u32,
    window_height: u32,
) -> Result<Vec<host_window::ActivityDialogOverlay>> {
    let content_width = crate::ui::activity_dialog_content_width(window_width);
    let content_height = window_height.saturating_sub(260).max(120);
    let mut overlays = Vec::new();

    for dialog in dialogs {
        let fields = dialog
            .view_fields
            .clone()
            .unwrap_or_else(|| dex_run::DexViewFields {
                texts: activity_snapshot.view_texts.clone(),
                images: activity_snapshot.view_images.clone(),
                visibilities: activity_snapshot.view_visibilities.clone(),
                enabled_states: activity_snapshot.view_enabled_states.clone(),
                checked_states: activity_snapshot.view_checked_states.clone(),
                click_listeners: activity_snapshot.click_listeners.clone(),
                container_layouts: activity_snapshot.container_layouts.clone(),
            });
        let dialog_snapshot = dex_run::DexViewSnapshot {
            content_layouts: dialog.content_layouts.clone(),
            inflated_layouts: Vec::new(),
            theme_styles: activity_snapshot.theme_styles.clone(),
            resource_sdk_version: activity_snapshot.resource_sdk_version,
            resource_ui_mode: activity_snapshot.resource_ui_mode,
            resource_display_width: activity_snapshot.resource_display_width,
            resource_display_height: activity_snapshot.resource_display_height,
            runtime_view_roots: Vec::new(),
            runtime_canvas_frames: Vec::new(),
            view_lookup_ids: Vec::new(),
            view_texts: fields.texts,
            view_text_cursors: activity_snapshot.view_text_cursors.clone(),
            view_images: fields.images,
            view_visibilities: fields.visibilities,
            transparent_view_ids: activity_snapshot.transparent_view_ids.clone(),
            view_ids_to_place: Vec::new(),
            app_placed_children: Vec::new(),
            surface_view_ids: Vec::new(),
            // cite: frameworks-base AlertController.java#setupCustomContent
            // cite: frameworks-base PhoneWindow.java#generateLayout, mIsFloating
            window_wraps_content: true,
            view_enabled_states: fields.enabled_states,
            view_checked_states: fields.checked_states,
            click_listeners: fields.click_listeners,
            declared_on_click_handlers: activity_snapshot.declared_on_click_handlers.clone(),
            adapter_rows: activity_snapshot.adapter_rows.clone(),
            dynamic_children: activity_snapshot.dynamic_children.clone(),
            container_layouts: fields.container_layouts,
            activity_overlays: Vec::new(),
            dialog_overlays: Vec::new(),
            windows: Vec::new(),
            action_bar_title: None,
            action_bar_nav_icon: None,
            action_bar_overflow_open: false,
            action_bar_present: false,
            action_bar_home_as_up: false,
            options_menu: Vec::new(),
        };
        let summary = layout_render::summarize_activity_layouts(
            apk,
            &dialog_snapshot,
            content_width,
            content_height,
        )?;
        let mut text_elements = activity_text_elements(&summary, content_width, content_height);
        apply_activity_image_resources(apk, &dialog_snapshot, &mut text_elements)?;
        apply_activity_text_cursors(&dialog_snapshot, &mut text_elements);
        if let Some(message) = &dialog.message {
            put_message_above(message, content_width, &mut text_elements);
        }

        overlays.push(host_window::ActivityDialogOverlay {
            title: dialog.title.clone(),
            content_layouts: dialog.content_layouts.clone(),
            text_elements,
            items: dialog
                .items
                .iter()
                .map(|item| host_window::ActivityDialogItem {
                    text: item.text.clone(),
                    enabled: item.enabled,
                    selected: item.selected,
                })
                .collect(),
            item_scroll_offset: 0,
            buttons: dialog
                .buttons
                .iter()
                .map(|button| host_window::ActivityDialogButton {
                    text: button.text.clone(),
                    enabled: button.enabled,
                })
                .collect(),
        });
    }

    Ok(overlays)
}

// cite: frameworks-base alert_dialog_material.xml#contentPanel, scrollView, message, customPanel
// cite: frameworks-base styles_material.xml#TextAppearance.Material.Subhead
// cite: frameworks-base dimens_material.xml#text_size_subhead_material
fn put_message_above(
    message: &str,
    width: u32,
    elements: &mut Vec<host_window::ActivityTextElement>,
) {
    const TEXT_SIZE: u32 = 16;
    let height = crate::skia_renderer::measure_label_text_height(message, width, TEXT_SIZE as f32);
    for element in elements.iter_mut() {
        *element = crate::ui::offset_dialog_element(element, 0, height);
    }
    elements.insert(
        0,
        host_window::ActivityTextElement {
            text: message.to_owned(),
            kind: host_window::ActivityTextKind::Label,
            view_id: None,
            preference_key: None,
            accessory: None,
            image: None,
            text_size: Some(TEXT_SIZE),
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
            alignment: host_window::ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x: 0,
            y: 0,
            width,
            height,
            parent_clip: None,
            clip: Some(host_window::ActivityRect {
                x: 0,
                y: 0,
                width,
                height,
            }),
        },
    );
}

pub(super) fn expand_scrollable_text_elements(
    elements: &mut [host_window::ActivityTextElement],
    scrollable_view_ids: &std::collections::BTreeSet<u32>,
    window_height: u32,
) {
    if scrollable_view_ids.is_empty() {
        return;
    }

    for element in elements.iter_mut() {
        if element.kind != host_window::ActivityTextKind::Label
            || element.clip.is_some()
            || element.text.trim().is_empty()
        {
            continue;
        }
        let Some(view_id) = element.view_id.and_then(|id| u32::try_from(id).ok()) else {
            continue;
        };
        if !scrollable_view_ids.contains(&view_id) {
            continue;
        }

        let content_height = crate::skia_renderer::measure_label_text_height(
            &element.text,
            element.width,
            crate::skia_renderer::SCROLLABLE_TEXT_FONT_SIZE,
        );
        let top = u32::try_from(element.y.max(0)).unwrap_or(0);
        let viewport_height = window_height.saturating_sub(top);
        if content_height <= viewport_height {
            continue;
        }

        element.height = content_height;
        element.clip = Some(host_window::ActivityRect {
            x: element.x.max(0).unsigned_abs(),
            y: top,
            width: element.width,
            height: viewport_height,
        });
    }
}

pub(super) fn refresh_activity_text_elements(
    activity_runtime: &ActivityRuntimeWorker,
    elements: &mut [host_window::ActivityTextElement],
) -> Result<()> {
    let mut element_indices = Vec::new();
    let mut view_ids = Vec::new();
    for (index, element) in elements.iter().enumerate() {
        if let Some(view_id) = element.view_id {
            element_indices.push(index);
            view_ids.push(view_id);
        }
    }
    if view_ids.is_empty() {
        return Ok(());
    }

    let texts = activity_runtime.view_texts(view_ids)?;
    for (index, text) in element_indices.into_iter().zip(texts) {
        if let Some(text) = text {
            elements[index].text = text;
        }
    }

    Ok(())
}

pub(super) fn apply_activity_image_resources(
    apk: &CachedApk,
    snapshot: &dex_run::DexViewSnapshot,
    elements: &mut [host_window::ActivityTextElement],
) -> Result<()> {
    let theme = layout_render::layout_theme_from_snapshot(snapshot);
    for image in &snapshot.view_images {
        let drawable =
            layout_render::load_drawable_resource(apk, image.drawable_resource_id, &theme)?;
        let Some(element) = elements
            .iter_mut()
            .find(|element| element.view_id == Some(image.view_id))
        else {
            continue;
        };

        element.text.clear();
        element.image = Some(activity_image(&drawable, 0));
    }

    Ok(())
}

pub(super) fn apply_activity_text_cursors(
    snapshot: &dex_run::DexViewSnapshot,
    elements: &mut [host_window::ActivityTextElement],
) {
    for cursor in &snapshot.view_text_cursors {
        let Some(element) = elements
            .iter_mut()
            .find(|element| element.view_id == Some(cursor.view_id) && element.editable)
        else {
            continue;
        };

        element.cursor = Some(host_window::ActivityTextCursor {
            selection_start: cursor.selection_start,
            selection_end: cursor.selection_end,
            visible: cursor.cursor_visible,
        });
    }
}

pub(super) fn active_activity_message(
    package_name: &str,
    activity_start: &dex_run::DexActivityStart,
    summary: &layout_render::LayoutRenderSummary,
) -> String {
    let mut lines = vec![
        package_name.to_owned(),
        activity_start.class_descriptor.clone(),
        "managed onCreate completed".to_owned(),
    ];
    lines.extend(view_snapshot_detail_lines(&activity_start.view_snapshot));
    lines.extend(summary.lines.clone());
    lines.join("\n")
}

pub(super) fn register_layout_state(
    activity_runtime: &ActivityRuntimeWorker,
    summary: &layout_render::LayoutRenderSummary,
) -> Result<()> {
    let mut texts = Vec::new();
    let mut on_click_handlers = Vec::new();
    for element in &summary.text_elements {
        let Some(view_id) = activity_view_id(element.view_id) else {
            continue;
        };
        // cite: frameworks-base TextView.java#getText
        if !element.text.is_empty() {
            texts.push((view_id, element.text.clone()));
        }
        if let Some(method_name) = &element.on_click {
            on_click_handlers.push((view_id, method_name.clone()));
        }
    }

    let mut visibilities = Vec::with_capacity(summary.view_visibilities.len());
    for visibility in &summary.view_visibilities {
        let view_id = i32::try_from(visibility.view_id).map_err(|error| {
            FenestraError::with_source(
                format!(
                    "layout view visibility ID does not fit Android int\nview id: {}",
                    visibility.view_id
                ),
                error,
            )
        })?;
        visibilities.push((view_id, visibility.visibility));
    }

    activity_runtime.register_layout_state(LayoutRegistrationBatch {
        texts,
        visibilities,
        on_click_handlers,
    })
}

pub(super) fn activity_text_elements(
    summary: &layout_render::LayoutRenderSummary,
    window_width: u32,
    window_height: u32,
) -> Vec<host_window::ActivityTextElement> {
    let mut elements = Vec::new();
    let row_height = 34u32;
    let label_height = 26u32;
    let top_margin = 44u32;
    let side_margin = 24u32;

    for source in &summary.text_elements {
        if let Some(frame) = source.frame {
            // cite: frameworks-base ViewGroup.java#FLAG_CLIP_CHILDREN, drawChild
            let visible = source
                .parent_clip
                .map_or(frame, |clip| source.clip.unwrap_or(frame).intersect(clip));
            if visible.width == 0 || visible.height == 0 {
                continue;
            }
            elements.push(host_window::ActivityTextElement {
                text: source.text.clone(),
                kind: activity_text_kind(source.kind),
                view_id: activity_view_id(source.view_id),
                preference_key: None,
                accessory: source.accessory,
                image: source
                    .drawable
                    .as_ref()
                    .map(|drawable| activity_image(drawable, source.drawable_padding)),
                text_size: source.text_size,
                text_padding_left: source.text_padding_left,
                text_padding_right: source.text_padding_right,
                text_color: source.text_color,
                background_color: source.background_color,
                background_corner_radius: source.background_corner_radius,
                background_border_color: source.background_border_color,
                background_border_width: source.background_border_width,
                elevation_px: source.elevation_px,
                alignment: activity_text_alignment(source.alignment),
                editable: source.editable,
                enabled: source.enabled,
                cursor: None,
                x: frame.x,
                y: frame.y,
                width: frame.width,
                height: frame.height,
                clip: source.clip.map(layout_frame_to_activity_rect),
                parent_clip: source.parent_clip.map(layout_frame_to_activity_rect),
            });
            continue;
        }

        let row = elements.len() as u32;
        let top_y = top_margin
            .saturating_add(row.saturating_mul(row_height))
            .saturating_add(row_height.saturating_sub(label_height));
        if top_y
            .saturating_add(label_height)
            .saturating_add(side_margin)
            > window_height
        {
            continue;
        }

        let x = side_margin + (source.depth as u32).saturating_mul(8).min(72);
        let width = window_width.saturating_sub(x + side_margin);

        if width == 0 {
            continue;
        }

        elements.push(host_window::ActivityTextElement {
            text: source.text.clone(),
            kind: activity_text_kind(source.kind),
            view_id: activity_view_id(source.view_id),
            preference_key: None,
            accessory: source.accessory,
            image: source
                .drawable
                .as_ref()
                .map(|drawable| activity_image(drawable, source.drawable_padding)),
            text_size: source.text_size,
            text_padding_left: source.text_padding_left,
            text_padding_right: source.text_padding_right,
            text_color: source.text_color,
            background_color: source.background_color,
            background_corner_radius: source.background_corner_radius,
            background_border_color: source.background_border_color,
            background_border_width: source.background_border_width,
            elevation_px: source.elevation_px,
            alignment: activity_text_alignment(source.alignment),
            editable: source.editable,
            enabled: source.enabled,
            cursor: None,
            x: x as i32,
            y: i32::try_from(top_y).unwrap_or(i32::MAX),
            width,
            height: label_height,
            parent_clip: None,
            clip: None,
        });
    }

    elements
}

pub(super) fn append_preference_text_elements(
    elements: &mut Vec<host_window::ActivityTextElement>,
    preferences: &[dex_run::DexPreferenceSnapshot],
    apk: Option<&CachedApk>,
    theme: &layout_render::LayoutTheme,
    window_width: u32,
    window_height: u32,
) -> Result<()> {
    if preferences.is_empty() {
        return Ok(());
    }

    let bottom_margin = 28;
    let mut top_y = preference_row_start_top(elements);
    let viewport = preference_row_viewport(top_y, bottom_margin, window_width, window_height);
    let mut colors = preference_row_colors(elements, window_width);
    if let Some(apk) = apk {
        let (background, text) = layout_render::theme_window_colors(apk, theme)?;
        colors.background = colors.background.or(background);
        colors.text = colors.text.or(text);
    }

    for preference in preferences {
        if preference.title.trim().is_empty() {
            continue;
        }

        let row_height = if preference.summary.is_some() { 58 } else { 42 };
        let x = 0;
        let width = window_width;
        let image = preference_row_image(apk, preference, theme, colors.text)?;

        elements.push(host_window::ActivityTextElement {
            text: preference_row_text(preference),
            kind: host_window::ActivityTextKind::ListItem,
            view_id: None,
            preference_key: preference_row_click_key(preference),
            accessory: preference_row_accessory(preference),
            image,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: colors.text,
            background_color: colors.background,
            alignment: host_window::ActivityTextAlignment::Start,
            editable: false,
            enabled: true,
            cursor: None,
            x,
            y: i32::try_from(top_y).unwrap_or(i32::MAX),
            width,
            height: row_height,
            parent_clip: None,
            clip: Some(viewport),
            background_corner_radius: 0,
            background_border_color: None,
            background_border_width: 0,
            elevation_px: 0,
        });

        top_y += row_height;
    }

    Ok(())
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct PreferenceRowColors {
    background: Option<u32>,
    text: Option<u32>,
}

fn preference_row_colors(
    elements: &[host_window::ActivityTextElement],
    window_width: u32,
) -> PreferenceRowColors {
    PreferenceRowColors {
        background: dominant_background_color(elements),
        text: foreground_text_color(elements, window_width),
    }
}

fn dominant_background_color(elements: &[host_window::ActivityTextElement]) -> Option<u32> {
    elements
        .iter()
        .filter(|element| is_projected_background_element(element))
        .filter_map(|element| {
            let color = element.background_color?;
            let area = u64::from(element.width) * u64::from(element.height);
            Some((area, color))
        })
        .max_by_key(|(area, _color)| *area)
        .map(|(_area, color)| color)
}

fn is_projected_background_element(element: &host_window::ActivityTextElement) -> bool {
    element.kind == host_window::ActivityTextKind::Label
        && element.text.is_empty()
        && element.image.is_none()
        && element.accessory.is_none()
        && element.cursor.is_none()
}

fn foreground_text_color(
    elements: &[host_window::ActivityTextElement],
    window_width: u32,
) -> Option<u32> {
    elements
        .iter()
        .filter(|element| !element.text.trim().is_empty())
        .filter_map(|element| {
            let color = element.text_color?;
            let top = u32::try_from(element.y.max(0)).unwrap_or(0);
            let left = element.x.max(0).unsigned_abs();
            let distance_from_left = left.min(window_width.saturating_sub(left));
            Some((top, distance_from_left, color))
        })
        .min_by_key(|(top, distance_from_left, _color)| (*top, *distance_from_left))
        .map(|(_top, _distance_from_left, color)| color)
}

pub(super) fn append_runtime_view_root_elements(
    elements: &mut Vec<host_window::ActivityTextElement>,
    snapshot: &dex_run::DexViewSnapshot,
    window_width: u32,
    window_height: u32,
) {
    if !elements.is_empty() {
        return;
    }

    let Some(root) = snapshot.runtime_view_roots.last() else {
        return;
    };

    elements.push(host_window::ActivityTextElement {
        text: runtime_view_root_text(root),
        kind: host_window::ActivityTextKind::RuntimeViewRoot,
        view_id: None,
        preference_key: None,
        accessory: None,
        image: None,
        text_size: None,
        text_padding_left: 0,
        text_padding_right: 0,
        text_color: None,
        background_color: None,
        alignment: host_window::ActivityTextAlignment::Start,
        editable: false,
        enabled: true,
        cursor: None,
        x: 0,
        y: 0,
        width: window_width,
        height: window_height,
        parent_clip: None,
        clip: None,
        background_corner_radius: 0,
        background_border_color: None,
        background_border_width: 0,
        elevation_px: 0,
    });
}

fn align_runtime_canvas_frame_to_layout(
    frame: &dex_run::DexRuntimeCanvasFrame,
    elements: &[host_window::ActivityTextElement],
) -> (i32, i32, u32, u32) {
    if let Some(id_str) = frame.root_view_key.rsplit("/id/").next() {
        if let Ok(view_id) = id_str.parse::<i32>() {
            if let Some(el) = elements.iter().find(|e| e.view_id == Some(view_id)) {
                return (el.x as i32, el.y as i32, el.width, el.height);
            }
        }
    }
    (frame.x, frame.y, frame.width, frame.height)
}

pub(super) fn activity_runtime_canvas_frames(
    snapshot: &dex_run::DexViewSnapshot,
    elements: &[host_window::ActivityTextElement],
) -> Vec<host_window::ActivityRuntimeCanvasFrame> {
    snapshot
        .runtime_canvas_frames
        .iter()
        .map(|frame| {
            let (x, y, width, height) = align_runtime_canvas_frame_to_layout(frame, elements);
            host_window::ActivityRuntimeCanvasFrame {
                x,
                y,
                width,
                height,
                ops: frame.ops.clone(),
            }
        })
        .collect()
}

fn take_activity_runtime_canvas_frames(
    snapshot: &mut dex_run::DexViewSnapshot,
    elements: &[host_window::ActivityTextElement],
) -> Vec<host_window::ActivityRuntimeCanvasFrame> {
    std::mem::take(&mut snapshot.runtime_canvas_frames)
        .into_iter()
        .map(|frame| {
            let (x, y, width, height) = align_runtime_canvas_frame_to_layout(&frame, elements);
            host_window::ActivityRuntimeCanvasFrame {
                x,
                y,
                width,
                height,
                ops: frame.ops,
            }
        })
        .collect()
}

pub(super) fn runtime_view_root_text(root: &dex_run::DexRuntimeViewRoot) -> String {
    format!("Runtime View root\n{}", root.class_descriptor)
}

fn layout_frame_to_activity_rect(clip: layout_render::LayoutFrame) -> host_window::ActivityRect {
    host_window::ActivityRect {
        x: clip.x.max(0).unsigned_abs(),
        y: clip.y.max(0).unsigned_abs(),
        width: layout_render::length_between(clip.x.max(0), clip.right()),
        height: layout_render::length_between(clip.y.max(0), clip.bottom()),
    }
}

pub(super) fn preference_row_viewport(
    top_y: u32,
    bottom_margin: u32,
    window_width: u32,
    window_height: u32,
) -> host_window::ActivityRect {
    host_window::ActivityRect {
        x: 0,
        y: top_y,
        width: window_width,
        height: window_height
            .saturating_sub(top_y)
            .saturating_sub(bottom_margin),
    }
}

pub(super) fn preference_row_start_top(elements: &[host_window::ActivityTextElement]) -> u32 {
    let mut bottom = 0;

    for element in elements {
        if !element_reserves_preference_row_space(element) {
            continue;
        }

        let top = u32::try_from(element.y.max(0)).unwrap_or(0);
        bottom = bottom.max(top.saturating_add(element.height));
    }

    bottom.saturating_add(8)
}

fn element_reserves_preference_row_space(element: &host_window::ActivityTextElement) -> bool {
    !element.text.trim().is_empty()
        || element.image.is_some()
        || element.cursor.is_some()
        || element.editable
        || element.accessory.is_some()
}

pub(super) fn preference_row_text(preference: &dex_run::DexPreferenceSnapshot) -> String {
    if let Some(summary) = &preference.summary {
        return format!("{}\n{}", preference.title, summary);
    }

    if let Some(value) = preference_list_value_label(preference) {
        return format!("{}\n{}", preference.title, value);
    }

    preference.title.clone()
}

pub(super) fn preference_list_value_label(
    preference: &dex_run::DexPreferenceSnapshot,
) -> Option<String> {
    let dex_run::DexPreferenceKind::List {
        value,
        entries,
        entry_values,
    } = &preference.kind
    else {
        return None;
    };
    let value = value.as_deref()?;

    for (entry, entry_value) in entries.iter().zip(entry_values) {
        if entry_value == value {
            return Some(entry.clone());
        }
    }

    Some(value.to_owned())
}

pub(super) fn preference_row_accessory(
    preference: &dex_run::DexPreferenceSnapshot,
) -> Option<host_window::ActivityTextAccessory> {
    match preference.kind {
        // cite: frameworks-base preference_widget_checkbox.xml#checkbox
        dex_run::DexPreferenceKind::Switch { checked }
            if preference.class_descriptor.ends_with("CheckBoxPreference;") =>
        {
            Some(host_window::ActivityTextAccessory::CheckBox { checked, start: 0 })
        }
        dex_run::DexPreferenceKind::Switch { checked } => {
            Some(host_window::ActivityTextAccessory::Switch { checked })
        }
        dex_run::DexPreferenceKind::List { .. } => {
            Some(host_window::ActivityTextAccessory::ListValue)
        }
        dex_run::DexPreferenceKind::Category | dex_run::DexPreferenceKind::Plain => None,
    }
}

pub(super) fn preference_row_click_key(
    preference: &dex_run::DexPreferenceSnapshot,
) -> Option<String> {
    match preference.kind {
        dex_run::DexPreferenceKind::Category => None,
        dex_run::DexPreferenceKind::Switch { .. }
        | dex_run::DexPreferenceKind::List { .. }
        | dex_run::DexPreferenceKind::Plain => Some(preference.runtime_key.clone()),
    }
}

pub(super) fn preference_row_image(
    apk: Option<&CachedApk>,
    preference: &dex_run::DexPreferenceSnapshot,
    theme: &layout_render::LayoutTheme,
    tint_color: Option<u32>,
) -> Result<Option<host_window::ActivityImage>> {
    let Some(resource_id) = preference.icon_resource_id else {
        return Ok(None);
    };

    let mut image = load_activity_image_resource(apk, resource_id, theme)?;
    if tint_color.is_some() {
        image.tint_color = tint_color;
    }

    Ok(Some(image))
}

pub(super) fn build_activity_action_bar(
    apk: &CachedApk,
    snapshot: &dex_run::DexViewSnapshot,
) -> Result<Option<host_window::ActivityActionBar>> {
    // cite: frameworks-base PhoneWindow.java#installDecor, onKeyUpPanel, mDecorContentParent
    let is_decor = layout_render::activity_has_decor_action_bar(apk, snapshot);
    if !is_decor && !snapshot.action_bar_present {
        return Ok(None);
    }

    let theme = layout_render::layout_theme_from_snapshot(snapshot);
    let mut items = Vec::with_capacity(snapshot.options_menu.len());
    for item in &snapshot.options_menu {
        // cite: androidx ActionMenuPresenter.java#flagActionItems
        let image = match item.icon_resource {
            Some(resource_id) if item.shows_in_action_bar() => {
                let mut image = load_activity_image_resource(Some(apk), resource_id, &theme)?;
                image.tint_color = item.icon_tint.or(image.tint_color);
                Some(image)
            }
            _ => None,
        };
        let overflow = image.is_none();
        items.push(host_window::ActivityActionItem {
            item_id: item.item_id,
            title: item.title.clone(),
            enabled: item.enabled,
            image,
            overflow,
            check_mark: item.check_mark.map(menu_check_mark),
        });
    }

    // cite: androidx ToolbarWidgetWrapper.java#setWindowTitle
    let title = snapshot.action_bar_title.clone().unwrap_or_default();
    let background_color =
        layout_render::resolve_theme_color_attribute(apk, snapshot, "colorPrimary")?;
    let navigation_icon = snapshot
        .action_bar_nav_icon
        .map(|resource_id| load_activity_image_resource(Some(apk), resource_id, &theme))
        .transpose()?;
    let navigation_is_up = snapshot.action_bar_home_as_up && navigation_icon.is_none();
    Ok(Some(host_window::ActivityActionBar {
        title,
        items,
        background_color,
        navigation_icon,
        navigation_is_up,
        is_decor,
    }))
}

fn activity_window_background_color(
    apk: &CachedApk,
    snapshot: &dex_run::DexViewSnapshot,
) -> Option<u32> {
    layout_render::activity_window_background_color(apk, snapshot)
}

pub(super) fn action_bar_overflow_overlay(
    snapshot: &dex_run::DexViewSnapshot,
    action_bar: Option<&host_window::ActivityActionBar>,
) -> Option<host_window::ActivityOverlay> {
    if !snapshot.action_bar_overflow_open {
        return None;
    }
    let Some(action_bar) = action_bar else {
        return options_panel_overlay(&snapshot.options_menu);
    };
    let items: Vec<host_window::ActivityOverlayItem> = action_bar
        .items
        .iter()
        .filter(|item| item.overflow)
        .map(|item| host_window::ActivityOverlayItem {
            item_id: item.item_id,
            text: item.title.clone(),
            enabled: item.enabled,
            check_mark: item.check_mark,
        })
        .collect();
    if items.is_empty() {
        return None;
    }

    Some(host_window::ActivityOverlay {
        anchor_view_id: Some(host_window::ACTION_BAR_OVERFLOW_TOGGLE_ID),
        items,
    })
}

// cite: frameworks-base PhoneWindow.java#openPanel, initializePanelContent
fn options_panel_overlay(items: &[dex_run::DexMenuItem]) -> Option<host_window::ActivityOverlay> {
    if items.is_empty() {
        return None;
    }
    Some(host_window::ActivityOverlay {
        anchor_view_id: Some(crate::ui::OPTIONS_PANEL_ID),
        items: items
            .iter()
            .map(|item| host_window::ActivityOverlayItem {
                item_id: item.item_id,
                text: item.title.clone(),
                enabled: item.enabled,
                check_mark: item.check_mark.map(menu_check_mark),
            })
            .collect(),
    })
}

pub(super) fn inset_elements_below_action_bar(
    elements: &mut [host_window::ActivityTextElement],
    inset: u32,
    window_height: u32,
) {
    for element in elements {
        element.y = element.y.saturating_add(inset as i32);
        for clip in [&mut element.clip, &mut element.parent_clip]
            .into_iter()
            .flatten()
        {
            clip.y = clip.y.saturating_add(inset);
            let max_height = window_height.saturating_sub(clip.y);
            clip.height = clip.height.min(max_height);
        }
    }
}

pub(super) fn activity_image(
    drawable: &layout_render::LayoutDrawable,
    padding_after: u32,
) -> host_window::ActivityImage {
    host_window::ActivityImage {
        source: drawable.path.clone(),
        content: drawable.content.clone(),
        tint_color: drawable.tint_color,
        padding_after,
        center_inside: drawable.center_inside,
    }
}

fn load_activity_image_resource(
    apk: Option<&CachedApk>,
    resource_id: u32,
    theme: &layout_render::LayoutTheme,
) -> Result<host_window::ActivityImage> {
    load_activity_image_resource_with_strict(
        apk,
        resource_id,
        theme,
        crate::missing::strict_enabled(),
    )
}

fn load_activity_image_resource_with_strict(
    apk: Option<&CachedApk>,
    resource_id: u32,
    theme: &layout_render::LayoutTheme,
    strict: bool,
) -> Result<host_window::ActivityImage> {
    if android_framework::is_framework_package_resource_id(resource_id) {
        // cite: frameworks-base ResourcesImpl.java#loadDrawable, loadDrawableForCookie
        if let Some((source, vector)) = android_framework::framework_drawable_vector(resource_id) {
            return Ok(host_window::ActivityImage {
                source,
                content: crate::ui::ActivityImageContent::Vector(vector),
                tint_color: None,
                padding_after: 0,
                center_inside: false,
            });
        }
        if strict {
            return Err(FenestraError::new(format!(
                "framework drawable resource 0x{resource_id:08x} is not bundled with the app\nnext missing primitive: framework drawable resource loading"
            )));
        }
        return Ok(missing_framework_drawable_image(resource_id));
    }

    let apk = apk.ok_or_else(|| {
        FenestraError::new(format!(
            "drawable resource 0x{resource_id:08x} cannot be loaded without an opened APK"
        ))
    })?;
    let drawable = layout_render::load_drawable_resource(apk, resource_id, theme)?;
    Ok(activity_image(&drawable, 0))
}

fn missing_framework_drawable_image(resource_id: u32) -> host_window::ActivityImage {
    crate::missing::record_from_error_message(&format!(
        "framework drawable resource 0x{resource_id:08x} is not bundled with the app\nnext missing primitive: framework drawable 0x{resource_id:08x}"
    ));

    host_window::ActivityImage {
        source: host_window::MISSING_FRAMEWORK_DRAWABLE_SOURCE.to_owned(),
        content: crate::ui::ActivityImageContent::MissingFrameworkDrawable,
        tint_color: None,
        padding_after: 0,
        center_inside: false,
    }
}

pub(super) fn activity_text_kind(
    kind: layout_render::LayoutTextKind,
) -> host_window::ActivityTextKind {
    match kind {
        layout_render::LayoutTextKind::Label => host_window::ActivityTextKind::Label,
        layout_render::LayoutTextKind::Button => host_window::ActivityTextKind::Button,
        layout_render::LayoutTextKind::Surface => host_window::ActivityTextKind::Surface,
    }
}

pub(super) fn activity_text_alignment(
    alignment: layout_render::LayoutTextAlignment,
) -> host_window::ActivityTextAlignment {
    match alignment {
        layout_render::LayoutTextAlignment::Start => host_window::ActivityTextAlignment::Start,
        layout_render::LayoutTextAlignment::Center => host_window::ActivityTextAlignment::Center,
        layout_render::LayoutTextAlignment::End => host_window::ActivityTextAlignment::End,
    }
}

pub(super) fn activity_view_id(view_id: Option<u32>) -> Option<i32> {
    view_id.and_then(|value| i32::try_from(value).ok())
}

#[cfg(test)]
mod tests {
    use super::{
        activity_image, load_activity_image_resource_with_strict, preference_row_image,
        put_message_above,
    };

    // cite: frameworks-base alert_dialog_material.xml#contentPanel, scrollView, message, customPanel
    #[test]
    fn long_dialog_message_wraps_above_the_custom_view_and_can_be_scrolled() {
        let mut elements = Vec::new();
        put_message_above("custom view", 320, &mut elements);
        put_message_above(&"a longer message ".repeat(12), 320, &mut elements);

        let [message, custom] = &elements[..] else {
            panic!("unexpected elements: {elements:?}");
        };
        assert!(message.height > 3 * custom.height);
        assert_eq!(custom.y, message.height as i32);
        assert_eq!(message.clip.unwrap().height, message.height);
        assert_eq!(custom.clip.unwrap().y, message.height);
    }

    // cite: frameworks-base ResourcesImpl.java#loadDrawable, loadDrawableForCookie
    // cite: frameworks-base Resources.java#resolveAttribute
    #[test]
    fn resources_impl_resolved_drawable_content_reaches_activity_image() {
        let content = crate::ui::ActivityImageContent::Shape(
            crate::ui::ResolvedShapeDrawable::rectangle(0xff12_3456),
        );
        let drawable = crate::layout_render::LayoutDrawable {
            resource_id: 0x7f01_0000,
            path: "res/drawable-land/icon.xml".to_owned(),
            content: content.clone(),
            tint_color: Some(0xffef_efef),
            center_inside: false,
        };

        let image = activity_image(&drawable, 4);

        assert_eq!(image.source, "res/drawable-land/icon.xml");
        assert_eq!(image.content, content);
        assert_eq!(image.tint_color, Some(0xffef_efef));
        assert_eq!(image.padding_after, 4);
    }

    // cite: frameworks-base ResourcesImpl.java#loadDrawableForCookie
    #[test]
    fn resources_impl_preference_drawable_load_failure_is_not_treated_as_no_image() {
        let preference = crate::dex_run::DexPreferenceSnapshot {
            runtime_key: "object:1".to_owned(),
            key: Some("preference".to_owned()),
            title: "Preference".to_owned(),
            summary: None,
            icon_resource_id: Some(0x7f01_0000),
            class_descriptor: "Landroidx/preference/Preference;".to_owned(),
            kind: crate::dex_run::DexPreferenceKind::Plain,
            depth: 0,
        };

        let error = preference_row_image(
            None,
            &preference,
            &crate::layout_render::LayoutTheme {
                styles: Vec::new(),
                config: crate::resource_table::ResourceResolutionConfig::default(),
            },
            None,
        )
        .expect_err("selected preference icon failure should propagate");

        assert!(error.to_string().contains("without an opened APK"));
    }

    // cite: frameworks-base ResourcesImpl.java#loadDrawable, loadDrawableForCookie
    #[test]
    fn resources_impl_framework_drawables_use_shared_placeholder_and_non_drawables_error() {
        let theme = crate::layout_render::LayoutTheme {
            styles: Vec::new(),
            config: crate::resource_table::ResourceResolutionConfig::default(),
        };
        let placeholder = load_activity_image_resource_with_strict(None, 0x0108_0000, &theme, true)
            .expect("framework drawable should resolve to shared square placeholder");
        assert_eq!(placeholder.source, "android:drawable/0x01080000");
        assert!(matches!(
            placeholder.content,
            crate::ui::ActivityImageContent::Vector(_)
        ));

        let error = load_activity_image_resource_with_strict(None, 0x0100_0000, &theme, true)
            .expect_err("non-drawable framework resource should fail");

        assert!(error
            .to_string()
            .contains("next missing primitive: framework drawable resource loading"));
    }
}
