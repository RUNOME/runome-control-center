//! Finds settings by what they are called.

use std::{env, io, process::Command};

use rlibadwaita::search_provider::{Description, SearchSource};

use crate::panel::Panel;

/// Settings with other words people may look for.
const ENTRIES: &[(Panel, &str, &str)] = &[
    (Panel::Wifi, "Wireless Networks", "wlan internet password connect"),
    (
        Panel::Network,
        "Wired Connection",
        "ethernet cable lan ip address gateway dns",
    ),
    (Panel::Network, "VPN", "tunnel wireguard openvpn private"),
    (Panel::Wifi, "Hidden Network", "wlan ssid"),
    (Panel::Wifi, "Saved Networks", "wlan forget password"),
    (Panel::Wifi, "Hotspot", "wlan share internet tether access point"),
    (
        Panel::Bluetooth,
        "Pair a Device",
        "headset headphones speaker keyboard mouse phone",
    ),
    (
        Panel::Displays,
        "Resolution",
        "monitor size pixels refresh rate hertz hz",
    ),
    (Panel::Displays, "Orientation", "rotate turn portrait landscape"),
    (Panel::Displays, "Scale", "zoom text size hidpi bigger"),
    (Panel::Displays, "Main Screen", "monitor primary position arrange"),
    (Panel::Displays, "Variable Refresh Rate", "vrr freesync gsync games"),
    (Panel::Displays, "Night Light", "blue warm evening sleep"),
    (Panel::DateTime, "World Clocks", "time zone city country"),
    (
        Panel::DateTime,
        "Weather",
        "forecast temperature city celsius fahrenheit",
    ),
    (
        Panel::Mouse,
        "Turn Pages With Two Fingers",
        "touchpad swipe gesture scroll apps",
    ),
    (Panel::Sound, "Output Volume", "speaker headphones loud audio"),
    (Panel::Sound, "Input Volume", "microphone record audio"),
    (Panel::Sound, "Test Speakers", "left right audio"),
    (Panel::Power, "Battery Charge", "energy percent"),
    (Panel::Power, "Show Battery Percentage", "energy number top bar"),
    (Panel::Power, "Power Mode", "performance saver balanced speed"),
    (Panel::Power, "Go to Sleep", "suspend standby idle"),
    (Panel::Power, "Lock the Screen", "idle timeout blank"),
    (Panel::Multitasking, "Hot Corner", "overview activities"),
    (Panel::Multitasking, "Windows Side by Side", "tile tiling snap split"),
    (Panel::Multitasking, "Active Screen Edges", "tile snap half windows"),
    (Panel::Multitasking, "Gestures", "swipe fingers touchpad workspace"),
    (Panel::Appearance, "Style", "dark light theme mode"),
    (Panel::Appearance, "Accent Color", "theme highlight"),
    (Panel::Appearance, "Background", "wallpaper picture desktop"),
    (Panel::Dock, "Dock Position", "taskbar left right bottom launcher"),
    (Panel::Dock, "Icon Size", "taskbar bigger smaller"),
    (Panel::Dock, "Auto-Hide the Dock", "taskbar"),
    (Panel::Dock, "Pinned Apps", "favorites taskbar"),
    (Panel::Apps, "Installed Apps", "programs permissions open"),
    (Panel::DefaultApps, "Default Browser", "web internet links"),
    (Panel::DefaultApps, "Default Mail App", "email"),
    (Panel::DefaultApps, "Default Music and Video Apps", "player media"),
    (
        Panel::DefaultApps,
        "Default Picture Viewer",
        "photos images pdf documents",
    ),
    (Panel::Notifications, "Do Not Disturb", "quiet silent focus"),
    (Panel::Notifications, "Notifications of Apps", "messages banners"),
    (Panel::Search, "Search Results", "apps overview order find"),
    (Panel::Search, "Search Locations", "folders files find"),
    (
        Panel::Accounts,
        "Add Account",
        "google gmail microsoft nextcloud mail calendar yahoo imap sign in",
    ),
    (Panel::Wellbeing, "Screen Time", "usage hours chart record"),
    (Panel::Wellbeing, "Screen Time Limit", "daily grayscale colors"),
    (Panel::Wellbeing, "Break Reminders", "eyesight movement rest pause"),
    (Panel::Mouse, "Pointer Speed", "mouse sensitivity dpi"),
    (Panel::Mouse, "Mouse Acceleration", "games flat profile"),
    (Panel::Mouse, "Left-Handed Buttons", "primary button swap"),
    (Panel::Mouse, "Tap to Click", "touchpad"),
    (Panel::Mouse, "Natural Scrolling", "direction reverse wheel"),
    (Panel::Mouse, "Touchpad", "disable off typing trackpad"),
    (Panel::Keyboard, "Keyboard Layout", "language input"),
    (Panel::Keyboard, "Repeat Keys", "held delay speed"),
    (Panel::Keyboard, "Keyboard Shortcuts", "hotkeys keys bindings"),
    (Panel::Keyboard, "Input Method", "chinese japanese korean language"),
    (Panel::Accessibility, "Reduce Animation", "motion effects"),
    (Panel::Accessibility, "On-Screen Keyboard", "touch typing"),
    (Panel::Accessibility, "Larger Text", "scale zoom seeing"),
    (Panel::Privacy, "Permissions", "camera location microphone screenshots"),
    (Panel::FileHistory, "File History", "recent files remember clear"),
    (Panel::FileHistory, "Empty Trash", "delete automatically old files"),
    (Panel::System, "Computer", "language users clock about"),
    (Panel::Region, "Language", "translation locale"),
    (Panel::Region, "Formats", "dates numbers currency units locale"),
    (Panel::Printers, "Add a Printer", "print paper scanner cups network usb"),
    (Panel::Printers, "Print Queue", "document job cancel stopped paper"),
    (Panel::Users, "Your Password", "account change"),
    (Panel::Users, "Add a User", "account family"),
    (Panel::Users, "Your Picture", "account avatar"),
    (Panel::RemoteLogin, "Remote Login", "ssh secure shell server terminal"),
    (Panel::DateTime, "Time Zone", "clock location"),
    (Panel::DateTime, "24-Hour Clock", "format am pm"),
    (Panel::DateTime, "Weekday and Seconds", "clock top bar"),
    (Panel::Proxy, "Network Proxy", "server socks http"),
    (Panel::Proxy, "Configuration URL", "server automatic"),
    (Panel::About, "Device Name", "hostname computer"),
    (
        Panel::About,
        "Processor and Memory",
        "hardware cpu ram graphics gpu disk",
    ),
    (Panel::About, "Operating System", "version kernel"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub panel: Panel,
    pub title: &'static str,
}

/// Returns whether every word is the start of a word in a text.
fn fits(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    let starts: Vec<&str> = text.split([' ', '-', '&']).collect();
    words
        .iter()
        .all(|word| starts.iter().any(|start| start.starts_with(word.as_str())))
}

/// Lists what fits a search, whole pages first.
pub fn find(query: &str, panels: &[Panel]) -> Vec<Found> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let pages = panels.iter().filter(|panel| fits(panel.title(), &words));
    let pages = pages.map(|panel| Found {
        panel: *panel,
        title: panel.title(),
    });
    let settings = ENTRIES
        .iter()
        .filter(|(panel, title, others)| panels.contains(panel) && fits(&format!("{title} {others}"), &words));
    let settings = settings.map(|(panel, title, _)| Found { panel: *panel, title });
    pages.chain(settings).collect()
}

/// Stands between the page and the setting in the name of a result.
const NAME_SEPARATOR: char = '/';

/// Finds settings for the overview, without a window.
pub struct SettingsSource;

/// Returns the page and the setting that the name of a result stands for.
fn result_named(name: &str) -> Option<Found> {
    let (panel, title) = name.split_once(NAME_SEPARATOR)?;
    let panel = Panel::from_name(panel)?;
    let entries = ENTRIES.iter().filter(|(known, ..)| *known == panel);
    let mut titles = entries.map(|(_, title, _)| *title).chain([panel.title()]);
    let title = titles.find(|known| *known == title)?;
    Some(Found { panel, title })
}

impl SearchSource for SettingsSource {
    fn find(&self, words: &[String], _: &dyn Fn() -> bool) -> Vec<String> {
        let name = |found: Found| format!("{}{NAME_SEPARATOR}{}", found.panel.name(), found.title);
        find(&words.join(" "), &Panel::ALL).into_iter().map(name).collect()
    }

    fn describe(&self, result: &str) -> Option<Description> {
        let found = result_named(result)?;
        let is_page = found.title == found.panel.title();
        Some(Description {
            title: found.title.to_owned(),
            text: if is_page {
                found.panel.summary().to_owned()
            } else {
                found.panel.title().to_owned()
            },
            icon: found.panel.symbol().to_owned(),
        })
    }

    fn command(&self, result: &str) -> io::Result<Command> {
        let found = result_named(result).ok_or(io::ErrorKind::NotFound)?;
        let mut command = Command::new(env::current_exe()?);
        command.arg(found.panel.name());
        Ok(command)
    }

    fn command_for_all(&self, _: &[String]) -> io::Result<Command> {
        env::current_exe().map(Command::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_found_by_other_words() {
        let titles = |query: &str| -> Vec<_> { find(query, &Panel::ALL).iter().map(|found| found.title).collect() };
        assert_eq!(titles("wallp"), ["Background"]);
        assert_eq!(titles("dock")[0], "Dock");
        assert_eq!(titles("natural scr"), ["Natural Scrolling"]);
        assert!(titles("  ").is_empty());
        assert!(titles("xyz").is_empty());
    }

    #[test]
    fn the_overview_gets_settings_with_their_pages() {
        let words = ["natural".to_owned(), "scr".to_owned()];
        let found = SettingsSource.find(&words, &|| true);
        assert_eq!(found, ["mouse/Natural Scrolling"]);
        let description = SettingsSource.describe(&found[0]).expect("the setting is known");
        assert_eq!(
            (description.title.as_str(), description.text.as_str()),
            ("Natural Scrolling", "Mouse & Touchpad")
        );
        for strange in ["", "mouse", "mouse/--help", "nothing/Sound"] {
            assert!(SettingsSource.command(strange).is_err(), "{strange}");
        }
    }

    #[test]
    fn pages_that_are_hidden_are_not_found() {
        assert!(find("wireless", &[Panel::Power]).is_empty());
    }

    #[test]
    fn every_page_is_found_by_its_settings() {
        for panel in Panel::ALL {
            assert!(ENTRIES.iter().any(|(known, ..)| *known == panel), "{panel:?}");
        }
    }
}
