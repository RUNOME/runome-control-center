//! The page for the keyboard, with the shortcuts of the desktop.

use std::ops::RangeInclusive;

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use rtk::apps::App;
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
    shortcuts,
};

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
        if page.drop_down(content, chosen.map_or(Choice::NO_INPUT_METHOD, |app| &app.name)) {
            ask = Some(Ask::Choose(Choice::InputMethod));
        }
    }
    ask.or(shortcuts::show(page, services))
}
