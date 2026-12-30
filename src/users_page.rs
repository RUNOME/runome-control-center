//! The page for the people who use the computer.

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use runome_settings_daemon::client::users::{User, UsersRequest};

use crate::{app::Ask, forms::Asked, services::Services};

const BUTTON_WIDTH: f32 = 92.0;

fn named(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Shows a switch for the rights of a user, which the last administrator cannot give up.
fn show_rights(page: &mut Page, services: &mut Services, user: &User, is_only_admin: bool) {
    let content = RowContent {
        title: "Administrator",
        subtitle: if is_only_admin {
            "The computer needs at least one"
        } else {
            "Can install programs and change other users"
        },
        ..RowContent::default()
    };
    if page.switch(content, user.is_admin) && !is_only_admin && !services.users.is_busy() {
        let request = UsersRequest::SetAdmin(user.clone(), !user.is_admin);
        services.users.request(request);
    }
}

fn show_self(page: &mut Page, services: &mut Services, user: &User, is_only_admin: bool) -> Option<Ask> {
    page.group("Your Account", 5);
    page.value(named("User Name"), &user.login);
    let mut ask = None;
    if page.choice(named("Name"), user.shown_name()) {
        ask = Some(Ask::Form(Asked::Rename(user.clone())));
    }
    if page.choice(named("Picture"), "Choose…") {
        ask = Some(Ask::UserPicture(user.clone()));
    }
    let password = if services.own_password.is_changing() {
        "Changing…"
    } else {
        "Change…"
    };
    if page.choice(named("Password"), password) && !services.own_password.is_changing() {
        ask = Some(Ask::Form(Asked::OwnPassword));
    }
    show_rights(page, services, user, is_only_admin);
    ask
}

fn show_other(page: &mut Page, services: &mut Services, user: &User, is_only_admin: bool) -> Option<Ask> {
    page.group(user.shown_name(), 4);
    let mut ask = None;
    if page.choice(named("Name"), user.shown_name()) {
        ask = Some(Ask::Form(Asked::Rename(user.clone())));
    }
    if page.choice(named("Password"), "Change…") {
        ask = Some(Ask::Form(Asked::UserPassword(user.clone())));
    }
    show_rights(page, services, user, is_only_admin);
    let remove = RowButton {
        label: "Remove…",
        width: BUTTON_WIDTH,
        kind: ButtonKind::Destructive,
    };
    let content = RowContent {
        title: "User Name",
        subtitle: &user.login,
        ..RowContent::default()
    };
    if page.buttons(&user.login, content, &[remove]).is_some() {
        ask = Some(Ask::RemoveUser(user.clone()));
    }
    ask
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let users = services.users.state().clone();
    if users.is_empty() {
        let text = "The service for users does not run. It is part of the package accountsservice.";
        page.message("system-users-symbolic", "No Users", text);
        return None;
    }
    let admin_count = users.iter().filter(|user| user.is_admin).count();
    let mut ask = None;
    for user in &users {
        let is_only_admin = user.is_admin && admin_count == 1;
        let asked = if user.is_self {
            show_self(page, services, user, is_only_admin)
        } else {
            show_other(page, services, user, is_only_admin)
        };
        ask = asked.or(ask);
    }
    page.group("Other Users", 1);
    let add = RowButton {
        label: "Add…",
        width: BUTTON_WIDTH,
        kind: ButtonKind::Normal,
    };
    let content = RowContent {
        title: "New User",
        subtitle: "With own files and settings",
        ..RowContent::default()
    };
    if page.buttons("add", content, &[add]).is_some() && !services.users.is_busy() {
        ask = Some(Ask::Form(Asked::NewUser));
    }
    ask
}
