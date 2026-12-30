//! The page for the keyboard, with the shortcuts of the desktop.

use std::ops::RangeInclusive;

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use rtk::{Align, Rect, TextStyle, apps::App};
use runome_settings_daemon::{
    Settings,
    layouts::name_of,
    settings::{KEY_DELAY_RANGE_MS, KEY_INTERVAL_RANGE_MS},
};

use crate::{
    app::Ask,
    choice::{Choice, Installed},
    preferences::{row, show_keyboard_switch, toggle},
    services::Services,
};

/// The keys of every shortcut, where a space stands between keys that are held together.
const SHORTCUTS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Shortcuts for the Desktop",
        &[
            ("Overview and Search", "Super"),
            ("All Apps", "Super Super"),
            ("All Apps", "Super A"),
            ("One View Up or Down", "Super Alt ↑↓"),
            ("Run a Command", "Alt F2"),
            ("Notifications and Calendar", "Super V"),
            ("Newest Notification", "Super N"),
            ("System Menu", "Super S"),
            ("Use the Top Bar or Dock with the Keyboard", "Ctrl Alt Tab"),
            ("Show the Desktop", "Super D"),
            ("Next Keyboard Layout", "Super Space"),
            ("Change How the Screens Are Used", "Super P"),
            ("Lock the Screen", "Super L"),
            ("Log Out", "Ctrl Alt Delete"),
            ("This List", "Super F1"),
        ],
    ),
    (
        "Shortcuts for Apps",
        &[
            ("App in the Dock", "Super 1…9"),
            ("New Window of an App in the Dock", "Super Ctrl 1…9"),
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
            ("Go Through the Windows at Once", "Alt Escape"),
            ("Go Through the Windows of the App at Once", "Alt F6"),
            ("Close", "Alt F4"),
            ("Minimize", "Super H"),
            ("Maximize", "Super ↑"),
            ("Restore", "Super ↓"),
            ("Maximize or Restore", "Alt F10"),
            ("Move with the Arrow Keys", "Alt F7"),
            ("Resize with the Arrow Keys", "Alt F8"),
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
            ("First Workspace", "Super Home"),
            ("Last Workspace", "Super End"),
            ("Take the Window Along", "Ctrl Alt Shift →"),
            ("Choose What to Photograph", "Print"),
            ("Photograph the Screen", "Shift Print"),
            ("Photograph the Window", "Alt Print"),
            ("Record a Video", "Ctrl Alt Shift R"),
        ],
    ),
    (
        "Shortcuts for Accessibility",
        &[
            ("Magnifier", "Super Alt 8"),
            ("Magnify More", "Super Alt ="),
            ("Magnify Less", "Super Alt -"),
            ("Screen Reader", "Super Alt S"),
            ("Give the Shortcuts Back to the Desktop", "Super Escape"),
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

/// Lists the keyboard layouts and lets the user add more.
fn show_layouts(page: &mut Page, services: &mut Services, installed: &Installed) -> Option<Ask> {
    const REMOVE: RowButton = RowButton {
        label: "Remove",
        kind: ButtonKind::Normal,
        width: 90.0,
    };
    let settings = services.settings.settings().clone();
    let codes = settings.layouts();
    let mut ask = None;
    page.group("Layouts", codes.len() + 1);
    if let [only] = codes.as_slice() {
        if page.choice(row("Layout"), name_of(&installed.layouts, only)) {
            ask = Some(Ask::Choose(Choice::KeyboardLayout));
        }
    } else {
        for code in &codes {
            let is_used = *code == settings.keyboard_layout;
            let content = RowContent {
                subtitle: if is_used { "In use" } else { "" },
                ..row(name_of(&installed.layouts, code))
            };
            if page.buttons(code, content, &[REMOVE]).is_some() {
                services.settings.change(|settings| settings.remove_layout(code));
            }
        }
    }
    let another = RowContent {
        subtitle: "Super + Space goes from one layout to the next",
        ..row("Add Another Layout")
    };
    if page.choice(another, "") {
        ask = Some(Ask::Choose(Choice::AnotherLayout));
    }
    ask
}

pub fn show(page: &mut Page, services: &mut Services, installed: &Installed) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    let mut ask = show_layouts(page, services, installed);
    page.group("", 1);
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
