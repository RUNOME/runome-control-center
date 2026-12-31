//! The page for what the search of the overview finds.

use std::{env, path::Path};

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use rtk::folders::data_folders;
use runome_settings_daemon::client::search::{SearchProvider, chosen_providers, decisions, installed_providers};

use crate::{app::Ask, choice::Installed, services::Services};

/// Stands for the home folder of whoever is logged in.
const HOME: &str = "~";
const REMOVE_WIDTH: f32 = 92.0;

/// Lists the known applications that have results.
pub fn read_providers(installed: &Installed) -> Vec<SearchProvider> {
    let mut providers = installed_providers(&data_folders());
    providers.retain(|provider| installed.shown_apps.iter().any(|app| app.id == provider.app));
    providers
}

fn titled(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Moves an application by some places in the order of the results.
pub fn move_app(services: &mut Services, providers: &[SearchProvider], app: &str, step: isize) {
    let chosen = chosen_providers(providers.to_vec(), services.settings.settings());
    let place = chosen.iter().position(|(provider, _)| provider.app == app);
    if let Some(place) = place.and_then(|place| place.checked_add_signed(step)) {
        put_at(services, chosen, app, place);
    }
}

fn put_at(services: &mut Services, mut chosen: Vec<(SearchProvider, bool)>, app: &str, place: usize) {
    let from = chosen.iter().position(|(provider, _)| provider.app == app);
    if let Some(from) = from.filter(|_| place < chosen.len()) {
        let moved = chosen.remove(from);
        chosen.insert(place, moved);
        services
            .settings
            .change(|settings| settings.search_apps = decisions(&chosen));
    }
}

/// Adds a folder to the places for files, next to the home folder that is searched at first.
pub fn add_folder(folders: &mut Vec<String>, folder: String) {
    if folders.is_empty() {
        folders.push(HOME.to_owned());
    }
    if !folders.contains(&folder) {
        folders.push(folder);
    }
}

/// Writes a folder the way people know it.
fn folder_text(folder: &str, home: Option<&Path>) -> String {
    let below_home = home.and_then(|home| Path::new(folder).strip_prefix(home).ok());
    match below_home {
        _ if folder == HOME => "Home".to_owned(),
        Some(rest) if rest.as_os_str().is_empty() => "Home".to_owned(),
        Some(rest) => format!("{HOME}/{}", rest.display()),
        None => folder.to_owned(),
    }
}

fn show_folders(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let mut folders = services.settings.settings().search_folders.clone();
    if folders.is_empty() {
        folders.push(HOME.to_owned());
    }
    let text = "Files looks for your documents in these folders and everything below them.";
    page.explained_group("Search Locations", text, folders.len() + 1);
    let home = env::home_dir();
    for folder in &folders {
        let text = folder_text(folder, home.as_deref());
        let content = RowContent {
            symbol: Some(if folder == HOME {
                "user-home-symbolic"
            } else {
                "folder-symbolic"
            }),
            ..titled(&text)
        };
        // The home folder comes back when nothing else is left, so it cannot be removed alone.
        if folders.len() == 1 && folder == HOME {
            page.row(content);
            continue;
        }
        let remove = RowButton {
            label: "Remove",
            width: REMOVE_WIDTH,
            kind: ButtonKind::Normal,
        };
        if page.buttons(folder, content, &[remove]).is_some() {
            services
                .settings
                .change(|settings| settings.search_folders.retain(|other| other != folder));
        }
    }
    page.button_row("Add Folder…", ButtonKind::Normal)
        .then_some(Ask::SearchFolder)
}

fn show_apps(
    page: &mut Page,
    services: &mut Services,
    installed: &Installed,
    providers: &[SearchProvider],
) -> Option<Ask> {
    let chosen = chosen_providers(providers.to_vec(), services.settings.settings());
    if chosen.is_empty() {
        return None;
    }
    let text = "Results of apps are shown in this order. Drag the handles to change it.";
    page.explained_group("Search Results", text, chosen.len());
    let (mut ask, mut held, mut places) = (None, None, Vec::new());
    for (provider, is_on) in &chosen {
        let app = installed.shown_apps.iter().find(|app| app.id == provider.app);
        let content = RowContent {
            icon: app.map(|app| app.icon.as_str()),
            ..titled(app.map_or(provider.app.as_str(), |app| app.name.as_str()))
        };
        let row = page.movable_switch(&provider.app, content, *is_on);
        if row.is_flipped {
            let mut chosen = chosen.clone();
            for (other, is_on) in &mut chosen {
                *is_on ^= other.app == provider.app;
            }
            services
                .settings
                .change(|settings| settings.search_apps = decisions(&chosen));
        }
        if row.is_more_wanted {
            ask = Some(Ask::MoveSearchApp(provider.app.clone()));
        }
        if row.is_held {
            held = Some(provider.app.clone());
        }
        places.push(row.place);
    }
    // The held row takes the place it is over.
    if let (Some(app), Some(pointer)) = (held, page.ui.input.pointer) {
        let over = places
            .iter()
            .position(|place| (place.y..place.bottom()).contains(&pointer.y));
        if let Some(place) = over.filter(|place| chosen[*place].0.app != app) {
            put_at(services, chosen, &app, place);
        }
    }
    ask
}

pub fn show(
    page: &mut Page,
    services: &mut Services,
    installed: &Installed,
    providers: &[SearchProvider],
) -> Option<Ask> {
    let has_app_search = services.settings.settings().has_app_search;
    page.group("", 1);
    let content = RowContent {
        subtitle: "Apps show results when you search in the overview",
        ..titled("App Search")
    };
    if page.switch(content, has_app_search) {
        services
            .settings
            .change(|settings| settings.has_app_search = !settings.has_app_search);
    }
    if !has_app_search {
        return None;
    }
    let folder = show_folders(page, services);
    folder.or(show_apps(page, services, installed, providers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_in_the_home_folder_have_a_short_name() {
        let home = Some(Path::new("/home/sam"));
        for (folder, text) in [
            ("~", "Home"),
            ("/home/sam", "Home"),
            ("/home/sam/Work", "~/Work"),
            ("/home/samuel", "/home/samuel"),
            ("/data", "/data"),
        ] {
            assert_eq!(folder_text(folder, home), text);
        }
    }

    #[test]
    fn the_home_folder_stays_when_another_one_comes() {
        let mut folders = Vec::new();
        add_folder(&mut folders, "/data".to_owned());
        add_folder(&mut folders, "/data".to_owned());
        assert_eq!(folders, ["~", "/data"]);
    }
}
