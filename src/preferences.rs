//! The pages for what the settings service keeps.

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent, Thumbnails};
use rtk::{
    Rect,
    apps::{App, AppSystem},
};
use runome_settings_daemon::{
    Settings,
    settings::{
        DockPlace, HOURS_PER_DAY, MAX_DOCK_ICON_SIZE, MAX_POINTER_SPEED, MAX_SCALE_PERCENT, MIN_DOCK_ICON_SIZE,
        MIN_SCALE_PERCENT, hour_text,
    },
};

use crate::{
    app::Ask,
    layouts::{self, Layout},
    services::Services,
};

const NEVER: u32 = 0;
const LOCK_MINUTES: [u32; 9] = [NEVER, 1, 2, 3, 5, 10, 15, 30, 60];
const SUSPEND_MINUTES: [u32; 8] = [NEVER, 5, 15, 30, 45, 60, 90, 120];
const AUTOMATIC_SCALE: u32 = 0;
const SCALE_STEP_PERCENT: usize = 25;
const PREVIEW_HEIGHT: f32 = 160.0;
const PREVIEW_RADIUS: f32 = 12.0;
const BUTTON_WIDTH: f32 = 92.0;

/// What this computer has to choose from.
pub struct Installed {
    pub layouts: Vec<Layout>,
    pub input_methods: Vec<App>,
    pub apps: Vec<App>,
}

impl Installed {
    pub fn read() -> Self {
        let apps = AppSystem::load_all();
        let input_methods = apps.apps().iter().filter(|app| app.is_input_method);
        Self {
            layouts: layouts::read(),
            input_methods: input_methods.cloned().collect(),
            apps: apps.apps().to_vec(),
        }
    }
}

/// A setting that is picked from a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    LockAfter,
    SuspendAfter,
    Scale,
    KeyboardLayout,
    InputMethod,
    NightLightStart,
    NightLightEnd,
}

pub fn minutes_text(minutes: u32) -> String {
    match minutes {
        NEVER => "Never".to_owned(),
        1 => "After 1 minute".to_owned(),
        _ => format!("After {minutes} minutes"),
    }
}

pub fn scale_text(percent: u32) -> String {
    match percent {
        AUTOMATIC_SCALE => "Automatic".to_owned(),
        _ => format!("{percent}%"),
    }
}

pub fn scales() -> Vec<u32> {
    let steps = (MIN_SCALE_PERCENT..=MAX_SCALE_PERCENT).step_by(SCALE_STEP_PERCENT);
    std::iter::once(AUTOMATIC_SCALE).chain(steps).collect()
}

/// Returns the hour at a position of a list with all hours of a day.
fn hour_at(position: usize) -> u8 {
    u8::try_from(position).unwrap_or_default()
}

/// Returns the name of a layout, or its code when this computer does not know it.
fn layout_name<'a>(layouts: &'a [Layout], code: &'a str) -> &'a str {
    if code.is_empty() {
        return Choice::OWN_LAYOUT;
    }
    let known = layouts.iter().find(|layout| layout.code == code);
    known.map_or(code, |layout| &layout.name)
}

/// Lists names after one that stands for no value, with the position of the value in use.
fn with_none<'a>(
    none: &str,
    values: impl Iterator<Item = (&'a String, &'a String)>,
    used: &str,
) -> (Vec<String>, Option<usize>) {
    let (mut names, mut codes) = (vec![none.to_owned()], vec![""]);
    for (name, code) in values {
        names.push(name.clone());
        codes.push(code);
    }
    (names, codes.iter().position(|code| *code == used))
}

impl Choice {
    const OWN_LAYOUT: &'static str = "Layout of This Computer";
    const NO_INPUT_METHOD: &'static str = "None";

    pub fn title(self) -> &'static str {
        match self {
            Choice::LockAfter => "Lock the Screen",
            Choice::SuspendAfter => "Go to Sleep",
            Choice::Scale => "Scale",
            Choice::KeyboardLayout => "Keyboard Layout",
            Choice::InputMethod => "Input Method",
            Choice::NightLightStart => "Night Light From",
            Choice::NightLightEnd => "Night Light To",
        }
    }

    /// Lists the names to pick from with the position of the one in use.
    pub fn items(self, settings: &Settings, installed: &Installed) -> (Vec<String>, Option<usize>) {
        let with_position = |values: &[u32], used: u32, text: fn(u32) -> String| {
            let names = values.iter().map(|value| text(*value)).collect();
            (names, values.iter().position(|value| *value == used))
        };
        let hours = |used: u8| {
            let names = (0..HOURS_PER_DAY).map(|hour| hour_text(hour, settings.is_clock_24h));
            (names.collect(), Some(usize::from(used)))
        };
        match self {
            Choice::LockAfter => with_position(&LOCK_MINUTES, settings.lock_after_minutes, minutes_text),
            Choice::SuspendAfter => with_position(&SUSPEND_MINUTES, settings.suspend_after_minutes, minutes_text),
            Choice::Scale => with_position(&scales(), settings.scale_percent, scale_text),
            Choice::NightLightStart => hours(settings.night_light_start_hour),
            Choice::NightLightEnd => hours(settings.night_light_end_hour),
            Choice::KeyboardLayout => {
                let layouts = installed.layouts.iter().map(|layout| (&layout.name, &layout.code));
                with_none(Self::OWN_LAYOUT, layouts, &settings.keyboard_layout)
            }
            Choice::InputMethod => {
                let methods = installed.input_methods.iter().map(|app| (&app.name, &app.id));
                with_none(Self::NO_INPUT_METHOD, methods, &settings.input_method)
            }
        }
    }

    /// Uses the value at a position of the list.
    pub fn apply(self, settings: &mut Settings, installed: &Installed, position: usize) {
        match self {
            Choice::LockAfter => settings.lock_after_minutes = LOCK_MINUTES[position],
            Choice::SuspendAfter => settings.suspend_after_minutes = SUSPEND_MINUTES[position],
            Choice::Scale => settings.scale_percent = scales()[position],
            Choice::NightLightStart => settings.night_light_start_hour = hour_at(position),
            Choice::NightLightEnd => settings.night_light_end_hour = hour_at(position),
            Choice::KeyboardLayout => {
                let layout = position.checked_sub(1).and_then(|index| installed.layouts.get(index));
                settings.keyboard_layout = layout.map(|layout| layout.code.clone()).unwrap_or_default();
            }
            Choice::InputMethod => {
                let method = position
                    .checked_sub(1)
                    .and_then(|index| installed.input_methods.get(index));
                settings.input_method = method.map(|app| app.id.clone()).unwrap_or_default();
            }
        }
    }
}

fn row(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Fills a place with the middle of the wallpaper.
fn draw_preview(page: &mut Page, place: Rect, file: &std::path::Path, thumbnails: &mut Thumbnails) {
    let changed_at = file.metadata().and_then(|data| data.modified()).ok();
    let scale = page.ui.canvas.scale();
    let longest_px = (place.width * scale) as u32;
    let palette = page.style.palette;
    let Some(picture) = thumbnails.get(file, changed_at, longest_px) else {
        page.ui.canvas.fill_rounded(place, PREVIEW_RADIUS, palette.card);
        return;
    };
    let (width, height) = (picture.width() as f32 / scale, picture.height() as f32 / scale);
    let fit = (place.width / width).min(place.height / height).min(1.0);
    let size = rtk::Size::new(width * fit, height * fit);
    let shown = Rect::centered_at(place.center(), size);
    page.ui.canvas.fill_rounded(place, PREVIEW_RADIUS, palette.card);
    page.ui.canvas.draw_picture(&picture, shown);
}

pub fn show_appearance(page: &mut Page, services: &mut Services, thumbnails: &mut Thumbnails) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    page.group("Style", 1);
    let dark = RowContent {
        subtitle: "Dark windows and menus that are easy on the eyes",
        ..row("Dark Style")
    };
    if page.switch(dark, settings.is_dark) {
        services
            .settings
            .change(|settings| settings.is_dark = !settings.is_dark);
    }
    let wallpaper = settings.wallpaper_file();
    if let Some(file) = wallpaper {
        let place = page.space(PREVIEW_HEIGHT);
        draw_preview(page, place, file, thumbnails);
    }
    page.group("Background", 1);
    let name = wallpaper
        .and_then(|file| file.file_name())
        .map(|name| name.to_string_lossy());
    let content = RowContent {
        subtitle: name.as_deref().unwrap_or("Plain color"),
        ..row("Picture")
    };
    let buttons = [("Choose…", ButtonKind::Normal), ("Remove", ButtonKind::Normal)].map(|(label, kind)| RowButton {
        label,
        kind,
        width: BUTTON_WIDTH,
    });
    let count = if wallpaper.is_some() { buttons.len() } else { 1 };
    match page.buttons("wallpaper", content, &buttons[..count]) {
        Some(0) => return Some(Ask::Wallpaper),
        Some(_) => services.settings.change(|settings| settings.wallpaper.clear()),
        None => {}
    }
    None
}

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
fn draw_dock_preview(page: &mut Page, settings: &Settings) {
    const SCREEN: rtk::Size = rtk::Size::new(224.0, 140.0);
    const BAR: f32 = 16.0;
    const PANEL: f32 = 8.0;
    const MARK: f32 = 8.0;
    const MARK_DISTANCE: f32 = 13.0;
    const MARK_COUNT: usize = 5;
    const FLOATING_SHARE: f32 = 0.6;
    const RADIUS: f32 = 3.0;
    let space = page.space(PREVIEW_HEIGHT);
    let palette = page.style.palette;
    let canvas = &mut *page.ui.canvas;
    let screen = Rect::centered_at(space.center(), SCREEN);
    canvas.fill_rounded(screen, PREVIEW_RADIUS / 2.0, palette.control);
    let (panel, desktop) = screen.split_top(PANEL);
    canvas.fill_rounded(panel, RADIUS, rtk::Color::BLACK);
    let is_vertical = matches!(settings.dock_place, DockPlace::Left | DockPlace::Right);
    let side = if is_vertical { desktop.height } else { desktop.width };
    let is_full = settings.is_dock_full_length && settings.dock_place != DockPlace::OverviewOnly;
    let length = if is_full { side } else { side * FLOATING_SHARE };
    let half = BAR / 2.0;
    let (center, size) = match settings.dock_place {
        DockPlace::Left => ((desktop.x + half, desktop.center().y), (BAR, length)),
        DockPlace::Right => ((desktop.right() - half, desktop.center().y), (BAR, length)),
        DockPlace::Bottom => ((desktop.center().x, desktop.bottom() - half), (length, BAR)),
        DockPlace::OverviewOnly => return,
    };
    let bar = Rect::centered_at(rtk::Point::new(center.0, center.1), rtk::Size::new(size.0, size.1));
    canvas.fill_rounded(bar, RADIUS, rtk::Color::BLACK);
    for index in 0..MARK_COUNT {
        let along = (index as f32 - (MARK_COUNT as f32 - 1.0) / 2.0) * MARK_DISTANCE;
        let middle = if is_vertical {
            rtk::Point::new(bar.center().x, bar.center().y + along)
        } else {
            rtk::Point::new(bar.center().x + along, bar.center().y)
        };
        canvas.fill_rounded(
            Rect::centered_at(middle, rtk::Size::new(MARK, MARK)),
            RADIUS,
            palette.accent,
        );
    }
}

pub fn show_dock(page: &mut Page, services: &mut Services) {
    let settings = services.settings.settings().clone();
    draw_dock_preview(page, &settings);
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
        if let Some(chosen) = page.slider(row("Icon Size"), position) {
            let size = MIN_DOCK_ICON_SIZE + (chosen * range).round() as u32;
            services.settings.change(|settings| settings.dock_icon_size = size);
        }
        let full = RowContent {
            subtitle: "The dock reaches from one end of the screen to the other",
            ..row("Panel Mode")
        };
        if page.switch(full, settings.is_dock_full_length) {
            services
                .settings
                .change(|settings| settings.is_dock_full_length = !settings.is_dock_full_length);
        }
        let hiding = RowContent {
            subtitle: "The dock leaves when a window needs the space",
            ..row("Auto-Hide the Dock")
        };
        if page.switch(hiding, settings.is_dock_auto_hidden) {
            services
                .settings
                .change(|settings| settings.is_dock_auto_hidden = !settings.is_dock_auto_hidden);
        }
        let everywhere = RowContent {
            subtitle: "Every screen gets a dock, and not only the main one",
            ..row("Show on All Screens")
        };
        if page.switch(everywhere, settings.is_dock_on_all_screens) {
            services
                .settings
                .change(|settings| settings.is_dock_on_all_screens = !settings.is_dock_on_all_screens);
        }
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

pub fn show_multitasking(page: &mut Page, services: &mut Services) {
    let settings = services.settings.settings().clone();
    page.group("", 2);
    let corner = RowContent {
        subtitle: "Touch the top left corner to open the overview",
        ..row("Hot Corner")
    };
    if page.switch(corner, settings.has_hot_corner) {
        services
            .settings
            .change(|settings| settings.has_hot_corner = !settings.has_hot_corner);
    }
    let edges = RowContent {
        subtitle: "Drag windows to the top, left or right edge to resize them",
        ..row("Active Screen Edges")
    };
    if page.switch(edges, settings.has_active_edges) {
        services
            .settings
            .change(|settings| settings.has_active_edges = !settings.has_active_edges);
    }
}

pub fn show_accessibility(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    page.group("Seeing", 2);
    let still = RowContent {
        subtitle: "Windows and menus appear at once instead of moving",
        ..row("Reduce Animation")
    };
    if page.switch(still, settings.has_reduced_motion) {
        services
            .settings
            .change(|settings| settings.has_reduced_motion = !settings.has_reduced_motion);
    }
    let size = RowContent {
        subtitle: "The size of text, windows and pictures",
        ..row("Scale")
    };
    let asks_for_scale = page.choice(size, &scale_text(settings.scale_percent));
    page.group("Typing", 1);
    show_keyboard_switch(page, services);
    asks_for_scale.then_some(Ask::Choose(Choice::Scale))
}

/// Shows the switch for the keyboard on the screen, which is on two pages.
fn show_keyboard_switch(page: &mut Page, services: &mut Services) {
    let is_on = services.settings.settings().has_screen_keyboard;
    let content = RowContent {
        subtitle: "Shows a keyboard whenever text can be typed, not only after a touch",
        ..row("On-Screen Keyboard")
    };
    if page.switch(content, is_on) {
        services
            .settings
            .change(|settings| settings.has_screen_keyboard = !is_on);
    }
}

pub fn show_notifications(page: &mut Page, services: &mut Services) {
    page.group("", 1);
    let content = RowContent {
        subtitle: "Notifications wait in the list below the clock",
        ..row("Do Not Disturb")
    };
    if page.switch(content, services.settings.settings().is_do_not_disturb) {
        services
            .settings
            .change(|settings| settings.is_do_not_disturb = !settings.is_do_not_disturb);
    }
}

pub fn show_mouse(page: &mut Page, services: &mut Services) {
    let settings = services.settings.settings().clone();
    let top_speed = MAX_POINTER_SPEED as f32;
    page.group("Pointer", 1);
    let position = (settings.pointer_speed as f32 / top_speed + 1.0) / 2.0;
    if let Some(chosen) = page.slider(row("Pointer Speed"), position) {
        let speed = ((chosen * 2.0 - 1.0) * top_speed).round() as i32;
        services.settings.change(|settings| settings.pointer_speed = speed);
    }
    page.group("Touchpad", 2);
    let tapping = RowContent {
        subtitle: "Touch the pad quickly to click",
        ..row("Tap to Click")
    };
    if page.switch(tapping, settings.has_tap_to_click) {
        services
            .settings
            .change(|settings| settings.has_tap_to_click = !settings.has_tap_to_click);
    }
    let scrolling = RowContent {
        subtitle: "Content follows your fingers",
        ..row("Natural Scrolling")
    };
    if page.switch(scrolling, settings.has_natural_scrolling) {
        services
            .settings
            .change(|settings| settings.has_natural_scrolling = !settings.has_natural_scrolling);
    }
}

pub fn show_keyboard(page: &mut Page, services: &mut Services, installed: &Installed) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    page.group("", 2);
    let used = layout_name(&installed.layouts, &settings.keyboard_layout);
    if page.choice(row("Layout"), used) {
        return Some(Ask::Choose(Choice::KeyboardLayout));
    }
    show_keyboard_switch(page, services);
    page.group("Other Languages", 1);
    let content = RowContent {
        subtitle: "Helps to type languages such as Chinese and Japanese",
        ..row("Input Method")
    };
    if installed.input_methods.is_empty() {
        page.value(content, "Not Installed");
        return None;
    }
    let is_chosen = |app: &&App| app.id == settings.input_method;
    let chosen = installed.input_methods.iter().find(is_chosen);
    let is_used = page.choice(content, chosen.map_or(Choice::NO_INPUT_METHOD, |app| &app.name));
    is_used.then_some(Ask::Choose(Choice::InputMethod))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_value_is_the_one_in_use_afterwards() {
        let layouts = [("us", "English"), ("de", "German")].map(|(code, name)| Layout {
            code: code.to_owned(),
            name: name.to_owned(),
        });
        let input_methods = ["one", "two"].map(|id| {
            let mut app = App::default();
            app.id = id.to_owned();
            app
        });
        let installed = Installed {
            apps: Vec::new(),
            layouts: layouts.into(),
            input_methods: input_methods.into(),
        };
        let mut settings = Settings::default();
        for choice in [
            Choice::LockAfter,
            Choice::SuspendAfter,
            Choice::Scale,
            Choice::KeyboardLayout,
            Choice::InputMethod,
            Choice::NightLightStart,
            Choice::NightLightEnd,
        ] {
            let (names, used) = choice.items(&settings, &installed);
            assert!(used.is_some(), "{choice:?} has no default");
            for position in 0..names.len() {
                choice.apply(&mut settings, &installed, position);
                assert_eq!(choice.items(&settings, &installed).1, Some(position), "{choice:?}");
            }
        }
    }
}
