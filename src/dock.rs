//! The page for the bar with the applications.

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use rtk::{Point, Rect, Size};
use runome_settings_daemon::{
    Settings,
    settings::{DockPlace, MAX_DOCK_ICON_SIZE, MIN_DOCK_ICON_SIZE},
};

use crate::{
    preferences::{row, toggle},
    screen_model::{MODEL_HEIGHT, draw_screen},
    services::Services,
};

const BUTTON_WIDTH: f32 = 92.0;

const DOCK_PLACES: [(DockPlace, &str, &str); 4] = [
    (DockPlace::Left, "Left", ""),
    (DockPlace::Right, "Right", ""),
    (DockPlace::Bottom, "Bottom", ""),
    (
        DockPlace::OverviewOnly,
        "Only in the Overview",
        "The desktop stays free until you open the overview",
    ),
];

/// Draws the screen with the dock where it is now.
fn draw_dock(page: &mut Page, settings: &Settings) {
    const BAR: f32 = 16.0;
    const MARK: f32 = 8.0;
    const MARK_DISTANCE: f32 = 13.0;
    const MARK_COUNT: usize = 5;
    const FLOATING_SHARE: f32 = 0.6;
    const RADIUS: f32 = 3.0;
    let space = page.space(MODEL_HEIGHT);
    let accent = page.style.palette.accent;
    let desktop = draw_screen(page, space);
    let is_vertical = matches!(settings.dock_place, DockPlace::Left | DockPlace::Right);
    let side = if is_vertical { desktop.height } else { desktop.width };
    let share = if settings.is_dock_full_length {
        1.0
    } else {
        FLOATING_SHARE
    };
    let length = side * share;
    let half = BAR / 2.0;
    let (center, size) = match settings.dock_place {
        DockPlace::Left => ((desktop.x + half, desktop.center().y), (BAR, length)),
        DockPlace::Right => ((desktop.right() - half, desktop.center().y), (BAR, length)),
        DockPlace::Bottom => ((desktop.center().x, desktop.bottom() - half), (length, BAR)),
        DockPlace::OverviewOnly => return,
    };
    let bar = Rect::centered_at(Point::new(center.0, center.1), Size::new(size.0, size.1));
    let canvas = &mut *page.ui.canvas;
    canvas.fill_rounded(bar, RADIUS, rtk::Color::BLACK);
    for index in 0..MARK_COUNT {
        let along = (index as f32 - (MARK_COUNT as f32 - 1.0) / 2.0) * MARK_DISTANCE;
        let middle = if is_vertical {
            Point::new(bar.center().x, bar.center().y + along)
        } else {
            Point::new(bar.center().x + along, bar.center().y)
        };
        canvas.fill_rounded(Rect::centered_at(middle, Size::new(MARK, MARK)), RADIUS, accent);
    }
}

pub fn show(page: &mut Page, services: &mut Services) {
    let settings = services.settings.settings().clone();
    draw_dock(page, &settings);
    page.group("Position on Screen", DOCK_PLACES.len());
    for (place, title, subtitle) in DOCK_PLACES {
        let content = RowContent { subtitle, ..row(title) };
        if page.option(content, settings.dock_place == place) {
            services.settings.change(|settings| settings.dock_place = place);
        }
    }
    if settings.dock_place != DockPlace::OverviewOnly {
        page.group("Look", 4);
        let range = (MAX_DOCK_ICON_SIZE - MIN_DOCK_ICON_SIZE) as f32;
        let position = (settings.dock_icon_size - MIN_DOCK_ICON_SIZE) as f32 / range;
        let subtitle = format!("{} pixels", settings.dock_icon_size);
        let content = RowContent {
            subtitle: &subtitle,
            ..row("Icon Size")
        };
        if let Some(chosen) = page.slider(content, position) {
            let size = MIN_DOCK_ICON_SIZE + (chosen * range).round() as u32;
            services.settings.change(|settings| settings.dock_icon_size = size);
        }
        let full = "The dock reaches from one end of the screen to the other";
        toggle(page, services, "Panel Mode", full, |settings| {
            &mut settings.is_dock_full_length
        });
        let hiding = "The dock leaves when a window needs the space";
        toggle(page, services, "Auto-Hide the Dock", hiding, |settings| {
            &mut settings.is_dock_auto_hidden
        });
        let everywhere = "Every screen gets a dock, and not only the main one";
        toggle(page, services, "Show on All Screens", everywhere, |settings| {
            &mut settings.is_dock_on_all_screens
        });
    }
    page.group("Apps", 1);
    let content = RowContent {
        subtitle: "Right-click an app in the dock to pin or unpin it",
        ..row("Pinned Apps")
    };
    let reset = RowButton {
        label: "Reset",
        kind: ButtonKind::Normal,
        width: BUTTON_WIDTH,
    };
    let count = usize::from(settings.has_own_pins);
    if page.buttons("pinned", content, &[reset][..count]).is_some() {
        services.settings.change(|settings| {
            settings.has_own_pins = false;
            settings.pinned_apps.clear();
        });
    }
}
