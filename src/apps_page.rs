//! The page for the installed applications and what each may do.

use std::{
    io,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    thread,
};

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent, TextField};
use rtk::apps::{App, AppSystem};

use crate::{
    app::Ask,
    privacy::{answer_text, title},
    services::Services,
};

const BUTTON_WIDTH: f32 = 92.0;
/// Kinds of files that are listed before the rest is only counted.
const MAX_KINDS: usize = 8;

pub struct AppsPage {
    apps: AppSystem,
    search: TextField,
    /// The desktop entry of the application that is shown alone.
    chosen: Option<String>,
}

/// Starts an application that stays when this window closes.
fn open(app: &App) -> io::Result<()> {
    let command = app.command();
    let (program, arguments) = command
        .split_first()
        .ok_or_else(|| io::Error::other("it has no command"))?;
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    // Waiting for it keeps the list of processes clean once it ends.
    thread::spawn(move || child.wait());
    Ok(())
}

impl AppsPage {
    pub fn load() -> Self {
        Self {
            apps: AppSystem::load(),
            search: TextField::default(),
            chosen: None,
        }
    }

    pub fn show(&mut self, page: &mut Page, services: &mut Services) -> Option<Ask> {
        let chosen = self.chosen.as_ref().and_then(|id| self.apps.position(id));
        let Some(app) = chosen.map(|position| self.apps.apps()[position].clone()) else {
            self.show_all(page);
            return None;
        };
        let back = RowButton {
            label: "Back",
            width: BUTTON_WIDTH,
            kind: ButtonKind::Normal,
        };
        let start = RowButton {
            label: "Open",
            width: BUTTON_WIDTH,
            kind: ButtonKind::Suggested,
        };
        page.group("", 1);
        let content = RowContent {
            icon: Some(&app.icon),
            title: &app.name,
            subtitle: &app.id,
            ..RowContent::default()
        };
        match page.buttons("app", content, &[back, start]) {
            Some(0) => {
                self.chosen = None;
                page.ui.refresh();
            }
            Some(_) => {
                if let Err(error) = open(&app) {
                    return Some(Ask::Problem(format!("{} cannot be opened: {error}.", app.name)));
                }
            }
            None => {}
        }
        show_details(page, services, &app)
    }

    fn show_all(&mut self, page: &mut Page) {
        page.group("", 1);
        let content = RowContent {
            symbol: Some("edit-find-symbolic"),
            title: "Search",
            ..RowContent::default()
        };
        if page
            .field(content, &mut self.search, "Name of an application")
            .is_some()
        {
            page.ui.refresh();
        }
        let found: Vec<usize> = if self.search.text().trim().is_empty() {
            (0..self.apps.apps().len()).collect()
        } else {
            self.apps.search(self.search.text())
        };
        if found.is_empty() {
            page.message("edit-find-symbolic", "Nothing Found", "No application fits the search.");
            return;
        }
        page.group("Installed", found.len());
        for position in found {
            let app = &self.apps.apps()[position];
            // Two applications can have the same name.
            let content = RowContent {
                icon: Some(&app.icon),
                title: &app.name,
                ..RowContent::default()
            };
            if page.choice(content, "") {
                self.chosen = Some(app.id.clone());
                page.ui.refresh();
            }
        }
    }
}

fn show_details(page: &mut Page, services: &mut Services, app: &App) -> Option<Ask> {
    page.group("Notifications", 1);
    let is_quiet = services.settings.settings().quiet_apps.contains(&app.id);
    let content = RowContent {
        title: "Show Notifications",
        ..RowContent::default()
    };
    if page.switch(content, !is_quiet) {
        services.settings.change(|settings| {
            settings.quiet_apps.retain(|id| *id != app.id);
            if !is_quiet {
                settings.quiet_apps.push(app.id.clone());
            }
        });
    }
    let mut ask = None;
    let all = services.permissions.state();
    let answers: Vec<_> = all.iter().filter(|answer| answer.app_id == app.id).collect();
    if !answers.is_empty() {
        page.group("Permissions", answers.len());
        for permission in answers {
            let content = RowContent {
                title: title(permission.access),
                ..RowContent::default()
            };
            if page.drop_down(content, answer_text(permission.is_allowed)) {
                ask = Some(Ask::Permission(permission.clone()));
            }
        }
    }
    if !app.file_types.is_empty() {
        let shown = &app.file_types[..app.file_types.len().min(MAX_KINDS)];
        let hidden_count = app.file_types.len() - shown.len();
        page.group("Opens", shown.len() + usize::from(hidden_count > 0));
        for kind in shown {
            let content = RowContent {
                title: kind,
                ..RowContent::default()
            };
            page.value(content, "");
        }
        if hidden_count > 0 {
            let content = RowContent {
                title: "Other Kinds",
                ..RowContent::default()
            };
            page.value(content, &hidden_count.to_string());
        }
    }
    ask
}
