use crate::framework::reachability::{holds, holds_nothing, Holds, Pass};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::Arc;

use crate::dex_interpreter::DexValue;
use crate::framework::android::view::video_layer::VideoLayer;
use crate::gles2::Gles2Context;

pub(crate) const GLSURFACEVIEW_RENDERMODE_WHEN_DIRTY: i32 = 0;
pub(crate) const GLSURFACEVIEW_RENDERMODE_CONTINUOUSLY: i32 = 1;

pub(crate) struct GlSurfaceViewState {
    pub(crate) view: DexValue,
    pub(crate) client_version: i32,
    pub(crate) config_chooser: Option<DexValue>,
    pub(crate) renderer: Option<DexValue>,
    pub(crate) render_mode: i32,
    pub(crate) resumed: bool,
    pub(crate) dirty: bool,
    pub(crate) surface_created: bool,
    pub(crate) egl_config: Option<DexValue>,
    pub(crate) gl_thread: Option<DexValue>,
    pub(crate) gl10: Option<DexValue>,
    pub(crate) in_flight_draw: bool,
    pub(crate) last_width: u32,
    pub(crate) last_height: u32,
    pub(crate) queued_events: Vec<DexValue>,
    pub(crate) context: Gles2Context,
    pub(crate) framebuffer_rgba: Option<Arc<[u8]>>,
    pub(crate) direct_gpu_generation: Option<u64>,
    pub(crate) framebuffer_width: u32,
    pub(crate) framebuffer_height: u32,
}

impl GlSurfaceViewState {
    pub(crate) fn new(view: DexValue) -> Self {
        Self {
            view,
            client_version: 1,
            config_chooser: None,
            renderer: None,
            render_mode: GLSURFACEVIEW_RENDERMODE_CONTINUOUSLY,
            resumed: false,
            dirty: true,
            surface_created: false,
            egl_config: None,
            gl_thread: None,
            gl10: None,
            in_flight_draw: false,
            last_width: 0,
            last_height: 0,
            queued_events: Vec::new(),
            context: Gles2Context::new(0, 0),
            framebuffer_rgba: None,
            direct_gpu_generation: None,
            framebuffer_width: 0,
            framebuffer_height: 0,
        }
    }

    pub(crate) fn wants_frame(&self) -> bool {
        self.renderer.is_some()
            && self.resumed
            && (self.render_mode == GLSURFACEVIEW_RENDERMODE_CONTINUOUSLY
                || self.dirty
                || !self.surface_created
                || !self.queued_events.is_empty())
    }

    pub(crate) fn has_urgent_work(&self) -> bool {
        self.wants_frame()
            && (!self.surface_created || self.dirty || !self.queued_events.is_empty())
    }
}

pub(crate) struct SurfaceHolderState {
    pub(crate) view: DexValue,
    pub(crate) follows_attachment: bool,
    pub(crate) callbacks: Vec<(DexValue, Option<(u32, u32)>)>,
    pub(crate) locked_canvas: Option<DexValue>,
    pub(crate) posted_canvas: Option<DexValue>,
    pub(crate) has_new_picture: bool,
}

impl SurfaceHolderState {
    pub(crate) fn new(view: DexValue) -> Self {
        Self {
            view,
            follows_attachment: false,
            callbacks: Vec::new(),
            locked_canvas: None,
            posted_canvas: None,
            has_new_picture: false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum SurfaceEvent {
    Created,
    Changed(u32, u32),
    Destroyed,
}

// cite: frameworks-base SurfaceView.java#updateSurface
pub(crate) fn surface_events(
    told: Option<(u32, u32)>,
    ready: Option<(u32, u32)>,
) -> Vec<SurfaceEvent> {
    match (told, ready) {
        (None, Some((w, h))) => vec![SurfaceEvent::Created, SurfaceEvent::Changed(w, h)],
        (Some(old), Some((w, h))) if old != (w, h) => vec![SurfaceEvent::Changed(w, h)],
        (Some(_), None) => vec![SurfaceEvent::Destroyed],
        _ => Vec::new(),
    }
}

pub(crate) struct GlesState {
    pub(crate) surface_holders: BTreeMap<String, SurfaceHolderState>,
    pub(crate) projected_view_places: BTreeMap<i32, Option<[i32; 4]>>,
    pub(crate) video_layers: BTreeMap<String, VideoLayer>,
    pub(crate) gl_surface_views: HashMap<String, GlSurfaceViewState>,
    pub(crate) active_surface_key: Option<String>,
    pub(crate) default_context: Gles2Context,
}

impl GlesState {
    pub(crate) fn new() -> Self {
        Self {
            surface_holders: BTreeMap::new(),
            projected_view_places: BTreeMap::new(),
            video_layers: BTreeMap::new(),
            gl_surface_views: HashMap::new(),
            active_surface_key: None,
            default_context: Gles2Context::new(0, 0),
        }
    }

    pub(crate) fn has_active_continuous_surface(&self) -> bool {
        self.gl_surface_views.values().any(|s| s.wants_frame())
    }

    pub(crate) fn has_urgent_surface_work(&self) -> bool {
        self.gl_surface_views.values().any(|s| s.has_urgent_work())
    }

    pub(crate) fn surface_key_for_gl_thread(&self, thread: &DexValue) -> Option<String> {
        self.gl_surface_views
            .iter()
            .find(|(_, surface)| surface.gl_thread.as_ref() == Some(thread))
            .map(|(key, _)| key.clone())
    }

    pub(crate) fn active_context(&self) -> &Gles2Context {
        if let Some(key) = &self.active_surface_key {
            if let Some(surface) = self.gl_surface_views.get(key) {
                return &surface.context;
            }
        }
        &self.default_context
    }

    pub(crate) fn active_context_mut(&mut self) -> &mut Gles2Context {
        if let Some(key) = &self.active_surface_key {
            if let Some(surface) = self.gl_surface_views.get_mut(key) {
                return &mut surface.context;
            }
        }
        &mut self.default_context
    }
}

holds!(GlSurfaceViewState {
    view, config_chooser, renderer, egl_config, gl_thread, gl10, queued_events, context,
    framebuffer_rgba;
    client_version, render_mode, resumed, dirty, surface_created, in_flight_draw, last_width,
    last_height, direct_gpu_generation, framebuffer_width, framebuffer_height,
});
holds_nothing!(Gles2Context, Arc<[u8]>);

impl Holds for SurfaceHolderState {
    fn held(&self, numbers: &mut Vec<u64>) {
        let Self {
            view,
            follows_attachment: _,
            callbacks,
            locked_canvas,
            posted_canvas,
            has_new_picture: _,
        } = self;
        view.held(numbers);
        for canvas in locked_canvas.iter().chain(posted_canvas) {
            canvas.held(numbers);
        }
        for (callback, _) in callbacks {
            callback.held(numbers);
        }
    }
}

impl GlesState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            surface_holders,
            projected_view_places: _,
            video_layers,
            gl_surface_views,
            active_surface_key,
            default_context: _,
        } = self;
        pass.owned(surface_holders);
        pass.owned_plain(video_layers);
        pass.owned(gl_surface_views);
        pass.roots(active_surface_key);
    }
}

#[cfg(test)]
mod tests {
    use super::{surface_events, SurfaceEvent};

    // cite: frameworks-base SurfaceView.java#updateSurface
    #[test]
    fn surface_is_created_once_then_changes_with_size_and_is_destroyed() {
        assert_eq!(
            surface_events(None, Some((4, 3))),
            [SurfaceEvent::Created, SurfaceEvent::Changed(4, 3)]
        );
        assert!(surface_events(Some((4, 3)), Some((4, 3))).is_empty());
        assert_eq!(
            surface_events(Some((4, 3)), Some((8, 6))),
            [SurfaceEvent::Changed(8, 6)]
        );
        assert_eq!(
            surface_events(Some((4, 3)), None),
            [SurfaceEvent::Destroyed]
        );
        assert!(surface_events(None, None).is_empty());
    }
}
