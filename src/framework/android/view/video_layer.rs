use std::collections::VecDeque;
use std::sync::Arc;

use crate::framework::vm::FrameworkVm;
use crate::media::DecodedVideoFrame;

pub(crate) struct ShownVideoFrame {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Arc<[u8]>,
}

#[derive(Default)]
pub(crate) struct VideoLayer {
    waiting: VecDeque<(i64, DecodedVideoFrame, VideoScaling)>,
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
    vm.framework()
        .gles
        .borrow_mut()
        .video_layers
        .entry(view_key.to_owned())
        .or_default()
        .waiting
        .push_back((show_at, frame, scaling));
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
                .is_some_and(|(show_at, _, _)| *show_at <= now)
            {
                latest = layer.waiting.pop_front();
            }
            latest.map(|(_, frame, scaling)| (view_key.clone(), frame, scaling))
        })
        .collect();
    for (view_key, frame, scaling) in &due {
        let view = vm
            .framework()
            .gles
            .borrow()
            .surface_holders
            .get(view_key)
            .map(|holder| holder.view.clone());
        let Some(view) = view else {
            continue;
        };
        let view_size = (
            vm.read_view_bound(&view, "right") - vm.read_view_bound(&view, "left"),
            vm.read_view_bound(&view, "bottom") - vm.read_view_bound(&view, "top"),
        );
        let frame_size = (frame.width(), frame.height());
        let kept = match scaling {
            VideoScaling::Crop => size_with_aspect_of(frame_size, view_size),
            VideoScaling::Fit => frame_size,
        };
        let halved = i64::from(kept.0) >= 2 * i64::from(view_size.0)
            && i64::from(kept.1) >= 2 * i64::from(view_size.1);
        let (width, height, rgba) = frame.middle_to_rgba(kept, halved);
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
            .get_mut(view_key)
        {
            layer.shown = Some(shown);
        }
    }
    due.len()
}

fn size_with_aspect_of(
    (width, height): (u32, u32),
    (view_width, view_height): (i32, i32),
) -> (u32, u32) {
    let (view_width, view_height) = (view_width.max(1) as u64, view_height.max(1) as u64);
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
