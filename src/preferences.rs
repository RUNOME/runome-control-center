//! The pages for what the settings service keeps.

use rlibadwaita::widgets::{ButtonKind, RowContent, Thumbnails};
use rtk::{
    Rect,
    apps::{App, AppSystem},
};
use runome_settings_daemon::{
    Settings,
    settings::{MAX_POINTER_SPEED, MAX_SCALE_PERCENT, MIN_SCALE_PERCENT},
};

use crate::{
    app::Ask,
    layouts::{self, Layout},
    page::{Page, RowButton},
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

fn scales() -> Vec<u32> {
    let steps = (MIN_SCALE_PERCENT..=MAX_SCALE_PERCENT).step_by(SCALE_STEP_PERCENT);
    std::iter::once(AUTOMATIC_SCALE).chain(steps).collect()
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
        }
    }

    /// Lists the names to pick from with the position of the one in use.
    pub fn items(self, settings: &Settings, installed: &Installed) -> (Vec<String>, Option<usize>) {
        let with_position = |values: &[u32], used: u32, text: fn(u32) -> String| {
            let names = values.iter().map(|value| text(*value)).collect();
            (names, values.iter().position(|value| *value == used))
        };
        match self {
            Choice::LockAfter => with_position(&LOCK_MINUTES, settings.lock_after_minutes, minutes_text),
            Choice::SuspendAfter => with_position(&SUSPEND_MINUTES, settings.suspend_after_minutes, minutes_text),
            Choice::Scale => with_position(&scales(), settings.scale_percent, scale_text),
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
    let on_screen = RowContent {
        subtitle: "Shows a keyboard whenever text can be typed, not only after a touch",
        ..row("On-Screen Keyboard")
    };
    if page.switch(on_screen, settings.has_screen_keyboard) {
        let is_wanted = !settings.has_screen_keyboard;
        services
            .settings
            .change(|settings| settings.has_screen_keyboard = is_wanted);
    }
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
