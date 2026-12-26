use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::framework::vm::FrameworkVm;
use crate::media::{DecodedVideoFrame, MediaError, ShownVideo, VideoPicture};

const NO_WINDOW: u32 = 0;
static WINDOW_PIXEL_SCALE: AtomicU32 = AtomicU32::new(NO_WINDOW);

#[cfg(windows)]
pub(crate) fn show_video_in_window(pixel_scale: Option<f32>) {
    let bits = pixel_scale.map_or(NO_WINDOW, f32::to_bits);
    WINDOW_PIXEL_SCALE.store(bits, Ordering::Relaxed);
}

fn window_pixel_scale() -> Option<f32> {
    let bits = WINDOW_PIXEL_SCALE.load(Ordering::Relaxed);
    (bits != NO_WINDOW).then(|| f32::from_bits(bits))
}

#[derive(Default)]
pub(crate) struct VideoLayer {
    waiting: VecDeque<(i64, VideoPicture)>,
    pub(crate) shown: Option<Arc<ShownVideo>>,
}

// cite: frameworks-base MediaCodec.java#VIDEO_SCALING_MODE_SCALE_TO_FIT, VIDEO_SCALING_MODE_SCALE_TO_FIT_WITH_CROPPING
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum VideoScaling {
    #[default]
    Fit,
    Crop,
}

impl VideoLayer {
    pub(crate) fn has_waiting_frames(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub(crate) fn waiting_frame_count(&self) -> usize {
        self.waiting.len()
    }
}

// cite: frameworks-base MediaCodec.java#releaseOutputBuffer
pub(crate) fn present(
    vm: &dyn FrameworkVm,
    view_key: &str,
    frame: DecodedVideoFrame,
    scaling: VideoScaling,
    render_time_nanos: Option<i64>,
) {
    const REASONABLY_CLOSE_NANOS: u64 = 1_000_000_000;
    let now = vm.current_monotonic_time_nanos();
    let show_at = render_time_nanos
        .filter(|time| time.abs_diff(now) <= REASONABLY_CLOSE_NANOS)
        .unwrap_or(now);
    let view = vm
        .framework()
        .gles
        .borrow()
        .surface_holders
        .get(view_key)
        .map(|holder| holder.view.clone());
    let Some(view) = view else {
        return;
    };
    let length =
        |from, to| (vm.read_view_bound(&view, to) - vm.read_view_bound(&view, from)).max(1) as u32;
    let view_size = (length("left", "right"), length("top", "bottom"));
    let frame_size = (frame.width(), frame.height());
    let kept = match scaling {
        VideoScaling::Crop => size_with_aspect_of(frame_size, view_size),
        VideoScaling::Fit => frame_size,
    };
    let in_window = |length: u32| match window_pixel_scale() {
        Some(scale) => ((length as f32 * scale).round() as u32).max(1),
        None => length,
    };
    let picture = VideoPicture {
        frame,
        kept,
        view: (in_window(view_size.0), in_window(view_size.1)),
    };
    vm.framework()
        .gles
        .borrow_mut()
        .video_layers
        .entry(view_key.to_owned())
        .or_default()
        .waiting
        .push_back((show_at, picture));
}

pub(crate) fn show_due_video_frames(vm: &dyn FrameworkVm) -> usize {
    let now = vm.current_monotonic_time_nanos();
    let mut newly_shown = 0;
    for layer in vm.framework().gles.borrow_mut().video_layers.values_mut() {
        let mut latest = None;
        while layer
            .waiting
            .front()
            .is_some_and(|(show_at, _)| *show_at <= now)
        {
            latest = layer.waiting.pop_front();
        }
        let Some((_, picture)) = latest else {
            continue;
        };
        match show(layer.shown.as_deref(), picture) {
            Ok(None) => {}
            Ok(Some(shown)) => {
                layer.shown = Some(Arc::new(shown));
                newly_shown += 1;
            }
            Err(error) => eprintln!("video frame dropped: {error}"),
        }
    }
    newly_shown
}

fn show(
    shown: Option<&ShownVideo>,
    picture: VideoPicture,
) -> Result<Option<ShownVideo>, MediaError> {
    #[cfg(windows)]
    if window_pixel_scale().is_some() {
        return match shown.filter(|shown| shown.has_room_for(&picture)) {
            Some(shown) => shown.show_next(picture).map(|()| None),
            None => ShownVideo::for_window(picture).map(Some),
        };
    }
    #[cfg(not(windows))]
    let _ = shown;
    Ok(Some(ShownVideo::for_renderer(picture)))
}

fn size_with_aspect_of(
    (width, height): (u32, u32),
    (view_width, view_height): (u32, u32),
) -> (u32, u32) {
    let (view_width, view_height) = (u64::from(view_width), u64::from(view_height));
    (
        (u64::from(height) * view_width / view_height).clamp(1, width.into()) as u32,
        (u64::from(width) * view_height / view_width).clamp(1, height.into()) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base MediaCodec.java#VIDEO_SCALING_MODE_SCALE_TO_FIT_WITH_CROPPING
    #[test]
    fn cropping_keeps_the_shape_of_the_view() {
        assert_eq!(size_with_aspect_of((8, 2), (100, 100)), (2, 2));
        assert_eq!(size_with_aspect_of((2, 8), (100, 100)), (2, 2));
        assert_eq!(size_with_aspect_of((1920, 1080), (960, 540)), (1920, 1080));
    }
}
