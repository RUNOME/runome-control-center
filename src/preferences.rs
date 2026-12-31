//! The pages for multitasking, notifications and accessibility, with helpers for all pages.

use rlibadwaita::widgets::{Page, RowContent};
use rtk::{Point, Rect};
use runome_settings_daemon::Settings;

use crate::{
    app::Ask,
    choice::{Choice, Installed, scale_text},
    hardware::Pointers,
    screen_model::{MODEL_HEIGHT, draw_corner_mark, draw_screen, draw_window},
    services::Services,
};

pub fn row(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Shows a switch for one setting and flips the setting with it.
pub fn toggle(
    page: &mut Page,
    services: &mut Services,
    title: &str,
    subtitle: &str,
    field: fn(&mut Settings) -> &mut bool,
) {
    let is_on = *field(&mut services.settings.settings().clone());
    if page.switch(RowContent { subtitle, ..row(title) }, is_on) {
        services.settings.change(|settings| *field(settings) = !is_on);
    }
}

/// What fingers do on a touchpad or a touchscreen.
const GESTURES: [(&str, &str); 4] = [
    ("Switch Workspaces", "Swipe left or right"),
    ("Open the Overview", "Swipe up"),
    ("Show All Apps", "Swipe up twice"),
    ("Back to the Desktop", "Swipe down"),
];

pub fn show_gestures(page: &mut Page) {
    page.group("Gestures With Three Fingers", GESTURES.len());
    for (name, movement) in GESTURES {
        page.value(row(name), movement);
    }
}

/// Draws the two settings for the edges of the screen.
fn draw_edges(page: &mut Page) {
    const WINDOW_WIDTH_SHARE: f32 = 0.4;
    const WINDOW_HEIGHT_SHARE: f32 = 0.55;
    let places = page.columns(2, MODEL_HEIGHT);
    let desktop = draw_screen(page, places[0]);
    let size = rtk::Size::new(desktop.width * WINDOW_WIDTH_SHARE, desktop.height * WINDOW_HEIGHT_SHARE);
    draw_window(page, Rect::centered_at(desktop.center(), size), false);
    draw_corner_mark(page, Point::new(desktop.x, desktop.y));
    let desktop = draw_screen(page, places[1]);
    let (left, right) = desktop.split_left(desktop.width / 2.0);
    draw_window(page, left.inset(2.0), true);
    draw_window(page, right.inset(2.0), false);
}

pub fn show_multitasking(page: &mut Page, services: &mut Services, pointers: Pointers) {
    draw_edges(page);
    page.group("", 3);
    let corner = "Touch the top left corner to open the overview";
    toggle(page, services, "Hot Corner", corner, |settings| {
        &mut settings.has_hot_corner
    });
    let edges = "Drag windows to the top, left or right edge to resize them";
    toggle(page, services, "Active Screen Edges", edges, |settings| {
        &mut settings.has_active_edges
    });
    let tiles = "Two or more windows share the screen on their own";
    toggle(page, services, "Windows Side by Side", tiles, |settings| {
        &mut settings.tiles_windows
    });
    if pointers.has_touchpad || pointers.has_touchscreen {
        show_gestures(page);
    }
}

pub fn show_accessibility(page: &mut Page, services: &mut Services) -> Option<Ask> {
    page.group("Seeing", 2);
    let still = "Windows and menus appear at once instead of moving";
    toggle(page, services, "Reduce Animation", still, |settings| {
        &mut settings.has_reduced_motion
    });
    let size = RowContent {
        subtitle: "The size of text, windows and pictures",
        ..row("Scale")
    };
    let scale = scale_text(services.settings.settings().scale_percent);
    let asks_for_scale = page.drop_down(size, &scale);
    page.group("Typing", 2);
    show_keyboard_switch(page, services);
    let repeat = "A key that is held down types again and again";
    toggle(page, services, "Repeat Keys", repeat, |settings| {
        &mut settings.has_key_repeat
    });
    page.group("Pointing", 1);
    let left_handed = "The right button is the main one";
    toggle(page, services, "Left-Handed Buttons", left_handed, |settings| {
        &mut settings.is_left_handed
    });
    asks_for_scale.then_some(Ask::Choose(Choice::Scale))
}

/// Shows the switch for the keyboard on the screen, which is on two pages.
pub fn show_keyboard_switch(page: &mut Page, services: &mut Services) {
    let subtitle = "Shows a keyboard whenever text can be typed, not only after a touch";
    toggle(page, services, "On-Screen Keyboard", subtitle, |settings| {
        &mut settings.has_screen_keyboard
    });
}

pub fn show_notifications(page: &mut Page, services: &mut Services, installed: &Installed) {
    page.group("", 1);
    let subtitle = "Notifications wait in the list below the clock";
    toggle(page, services, "Do Not Disturb", subtitle, |settings| {
        &mut settings.is_do_not_disturb
    });
    page.group("Apps That May Notify", installed.shown_apps.len());
    for app in &installed.shown_apps {
        let is_quiet = services.settings.settings().quiet_apps.contains(&app.id);
        let content = RowContent {
            icon: Some(&app.icon),
            ..row(&app.name)
        };
        if page.switch_named(&app.id, content, !is_quiet) {
            services.settings.change(|settings| {
                settings.quiet_apps.retain(|id| *id != app.id);
                if !is_quiet {
                    settings.quiet_apps.push(app.id.clone());
                }
            });
        }
    }
}
