//! The question for the password of a wireless network.

use rlibadwaita::widgets::{ButtonKind, FieldEvent, Style, TextField, button};
use rtk::{
    Align, Color, Rect, Size,
    window::{Id, Keysym, Modifiers, Ui},
};
use runome_settings_daemon::client::wifi::{Network, Protection};

const SIZE: Size = Size {
    width: 380.0,
    height: 206.0,
};
const PADDING: f32 = 24.0;
const RADIUS: f32 = 15.0;
const LINE_HEIGHT: f32 = 34.0;
const GAP: f32 = 12.0;
const SHADE_OPACITY: f32 = 0.45;
/// The shortest and longest password the older protection allows.
const PASSWORD_BYTES: std::ops::RangeInclusive<usize> = 8..=63;
/// A key that is written out instead of a password.
const KEY_DIGITS: usize = 64;

pub enum PasswordEvent {
    Connect(Network, String),
    Cancelled,
}

pub struct PasswordQuestion {
    network: Network,
    field: TextField,
    is_new: bool,
}

/// Returns whether a network could accept a password.
fn is_possible(protection: Protection, password: &str) -> bool {
    match protection {
        Protection::NewPassword => !password.is_empty(),
        _ => {
            let is_key = password.len() == KEY_DIGITS && password.chars().all(|digit| digit.is_ascii_hexdigit());
            PASSWORD_BYTES.contains(&password.len()) || is_key
        }
    }
}

impl PasswordQuestion {
    pub fn new(network: Network) -> Self {
        Self {
            network,
            field: TextField::secret(),
            is_new: true,
        }
    }

    /// Draws the question last, over everything else.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> Option<PasswordEvent> {
        let area = ui.area;
        ui.canvas.fill(area, Color::BLACK.with_opacity(SHADE_OPACITY));
        let rect = Rect::centered_at(area.center(), SIZE);
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        let (title, rest) = rect.inset(PADDING).split_top(LINE_HEIGHT);
        let title_style = style.title().align(Align::Center);
        ui.text.draw(ui.canvas, "Password Needed", title, title_style);
        let (body, rest) = rest.split_top(LINE_HEIGHT);
        let text = format!("Enter the password for “{}”.", self.network.name);
        ui.text.draw(ui.canvas, &text, body, style.text().align(Align::Center));
        let (_, rest) = rest.split_top(GAP / 2.0);
        let (place, rest) = rest.split_top(LINE_HEIGHT);
        let (_, rest) = rest.split_top(GAP);
        let (buttons, _) = rest.split_top(LINE_HEIGHT);

        let id = Id::new("network-password");
        if std::mem::take(&mut self.is_new) {
            ui.focus(id);
        }
        let event = self.field.show(ui, style, id, place, "Password");
        let is_ready = is_possible(self.network.protection, self.field.text());
        let (left, right) = buttons.split_left((buttons.width - GAP) / 2.0);
        let (_, right) = right.split_left(GAP);
        let cancel = button(
            ui,
            style,
            Id::new("password-cancel"),
            left,
            "Cancel",
            ButtonKind::Normal,
        );
        let kind = if is_ready {
            ButtonKind::Suggested
        } else {
            ButtonKind::Normal
        };
        let connect = button(ui, style, Id::new("password-connect"), right, "Connect", kind);
        let is_escaped = event == Some(FieldEvent::Dismissed) || ui.shortcut(Modifiers::NONE, Keysym::Escape);
        if cancel.is_clicked || is_escaped {
            return Some(PasswordEvent::Cancelled);
        }
        let is_accepted = connect.is_clicked || event == Some(FieldEvent::Submitted);
        (is_accepted && is_ready).then(|| PasswordEvent::Connect(self.network.clone(), self.field.text().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impossible_passwords_are_not_sent() {
        assert!(!is_possible(Protection::Password, "1234567"));
        assert!(is_possible(Protection::Password, "12345678"));
        assert!(is_possible(Protection::Password, &"a".repeat(KEY_DIGITS)));
        assert!(!is_possible(Protection::Password, &"z".repeat(KEY_DIGITS)));
        assert!(is_possible(Protection::NewPassword, "1"));
        assert!(!is_possible(Protection::NewPassword, ""));
    }
}
