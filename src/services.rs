//! Everything the settings window reads and changes.

use std::io;

use rtk::window::Waker;
use runome_settings_daemon::client::{
    ServiceLink, SettingsLink, battery::Battery, bluetooth::Bluetooth, date_time::DateTime, permissions::Permissions,
    power_mode::PowerModes, sound::Sound, wifi::Wifi,
};

pub struct Services {
    pub settings: SettingsLink,
    pub wifi: ServiceLink<Wifi>,
    pub bluetooth: ServiceLink<Bluetooth>,
    pub battery: ServiceLink<Battery>,
    pub power_modes: ServiceLink<PowerModes>,
    pub permissions: ServiceLink<Permissions>,
    pub date_time: ServiceLink<DateTime>,
    pub sound: Sound,
}

impl Services {
    pub fn start(waker: &Waker) -> io::Result<Self> {
        let wake = || {
            let waker = waker.clone();
            move || waker.wake()
        };
        Ok(Self {
            settings: SettingsLink::start(wake())?,
            wifi: ServiceLink::start(wake())?,
            bluetooth: ServiceLink::start(wake())?,
            battery: ServiceLink::start(wake())?,
            power_modes: ServiceLink::start(wake())?,
            permissions: ServiceLink::start(wake())?,
            date_time: ServiceLink::start(wake())?,
            sound: Sound::start(wake())?,
        })
    }

    /// Takes in all changes and returns why a service refused something.
    pub fn refresh(&mut self) -> Option<String> {
        self.settings.has_changed();
        self.wifi.refresh();
        self.bluetooth.refresh();
        self.battery.refresh();
        self.power_modes.refresh();
        self.permissions.refresh();
        self.date_time.refresh();
        self.sound.refresh();
        let problem = self.wifi.take_problem();
        problem
            .or_else(|| self.bluetooth.take_problem())
            .or_else(|| self.power_modes.take_problem())
            .or_else(|| self.permissions.take_problem())
            .or_else(|| self.date_time.take_problem())
    }
}
