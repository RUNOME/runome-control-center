//! The page for the keyboard, with the shortcuts of the desktop.

use std::ops::RangeInclusive;

use rlibadwaita::widgets::{Page, RowContent};
use rtk::{Align, Rect, TextStyle, apps::App};
use runome_settings_daemon::{
    Settings,
    settings::{KEY_DELAY_RANGE_MS, KEY_INTERVAL_RANGE_MS},
};

use crate::{
    app::Ask,
    choice::{Choice, Installed, layout_name},
    preferences::{row, show_keyboard_switch, toggle},
    services::Services,
};

/// The keys of every shortcut, where a space stands between keys that are held together.
const SHORTCUTS: [(&str, &[(&str, &str)]); 4] = [
    (
        "Shortcuts for the Desktop",
        &[
            ("Overview and Search", "Super"),
            ("All Apps", "Super A"),
            ("Run a Command", "Alt F2"),
            ("Notifications", "Super V"),
            ("System Menu", "Super S"),
            ("Show the Desktop", "Super D"),
            ("Lock the Screen", "Super L"),
            ("Log Out", "Ctrl Alt Delete"),
        ],
    ),
    (
        "Shortcuts for Apps",
        &[
            ("App in the Dock", "Super 1…9"),
            ("Files", "Super E"),
            ("Terminal", "Ctrl Alt T"),
            ("Settings", "Super I"),
        ],
    ),
    (
        "Shortcuts for Windows",
        &[
            ("Switch Windows", "Alt Tab"),
            ("Switch Windows of the App", "Alt `"),
            ("Close", "Alt F4"),
            ("Minimize", "Super H"),
            ("Maximize", "Super ↑"),
            ("Restore", "Super ↓"),
            ("Fill the Left Half", "Super ←"),
            ("Fill the Right Half", "Super →"),
            ("Move to Another Screen", "Super Shift ←"),
            ("Window Menu", "Alt Space"),
        ],
    ),
    (
        "Shortcuts for Workspaces and Pictures",
        &[
            ("Next Workspace", "Ctrl Alt →"),
            ("Previous Workspace", "Ctrl Alt ←"),
            ("Take the Window Along", "Ctrl Alt Shift →"),
            ("Choose What to Photograph", "Print"),
            ("Photograph the Screen", "Shift Print"),
            ("Photograph the Window", "Alt Print"),
            ("Record a Video", "Ctrl Alt Shift R"),
        ],
    ),
];

/// Draws keys at the end of a row, each in its own box.
fn draw_keys(page: &mut Page, inside: Rect, keys: &str) {
    const HEIGHT: f32 = 26.0;
    const PADDING: f32 = 9.0;
    const GAP: f32 = 6.0;
    const RADIUS: f32 = 6.0;
    let palette = page.style.palette;
    let style = TextStyle {
        color: palette.text,
        ..page.style.small().align(Align::Center)
    };
    let mut end = inside.right();
    for key in keys.split(' ').rev() {
        let text_width = page.ui.text.measure(key, style).width.ceil();
        let width = (text_width + PADDING * 2.0).max(HEIGHT);
        let place = Rect::new(end - width, inside.center().y - HEIGHT / 2.0, width, HEIGHT);
        page.ui.canvas.fill_rounded(place, RADIUS, palette.control);
        page.ui
            .canvas
            .stroke_rounded(place, RADIUS, 1.0, palette.popover_border);
        page.ui.text.draw(page.ui.canvas, key, place, style);
        end = place.x - GAP;
    }
}

/// Shows a slider for a time in milliseconds, where the shorter times are on the right when they mean faster.
fn time(
    page: &mut Page,
    services: &mut Services,
    content: RowContent,
    range: RangeInclusive<u32>,
    field: fn(&mut Settings) -> &mut u32,
) {
    let (shortest, longest) = (*range.start() as f32, *range.end() as f32);
    let used = *field(&mut services.settings.settings().clone()) as f32;
    let length = longest - shortest;
    if let Some(chosen) = page.slider(content, (longest - used) / length) {
        let time = (longest - chosen * length).round() as u32;
        services.settings.change(|settings| *field(settings) = time);
    }
}

pub fn show(page: &mut Page, services: &mut Services, installed: &Installed) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    let mut ask = None;
    page.group("", 2);
    let used = layout_name(&installed.layouts, &settings.keyboard_layout);
    if page.choice(row("Layout"), used) {
        ask = Some(Ask::Choose(Choice::KeyboardLayout));
    }
    show_keyboard_switch(page, services);
    page.group("Held Keys", if settings.has_key_repeat { 3 } else { 1 });
    let repeat = "A key that is held down types again and again";
    toggle(page, services, "Repeat Keys", repeat, |settings| {
        &mut settings.has_key_repeat
    });
    if settings.has_key_repeat {
        let delay = RowContent {
            subtitle: "How soon a held key repeats",
            ..row("Start")
        };
        time(page, services, delay, KEY_DELAY_RANGE_MS, |settings| {
            &mut settings.key_repeat_delay_ms
        });
        let interval = RowContent {
            subtitle: "How fast the letters follow each other",
            ..row("Speed")
        };
        time(page, services, interval, KEY_INTERVAL_RANGE_MS, |settings| {
            &mut settings.key_repeat_interval_ms
        });
    }
    page.group("Other Languages", 1);
    let content = RowContent {
        subtitle: "Helps to type languages such as Chinese and Japanese",
        ..row("Input Method")
    };
    if installed.input_methods.is_empty() {
        page.value(content, "Not Installed");
    } else {
        let is_chosen = |app: &&App| app.id == settings.input_method;
        let chosen = installed.input_methods.iter().find(is_chosen);
        if page.choice(content, chosen.map_or(Choice::NO_INPUT_METHOD, |app| &app.name)) {
            ask = Some(Ask::Choose(Choice::InputMethod));
        }
    }
    for (title, shortcuts) in SHORTCUTS {
        page.group(title, shortcuts.len());
        for (name, keys) in shortcuts {
            let inside = page.row(row(name));
            draw_keys(page, inside, keys);
        }
    }
    ask
}
