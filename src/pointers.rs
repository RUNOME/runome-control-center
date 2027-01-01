//! The page for the mouse and the touchpad, with a place to try them.

use std::time::Duration;

use rlibadwaita::widgets::{Page, RowContent};
use rtk::{
    Align, Rect,
    window::{Id, Ui},
};
use runome_settings_daemon::{Settings, settings::MAX_POINTER_SPEED};

use crate::{
    hardware::Pointers,
    preferences::{row, show_gestures, toggle},
    services::Services,
};

/// How often the page looks for devices that were plugged in or out.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

/// What the user last did in the place for trying.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tried {
    #[default]
    Nothing,
    Click,
    DoubleClick,
    RightClick,
    MiddleClick,
    Scrolling,
}

impl Tried {
    fn text(self) -> &'static str {
        match self {
            Tried::Nothing => "Click, double-click, right-click or scroll here",
            Tried::Click => "Click",
            Tried::DoubleClick => "Double-click",
            Tried::RightClick => "Right-click",
            Tried::MiddleClick => "Middle click",
            Tried::Scrolling => "Scrolling",
        }
    }
}

/// Between the lines that move when the user scrolls.
const STRIPE_DISTANCE: f32 = 24.0;

/// A place that shows what the desktop hears from the mouse or touchpad.
#[derive(Debug, Default)]
pub struct TestPlace {
    tried: Tried,
    /// How far the stripes were scrolled.
    offset: f32,
    /// Where it was drawn last.
    place: Rect,
}

impl TestPlace {
    /// Takes the scrolling over the place before the page does.
    pub fn take_scroll(&mut self, ui: &mut Ui, page: Rect) {
        if let Some(step) = ui.take_scroll(self.place.intersection(&page)) {
            self.tried = Tried::Scrolling;
            self.offset = (self.offset - step.y).rem_euclid(STRIPE_DISTANCE);
        }
    }

    fn show(&mut self, page: &mut Page) {
        const HEIGHT: f32 = 120.0;
        const RADIUS: f32 = 12.0;
        page.title("Try It Here");
        let place = page.space(HEIGHT);
        self.place = place;
        let response = page.ui.sense(Id::new("test place"), place);
        self.tried = match response.pressed {
            Some((_, 2)) => Tried::DoubleClick,
            Some(_) => Tried::Click,
            None if response.menu_at.is_some() => Tried::RightClick,
            None if response.middle_at.is_some() => Tried::MiddleClick,
            None => self.tried,
        };
        let palette = page.style.palette;
        let is_lit = response.is_held || matches!(self.tried, Tried::Scrolling);
        let color = if response.is_held {
            palette.control_hover
        } else {
            palette.card
        };
        let first = place.y + self.offset;
        page.ui.canvas.draw_rounded(place, RADIUS, |canvas| {
            canvas.fill(place, color);
            let mut y = first - STRIPE_DISTANCE;
            while is_lit && y < place.bottom() {
                canvas.fill(Rect::new(place.x, y, place.width, 1.0), palette.popover_border);
                y += STRIPE_DISTANCE;
            }
        });
        page.ui
            .canvas
            .stroke_rounded(place, RADIUS, 1.0, palette.popover_border);
        let style = page.style.bold().align(Align::Center);
        page.ui.text.draw(page.ui.canvas, self.tried.text(), place, style);
    }
}

/// Shows the slider for a speed from slow to fast.
fn speed(page: &mut Page, services: &mut Services, title: &str, field: fn(&mut Settings) -> &mut i32) {
    let top_speed = MAX_POINTER_SPEED as f32;
    let used = *field(&mut services.settings.settings().clone()) as f32;
    let content = RowContent {
        subtitle: "Slow to fast",
        ..row(title)
    };
    if let Some(chosen) = page.slider(content, (used / top_speed + 1.0) / 2.0) {
        let speed = ((chosen * 2.0 - 1.0) * top_speed).round() as i32;
        services.settings.change(|settings| *field(settings) = speed);
    }
}

fn show_mouse(page: &mut Page, services: &mut Services) {
    page.group("Mouse", 3);
    speed(page, services, "Pointer Speed", |settings| &mut settings.pointer_speed);
    let acceleration = "Fast movements go further, which some games dislike";
    toggle(page, services, "Mouse Acceleration", acceleration, |settings| {
        &mut settings.has_mouse_acceleration
    });
    let natural = "Content moves with the wheel, not against it";
    toggle(page, services, "Natural Scrolling", natural, |settings| {
        &mut settings.has_mouse_natural_scrolling
    });
}

fn show_touchpad(page: &mut Page, services: &mut Services) {
    const ROWS_WHEN_ON: usize = 9;
    let is_on = services.settings.settings().is_touchpad_on;
    page.group("Touchpad", if is_on { ROWS_WHEN_ON } else { 1 });
    toggle(page, services, "Use the Touchpad", "", |settings| {
        &mut settings.is_touchpad_on
    });
    if !is_on {
        return;
    }
    speed(page, services, "Touchpad Speed", |settings| {
        &mut settings.touchpad_speed
    });
    let tapping = "Tap to click, or tap with two fingers to right-click";
    toggle(page, services, "Tap to Click", tapping, |settings| {
        &mut settings.has_tap_to_click
    });
    let corner = "Press the lower right corner to right-click";
    toggle(page, services, "Right-Click in the Corner", corner, |settings| {
        &mut settings.has_corner_click
    });
    let natural = "Content follows your fingers";
    toggle(page, services, "Natural Scrolling", natural, |settings| {
        &mut settings.has_natural_scrolling
    });
    let edge = "Scroll at the right edge with one finger";
    toggle(page, services, "Scroll at the Edge", edge, |settings| {
        &mut settings.has_edge_scrolling
    });
    let pages = "Swipe sideways in the overview, where three fingers always work";
    toggle(page, services, "Turn Pages With Two Fingers", pages, |settings| {
        &mut settings.has_two_finger_pages
    });
    let typing = "The pointer stays where it is when your hand rests on the pad";
    toggle(page, services, "Off While Typing", typing, |settings| {
        &mut settings.is_touchpad_off_while_typing
    });
    let with_mouse = "The touchpad comes back when the mouse is unplugged";
    toggle(
        page,
        services,
        "Off While a Mouse Is Connected",
        with_mouse,
        |settings| &mut settings.is_touchpad_off_with_mouse,
    );
}

pub fn show(page: &mut Page, services: &mut Services, pointers: Pointers, test_place: &mut TestPlace) {
    page.ui.redraw_after(LOOK_AGAIN);
    test_place.show(page);
    page.group("General", 1);
    toggle(
        page,
        services,
        "Left-Handed Buttons",
        "The right button is the main one",
        |settings| &mut settings.is_left_handed,
    );
    // Without any known device the usual settings are better than none.
    if pointers.has_mouse || !pointers.has_touchpad {
        show_mouse(page, services);
    }
    if pointers.has_touchpad {
        show_touchpad(page, services);
    }
    if pointers.has_touchpad || pointers.has_touchscreen {
        show_gestures(page);
    }
}
