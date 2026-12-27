use crate::error::Result;
use crate::host_window::session::{
    click_rendered_target, drag_can_reach_layout, layout_content_origin, scroll_active_surface,
    session_dispatch_host_input, InteractivePointerMotionState, RenderedClickTarget,
    SessionSurfaceHost,
};
use crate::input::{HostInputEvent, PointerToolType};
use crate::input_dispatcher::BUTTON_PRIMARY;

// cite: frameworks-base ViewConfiguration.java#VERTICAL_SCROLL_FACTOR, getScaledVerticalScrollFactor
const SCROLL_FACTOR: f32 = 64.0;

#[derive(Clone, Copy)]
pub(in crate::host_window) struct DragPointer {
    pub(in crate::host_window) tool_type: PointerToolType,
    pub(in crate::host_window) modifiers: i32,
}

impl DragPointer {
    fn button_state(self) -> i32 {
        match self.tool_type {
            PointerToolType::Mouse => BUTTON_PRIMARY,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::host_window) enum LayoutDrag {
    #[default]
    NotStarted,
    Refused,
    Streaming {
        origin: (f64, f64),
    },
}

impl LayoutDrag {
    // cite: frameworks-base ViewGroup.java#dispatchTouchEvent
    pub(in crate::host_window) fn moved(
        &mut self,
        host: &dyn SessionSurfaceHost,
        start: (f64, f64),
        current: (f64, f64),
        motion: InteractivePointerMotionState,
        target: Option<&RenderedClickTarget>,
        pointer: DragPointer,
    ) -> Result<()> {
        if matches!(self, LayoutDrag::NotStarted) && motion.moved_beyond_slop {
            *self = LayoutDrag::Refused;
            if drag_can_reach_layout(start) {
                let origin = layout_content_origin(start);
                let down = HostInputEvent::PointerDown {
                    pointer_id: 0,
                    x: (start.0 - origin.0) as f32,
                    y: (start.1 - origin.1) as f32,
                    button_state: pointer.button_state(),
                    tool_type: pointer.tool_type,
                    modifiers: pointer.modifiers,
                    on_projected_target: target.is_some(),
                };
                if session_dispatch_host_input(host, down)?.handled != 0 {
                    *self = LayoutDrag::Streaming { origin };
                }
            }
        }
        if let LayoutDrag::Streaming { origin } = *self {
            let event = HostInputEvent::PointerMove {
                pointer_id: 0,
                x: (current.0 - origin.0) as f32,
                y: (current.1 - origin.1) as f32,
                button_state: pointer.button_state(),
                tool_type: pointer.tool_type,
                modifiers: pointer.modifiers,
            };
            session_dispatch_host_input(host, event)?;
        }
        Ok(())
    }

    // cite: frameworks-base View.java#onTouchEvent, pointInView
    pub(in crate::host_window) fn released(
        self,
        host: &dyn SessionSurfaceHost,
        end: (f64, f64),
        motion: InteractivePointerMotionState,
        target: Option<&RenderedClickTarget>,
        pointer: DragPointer,
    ) -> Result<bool> {
        let LayoutDrag::Streaming { origin } = self else {
            return Ok(false);
        };
        let event = HostInputEvent::PointerUp {
            pointer_id: 0,
            x: (end.0 - origin.0) as f32,
            y: (end.1 - origin.1) as f32,
            button_state: 0,
            tool_type: pointer.tool_type,
            modifiers: pointer.modifiers,
        };
        let handled = session_dispatch_host_input(host, event)?.handled != 0;
        if let Some(target) = target.filter(|_| !handled && motion.target_retained) {
            click_rendered_target(host, target.clone(), "Host renderer click");
        }
        Ok(true)
    }

    pub(in crate::host_window) fn is_streaming(self) -> bool {
        matches!(self, LayoutDrag::Streaming { .. })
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
    if drag_can_reach_layout(point) {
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
