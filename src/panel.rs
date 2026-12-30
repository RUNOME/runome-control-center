//! The pages of the settings window.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Wifi,
    Network,
    Bluetooth,
    Appearance,
    Dock,
    Multitasking,
    Notifications,
    Sound,
    Power,
    Displays,
    Mouse,
    Keyboard,
    DateTime,
    Accessibility,
    Apps,
    DefaultApps,
    Privacy,
    Users,
    About,
}

impl Panel {
    pub const ALL: [Panel; 19] = [
        Panel::Wifi,
        Panel::Network,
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
        Panel::Mouse,
        Panel::Keyboard,
        Panel::Accessibility,
        Panel::Privacy,
        Panel::Users,
        Panel::DateTime,
        Panel::About,
    ];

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
            Panel::Apps => "apps",
            Panel::Users => "users",
            Panel::Bluetooth => "bluetooth",
            Panel::Appearance => "appearance",
            Panel::Dock => "dock",
            Panel::Multitasking => "multitasking",
            Panel::Notifications => "notifications",
            Panel::Sound => "sound",
            Panel::Power => "power",
            Panel::Displays => "displays",
            Panel::Mouse => "mouse",
            Panel::Keyboard => "keyboard",
            Panel::DateTime => "date-time",
            Panel::Accessibility => "accessibility",
            Panel::DefaultApps => "default-apps",
            Panel::Privacy => "privacy",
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
            Panel::Apps => "Apps",
            Panel::Users => "Users",
            Panel::Bluetooth => "Bluetooth",
            Panel::Appearance => "Appearance",
            Panel::Dock => "Dock",
            Panel::Multitasking => "Multitasking",
            Panel::Notifications => "Notifications",
            Panel::Sound => "Sound",
            Panel::Power => "Power",
            Panel::Displays => "Displays",
            Panel::Mouse => "Mouse & Touchpad",
            Panel::Keyboard => "Keyboard",
            Panel::DateTime => "Date & Time",
            Panel::Accessibility => "Accessibility",
            Panel::DefaultApps => "Default Apps",
            Panel::Privacy => "Privacy",
            Panel::About => "About",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Panel::Wifi => "network-wireless-signal-excellent-symbolic",
            Panel::Network => "network-wired-symbolic",
            Panel::Apps => "view-grid-symbolic",
            Panel::Users => "system-users-symbolic",
            Panel::Bluetooth => "bluetooth-active-symbolic",
            Panel::Appearance => "preferences-desktop-appearance-symbolic",
            Panel::Dock => "view-app-grid-symbolic",
            Panel::Multitasking => "focus-windows-symbolic",
            Panel::Notifications => "preferences-system-notifications-symbolic",
            Panel::Sound => "audio-volume-high-symbolic",
            Panel::Power => "battery-level-50-symbolic",
            Panel::Displays => "video-display-symbolic",
            Panel::Mouse => "input-mouse-symbolic",
            Panel::Keyboard => "input-keyboard-symbolic",
            Panel::DateTime => "preferences-system-time-symbolic",
            Panel::Accessibility => "preferences-desktop-accessibility-symbolic",
            Panel::DefaultApps => "application-x-executable-symbolic",
            Panel::Privacy => "preferences-system-privacy-symbolic",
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
}
