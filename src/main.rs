//! The settings window of the RUNOME desktop.

mod about;
mod app;
mod chooser;
mod default_apps;
mod devices;
mod displays;
mod layouts;
mod page;
mod panel;
mod password;
mod preferences;
mod privacy;
mod services;

use std::{env, process::ExitCode};

use rtk::{
    Size,
    window::{WindowOptions, run},
};
use tracing::error;
use tracing_subscriber::EnvFilter;

use crate::{app::SettingsWindow, panel::Panel};

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_env("RUNOME_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    let panel = match env::args().nth(1) {
        None => Panel::Appearance,
        Some(name) => match Panel::from_name(&name) {
            Some(panel) => panel,
            None => {
                let names: Vec<_> = Panel::ALL.iter().map(|panel| panel.name()).collect();
                error!(
                    name,
                    "There is no such page of settings, use one of: {}",
                    names.join(", ")
                );
                return ExitCode::FAILURE;
            }
        },
    };
    let options = WindowOptions {
        app_id: "org.runome.Settings",
        size: Size::new(860.0, 640.0),
        min_size: Size::new(620.0, 380.0),
    };
    match run(options, |waker| SettingsWindow::new(&waker, panel)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "The settings window could not open");
            ExitCode::FAILURE
        }
    }
}
