//! A small drawing of a screen that explains settings.

use rlibadwaita::widgets::Page;
use rtk::{Color, Point, Rect, Size};

pub const MODEL_HEIGHT: f32 = 160.0;
const SCREEN: Size = Size::new(224.0, 140.0);
const SCREEN_RADIUS: f32 = 6.0;
const PANEL_HEIGHT: f32 = 8.0;
const PANEL_RADIUS: f32 = 3.0;

/// Draws a screen with its top bar in the middle of a place and returns the desktop below the bar.
pub fn draw_screen(page: &mut Page, place: Rect) -> Rect {
    let screen = Rect::centered_at(place.center(), SCREEN);
    let color = page.style.palette.control;
    page.ui.canvas.fill_rounded(screen, SCREEN_RADIUS, color);
    let (panel, desktop) = screen.split_top(PANEL_HEIGHT);
    page.ui.canvas.fill_rounded(panel, PANEL_RADIUS, Color::BLACK);
    desktop
}

/// Draws a window with a title bar and some lines of text.
pub fn draw_window(page: &mut Page, window: Rect, is_active: bool) {
    const RADIUS: f32 = 4.0;
    const TITLE_HEIGHT: f32 = 9.0;
    let palette = page.style.palette;
    let title_color = if is_active {
        palette.accent
    } else {
        palette.control_hover
    };
    page.ui.canvas.fill_rounded(window, RADIUS, palette.popover);
    page.ui
        .canvas
        .stroke_rounded(window, RADIUS, 1.0, palette.popover_border);
    let (title, _) = window.split_top(TITLE_HEIGHT);
    page.ui.canvas.fill_rounded(title, RADIUS, title_color);
}

/// Marks a corner of the screen the pointer goes to.
pub fn draw_corner_mark(page: &mut Page, corner: Point) {
    const RINGS: [(f32, f32); 3] = [(26.0, 0.25), (17.0, 0.45), (8.0, 1.0)];
    let accent = page.style.palette.accent;
    let area = Rect::new(corner.x, corner.y, RINGS[0].0, RINGS[0].0);
    page.ui.canvas.draw_rounded(area, 0.0, |canvas| {
        for (radius, opacity) in RINGS {
            canvas.fill_circle(corner, radius, accent.with_opacity(opacity));
        }
    });
}
