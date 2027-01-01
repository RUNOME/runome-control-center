//! Everything the settings window reads and changes.

use std::{
    io,
    sync::mpsc::{Receiver, channel},
};

use rtk::window::Waker;
use runome_settings_daemon::client::{
    ServiceLink, SettingsLink,
    accounts::OnlineAccounts,
    battery::Battery,
    bluetooth::Bluetooth,
    date_time::DateTime,
    pairing::{PairingDesk, PairingEvent},
    permissions::Permissions,
    power_mode::PowerModes,
    remote_login::RemoteLogin,
    sound::Sound,
    tunnels::Tunnels,
    users::Users,
    wifi::Wifi,
    wired::Wired,
};

use crate::own_password::OwnPassword;

pub struct Services {
    pub settings: SettingsLink,
    pub wifi: ServiceLink<Wifi>,
    pub bluetooth: ServiceLink<Bluetooth>,
    pub battery: ServiceLink<Battery>,
    pub power_modes: ServiceLink<PowerModes>,
    pub permissions: ServiceLink<Permissions>,
    pub date_time: ServiceLink<DateTime>,
    pub sound: Sound,
    pub wired: ServiceLink<Wired>,
    pub tunnels: ServiceLink<Tunnels>,
    pub users: ServiceLink<Users>,
    /// Accounts on the internet.
    pub accounts: ServiceLink<OnlineAccounts>,
    pub remote_login: ServiceLink<RemoteLogin>,
    pub own_password: OwnPassword,
    /// Goes along with each new Bluetooth device.
    pub desk: PairingDesk,
    pub pairing: Receiver<PairingEvent>,
}

impl Services {
    pub fn start(waker: &Waker) -> io::Result<Self> {
        let wake = || {
            let waker = waker.clone();
            move || waker.wake()
        };
        let (events, pairing) = channel();
        Ok(Self {
            settings: SettingsLink::start(wake())?,
            wifi: ServiceLink::start(wake())?,
            bluetooth: ServiceLink::start(wake())?,
            battery: ServiceLink::start(wake())?,
            power_modes: ServiceLink::start(wake())?,
            permissions: ServiceLink::start(wake())?,
            date_time: ServiceLink::start(wake())?,
            sound: Sound::start(wake())?,
            wired: ServiceLink::start(wake())?,
            tunnels: ServiceLink::start(wake())?,
            users: ServiceLink::start(wake())?,
            accounts: ServiceLink::start(wake())?,
            remote_login: ServiceLink::start(wake())?,
            own_password: OwnPassword::new(waker.clone()),
            desk: PairingDesk::new(events, wake()),
            pairing,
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
        self.wired.refresh();
        self.tunnels.refresh();
        self.users.refresh();
        self.accounts.refresh();
        self.remote_login.refresh();
        let problem = self.settings.take_problem();
        problem
            .or_else(|| self.wifi.take_problem())
            .or_else(|| self.bluetooth.take_problem())
            .or_else(|| self.power_modes.take_problem())
            .or_else(|| self.permissions.take_problem())
            .or_else(|| self.date_time.take_problem())
            .or_else(|| self.wired.take_problem())
            .or_else(|| self.tunnels.take_problem())
            .or_else(|| self.users.take_problem())
            .or_else(|| self.accounts.take_problem())
            .or_else(|| self.remote_login.take_problem())
            .or_else(|| self.own_password.take_problem())
    }
}
