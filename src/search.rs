//! Finds settings by what they are called.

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
