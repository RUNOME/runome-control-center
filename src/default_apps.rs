//! The page for the applications that open links and files.

use std::io;

use rlibadwaita::widgets::{Page, RowContent};
use rtk::file_apps::{self, FileApps};

use crate::app::Ask;

/// What an application is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Web,
    Mail,
    Calendar,
    Music,
    Video,
    Pictures,
    Text,
    Documents,
}

impl Role {
    const ALL: [Role; 8] = [
        Role::Web,
        Role::Mail,
        Role::Calendar,
        Role::Music,
        Role::Video,
        Role::Pictures,
        Role::Text,
        Role::Documents,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Role::Web => "Web",
            Role::Mail => "Mail",
            Role::Calendar => "Calendar",
            Role::Music => "Music",
            Role::Video => "Video",
            Role::Pictures => "Pictures",
            Role::Text => "Text",
            Role::Documents => "PDF Documents",
        }
    }

    /// Lists the kinds of files and links, where the first one decides which applications fit.
    fn kinds(self) -> &'static [&'static str] {
        match self {
            Role::Web => &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"],
            Role::Mail => &["x-scheme-handler/mailto"],
            Role::Calendar => &["text/calendar"],
            Role::Music => &["audio/mpeg", "audio/flac", "audio/ogg", "audio/mp4", "audio/x-wav"],
            Role::Video => &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime"],
            Role::Pictures => &["image/jpeg", "image/png", "image/gif", "image/webp"],
            Role::Text => &["text/plain"],
            Role::Documents => &["application/pdf"],
        }
    }
}

/// An application to pick, by its id and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    icon: String,
}

/// The applications for every use, the usual one first.
pub struct DefaultApps {
    roles: Vec<(Role, Vec<Candidate>)>,
}

impl DefaultApps {
    pub fn load() -> Self {
        let apps = FileApps::load();
        let candidates = |role: Role| {
            let fitting = apps.for_kind(role.kinds()[0]).into_iter();
            let named = fitting.map(|app| Candidate {
                id: app.id.clone(),
                name: app.name.clone(),
                icon: app.icon.clone(),
            });
            named.collect()
        };
        Self {
            roles: Role::ALL.map(|role| (role, candidates(role))).into(),
        }
    }

    pub fn show(&self, page: &mut Page) -> Option<Ask> {
        let mut ask = None;
        page.group("", self.roles.len());
        for (role, candidates) in &self.roles {
            let content = RowContent {
                icon: candidates.first().map(|app| app.icon.as_str()),
                title: role.title(),
                ..RowContent::default()
            };
            match candidates.first() {
                Some(usual) if page.drop_down(content, &usual.name) => {
                    ask = Some(Ask::ChooseApp(*role, candidates.clone()));
                }
                Some(_) => {}
                None => page.value(content, "No application"),
            }
        }
        page.note("Other kinds of files are set in Files, with “Open With” in the menu of a file.");
        ask
    }
}

/// Makes an application the usual one for everything it can do in this role.
pub fn choose(role: Role, app_id: &str) -> io::Result<()> {
    let apps = FileApps::load();
    let can_open = |kind: &&&str| apps.for_kind(kind).iter().any(|app| app.id == app_id);
    let kinds: Vec<&str> = role.kinds().iter().filter(can_open).copied().collect();
    file_apps::choose(&kinds, app_id)
}
