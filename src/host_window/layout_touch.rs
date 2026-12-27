use crate::error::Result;
use crate::host_window::session::{
    click_rendered_target, layout_content_origin, long_click_rendered_target,
    scroll_active_surface, session_dispatch_host_input, touch_can_reach_layout,
    InteractivePointerMotionState, RenderedClickTarget, SessionSurfaceHost,
};
use crate::input::{HostInputEvent, PointerToolType};
use crate::input_dispatcher::{BUTTON_PRIMARY, LONG_PRESS_TIMEOUT_MILLIS};

// cite: frameworks-base ViewConfiguration.java#VERTICAL_SCROLL_FACTOR, getScaledVerticalScrollFactor
const SCROLL_FACTOR: f32 = 64.0;

#[derive(Clone, Copy)]
pub(in crate::host_window) struct TouchPointer {
    pub(in crate::host_window) tool_type: PointerToolType,
    pub(in crate::host_window) modifiers: i32,
}

impl TouchPointer {
    fn button_state(self) -> i32 {
        match self.tool_type {
            PointerToolType::Mouse => BUTTON_PRIMARY,
            _ => 0,
        }
    }
}

#[derive(Default)]
pub(in crate::host_window) struct LayoutTouch {
    origin: Option<(f64, f64)>,
    was_hold_checked: bool,
    was_long_clicked: bool,
}

impl LayoutTouch {
    // cite: frameworks-base ViewRootImpl.java#processPointerEvent
    // cite: frameworks-base ViewGroup.java#dispatchTouchEvent
    pub(in crate::host_window) fn pressed(
        host: &dyn SessionSurfaceHost,
        point: (f64, f64),
        target: Option<&RenderedClickTarget>,
        pointer: TouchPointer,
    ) -> Result<Self> {
        if !touch_can_reach_layout(point) {
            return Ok(Self::default());
        }
        let origin = layout_content_origin(point);
        let event = HostInputEvent::PointerDown {
            pointer_id: 0,
            x: (point.0 - origin.0) as f32,
            y: (point.1 - origin.1) as f32,
            button_state: pointer.button_state(),
            tool_type: pointer.tool_type,
            modifiers: pointer.modifiers,
            on_projected_target: target.is_some(),
        };
        let is_taken = session_dispatch_host_input(host, event)?.handled != 0;
        Ok(Self {
            origin: is_taken.then_some(origin),
            ..Self::default()
        })
    }

    pub(in crate::host_window) fn moved(
        &self,
        host: &dyn SessionSurfaceHost,
        point: (f64, f64),
        pointer: TouchPointer,
    ) -> Result<()> {
        let Some(origin) = self.origin else {
            return Ok(());
        };
        let event = HostInputEvent::PointerMove {
            pointer_id: 0,
            x: (point.0 - origin.0) as f32,
            y: (point.1 - origin.1) as f32,
            button_state: pointer.button_state(),
            tool_type: pointer.tool_type,
            modifiers: pointer.modifiers,
        };
        session_dispatch_host_input(host, event)?;
        Ok(())
    }

    pub(in crate::host_window) fn millis_until_hold(
        &self,
        held_millis: i64,
        motion: InteractivePointerMotionState,
        target: Option<&RenderedClickTarget>,
    ) -> Option<i64> {
        let can_be_held = !self.was_hold_checked
            && !motion.moved_beyond_slop
            && matches!(target, Some(RenderedClickTarget::View(_)));
        can_be_held.then(|| (LONG_PRESS_TIMEOUT_MILLIS - held_millis).max(0))
    }

    // cite: frameworks-base View.java#CheckForLongPress, mHasPerformedLongPress
    // cite: frameworks-base AbsListView.java#performLongPress
    pub(in crate::host_window) fn held(
        &mut self,
        host: &dyn SessionSurfaceHost,
        held_millis: i64,
        motion: InteractivePointerMotionState,
        target: Option<&RenderedClickTarget>,
        label: &str,
    ) {
        if self.millis_until_hold(held_millis, motion, target) != Some(0) {
            return;
        }
        self.was_hold_checked = true;
        if let Some(RenderedClickTarget::View(view_id)) = target {
            self.was_long_clicked = long_click_rendered_target(host, *view_id, label);
        }
    }

    // cite: frameworks-base View.java#onTouchEvent, pointInView
    pub(in crate::host_window) fn released(
        self,
        host: &dyn SessionSurfaceHost,
        point: (f64, f64),
        motion: InteractivePointerMotionState,
        target: Option<&RenderedClickTarget>,
        pointer: TouchPointer,
    ) -> Result<bool> {
        let Some(origin) = self.origin else {
            return Ok(self.was_long_clicked);
        };
        let event = HostInputEvent::PointerUp {
            pointer_id: 0,
            x: (point.0 - origin.0) as f32,
            y: (point.1 - origin.1) as f32,
            button_state: 0,
            tool_type: pointer.tool_type,
            modifiers: pointer.modifiers,
        };
        let handled = session_dispatch_host_input(host, event)?.handled != 0;
        let is_click = !handled && !self.was_long_clicked && motion.target_retained;
        if let Some(target) = target.filter(|_| is_click) {
            click_rendered_target(host, target.clone(), "Host renderer click");
        }
        Ok(true)
    }

    pub(in crate::host_window) fn is_streaming(&self) -> bool {
        self.origin.is_some()
    }
}

// cite: frameworks-base View.java#onGenericMotionEvent
// cite: frameworks-base ViewRootImpl.java#processGenericMotionEvent
pub(in crate::host_window) fn scroll_at(
    host: &dyn SessionSurfaceHost,
    delta_y: i32,
    point: (f64, f64),
    surface_width: u32,
    surface_height: u32,
) -> Result<bool> {
    if touch_can_reach_layout(point) {
        let origin = layout_content_origin(point);
        let event = HostInputEvent::Scroll {
            x: (point.0 - origin.0) as f32,
            y: (point.1 - origin.1) as f32,
            delta_x: 0.0,
            delta_y: -delta_y as f32 / SCROLL_FACTOR,
            modifiers: 0,
        };
        if session_dispatch_host_input(host, event)?.handled != 0 {
            return Ok(true);
        }
    }
    Ok(scroll_active_surface(
        host,
        delta_y,
        point,
        surface_width,
        surface_height,
    ))
}
