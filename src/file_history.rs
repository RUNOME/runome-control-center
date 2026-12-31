//! The page for recent files and the trash.

use rlibadwaita::widgets::{ButtonKind, Page, RowContent};

use crate::{app::Ask, choice::Choice, services::Services};

fn row<'a>(title: &'a str, subtitle: &'a str) -> RowContent<'a> {
    RowContent {
        title,
        subtitle,
        ..RowContent::default()
    }
}

/// Says how long something is kept.
pub fn days_text(days: u32) -> String {
    match days {
        0 => "Forever".to_owned(),
        1 => "1 day".to_owned(),
        _ => format!("{days} days"),
    }
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    let mut ask = None;
    page.explained_group(
        "File History",
        "Recent files make it easier to open what you worked on. The list stays on this computer.",
        if settings.remembers_files { 2 } else { 1 },
    );
    if page.switch(row("File History", ""), settings.remembers_files) {
        services
            .settings
            .change(|settings| settings.remembers_files = !settings.remembers_files);
    }
    if settings.remembers_files && page.drop_down(row("Keep For", ""), &days_text(settings.history_days)) {
        ask = Some(Ask::Choose(Choice::HistoryDays));
    }
    page.group("", 1);
    if page.button_row("Clear History…", ButtonKind::Destructive) {
        ask = Some(Ask::ClearHistory);
    }
    page.explained_group(
        "Trash",
        "Files that are in the trash for a long time can be deleted on their own.",
        if settings.empties_trash { 2 } else { 1 },
    );
    if page.switch(row("Delete Old Files", ""), settings.empties_trash) {
        services
            .settings
            .change(|settings| settings.empties_trash = !settings.empties_trash);
    }
    if settings.empties_trash && page.drop_down(row("Delete After", ""), &days_text(settings.trash_days)) {
        ask = Some(Ask::Choose(Choice::TrashDays));
    }
    page.group("", 1);
    if page.button_row("Empty Trash…", ButtonKind::Destructive) {
        ask = Some(Ask::EmptyTrash);
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_readable() {
        assert_eq!([0, 1, 7].map(days_text), ["Forever", "1 day", "7 days"]);
    }
}
