use super::surface::ActivityRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityWindowLayerKind {
    Activity,
    Dialog,
    Popup,
    Toast,
    SubPanel,
    Overlay,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActivityWindowLayerContent {
    None,
    Toast { text: String },
    RuntimeCanvasFrame { frame_index: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityWindowLayer {
    pub window_id: u64,
    pub kind: ActivityWindowLayerKind,
    pub frame: ActivityRect,
    pub dim_amount: Option<f32>,
    pub alpha: f32,
    pub focusable: bool,
    pub touchable: bool,
    pub modal: bool,
    pub draws_own_scrim: bool,
    pub content: ActivityWindowLayerContent,
}

// cite: frameworks-base WindowManager.java#FLAG_DIM_BEHIND, dimAmount
pub fn window_layer_scrim_color(dim_amount: f32) -> u32 {
    let clamped = dim_amount.clamp(0.0, 1.0);
    let alpha = (clamped * 255.0).round() as u32;
    alpha << 24
}

// cite: frameworks-base Toast.java#makeText, show
pub fn toast_pill_frame(
    surface_width: u32,
    surface_height: u32,
    requested: ActivityRect,
    text: &str,
) -> ActivityRect {
    let max_width = surface_width.saturating_sub(32).max(120);
    let longest = text.lines().map(|line| line.chars().count()).max();
    let est_width = ((longest.unwrap_or_default() as u32)
        .saturating_mul(9)
        .saturating_add(40))
    .max(requested.width)
    .clamp(120, max_width);
    let height = requested.height.clamp(40, 88);
    let x = if requested.width > 0 && requested.x + est_width <= surface_width {
        requested.x
    } else {
        surface_width.saturating_sub(est_width) / 2
    };
    let max_y = surface_height.saturating_sub(height.saturating_add(16));
    let y = if requested.y > 0 && requested.y <= max_y {
        requested.y
    } else {
        surface_height.saturating_sub(height.saturating_add(64))
    };
    ActivityRect {
        x,
        y,
        width: est_width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base WindowManager.java#FLAG_DIM_BEHIND, dimAmount
    #[test]
    fn window_layer_scrim_color_scales_alpha_channel() {
        assert_eq!(window_layer_scrim_color(0.0), 0x0000_0000);
        assert_eq!(window_layer_scrim_color(0.5), 0x8000_0000);
        assert_eq!(window_layer_scrim_color(1.0), 0xff00_0000);
        assert_eq!(window_layer_scrim_color(2.5), 0xff00_0000);
    }

    // cite: frameworks-base Toast.java#makeText, show
    #[test]
    fn toast_pill_frame_clamps_within_surface_bounds() {
        let pill = toast_pill_frame(
            360,
            640,
            ActivityRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            "Saved",
        );
        assert!(pill.width >= 120 && pill.width <= 328);
        assert!(pill.x + pill.width <= 360);
        assert!(pill.y + pill.height <= 640);
    }
}
