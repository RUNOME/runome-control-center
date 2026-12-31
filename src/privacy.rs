//! The page with what programs may do.

use rlibadwaita::widgets::{Page, RowContent};
use rtk::apps::App;
use runome_settings_daemon::client::permissions::{Access, Permission, PermissionRequest};

use crate::{
    app::{Ask, show_children},
    panel::Panel,
    services::Services,
};

const ALLOWED: &str = "Allowed";
const DENIED: &str = "Not Allowed";
const ASK_AGAIN: &str = "Ask Again";

pub fn title(access: Access) -> &'static str {
    match access {
        Access::Camera => "Camera",
        Access::Location => "Location",
        Access::Screenshots => "Screenshots",
        Access::Background => "Running in the Background",
    }
}

pub fn answer_text(is_allowed: bool) -> &'static str {
    if is_allowed { ALLOWED } else { DENIED }
}

/// Lists the answers to pick from with the position of the one in use.
pub fn items(permission: &Permission) -> (Vec<String>, Option<usize>) {
    let names = [ALLOWED, DENIED, ASK_AGAIN];
    let used = names
        .iter()
        .position(|name| *name == answer_text(permission.is_allowed));
    (names.map(str::to_owned).to_vec(), used)
}

/// Returns what the answer at a position of the list means for the program.
pub fn request(permission: &Permission, position: usize) -> PermissionRequest {
    let with_answer = |is_allowed| {
        PermissionRequest::Set(Permission {
            is_allowed,
            ..permission.clone()
        })
    };
    match position {
        0 => with_answer(true),
        1 => with_answer(false),
        _ => PermissionRequest::Forget(permission.clone()),
    }
}

/// Returns the name of a program, or its identifier when it is not installed.
fn app_name<'a>(apps: &'a [App], id: &'a str) -> &'a str {
    if id.is_empty() {
        return "Programs Without a Name";
    }
    let known = apps.iter().find(|app| app.id == id);
    known.map_or(id, |app| &app.name)
}

pub fn show(page: &mut Page, services: &Services, apps: &[App]) -> Option<Ask> {
    let mut ask = show_children(page, Panel::Privacy);
    let permissions = services.permissions.state();
    if permissions.is_empty() {
        page.explained_group(
            "Permissions",
            "Programs that ask for the camera, the location or screenshots appear here.",
            1,
        );
        page.nothing("None yet");
        return ask;
    }
    for access in Access::ALL {
        let answers: Vec<_> = permissions.iter().filter(|answer| answer.access == access).collect();
        if answers.is_empty() {
            continue;
        }
        page.group(title(access), answers.len());
        for permission in answers {
            let content = RowContent {
                title: app_name(apps, &permission.app_id),
                ..RowContent::default()
            };
            if page.drop_down(content, answer_text(permission.is_allowed)) {
                ask = Some(Ask::Permission(permission.clone()));
            }
        }
    }
    page.note("Programs that are not in a sandbox can get around these choices.");
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    fn permission(is_allowed: bool) -> Permission {
        Permission {
            access: Access::Camera,
            app_id: "org.example.Camera".to_owned(),
            is_allowed,
        }
    }

    #[test]
    fn each_answer_does_what_it_says() {
        let (names, used) = items(&permission(false));
        assert_eq!(used, Some(1));
        for (position, name) in names.iter().enumerate() {
            match request(&permission(false), position) {
                PermissionRequest::Set(changed) => assert_eq!(name, answer_text(changed.is_allowed)),
                PermissionRequest::Forget(_) => assert_eq!(name, ASK_AGAIN),
            }
        }
    }

    #[test]
    fn programs_go_by_their_name() {
        let mut app = App::default();
        app.id = "org.example.Camera".to_owned();
        app.name = "Camera".to_owned();
        assert_eq!(app_name(std::slice::from_ref(&app), "org.example.Camera"), "Camera");
        assert_eq!(app_name(&[app], "org.example.Gone"), "org.example.Gone");
    }
}
