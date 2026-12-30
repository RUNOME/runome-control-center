//! The list of shortcuts and the question for other keys.

use rlibadwaita::widgets::{Answer, ButtonKind, Page, Question, RowButton, RowContent, Style};
use rtk::{
    Align, Rect, TextStyle,
    window::{Event, KeyPress, Keysym, Modifiers, Request, Ui},
};
use runome_settings_daemon::{
    Settings,
    settings::MAX_OWN_SHORTCUTS,
    shortcuts::{Action, Combination, GROUPS, Owner, actions},
};

use crate::{app::Ask, forms::Asked, preferences::row, services::Services};

/// Keys that always do the same.
const FIXED: [(&str, &str); 4] = [
    ("Overview and Search", "Super"),
    ("All Apps", "Super+Super"),
    ("App in the Dock", "Super+1…9"),
    ("New Window of an App in the Dock", "Super+Ctrl+1…9"),
];

/// Returns what is printed on a key.
fn key_label(name: &str) -> String {
    let label = match name {
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        "Escape" => "Esc",
        "space" => "Space",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "bracketleft" => "[",
        "bracketright" => "]",
        "grave" => "`",
        "equal" => "=",
        "plus" => "Plus",
        "minus" => "-",
        _ => name,
    };
    let label = label.strip_prefix("XF86").unwrap_or(label).replace('_', " ");
    if label.chars().count() == 1 {
        label.to_uppercase()
    } else {
        label
    }
}

fn keys_text(keys: &str) -> String {
    let labels: Vec<String> = keys.split('+').map(key_label).collect();
    labels.join(" + ")
}

/// Returns the name of a pressed key, which is the same with and without Shift for letters.
fn key_name(key: Keysym) -> Option<String> {
    let letter = key.key_char().filter(|letter| letter.is_ascii_alphabetic());
    if let Some(letter) = letter {
        return Some(letter.to_ascii_lowercase().to_string());
    }
    let name = key.name()?;
    let name = match name.strip_prefix("XF86XK_") {
        Some(special) => format!("XF86{special}"),
        None => name.strip_prefix("XK_")?.to_owned(),
    };
    Some(match name.as_str() {
        "Prior" => "Page_Up".to_owned(),
        "Next" => "Page_Down".to_owned(),
        "ISO_Left_Tab" => "Tab".to_owned(),
        _ => name,
    })
}

/// Returns pressed keys as a shortcut, or nothing for a key that cannot be one.
fn combination(press: &KeyPress) -> Option<Combination> {
    let modifiers = press.modifiers;
    Some(Combination {
        has_super: modifiers.is_super,
        has_ctrl: modifiers.is_ctrl,
        has_alt: modifiers.is_alt,
        has_shift: modifiers.is_shift,
        key: key_name(press.key)?,
    })
}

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
    for key in keys.split('+').rev() {
        let label = key_label(key);
        let text_width = page.ui.text.measure(&label, style).width.ceil();
        let width = (text_width + PADDING * 2.0).max(HEIGHT);
        let place = Rect::new(end - width, inside.center().y - HEIGHT / 2.0, width, HEIGHT);
        page.ui.canvas.fill_rounded(place, RADIUS, palette.control);
        page.ui
            .canvas
            .stroke_rounded(place, RADIUS, 1.0, palette.popover_border);
        page.ui.text.draw(page.ui.canvas, &label, place, style);
        end = place.x - GAP;
    }
}

fn title_of(settings: &Settings, owner: &Owner) -> String {
    match owner {
        Owner::Action(id) => actions()
            .find(|action| action.id == *id)
            .map_or_else(String::new, |action| action.title.to_owned()),
        Owner::Command(place) => settings
            .own_shortcuts
            .get(*place)
            .map_or_else(String::new, |own| own.name.clone()),
    }
}

/// Lists the commands of the user.
fn show_own(page: &mut Page, services: &mut Services) -> Option<Ask> {
    const fn plain(label: &'static str, width: f32) -> RowButton<'static> {
        RowButton {
            label,
            kind: ButtonKind::Normal,
            width,
        }
    }
    const BUTTONS: [RowButton; 3] = [plain("Keys", 70.0), plain("Edit", 70.0), plain("Remove", 90.0)];
    let own_shortcuts = services.settings.settings().own_shortcuts.clone();
    let mut ask = None;
    let has_room = own_shortcuts.len() < MAX_OWN_SHORTCUTS;
    page.group("Your Own Shortcuts", own_shortcuts.len() + usize::from(has_room));
    for (place, own) in own_shortcuts.iter().enumerate() {
        let keys = if own.keys.is_empty() {
            "No keys yet".to_owned()
        } else {
            keys_text(&own.keys)
        };
        let subtitle = format!("{keys} runs {}", own.command);
        let content = RowContent {
            subtitle: if own.keys.is_empty() { &keys } else { &subtitle },
            ..row(&own.name)
        };
        match page.buttons(&format!("own {place}"), content, &BUTTONS) {
            Some(0) => ask = Some(Ask::Shortcut(Owner::Command(place))),
            Some(1) => ask = Some(Ask::Form(Asked::OwnShortcut(place, own.clone()))),
            Some(_) => services.settings.change(|settings| {
                settings.own_shortcuts.remove(place);
            }),
            None => {}
        }
    }
    let content = RowContent {
        subtitle: "Runs any program or command with the keys you choose",
        ..row("Add a Shortcut")
    };
    if has_room && page.choice(content, "") {
        ask = Some(Ask::Form(Asked::OwnShortcut(own_shortcuts.len(), Default::default())));
    }
    ask
}

/// Shows every shortcut, where a click on one asks for other keys.
pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let mut ask = show_own(page, services);
    let settings = services.settings.settings().clone();
    for (title, actions) in GROUPS {
        page.group(title, actions.len());
        for action in actions {
            let keys = settings.keys_of(action);
            let value = if keys.is_empty() { "Not Set" } else { "" };
            let said = keys.first().map(|keys| keys_text(keys)).unwrap_or_default();
            page.ui.name_next(format!("{} {said}", action.title).trim_end());
            let (is_used, inside) = page.choice_with_room(row(action.title), value);
            if let Some(first) = keys.first() {
                draw_keys(page, inside, first);
            }
            if is_used {
                ask = Some(Ask::Shortcut(Owner::Action(action.id)));
            }
        }
    }
    page.group("Shortcuts That Never Change", FIXED.len());
    for (name, keys) in FIXED {
        let inside = page.row(row(name));
        draw_keys(page, inside, keys);
    }
    if !settings.changed_shortcuts.is_empty() {
        page.group("", 1);
        let content = RowContent {
            subtitle: "Your own commands keep their keys",
            ..row("Use the Usual Keys for Everything")
        };
        if page.choice(content, "") {
            services.settings.change(Settings::reset_all_shortcuts);
        }
    }
    ask
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Cancel,
    NoKeys,
    UsualKeys,
    Accept,
}

/// Asks for the new keys of a shortcut.
pub struct Recorder {
    owner: Owner,
    pressed: Option<Combination>,
    is_started: bool,
}

impl Recorder {
    pub fn new(owner: Owner) -> Self {
        Self {
            owner,
            pressed: None,
            is_started: false,
        }
    }

    fn follow_keys(&mut self, ui: &mut Ui) {
        let is_answer = |press: &KeyPress| {
            let answers = [
                Keysym::Escape,
                Keysym::Return,
                Keysym::KP_Enter,
                Keysym::Tab,
                Keysym::space,
            ];
            press.modifiers == Modifiers::NONE && answers.contains(&press.key)
        };
        while let Some(pressed) = ui.take(|event| match event {
            Event::Key(press) if !press.key.is_modifier_key() && !is_answer(press) => Some(combination(press)),
            _ => None,
        }) {
            if pressed.is_some() {
                self.pressed = pressed;
            }
        }
    }

    /// Returns what the user has to know about the pressed keys.
    fn explanation(&self, settings: &Settings) -> String {
        let other_owner = |keys: &str| settings.owner_of(keys).filter(|owner| *owner != self.owner);
        match &self.pressed {
            None => {
                let title = title_of(settings, &self.owner);
                format!("Press the new keys for “{title}”.\nPress Esc to keep the old ones.")
            }
            Some(pressed) if !pressed.is_usable() => {
                let keys = keys_text(&pressed.to_string());
                format!("{keys} is needed for typing.\nHold Super, Ctrl or Alt too.")
            }
            Some(pressed) => {
                let keys = pressed.to_string();
                let shown = keys_text(&keys);
                other_owner(&keys).map_or(shown.clone(), |owner| {
                    let title = title_of(settings, &owner);
                    format!("{shown}\n“{title}” uses these keys now and loses them.")
                })
            }
        }
    }

    /// Draws the question over everything else and returns whether it is answered.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, services: &mut Services) -> bool {
        if !std::mem::replace(&mut self.is_started, true) {
            ui.request(Request::TakeShortcuts(true));
        }
        self.follow_keys(ui);
        let settings = services.settings.settings();
        let answer = |label, kind, action| Answer { label, kind, action };
        let cancel = answer("Cancel", ButtonKind::Normal, Reply::Cancel);
        let is_ready = self.pressed.as_ref().is_some_and(Combination::is_usable);
        let mut answers = vec![cancel];
        if is_ready {
            answers.push(answer("Use These Keys", ButtonKind::Suggested, Reply::Accept));
        } else {
            answers.push(answer("No Keys", ButtonKind::Normal, Reply::NoKeys));
            if matches!(self.owner, Owner::Action(_)) {
                answers.push(answer("Usual Keys", ButtonKind::Normal, Reply::UsualKeys));
            }
        }
        let question = Question {
            title: "Change the Shortcut",
            body: &self.explanation(settings),
            answers: &answers,
        };
        let Some(reply) = question.show(ui, style) else {
            return false;
        };
        ui.request(Request::TakeShortcuts(false));
        self.answer(reply, services);
        true
    }

    fn answer(&self, reply: Reply, services: &mut Services) {
        let usual: Option<&Action> = match self.owner {
            Owner::Action(id) => actions().find(|action| action.id == id),
            Owner::Command(_) => None,
        };
        let pressed = self.pressed.as_ref().map(ToString::to_string);
        services.settings.change(|settings| match reply {
            Reply::Cancel => {}
            Reply::NoKeys => settings.set_shortcut(&self.owner, ""),
            Reply::UsualKeys => {
                if let Some(action) = usual {
                    settings.reset_shortcut(action);
                }
            }
            Reply::Accept => settings.set_shortcut(&self.owner, &pressed.unwrap_or_default()),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_names_the_settings_use() {
        let expected = [
            (Keysym::A, "a"),
            (Keysym::grave, "grave"),
            (Keysym::comma, "comma"),
            (Keysym::space, "space"),
            (Keysym::equal, "equal"),
            (Keysym::minus, "minus"),
            (Keysym::_8, "8"),
            (Keysym::Page_Up, "Page_Up"),
            (Keysym::Page_Down, "Page_Down"),
            (Keysym::ISO_Left_Tab, "Tab"),
            (Keysym::Left, "Left"),
            (Keysym::Home, "Home"),
            (Keysym::Escape, "Escape"),
            (Keysym::Delete, "Delete"),
            (Keysym::Print, "Print"),
            (Keysym::F5, "F5"),
            (Keysym::XF86_AudioPlay, "XF86AudioPlay"),
        ];
        for (key, name) in expected {
            assert_eq!(key_name(key).as_deref(), Some(name));
        }
    }

    #[test]
    fn keys_are_shown_as_they_are_printed() {
        assert_eq!(keys_text("Super+Shift+Left"), "Super + Shift + ←");
        assert_eq!(keys_text("Ctrl+Alt+t"), "Ctrl + Alt + T");
        assert_eq!(keys_text("Super+Page_Up"), "Super + Page Up");
    }
}
