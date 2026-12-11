//! Full-screen layout: the app window (logical size, nav bar included) is
//! scaled uniformly to fit the monitor and centred, with black bars where the
//! aspect ratios differ.

/// Where the scaled app window sits inside a full-screen surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FullscreenFit {
    /// Pixels per logical pixel.
    pub scale: f32,
    /// Size in pixels of the scaled app window.
    pub content_width: u32,
    pub content_height: u32,
    /// Top-left corner of the scaled app window in the surface, in pixels.
    pub offset_x: u32,
    pub offset_y: u32,
}

/// Fits a `window_width` x `window_height` logical window into a
/// `surface_width` x `surface_height` pixel surface. Returns `None` when any
/// size is zero.
pub fn fit_fullscreen(
    window_width: u32,
    window_height: u32,
    surface_width: u32,
    surface_height: u32,
) -> Option<FullscreenFit> {
    if window_width == 0 || window_height == 0 || surface_width == 0 || surface_height == 0 {
        return None;
    }
    let scale = (surface_width as f32 / window_width as f32)
        .min(surface_height as f32 / window_height as f32);
    let content_width = ((window_width as f32 * scale).round() as u32).clamp(1, surface_width);
    let content_height = ((window_height as f32 * scale).round() as u32).clamp(1, surface_height);

    Some(FullscreenFit {
        scale,
        content_width,
        content_height,
        offset_x: (surface_width - content_width) / 2,
        offset_y: (surface_height - content_height) / 2,
    })
}

impl FullscreenFit {
    /// Maps a pixel position in the surface to a logical position in the app
    /// window.
    pub fn logical_point(&self, x: f64, y: f64) -> (f64, f64) {
        let scale = f64::from(self.scale);
        (
            (x - f64::from(self.offset_x)) / scale,
            (y - f64::from(self.offset_y)) / scale,
        )
    }
}

/// Copies `content` (`content_width` x `content_height`) into `surface`
/// (`surface_width` pixels per row) at the fit's offset and clears the rest to
/// opaque black. `surface` must hold `surface_width * surface_height` pixels
/// and `content` must hold `content_width * content_height` pixels.
pub fn compose_centered(
    fit: &FullscreenFit,
    content: &[u32],
    surface: &mut [u32],
    surface_width: u32,
) {
    const BLACK: u32 = 0xff00_0000;
    surface.fill(BLACK);
    let content_width = fit.content_width as usize;
    let surface_width = surface_width as usize;
    if content_width == 0 || surface_width == 0 {
        return;
    }
    for (row, source) in content.chunks_exact(content_width).enumerate() {
        let start = (fit.offset_y as usize + row) * surface_width + fit.offset_x as usize;
        let Some(target) = surface.get_mut(start..start + content_width) else {
            return;
        };
        target.copy_from_slice(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Truth origin: plain arithmetic. A 960x540 window on a 1920x1080 surface
    // is exactly 2x with no bars (REPORT.md 7b: TV apps are 960x540 dp at
    // 1920x1080).
    #[test]
    fn tv_window_on_full_hd_fills_the_surface_at_2x() {
        let fit = fit_fullscreen(960, 540, 1920, 1080).unwrap();
        assert_eq!(fit.scale, 2.0);
        assert_eq!((fit.content_width, fit.content_height), (1920, 1080));
        assert_eq!((fit.offset_x, fit.offset_y), (0, 0));
    }

    // Truth origin: plain arithmetic. 960x540 on a 1920x1200 (16:10) surface is
    // limited by width: 2x, content 1920x1080, 60 px bars above and below.
    #[test]
    fn narrower_aspect_gets_bars_top_and_bottom() {
        let fit = fit_fullscreen(960, 540, 1920, 1200).unwrap();
        assert_eq!(fit.scale, 2.0);
        assert_eq!((fit.content_width, fit.content_height), (1920, 1080));
        assert_eq!((fit.offset_x, fit.offset_y), (0, 60));
    }

    // Truth origin: plain arithmetic. A portrait 420x800 window on 1920x1080 is
    // limited by height: scale 1080/800 = 1.35, content 567x1080, bars left and
    // right of (1920 - 567) / 2 = 676 (integer division).
    #[test]
    fn portrait_window_gets_bars_left_and_right() {
        let fit = fit_fullscreen(420, 800, 1920, 1080).unwrap();
        assert_eq!(fit.scale, 1.35);
        assert_eq!((fit.content_width, fit.content_height), (567, 1080));
        assert_eq!((fit.offset_x, fit.offset_y), (676, 0));
    }

    #[test]
    fn zero_sizes_have_no_fit() {
        assert!(fit_fullscreen(0, 540, 1920, 1080).is_none());
        assert!(fit_fullscreen(960, 540, 1920, 0).is_none());
    }

    // Truth origin: plain arithmetic on the portrait case above: the surface
    // pixel (676 + 270, 540) is the content pixel (270, 540), which is the
    // logical point (270 / 1.35, 540 / 1.35) = (200, 400).
    #[test]
    fn pointer_maps_back_to_logical_coordinates() {
        let fit = fit_fullscreen(420, 800, 1920, 1080).unwrap();
        let (x, y) = fit.logical_point(676.0 + 270.0, 540.0);
        assert!((x - 200.0).abs() < 1e-3, "x was {x}");
        assert!((y - 400.0).abs() < 1e-3, "y was {y}");
    }

    // Truth origin: constructed 4x4 surface with a 2x2 content block: the block
    // lands at the offset, everything else is opaque black.
    #[test]
    fn compose_centres_content_on_black() {
        let fit = FullscreenFit {
            scale: 1.0,
            content_width: 2,
            content_height: 2,
            offset_x: 1,
            offset_y: 1,
        };
        let content = [0xff11_1111, 0xff22_2222, 0xff33_3333, 0xff44_4444];
        let mut surface = vec![0xffff_ffff; 16];
        compose_centered(&fit, &content, &mut surface, 4);
        let black = 0xff00_0000;
        assert_eq!(
            surface,
            vec![
                black,
                black,
                black,
                black, //
                black,
                0xff11_1111,
                0xff22_2222,
                black, //
                black,
                0xff33_3333,
                0xff44_4444,
                black, //
                black,
                black,
                black,
                black,
            ]
        );
    }
}
