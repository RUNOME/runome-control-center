//! The settings window of the RUNOME desktop.

mod about;
mod accounts_page;
mod app;
mod appearance;
mod apps_page;
mod choice;
mod date_time;
mod default_apps;
mod devices;
mod displays;
mod dock;
mod file_history;
mod form;
mod forms;
mod hardware;
mod keyboard;
mod network_page;
mod own_password;
mod panel;
mod places;
mod pointers;
mod power;
mod preferences;
mod printers;
mod printers_page;
mod privacy;
mod proxy;
mod region;
mod remote_login_page;
mod screen_model;
mod search;
mod search_page;
mod services;
mod share;
mod shortcuts;
mod sidebar;
mod users_page;
mod wallpapers;
mod wellbeing_page;
mod wifi_page;

use std::{env, process::ExitCode};

use rlibadwaita::{
    search_provider,
    single_window::{Wish, hand_over},
};
use rtk::{
    Size,
    window::{WindowOptions, run},
};
use tracing::error;
use tracing_subscriber::EnvFilter;

use crate::{app::SettingsWindow, panel::Panel, search::SettingsSource};

/// What the window is called on the bus.
const BUS_NAME: &str = "org.runome.ControlCenter";
/// Asks the open window for a page, with the name of the page and of a network.
const SHOW_PAGE: &str = "show-page";

/// Answers the search of the overview.
const SEARCH_OPTION: &str = "--search-provider";
const HELP_OPTION: &str = "--help";
const SEARCH_BUS_NAME: &str = "org.runome.ControlCenter.SearchProvider";
const SEARCH_PATH: &str = "/org/runome/ControlCenter/SearchProvider";

fn page_names() -> String {
    let names: Vec<_> = Panel::ALL.iter().map(|panel| panel.name()).collect();
    names.join(", ")
}

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_env("RUNOME_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    let panel = match env::args().nth(1) {
        Some(option) if option == SEARCH_OPTION => return answer_searches(),
        Some(option) if option == HELP_OPTION => {
            println!("Usage: runome-control-center [PAGE]\n\nPages: {}", page_names());
            return ExitCode::SUCCESS;
        }
        None => Panel::Appearance,
        Some(name) => match Panel::from_name(&name) {
            Some(panel) => panel,
            None => {
                error!(name, "There is no such page of settings, use one of: {}", page_names());
                return ExitCode::FAILURE;
            }
        },
    };
    let network = env::args().nth(2).filter(|_| panel == Panel::Wifi);
    let details: Vec<String> = env::args().skip(1).collect();
    let wish = if details.is_empty() {
        Wish::Show
    } else {
        Wish::Do(SHOW_PAGE.to_owned(), details)
    };
    if hand_over(BUS_NAME, &wish) {
        return ExitCode::SUCCESS;
    }
    let options = WindowOptions {
        app_id: "org.runome.Settings",
        size: Size::new(980.0, 680.0),
        min_size: Size::new(560.0, 380.0),
    };
    match run(options, |waker| SettingsWindow::new(&waker, panel, network)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "The settings window could not open");
            ExitCode::FAILURE
        }
    }
}

fn answer_searches() -> ExitCode {
    match search_provider::serve(SEARCH_BUS_NAME, SEARCH_PATH, SettingsSource) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "The search cannot find settings");
            ExitCode::FAILURE
        }
    }
}
