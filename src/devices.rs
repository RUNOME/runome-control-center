//! The pages for Wi-Fi, Bluetooth, sound and power.

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use runome_settings_daemon::client::{
    battery::BatteryState,
    bluetooth::{BluetoothDevice, BluetoothRequest},
    sound::{Direction, Level, SoundDevice},
    wifi::{Network, Protection, WifiRequest},
};

use crate::{
    app::Ask,
    forms::Asked,
    preferences::{Choice, minutes_text},
    services::Services,
};

const WIDE_BUTTON: f32 = 104.0;
const NARROW_BUTTON: f32 = 78.0;
const SECONDS_PER_MINUTE: i64 = 60;
const MINUTES_PER_HOUR: i64 = 60;

fn normal(label: &str, width: f32) -> RowButton<'_> {
    RowButton {
        label,
        width,
        kind: ButtonKind::Normal,
    }
}

const FORGET: RowButton = RowButton {
    label: "Forget",
    width: NARROW_BUTTON,
    kind: ButtonKind::Destructive,
};

fn network_detail(network: &Network) -> &'static str {
    match network.protection {
        _ if network.is_connected => "Connected",
        Protection::None => "Not protected, others can read along",
        _ if network.is_known => "Saved",
        Protection::Account => "Account needed",
        Protection::Outdated => "Outdated protection, others can read along",
        Protection::EncryptedOpen => "No password",
        Protection::Password | Protection::NewPassword => "Password needed",
    }
}

pub fn show_wifi(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let state = services.wifi.state().clone();
    if !state.has_card {
        page.message("No Wi-Fi", "There is no wireless card, or NetworkManager does not run.");
        return None;
    }
    page.group("", 1);
    let content = RowContent {
        title: "Wi-Fi",
        ..RowContent::default()
    };
    if page.switch(content, state.is_on) {
        services.wifi.request(WifiRequest::Power(!state.is_on));
    }
    if !state.is_on {
        return None;
    }
    let is_busy = services.wifi.is_busy();
    page.group("Networks", state.networks.len() + 1);
    let search = RowContent {
        title: if is_busy { "Working…" } else { "Networks in Reach" },
        ..RowContent::default()
    };
    if page
        .buttons("search", search, &[normal("Search", NARROW_BUTTON)])
        .is_some()
        && !is_busy
    {
        services.wifi.request(WifiRequest::Search);
    }
    let mut ask = None;
    for network in &state.networks {
        let content = RowContent {
            symbol: Some(network.symbol()),
            title: &network.name,
            subtitle: network_detail(network),
        };
        let first = if network.is_connected { "Disconnect" } else { "Connect" };
        let buttons = [normal(first, WIDE_BUTTON), FORGET];
        let shown = if network.is_known { &buttons[..] } else { &buttons[..1] };
        match page.buttons(&network.name, content, shown).filter(|_| !is_busy) {
            Some(0) if network.is_connected => services.wifi.request(WifiRequest::Disconnect),
            Some(0) if network.protection.needs_password() && !network.is_known => {
                ask = Some(Ask::Form(Asked::NetworkPassword(network.clone())));
            }
            Some(0) if network.protection == Protection::Account && !network.is_known => {
                ask = Some(Ask::Form(Asked::NetworkAccount(network.clone())));
            }
            Some(0) => services.wifi.request(WifiRequest::Connect(network.clone(), None)),
            Some(_) => ask = Some(Ask::ForgetNetwork(network.clone())),
            None => {}
        }
    }
    ask
}

fn device_detail(device: &BluetoothDevice) -> &'static str {
    match (device.is_connected, device.is_paired) {
        (true, _) => "Connected",
        (false, true) => "Not connected",
        (false, false) => "New",
    }
}

pub fn show_bluetooth(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let Services { bluetooth, desk, .. } = services;
    let link = bluetooth;
    let state = link.state().clone();
    if state.adapter.is_none() {
        page.message(
            "No Bluetooth",
            "There is no Bluetooth adapter, or its service does not run.",
        );
        return None;
    }
    page.group("", 1);
    let content = RowContent {
        title: "Bluetooth",
        ..RowContent::default()
    };
    if page.switch(content, state.is_on) {
        link.request(BluetoothRequest::Power(!state.is_on));
    }
    if !state.is_on {
        return None;
    }
    let is_busy = link.is_busy();
    page.group("Devices", state.devices.len() + 1);
    let title = match (is_busy, state.is_searching) {
        (true, _) => "Working…",
        (false, true) => "Searching…",
        (false, false) => "Devices in Reach",
    };
    let search = RowContent {
        title,
        subtitle: "New devices have to be ready to connect",
        ..RowContent::default()
    };
    let label = if state.is_searching { "Stop" } else { "Search" };
    if page
        .buttons("search", search, &[normal(label, NARROW_BUTTON)])
        .is_some()
    {
        link.request(BluetoothRequest::Search(!state.is_searching));
    }
    let mut ask = None;
    for (index, device) in state.devices.iter().enumerate() {
        let content = RowContent {
            symbol: Some(device.symbol()),
            title: &device.name,
            subtitle: device_detail(device),
        };
        let first = if device.is_connected { "Disconnect" } else { "Connect" };
        let buttons = [normal(first, WIDE_BUTTON), FORGET];
        let shown = if device.is_paired { &buttons[..] } else { &buttons[..1] };
        // Two devices can have the same name.
        let name = format!("{index} {}", device.name);
        match page.buttons(&name, content, shown).filter(|_| !is_busy) {
            Some(0) if device.is_connected => link.request(BluetoothRequest::Disconnect(device.clone())),
            Some(0) => {
                ask = (!device.is_paired).then(|| Ask::Pairing(device.name.clone()));
                link.request(BluetoothRequest::Connect(device.clone(), desk.clone()));
            }
            Some(_) => ask = Some(Ask::ForgetDevice(device.clone())),
            None => {}
        }
    }
    ask
}

/// What the user did in a group of the sound page.
enum SoundChange {
    Volume(f32),
    Muted,
    Device(SoundDevice),
}

fn show_direction(page: &mut Page, direction: Direction, level: Level, devices: &[SoundDevice]) -> Option<SoundChange> {
    let (title, volume_name, mute_name) = match direction {
        Direction::Output => ("Output", "Output Volume", "Mute Output"),
        Direction::Input => ("Input", "Input Volume", "Mute Input"),
    };
    let mut change = None;
    page.group(title, 2 + devices.len());
    let content = RowContent {
        title: volume_name,
        ..RowContent::default()
    };
    if let Some(volume) = page.slider(content, level.volume.min(1.0)) {
        change = Some(SoundChange::Volume(volume));
    }
    let content = RowContent {
        title: mute_name,
        ..RowContent::default()
    };
    if page.switch(content, level.is_muted) {
        change = Some(SoundChange::Muted);
    }
    for device in devices {
        let content = RowContent {
            title: &device.label,
            ..RowContent::default()
        };
        if page.option(content, device.is_used) {
            change = Some(SoundChange::Device(device.clone()));
        }
    }
    change
}

pub fn show_sound(page: &mut Page, services: &mut Services) {
    let sound = &mut services.sound;
    let state = sound.state().clone();
    if state.speaker.is_none() && state.microphone.is_none() {
        page.message(
            "No Sound",
            "There is no sound device, or the sound service does not run.",
        );
        return;
    }
    if let Some(level) = state.speaker {
        match show_direction(page, Direction::Output, level, &state.outputs) {
            Some(SoundChange::Volume(volume)) => sound.set_volume(volume),
            Some(SoundChange::Muted) => sound.toggle_speaker(),
            Some(SoundChange::Device(device)) => sound.use_device(Direction::Output, &device),
            None => {}
        }
    }
    if let Some(level) = state.microphone {
        match show_direction(page, Direction::Input, level, &state.inputs) {
            Some(SoundChange::Volume(volume)) => sound.set_microphone_volume(volume),
            Some(SoundChange::Muted) => sound.toggle_microphone(),
            Some(SoundChange::Device(device)) => sound.use_device(Direction::Input, &device),
            None => {}
        }
    }
}

fn battery_text(battery: BatteryState) -> String {
    let minutes = battery.seconds_left / SECONDS_PER_MINUTE;
    let time = format!("{}:{:02}", minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR);
    match (battery.is_full, battery.is_charging, minutes > 0) {
        (true, ..) => "Full".to_owned(),
        (false, true, true) => format!("{time} until full"),
        (false, true, false) => "Charging".to_owned(),
        (false, false, true) => format!("{time} left"),
        (false, false, false) => "In use".to_owned(),
    }
}

pub fn show_power(page: &mut Page, services: &mut Services) -> Option<Ask> {
    if let Some(battery) = *services.battery.state() {
        page.group("Battery", 1);
        let content = RowContent {
            title: "Charge",
            subtitle: &battery_text(battery),
            ..RowContent::default()
        };
        page.value(content, &format!("{:.0}%", battery.percent));
    }
    let modes = services.power_modes.state().clone();
    if !modes.available.is_empty() {
        page.group("Power Mode", modes.available.len());
        for mode in modes.available {
            let content = RowContent {
                symbol: Some(mode.symbol()),
                title: mode.name(),
                ..RowContent::default()
            };
            if page.option(content, modes.active == Some(mode)) {
                services.power_modes.request(mode);
            }
        }
    }
    let settings = services.settings.settings();
    let mut ask = None;
    page.group("When Nobody Uses the Computer", 2);
    let lock = RowContent {
        title: "Lock the Screen",
        ..RowContent::default()
    };
    if page.choice(lock, &minutes_text(settings.lock_after_minutes)) {
        ask = Some(Ask::Choose(Choice::LockAfter));
    }
    let sleep = RowContent {
        title: "Go to Sleep",
        ..RowContent::default()
    };
    if page.choice(sleep, &minutes_text(settings.suspend_after_minutes)) {
        ask = Some(Ask::Choose(Choice::SuspendAfter));
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battery_says_how_long_it_lasts() {
        let battery = BatteryState {
            percent: 50.0,
            is_charging: false,
            is_full: false,
            seconds_left: 5400,
        };
        assert_eq!(battery_text(battery), "1:30 left");
        let charging = BatteryState {
            is_charging: true,
            seconds_left: 0,
            ..battery
        };
        assert_eq!(battery_text(charging), "Charging");
    }
}
