use crate::dex_run;
use crate::error::Result;
use crate::input::{HostInputEvent, InputDispatchOutcome, InputKey};
use crate::trace;

const HOST_REFRESH_UI_WORK_ITEMS_PER_PASS: usize = 4;

pub(crate) struct ActivityRuntimeWorker {
    runtime: dex_run::DexActivityRuntime,
}

pub(crate) struct DrivenFrameStatus {
    pub(crate) wants_more_frames: bool,
    pub(crate) main_thread_idle: bool,
    pub(crate) next_wake_delay_millis: Option<i64>,
    pub(crate) session_finished: bool,
}

pub(crate) struct ActivitySurfaceSnapshot {
    pub(crate) activity_start: dex_run::DexActivityStart,
    pub(crate) dialog_content_layouts: Vec<i32>,
    pub(crate) preference_snapshot: Vec<dex_run::DexPreferenceSnapshot>,
}

pub(crate) struct LayoutRegistrationBatch {
    pub(crate) texts: Vec<(i32, String)>,
    pub(crate) visibilities: Vec<(i32, i32)>,
    pub(crate) on_click_handlers: Vec<(i32, String)>,
}

impl ActivityRuntimeWorker {
    pub(crate) fn start(spec: dex_run::ActivityRuntimeLaunchSpec) -> Result<Self> {
        let runtime = dex_run::start_activity_on_create_runtime(spec)?;

        Ok(Self { runtime })
    }

    pub(crate) fn activity_start(&self) -> Result<dex_run::DexActivityStart> {
        Ok(self.runtime.activity_start())
    }

    pub(crate) fn pump_ui_thread(
        &self,
        width: u32,
        height: u32,
        max_passes: Option<usize>,
        max_work_items_per_pass: Option<usize>,
    ) -> Result<dex_run::DexUiPumpResult> {
        match max_passes {
            Some(max_passes) => self.runtime.pump_ui_thread_with_budget(
                width,
                height,
                max_passes,
                max_work_items_per_pass,
            ),
            None => self.runtime.pump_ui_thread(width, height),
        }
    }

    pub(crate) fn dispatch_view_tree_draw_listeners(&self) -> Result<usize> {
        self.runtime.dispatch_view_tree_draw_listeners()
    }

    pub(crate) fn set_frame_interval_nanos(&self, frame_interval_nanos: i64) -> Result<()> {
        self.runtime.set_frame_interval_nanos(frame_interval_nanos);
        Ok(())
    }

    pub(crate) fn advance_frame_clock(&self, skipped_intervals: i64) -> Result<()> {
        self.runtime.advance_frame_clock(skipped_intervals);
        Ok(())
    }

    pub(crate) fn finish_driven_frame(&self) -> Result<()> {
        self.runtime.finish_driven_frame();
        Ok(())
    }

    pub(crate) fn wants_frames(&self) -> Result<bool> {
        Ok(self.runtime.wants_frames())
    }

    pub(crate) fn main_thread_idle(&self) -> Result<bool> {
        Ok(self.runtime.main_thread_idle())
    }

    pub(crate) fn next_wake_delay_millis(&self) -> Result<Option<i64>> {
        Ok(self.runtime.next_wake_delay_millis())
    }

    pub(crate) fn click_view_id(&self, view_id: i32) -> Result<i32> {
        self.runtime.click_view_id(view_id)
    }

    pub(crate) fn long_click_view_id(&self, view_id: i32) -> Result<i32> {
        self.runtime.long_click_view_id(view_id)
    }

    pub(crate) fn click_preference(&self, preference_key: &str) -> Result<i32> {
        self.runtime.click_preference(preference_key)
    }

    pub(crate) fn click_touch(&self, x: u32, y: u32) -> Result<i32> {
        self.runtime.click_touch(x, y)
    }

    pub(crate) fn touch_hold(&self, x: u32, y: u32, hold_ms: u64) -> Result<i32> {
        self.runtime.touch_hold(x, y, hold_ms)
    }

    pub(crate) fn touch_swipe(
        &self,
        start: (u32, u32),
        end: (u32, u32),
        duration_ms: u64,
        steps: Option<u32>,
    ) -> Result<i32> {
        self.runtime.touch_swipe(start, end, duration_ms, steps)
    }

    pub(crate) fn dispatch_host_input(
        &self,
        event: HostInputEvent,
    ) -> Result<InputDispatchOutcome> {
        self.runtime.dispatch_host_input(event)
    }

    pub(crate) fn focus_view(&self, view_id: i32) -> Result<i32> {
        self.runtime.focus_view(view_id)
    }

    pub(crate) fn key_input(&self, characters: &str, key: InputKey) -> Result<i32> {
        self.runtime.key_input(characters, key)
    }

    pub(crate) fn click_dialog_button(
        &self,
        dialog_index: usize,
        button_index: usize,
    ) -> Result<i32> {
        self.runtime.click_dialog_button(dialog_index, button_index)
    }

    pub(crate) fn click_dialog_item(&self, dialog_index: usize, item_index: usize) -> Result<i32> {
        self.runtime.click_dialog_item(dialog_index, item_index)
    }

    pub(crate) fn close_window(&self) -> Result<()> {
        self.runtime.close_window()
    }

    pub(crate) fn take_host_actions(&self) -> Result<Vec<dex_run::DexHostAction>> {
        Ok(self.runtime.take_host_actions())
    }

    pub(crate) fn register_layout_state(&self, batch: LayoutRegistrationBatch) -> Result<()> {
        for (view_id, text) in &batch.texts {
            self.runtime.register_view_text(*view_id, text)?;
        }
        for (view_id, visibility) in &batch.visibilities {
            self.runtime
                .register_view_visibility(*view_id, *visibility)?;
        }
        for (view_id, method_name) in &batch.on_click_handlers {
            self.runtime
                .register_declared_on_click_handler(*view_id, method_name)?;
        }
        Ok(())
    }

    pub(crate) fn place_views(&self, places: Vec<(i32, [i32; 4])>) -> Result<bool> {
        Ok(self.runtime.place_views(&places))
    }

    pub(crate) fn view_texts(&self, view_ids: Vec<i32>) -> Result<Vec<Option<String>>> {
        view_ids
            .into_iter()
            .map(|view_id| self.runtime.view_text(view_id))
            .collect()
    }

    pub(crate) fn finish_driven_frame_status(&self) -> Result<DrivenFrameStatus> {
        self.runtime.finish_driven_frame();
        Ok(DrivenFrameStatus {
            wants_more_frames: self.runtime.wants_frames(),
            main_thread_idle: self.runtime.main_thread_idle(),
            next_wake_delay_millis: self.runtime.next_wake_delay_millis(),
            session_finished: self.runtime.session_finished(),
        })
    }

    pub(crate) fn surface_snapshot(&self) -> Result<ActivitySurfaceSnapshot> {
        Ok(ActivitySurfaceSnapshot {
            activity_start: self.runtime.activity_start(),
            dialog_content_layouts: self.runtime.dialog_content_layouts(),
            preference_snapshot: self.runtime.preference_snapshot(),
        })
    }
}

pub(crate) fn settle_runtime_view_frames(
    activity_runtime: &ActivityRuntimeWorker,
    width: u32,
    height: u32,
) -> Result<()> {
    settle_runtime_view_frames_with_limit(activity_runtime, width, height, 4, false).map(|_| ())
}

pub(crate) fn settle_runtime_view_frames_extended(
    activity_runtime: &ActivityRuntimeWorker,
    width: u32,
    height: u32,
) -> Result<bool> {
    settle_runtime_view_frames_with_limit(activity_runtime, width, height, 24, true)
}

fn settle_runtime_view_frames_with_limit(
    activity_runtime: &ActivityRuntimeWorker,
    width: u32,
    height: u32,
    max_passes: usize,
    stop_after_first_change: bool,
) -> Result<bool> {
    let mut total_pumped = 0;
    let mut saw_changed_snapshot = false;

    for pass in 0..max_passes {
        trace::event("ui", format!("settle runtime view pass {pass} start"));
        let max_passes = stop_after_first_change.then_some(1);
        let max_work_items_per_pass =
            stop_after_first_change.then_some(HOST_REFRESH_UI_WORK_ITEMS_PER_PASS);
        let pump =
            activity_runtime.pump_ui_thread(width, height, max_passes, max_work_items_per_pass)?;
        total_pumped += pump.dispatched;

        if pass > 0 && pump.dispatched == 0 {
            break;
        }
        if stop_after_first_change && pass > 0 && saw_changed_snapshot {
            break;
        }
        if stop_after_first_change && !pump.view_snapshot_changed && pump.pending_non_frame_work {
            break;
        }
        if pump.view_snapshot_changed {
            saw_changed_snapshot = true;
        }
        if pass > 0 && !pump.view_snapshot_changed && !pump.pending_non_frame_work {
            break;
        }
    }

    trace::event(
        "ui",
        format!("settle runtime view totals pumped={total_pumped}"),
    );

    Ok(saw_changed_snapshot)
}
