use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::framework::vm::FrameworkVm;
use crate::media::{DecodedVideoFrame, ScalingVideoFrame};

static WINDOW_PIXEL_SCALE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

pub(crate) fn set_window_pixel_scale(scale: f32) {
    WINDOW_PIXEL_SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

pub(crate) struct ShownVideoFrame {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Arc<[u8]>,
}

#[derive(Default)]
pub(crate) struct VideoLayer {
    waiting: VecDeque<(i64, ScalingVideoFrame)>,
    pub(crate) shown: Option<ShownVideoFrame>,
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
    let pixel_scale = f32::from_bits(WINDOW_PIXEL_SCALE.load(Ordering::Relaxed));
    match frame.start_scaling(kept, view_size, pixel_scale) {
        Ok(frame) => vm
            .framework()
            .gles
            .borrow_mut()
            .video_layers
            .entry(view_key.to_owned())
            .or_default()
            .waiting
            .push_back((show_at, frame)),
        Err(error) => eprintln!("video frame dropped: {error}"),
    }
}

pub(crate) fn show_due_video_frames(vm: &dyn FrameworkVm) -> usize {
    let now = vm.current_monotonic_time_nanos();
    let due: Vec<_> = vm
        .framework()
        .gles
        .borrow_mut()
        .video_layers
        .iter_mut()
        .filter_map(|(view_key, layer)| {
            let mut latest = None;
            while layer
                .waiting
                .front()
                .is_some_and(|(show_at, _)| *show_at <= now)
            {
                latest = layer.waiting.pop_front();
            }
            latest.map(|(_, frame)| (view_key.clone(), frame))
        })
        .collect();
    let count = due.len();
    for (view_key, frame) in due {
        let (width, height, rgba) = match frame.finish() {
            Ok(picture) => picture,
            Err(error) => {
                eprintln!("video frame dropped: {error}");
                continue;
            }
        };
        let shown = ShownVideoFrame {
            width,
            height,
            rgba: rgba.into(),
        };
        if let Some(layer) = vm
            .framework()
            .gles
            .borrow_mut()
            .video_layers
            .get_mut(&view_key)
        {
            layer.shown = Some(shown);
        }
    }
    count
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
