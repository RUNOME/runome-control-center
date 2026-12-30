//! The pages of the settings window.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Wifi,
    Bluetooth,
    Appearance,
    Dock,
    Notifications,
    Sound,
    Power,
    Displays,
    Mouse,
    Keyboard,
    DefaultApps,
    Privacy,
    About,
}

impl Panel {
    pub const ALL: [Panel; 13] = [
        Panel::Wifi,
        Panel::Bluetooth,
        Panel::Appearance,
        Panel::Dock,
        Panel::Notifications,
        Panel::Sound,
        Panel::Power,
        Panel::Displays,
        Panel::Mouse,
        Panel::Keyboard,
        Panel::DefaultApps,
        Panel::Privacy,
        Panel::About,
    ];

    /// Returns the word for the command line.
    pub fn name(self) -> &'static str {
        match self {
            Panel::Wifi => "wifi",
            Panel::Bluetooth => "bluetooth",
            Panel::Appearance => "appearance",
            Panel::Dock => "dock",
            Panel::Notifications => "notifications",
            Panel::Sound => "sound",
            Panel::Power => "power",
            Panel::Displays => "displays",
            Panel::Mouse => "mouse",
            Panel::Keyboard => "keyboard",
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
            Panel::Bluetooth => "Bluetooth",
            Panel::Appearance => "Appearance",
            Panel::Dock => "Dock",
            Panel::Notifications => "Notifications",
            Panel::Sound => "Sound",
            Panel::Power => "Power",
            Panel::Displays => "Displays",
            Panel::Mouse => "Mouse & Touchpad",
            Panel::Keyboard => "Keyboard",
            Panel::DefaultApps => "Default Apps",
            Panel::Privacy => "Privacy",
            Panel::About => "About",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Panel::Wifi => "network-wireless-signal-excellent-symbolic",
            Panel::Bluetooth => "bluetooth-active-symbolic",
            Panel::Appearance => "preferences-desktop-appearance-symbolic",
            Panel::Dock => "view-app-grid-symbolic",
            Panel::Notifications => "preferences-system-notifications-symbolic",
            Panel::Sound => "audio-volume-high-symbolic",
            Panel::Power => "battery-level-50-symbolic",
            Panel::Displays => "video-display-symbolic",
            Panel::Mouse => "input-mouse-symbolic",
            Panel::Keyboard => "input-keyboard-symbolic",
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
