use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{DecodedVideoFrame, MediaError};

pub(crate) struct VideoPicture {
    pub(crate) frame: DecodedVideoFrame,
    pub(crate) kept: (u32, u32),
    pub(crate) view: (u32, u32),
}

pub struct ShownVideo {
    picture: Mutex<VideoPicture>,
    #[cfg(windows)]
    queue: Option<window::PictureQueue>,
}

impl ShownVideo {
    pub(crate) fn for_renderer(picture: VideoPicture) -> Self {
        Self {
            picture: Mutex::new(picture),
            #[cfg(windows)]
            queue: None,
        }
    }

    pub(crate) fn rgba(&self) -> Result<(u32, u32, Vec<u8>), MediaError> {
        let picture = self.lock();
        picture.frame.to_rgba(picture.kept, picture.view)
    }

    fn lock(&self) -> MutexGuard<'_, VideoPicture> {
        self.picture.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PartialEq for ShownVideo {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl fmt::Debug for ShownVideo {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("ShownVideo").finish_non_exhaustive()
    }
}

#[cfg(windows)]
pub(crate) mod window {
    use std::sync::Mutex;

    use windows::core::Result;
    use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_R8G8B8A8_UNORM,
    };
    use windows::Win32::Graphics::Dxgi::{IDXGISwapChain1, DXGI_PRESENT};

    use super::{MediaError, ShownVideo, VideoPicture};
    use crate::host_window::composition::{drawing_device, picture_chain};

    impl ShownVideo {
        pub(crate) fn for_window(picture: VideoPicture) -> std::result::Result<Self, MediaError> {
            let queue = PictureQueue::new(&picture)?;
            queue.show(&picture)?;
            Ok(Self {
                picture: Mutex::new(picture),
                queue: Some(queue),
            })
        }

        pub(crate) fn has_room_for(&self, picture: &VideoPicture) -> bool {
            self.queue
                .as_ref()
                .is_some_and(|queue| queue.has_room_for(picture))
        }

        pub(crate) fn show_next(
            &self,
            picture: VideoPicture,
        ) -> std::result::Result<(), MediaError> {
            if let Some(queue) = &self.queue {
                queue.show(&picture)?;
            }
            *self.lock() = picture;
            Ok(())
        }

        pub(crate) fn queue(&self) -> Option<&PictureQueue> {
            self.queue.as_ref()
        }
    }

    pub(crate) struct PictureQueue {
        device: ID3D11Device,
        decodes: bool,
        pub(crate) chain: IDXGISwapChain1,
        pub(crate) size: (u32, u32),
    }

    impl PictureQueue {
        fn new(picture: &VideoPicture) -> Result<Self> {
            let chip = picture.frame.chip();
            let decodes = chip.is_some();
            let device = chip.map_or_else(drawing_device, Ok)?;
            let size = size_in_queue(picture);
            Ok(Self {
                chain: picture_chain(
                    &device,
                    size,
                    DXGI_FORMAT_R8G8B8A8_UNORM,
                    DXGI_ALPHA_MODE_IGNORE,
                )?,
                device,
                decodes,
                size,
            })
        }

        fn has_room_for(&self, picture: &VideoPicture) -> bool {
            let same_device = match picture.frame.chip() {
                Some(chip) => chip == self.device,
                None => !self.decodes,
            };
            same_device && size_in_queue(picture) == self.size
        }

        fn show(&self, picture: &VideoPicture) -> std::result::Result<(), MediaError> {
            let buffer: ID3D11Texture2D = unsafe { self.chain.GetBuffer(0) }?;
            if self.decodes {
                picture.frame.draw(picture.kept, &buffer)?;
            } else {
                let (width, _, rgba) = picture.frame.to_rgba(picture.kept, picture.view)?;
                unsafe {
                    self.device.GetImmediateContext()?.UpdateSubresource(
                        &buffer,
                        0,
                        None,
                        rgba.as_ptr().cast(),
                        width * 4,
                        0,
                    );
                }
            }
            unsafe { self.chain.Present(0, DXGI_PRESENT(0)) }.ok()?;
            Ok(())
        }
    }

    fn size_in_queue(picture: &VideoPicture) -> (u32, u32) {
        if picture.frame.chip().is_some() {
            picture.view
        } else {
            picture.frame.rgba_size(picture.kept, picture.view)
        }
    }
}

#[cfg(all(test, windows, feature = "media-ffmpeg"))]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::media::{h264_test_access_units, VideoCodec, VideoDecoder};
    use crate::ui::{
        ActivityRuntimeCanvasBlendMode, ActivityRuntimeCanvasFrame, ActivityRuntimeCanvasOp,
        ActivityRuntimeCanvasPaintStyle, ActivitySurfaceState,
    };

    const VIDEO: (u32, u32) = (66, 34);

    fn red_and_blue_frames() -> Vec<DecodedVideoFrame> {
        let mut decoder = VideoDecoder::new(VideoCodec::Avc, &[]).unwrap();
        let mut frames = Vec::new();
        for (index, unit) in h264_test_access_units().iter().enumerate() {
            frames.extend(
                decoder
                    .decode(unit.to_vec(), index as i64 * 40_000)
                    .unwrap(),
            );
        }
        frames.extend(decoder.finish().unwrap());
        frames
    }

    fn picture(frame: DecodedVideoFrame, view: (u32, u32)) -> VideoPicture {
        VideoPicture {
            frame,
            kept: VIDEO,
            view,
        }
    }

    // cite: frameworks-base SurfaceView.java#updateSurface
    #[test]
    fn one_queue_takes_all_pictures_of_a_decoder_until_the_view_changes_size() {
        if !VideoCodec::Avc.is_available() {
            return;
        }
        let mut frames = red_and_blue_frames().into_iter();
        let mut next = |view| picture(frames.next().unwrap(), view);
        let shown = ShownVideo::for_window(next(VIDEO)).unwrap();
        let second = next(VIDEO);
        assert!(shown.has_room_for(&second));
        shown.show_next(second).unwrap();
        shown.show_next(next(VIDEO)).unwrap();
        let (_, _, rgba) = shown.rgba().unwrap();
        assert!(rgba[0] < 10 && rgba[2] > 245, "{:?}", &rgba[..4]);

        let larger = next((132, 68));
        let decoded_on_chip = larger.frame.chip().is_some();
        assert_eq!(shown.has_room_for(&larger), !decoded_on_chip);
        let other_decoder = picture(red_and_blue_frames().remove(0), VIDEO);
        assert_eq!(shown.has_room_for(&other_decoder), !decoded_on_chip);
    }

    // cite: frameworks-base SurfaceView.java#clearSurfaceViewPort
    #[test]
    fn app_picture_has_a_hole_where_its_video_is_except_where_the_app_draws_over_it() {
        if !VideoCodec::Avc.is_available() {
            return;
        }
        const BLACK: u32 = 0xff00_0000;
        const WHITE: u32 = 0xffff_ffff;
        let video = Arc::new(ShownVideo::for_renderer(picture(
            red_and_blue_frames().remove(0),
            VIDEO,
        )));
        let frame = |x, y, op| ActivityRuntimeCanvasFrame {
            x,
            y,
            width: 20,
            height: 20,
            ops: vec![op],
        };
        let surface = ActivitySurfaceState {
            message: String::new(),
            text_elements: Vec::new(),
            runtime_canvas_frames: vec![
                frame(
                    10,
                    10,
                    ActivityRuntimeCanvasOp::Video {
                        left: 0.0,
                        top: 0.0,
                        right: 20.0,
                        bottom: 20.0,
                        video: Arc::clone(&video),
                    },
                ),
                frame(
                    15,
                    15,
                    ActivityRuntimeCanvasOp::Rect {
                        left: 0.0,
                        top: 0.0,
                        right: 5.0,
                        bottom: 5.0,
                        color: WHITE,
                        blend_mode: ActivityRuntimeCanvasBlendMode::SrcOver,
                        paint_style: ActivityRuntimeCanvasPaintStyle::Fill,
                    },
                ),
            ],
            overlays: Vec::new(),
            dialogs: Vec::new(),
            window_layers: Vec::new(),
            action_bar: None,
            floating_panel: None,
            window_background: Some(BLACK),
            resource_id_names: Arc::default(),
        };
        let bgra_at = |surface: &ActivitySurfaceState, x: usize, y: usize| {
            crate::skia_renderer::with_premultiplied_surface_pixels(
                40,
                40,
                surface,
                2.0,
                None,
                |pixels, size| {
                    assert_eq!(size, (80, 80));
                    let start = (2 * y * 80 + 2 * x) * 4;
                    Ok(<[u8; 4]>::try_from(&pixels[start..start + 4]).unwrap())
                },
            )
            .unwrap()
        };

        let (cut_out, videos) = surface.cut_out_videos().unwrap();
        assert_eq!(bgra_at(&cut_out, 5, 5), [0, 0, 0, 255]);
        assert_eq!(bgra_at(&cut_out, 12, 12), [0, 0, 0, 0]);
        assert_eq!(bgra_at(&cut_out, 17, 17), [255, 255, 255, 255]);
        let [placed] = &videos[..] else {
            panic!("{} videos", videos.len());
        };
        assert_eq!(
            [placed.left, placed.top, placed.width, placed.height],
            [10.0, 10.0, 20.0, 20.0]
        );

        let [blue, _, red, _] = bgra_at(&surface, 12, 12);
        assert!(red > 245 && blue < 10, "red {red}, blue {blue}");
        assert!(cut_out.cut_out_videos().is_none());
    }
}
