//! The page that lets people log in from other computers.

use std::net::{Ipv4Addr, UdpSocket};

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use rtk::window::Request;
use runome_settings_daemon::client::remote_login::RemoteLoginRequest;

use crate::{about::device_name, services::Services};

/// An address that is reserved for examples, so it only stands for any place outside.
const OUTSIDE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);
const BUTTON_WIDTH: f32 = 92.0;

#[derive(Default)]
pub struct RemoteLoginPage {
    /// The command that was copied last.
    copied: Option<String>,
}

/// Returns the address that other computers in the network can reach, or nothing without a network.
fn own_address() -> Option<String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // This only picks the way to the outside and sends nothing.
    socket.connect(OUTSIDE).ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_unspecified()).then(|| address.to_string())
}

fn login_command(login: &str, address: &str) -> String {
    format!("ssh {login}@{address}")
}

impl RemoteLoginPage {
    pub fn show(&mut self, page: &mut Page, services: &mut Services) {
        let state = services.remote_login.state().clone();
        if state.units.is_empty() {
            page.message(
                "utilities-terminal-symbolic",
                "Secure Shell Is Not Installed",
                "Install the OpenSSH server to log in to this computer from another one.",
            );
            return;
        }
        page.group("", if state.is_on { 2 } else { 1 });
        let content = RowContent {
            title: "Remote Login",
            subtitle: "Every account can log in from the network with its password",
            ..RowContent::default()
        };
        if page.switch(content, state.is_on) && !services.remote_login.is_busy() {
            let request = if state.is_on {
                RemoteLoginRequest::TurnOff
            } else {
                RemoteLoginRequest::TurnOn
            };
            services.remote_login.request(request);
        }
        if state.is_on {
            self.show_command(page, services);
        }
    }

    /// Shows what to type on the other computer.
    fn show_command(&mut self, page: &mut Page, services: &Services) {
        let own_account = services.users.state().iter().find(|user| user.is_self);
        let login = own_account.map_or_else(|| std::env::var("USER").unwrap_or_default(), |user| user.login.clone());
        let command = login_command(&login, &own_address().unwrap_or_else(device_name));
        let is_copied = self.copied.as_ref() == Some(&command);
        let button = RowButton {
            label: if is_copied { "Copied" } else { "Copy" },
            kind: ButtonKind::Normal,
            width: BUTTON_WIDTH,
        };
        let content = RowContent {
            title: "Login Command",
            subtitle: &command,
            ..RowContent::default()
        };
        if page.buttons("login command", content, &[button]).is_some() {
            page.ui.request(Request::Copy(command.clone()));
            self.copied = Some(command);
            page.ui.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_names_the_account_and_the_computer() {
        assert_eq!(login_command("ada", "10.0.0.7"), "ssh ada@10.0.0.7");
    }

    #[test]
    fn the_own_address_is_never_the_one_outside() {
        let address = own_address();
        assert_ne!(address.as_deref(), Some("192.0.2.1"));
        assert_ne!(address.as_deref(), Some("0.0.0.0"));
    }
}
