use super::surface::ActivityRect;

pub const GUI_NAV_BAR_HEIGHT: u32 = 40;
const GUI_BACK_BUTTON_WIDTH: u32 = 64;
const GUI_BACK_BUTTON_HEIGHT: u32 = 28;
const GUI_FULLSCREEN_BUTTON_WIDTH: u32 = 40;
const GUI_FULLSCREEN_BUTTON_MARGIN: u32 = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuiNavBarState {
    pub hovered: bool,
    pub pressed: bool,
    pub fullscreen_hovered: bool,
    pub fullscreen_pressed: bool,
    /// The window is full screen, so the button shows "leave full screen".
    pub fullscreen_active: bool,
    pub fullscreen_hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiNavBarLayout {
    pub bar_rect: ActivityRect,
    pub back_button_rect: ActivityRect,
    pub fullscreen_button_rect: ActivityRect,
}

pub fn gui_nav_bar_layout(surface_width: u32, app_height: u32) -> GuiNavBarLayout {
    let bar_rect = ActivityRect {
        x: 0,
        y: app_height,
        width: surface_width,
        height: GUI_NAV_BAR_HEIGHT,
    };
    let button_width = GUI_BACK_BUTTON_WIDTH.min(surface_width);
    let button_height = GUI_BACK_BUTTON_HEIGHT.min(GUI_NAV_BAR_HEIGHT);
    let button_x = surface_width.saturating_sub(button_width) / 2;
    let button_y = app_height.saturating_add(GUI_NAV_BAR_HEIGHT.saturating_sub(button_height) / 2);

    // The full-screen button sits at the right edge. It is dropped (zero
    // width) when the bar is too narrow to keep it clear of the back button.
    let fullscreen_width =
        if surface_width >= button_x + button_width + GUI_FULLSCREEN_BUTTON_WIDTH * 2 {
            GUI_FULLSCREEN_BUTTON_WIDTH
        } else {
            0
        };
    let fullscreen_x = surface_width
        .saturating_sub(fullscreen_width)
        .saturating_sub(GUI_FULLSCREEN_BUTTON_MARGIN);

    GuiNavBarLayout {
        bar_rect,
        back_button_rect: ActivityRect {
            x: button_x,
            y: button_y,
            width: button_width,
            height: button_height,
        },
        fullscreen_button_rect: ActivityRect {
            x: fullscreen_x,
            y: button_y,
            width: fullscreen_width,
            height: button_height,
        },
    }
}

pub fn hit_test_gui_nav_bar_back(point: (f64, f64), surface_width: u32, app_height: u32) -> bool {
    hit_test_rect(
        point,
        gui_nav_bar_layout(surface_width, app_height).back_button_rect,
    )
}

pub fn hit_test_gui_nav_bar_fullscreen(
    point: (f64, f64),
    surface_width: u32,
    app_height: u32,
) -> bool {
    hit_test_rect(
        point,
        gui_nav_bar_layout(surface_width, app_height).fullscreen_button_rect,
    )
}

pub fn hit_test_gui_nav_bar_fullscreen_button(
    state: &GuiNavBarState,
    point: (f64, f64),
    surface_width: u32,
    app_height: u32,
) -> bool {
    !state.fullscreen_hidden && hit_test_gui_nav_bar_fullscreen(point, surface_width, app_height)
}

fn hit_test_rect(point: (f64, f64), rect: ActivityRect) -> bool {
    if point.0 < 0.0 || point.1 < 0.0 {
        return false;
    }
    point.0 >= f64::from(rect.x)
        && point.0 < f64::from(rect.x.saturating_add(rect.width))
        && point.1 >= f64::from(rect.y)
        && point.1 < f64::from(rect.y.saturating_add(rect.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_back_button_below_app_surface() {
        let layout = gui_nav_bar_layout(420, 760);
        assert_eq!(layout.bar_rect.x, 0);
        assert_eq!(layout.bar_rect.y, 760);
        assert_eq!(layout.bar_rect.width, 420);
        assert_eq!(layout.bar_rect.height, GUI_NAV_BAR_HEIGHT);
        assert_eq!(layout.back_button_rect.x, 178);
        assert_eq!(layout.back_button_rect.y, 766);
        assert_eq!(layout.back_button_rect.width, 64);
        assert_eq!(layout.back_button_rect.height, 28);
    }

    #[test]
    fn hit_tests_back_button_rect_precisely() {
        assert!(hit_test_gui_nav_bar_back((210.0, 780.0), 420, 760));
        assert!(!hit_test_gui_nav_bar_back((210.0, 759.0), 420, 760));
        assert!(!hit_test_gui_nav_bar_back((10.0, 780.0), 420, 760));
        assert!(!hit_test_gui_nav_bar_back((410.0, 780.0), 420, 760));
    }

    // Truth origin: plain arithmetic on the layout constants (button 40 wide,
    // 12 from the right edge): on a 420-wide bar the button spans x 368..408.
    #[test]
    fn places_fullscreen_button_at_the_right_edge() {
        let layout = gui_nav_bar_layout(420, 760);
        assert_eq!(layout.fullscreen_button_rect.x, 368);
        assert_eq!(layout.fullscreen_button_rect.width, 40);
        assert_eq!(layout.fullscreen_button_rect.y, 766);
        assert!(hit_test_gui_nav_bar_fullscreen((380.0, 780.0), 420, 760));
        assert!(!hit_test_gui_nav_bar_fullscreen((367.0, 780.0), 420, 760));
        assert!(!hit_test_gui_nav_bar_fullscreen((408.0, 780.0), 420, 760));
        assert!(!hit_test_gui_nav_bar_back((380.0, 780.0), 420, 760));
    }

    #[test]
    fn a_docked_window_has_no_fullscreen_button_by_the_vm_try_of_24_dec_2026() {
        let shown = GuiNavBarState::default();
        let hidden = GuiNavBarState {
            fullscreen_hidden: true,
            ..GuiNavBarState::default()
        };
        assert!(hit_test_gui_nav_bar_fullscreen_button(
            &shown,
            (380.0, 780.0),
            420,
            760
        ));
        assert!(!hit_test_gui_nav_bar_fullscreen_button(
            &hidden,
            (380.0, 780.0),
            420,
            760
        ));
        assert!(hit_test_gui_nav_bar_back((210.0, 780.0), 420, 760));
    }

    // Truth origin: plain arithmetic. A 100-wide bar cannot hold the back
    // button (64) and a clear 40-wide button, so the full-screen button is
    // dropped and nothing hits.
    #[test]
    fn drops_fullscreen_button_on_a_narrow_bar() {
        let layout = gui_nav_bar_layout(100, 760);
        assert_eq!(layout.fullscreen_button_rect.width, 0);
        assert!(!hit_test_gui_nav_bar_fullscreen((90.0, 780.0), 100, 760));
    }
}
