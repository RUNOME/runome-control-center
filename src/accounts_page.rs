//! The page for accounts on the internet.

use std::process::Command;

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use rtk::apps::{is_in_path, start};
use runome_settings_daemon::client::accounts::{AccountsRequest, OnlineAccount};

use crate::{app::Ask, preferences::row, services::Services};

/// Signs in to an account in the browser and hands it to the service.
const SIGN_IN: &str = "gnome-online-accounts-gtk";
const BUTTON_WIDTH: f32 = 92.0;

/// Opens the program that signs in, or returns why it cannot.
fn sign_in() -> Option<Ask> {
    let opened = start(&mut Command::new(SIGN_IN));
    let problem = opened.err()?;
    Some(Ask::Problem(format!(
        "The window to sign in cannot be opened: {problem}."
    )))
}

/// Shows what an account is used for, and returns whether the user wants to remove it.
fn show_account(page: &mut Page, services: &mut Services, account: &OnlineAccount) -> bool {
    page.group(&account.provider, account.parts.len() + 1);
    let remove = RowButton {
        label: "Remove…",
        width: BUTTON_WIDTH,
        kind: ButtonKind::Destructive,
    };
    let content = RowContent {
        subtitle: if account.needs_attention {
            "Sign in again under Add Account"
        } else {
            ""
        },
        ..row(&account.name)
    };
    let is_unwanted = page.buttons(&account.name, content, &[remove]).is_some();
    for part in &account.parts {
        let name = format!("{} {} {}", account.provider, account.name, part.name);
        if page.switch_named(&name, row(part.name), part.is_on) && !services.accounts.is_busy() {
            let request = AccountsRequest::SetPart(account.clone(), part.clone(), !part.is_on);
            services.accounts.request(request);
        }
    }
    is_unwanted
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let state = services.accounts.state().clone();
    if !state.is_available {
        let text = "The service for accounts does not run. It is part of the package gnome-online-accounts.";
        page.message("goa-panel-symbolic", "No Online Accounts", text);
        return None;
    }
    let mut ask = None;
    for account in &state.accounts {
        if show_account(page, services, account) {
            ask = Some(Ask::RemoveAccount(account.clone()));
        }
    }
    page.group("New Account", 1);
    if is_in_path(SIGN_IN) {
        let content = RowContent {
            subtitle: "Google, Microsoft, Nextcloud, mail and others",
            ..row("Add Account")
        };
        if page.choice(content, "") {
            ask = sign_in().or(ask);
        }
    } else {
        page.row(RowContent {
            subtitle: "The package gnome-online-accounts-gtk has the window to sign in",
            ..row("Accounts cannot be added yet")
        });
    }
    ask
}
