//! The pages of the settings window.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Wifi,
    Network,
    Proxy,
    Bluetooth,
    Displays,
    Sound,
    Power,
    Multitasking,
    Appearance,
    Dock,
    Apps,
    DefaultApps,
    Notifications,
    Search,
    Accounts,
    Wellbeing,
    Mouse,
    Keyboard,
    Printers,
    Accessibility,
    Privacy,
    FileHistory,
    System,
    Region,
    DateTime,
    Users,
    RemoteLogin,
    About,
}

impl Panel {
    pub const ALL: [Panel; 28] = [
        Panel::Wifi,
        Panel::Network,
        Panel::Proxy,
        Panel::Bluetooth,
        Panel::Displays,
        Panel::Sound,
        Panel::Power,
        Panel::Multitasking,
        Panel::Appearance,
        Panel::Dock,
        Panel::Apps,
        Panel::DefaultApps,
        Panel::Notifications,
        Panel::Search,
        Panel::Accounts,
        Panel::Wellbeing,
        Panel::Mouse,
        Panel::Keyboard,
        Panel::Printers,
        Panel::Accessibility,
        Panel::Privacy,
        Panel::FileHistory,
        Panel::System,
        Panel::Region,
        Panel::DateTime,
        Panel::Users,
        Panel::RemoteLogin,
        Panel::About,
    ];

    /// Returns the page with the row that leads to this one, or nothing for the pages in the list.
    pub fn parent(self) -> Option<Self> {
        match self {
            Panel::Proxy => Some(Panel::Network),
            Panel::DefaultApps => Some(Panel::Apps),
            Panel::FileHistory => Some(Panel::Privacy),
            Panel::Region | Panel::DateTime | Panel::Users | Panel::RemoteLogin | Panel::About => Some(Panel::System),
            _ => None,
        }
    }

    /// Returns the page of the list that this one belongs to.
    pub fn top(self) -> Self {
        self.parent().unwrap_or(self)
    }

    /// Says what is on a page that is reached through a row.
    pub fn summary(self) -> &'static str {
        match self {
            Panel::DefaultApps => "The apps that open links, files and media",
            Panel::FileHistory => "What is remembered and when it is deleted",
            Panel::Region => "The language of apps and how they write dates and numbers",
            Panel::DateTime => "Time zone and clock",
            Panel::Users => "Accounts, passwords and pictures",
            Panel::RemoteLogin => "Log in from another computer",
            Panel::About => "Hardware and versions",
            _ => "",
        }
    }

    /// Returns whether a line separates it from the pages above.
    pub fn starts_group(self) -> bool {
        matches!(
            self,
            Panel::Displays | Panel::Apps | Panel::Mouse | Panel::Accessibility
        )
    }

    /// Returns the word for the command line.
    pub fn name(self) -> &'static str {
        match self {
            Panel::Wifi => "wifi",
            Panel::Network => "network",
            Panel::Proxy => "proxy",
            Panel::Bluetooth => "bluetooth",
            Panel::Displays => "displays",
            Panel::Sound => "sound",
            Panel::Power => "power",
            Panel::Multitasking => "multitasking",
            Panel::Appearance => "appearance",
            Panel::Dock => "dock",
            Panel::Apps => "apps",
            Panel::DefaultApps => "default-apps",
            Panel::Notifications => "notifications",
            Panel::Search => "search",
            Panel::Accounts => "online-accounts",
            Panel::Wellbeing => "wellbeing",
            Panel::Mouse => "mouse",
            Panel::Keyboard => "keyboard",
            Panel::Printers => "printers",
            Panel::Accessibility => "accessibility",
            Panel::Privacy => "privacy",
            Panel::FileHistory => "file-history",
            Panel::System => "system",
            Panel::Region => "region",
            Panel::DateTime => "date-time",
            Panel::Users => "users",
            Panel::RemoteLogin => "secure-shell",
            Panel::About => "about",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|panel| panel.name() == name)
    }

    pub fn title(self) -> &'static str {
        match self {
            Panel::Wifi => "Wi-Fi",
            Panel::Network => "Network",
            Panel::Proxy => "Proxy",
            Panel::Bluetooth => "Bluetooth",
            Panel::Displays => "Displays",
            Panel::Sound => "Sound",
            Panel::Power => "Power",
            Panel::Multitasking => "Multitasking",
            Panel::Appearance => "Appearance",
            Panel::Dock => "Dock",
            Panel::Apps => "Apps",
            Panel::DefaultApps => "Default Apps",
            Panel::Notifications => "Notifications",
            Panel::Search => "Search",
            Panel::Accounts => "Online Accounts",
            Panel::Wellbeing => "Wellbeing",
            Panel::Mouse => "Mouse & Touchpad",
            Panel::Keyboard => "Keyboard",
            Panel::Printers => "Printers",
            Panel::Accessibility => "Accessibility",
            Panel::Privacy => "Privacy & Security",
            Panel::FileHistory => "File History & Trash",
            Panel::System => "System",
            Panel::Region => "Region & Language",
            Panel::DateTime => "Date & Time",
            Panel::Users => "Users",
            Panel::RemoteLogin => "Secure Shell",
            Panel::About => "About",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Panel::Wifi => "network-wireless-signal-excellent-symbolic",
            Panel::Network => "network-wired-symbolic",
            Panel::Proxy => "preferences-system-network-proxy-symbolic",
            Panel::Bluetooth => "bluetooth-active-symbolic",
            Panel::Displays => "video-display-symbolic",
            Panel::Sound => "audio-volume-high-symbolic",
            Panel::Power => "battery-level-50-symbolic",
            Panel::Multitasking => "focus-windows-symbolic",
            Panel::Appearance => "preferences-desktop-appearance-symbolic",
            Panel::Dock => "view-app-grid-symbolic",
            Panel::Apps => "view-grid-symbolic",
            Panel::DefaultApps => "application-x-executable-symbolic",
            Panel::Notifications => "preferences-system-notifications-symbolic",
            Panel::Search => "system-search-symbolic",
            Panel::Accounts => "goa-panel-symbolic",
            Panel::Wellbeing => "emote-love-symbolic",
            Panel::Mouse => "input-mouse-symbolic",
            Panel::Keyboard => "input-keyboard-symbolic",
            Panel::Printers => "printer-symbolic",
            Panel::Accessibility => "preferences-desktop-accessibility-symbolic",
            Panel::Privacy => "preferences-system-privacy-symbolic",
            Panel::FileHistory => "user-trash-symbolic",
            Panel::System => "emblem-system-symbolic",
            Panel::Region => "preferences-desktop-locale-symbolic",
            Panel::DateTime => "preferences-system-time-symbolic",
            Panel::Users => "system-users-symbolic",
            Panel::RemoteLogin => "utilities-terminal-symbolic",
            Panel::About => "help-about-symbolic",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_opens_by_its_name() {
        for panel in Panel::ALL {
            assert_eq!(Panel::from_name(panel.name()), Some(panel));
        }
        assert_eq!(Panel::from_name("Wi-Fi"), None);
    }

    #[test]
    fn every_page_is_one_step_away_from_the_list() {
        for panel in Panel::ALL {
            assert_eq!(panel.top().parent(), None, "{panel:?}");
        }
    }
}
