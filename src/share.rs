//! Shows a code that phones read to join a wireless network.

use std::sync::mpsc::Receiver;

use qrcodegen::{QrCode, QrCodeEcc};
use rlibadwaita::widgets::{Dialog, Page, RowContent, SheetBar, SheetEvent, SheetRoom, Style};
use rtk::{Color, Rect, Size, window::Ui};
use runome_settings_daemon::client::wifi::SharedLogin;
use tracing::warn;

/// The bright frame that cameras need, in dots.
const FRAME_DOTS: i32 = 4;
const CODE_SIZE: f32 = 260.0;
const CARD_RADIUS: f32 = 12.0;
const GAP: f32 = 12.0;

/// A login with its code.
struct Shown {
    login: SharedLogin,
    /// Empty if the login is too long for a code.
    code: Option<QrCode>,
}

impl Shown {
    fn new(login: SharedLogin) -> Self {
        let code = QrCode::encode_text(&login.code_text(), QrCodeEcc::Medium);
        let code = code.inspect_err(|error| warn!(%error, "The network has no code")).ok();
        Self { login, code }
    }
}

/// The window with the code of one network.
pub struct ShareSheet {
    shown: Option<Shown>,
    /// Brings the login as soon as the network service told it.
    answer: Option<Receiver<SharedLogin>>,
    dialog: Dialog,
}

fn draw_code(page: &mut Page, code: &QrCode) {
    let row = page.space(CODE_SIZE + GAP);
    let card = Rect::centered_at(row.center(), Size::new(CODE_SIZE, CODE_SIZE));
    // Cameras need dark dots on a bright card in the dark style too.
    page.ui.canvas.fill_rounded(card, CARD_RADIUS, Color::WHITE);
    let count = code.size() + FRAME_DOTS * 2;
    let scale = page.ui.canvas.scale();
    // Dots of whole pixels leave no lines between them.
    let dot = (CODE_SIZE * scale / count as f32).floor() / scale;
    let side = dot * code.size() as f32;
    let area = Rect::centered_at(card.center(), Size::new(side, side));
    let snap = |place: f32| (place * scale).round() / scale;
    let (left, top) = (snap(area.x), snap(area.y));
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                let place = Rect::new(left + x as f32 * dot, top + y as f32 * dot, dot, dot);
                page.ui.canvas.fill(place, Color::BLACK);
            }
        }
    }
}

fn named(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

fn show_login(page: &mut Page, shown: &Shown) {
    page.explanation("Read this code with the camera of a phone or tablet to join the network.");
    if let Some(code) = &shown.code {
        draw_code(page, code);
    }
    let has_password = !shown.login.password.is_empty();
    page.group("", 1 + usize::from(has_password));
    page.value(named("Network Name"), &shown.login.name);
    if has_password {
        page.value(named("Password"), &shown.login.password);
    }
}

impl ShareSheet {
    pub fn new(login: SharedLogin) -> Self {
        Self {
            shown: Some(Shown::new(login)),
            answer: None,
            dialog: Dialog::default(),
        }
    }

    pub fn waiting(answer: Receiver<SharedLogin>) -> Self {
        Self {
            shown: None,
            answer: Some(answer),
            dialog: Dialog::default(),
        }
    }

    /// Draws the code last, over everything else, and returns whether the user is done with it.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> bool {
        if let Some(login) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
            self.shown = Some(Shown::new(login));
            self.answer = None;
        }
        let bar = SheetBar {
            title: "Share Network",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let shown = self.shown.as_ref();
        let ((), event) = self.dialog.show_sheet(ui, style, bar, |page| match shown {
            Some(shown) => show_login(page, shown),
            None => page.explanation("Waiting for the password of the network…"),
        });
        event == Some(SheetEvent::Closed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_login_fits_into_a_code() {
        const LONGEST_NAME: usize = 32;
        const LONGEST_PASSWORD: usize = 63;
        let login = SharedLogin {
            name: ";".repeat(LONGEST_NAME),
            password: "\\".repeat(LONGEST_PASSWORD),
            ..SharedLogin::default()
        };
        assert!(Shown::new(login).code.is_some());
    }
}
