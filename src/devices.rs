//! The pages for Wi-Fi, Bluetooth and sound.

use std::{
    path::Path,
    process::{Command, Stdio},
    thread,
};

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use runome_settings_daemon::client::{
    bluetooth::{BluetoothDevice, BluetoothRequest},
    sound::{Direction, Level, SoundDevice},
    wifi::{Network, Protection, WifiRequest},
};

use tracing::warn;

use crate::{app::Ask, forms::Asked, services::Services};

const WIDE_BUTTON: f32 = 104.0;
const NARROW_BUTTON: f32 = 78.0;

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
        page.message(
            "network-wireless-offline-symbolic",
            "No Wi-Fi",
            "There is no wireless card, or NetworkManager does not run.",
        );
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
            ..RowContent::default()
        };
        let first = if network.is_connected { "Disconnect" } else { "Connect" };
        let buttons = [normal(first, WIDE_BUTTON), FORGET];
        let shown = if network.is_known { &buttons[..] } else { &buttons[..1] };
        match page.buttons(&network.name, content, shown).filter(|_| !is_busy) {
            Some(0) if network.is_connected => services.wifi.request(WifiRequest::Disconnect),
            Some(0) => {
                ask = login_question(network);
                if ask.is_none() {
                    services.wifi.request(WifiRequest::Connect(network.clone(), None));
                }
            }
            Some(_) => ask = Some(Ask::ForgetNetwork(network.clone())),
            None => {}
        }
    }
    ask
}

/// Returns the form for what a network wants to know, or nothing when the computer can just join it.
pub fn login_question(network: &Network) -> Option<Ask> {
    let asked = match network.protection {
        _ if network.is_known => return None,
        Protection::Account => Asked::NetworkAccount(network.clone()),
        protection if protection.needs_password() => Asked::NetworkPassword(network.clone()),
        _ => return None,
    };
    Some(Ask::Form(asked))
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
            "bluetooth-disabled-symbolic",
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
            ..RowContent::default()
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
        symbol: Some(match direction {
            Direction::Output => level.symbol(),
            Direction::Input if level.is_muted => "microphone-disabled-symbolic",
            Direction::Input => "audio-input-microphone-symbolic",
        }),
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

/// Lets the user hear which speaker is where, if the usual sounds are installed.
fn show_speaker_test(page: &mut Page) {
    const PLAYER: &str = "/usr/bin/pw-play";
    const SOUNDS: [&str; 2] = [
        "/usr/share/sounds/freedesktop/stereo/audio-channel-front-left.oga",
        "/usr/share/sounds/freedesktop/stereo/audio-channel-front-right.oga",
    ];
    if ![PLAYER, SOUNDS[0], SOUNDS[1]]
        .iter()
        .all(|file| Path::new(file).exists())
    {
        return;
    }
    page.group("", 1);
    let content = RowContent {
        title: "Test Speakers",
        ..RowContent::default()
    };
    let buttons = [normal("Left", NARROW_BUTTON), normal("Right", NARROW_BUTTON)];
    if let Some(side) = page.buttons("speakers", content, &buttons) {
        let mut player = Command::new(PLAYER);
        match player.arg(SOUNDS[side]).stdin(Stdio::null()).spawn() {
            // Waiting for it keeps the list of processes clean once it ends.
            Ok(mut child) => drop(thread::spawn(move || child.wait())),
            Err(error) => warn!(%error, "The test sound cannot be played"),
        }
    }
}

pub fn show_sound(page: &mut Page, services: &mut Services) {
    let sound = &mut services.sound;
    let state = sound.state().clone();
    if state.speaker.is_none() && state.microphone.is_none() {
        page.message(
            "audio-volume-muted-symbolic",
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
    show_speaker_test(page);
    if let Some(level) = state.microphone {
        match show_direction(page, Direction::Input, level, &state.inputs) {
            Some(SoundChange::Volume(volume)) => sound.set_microphone_volume(volume),
            Some(SoundChange::Muted) => sound.toggle_microphone(),
            Some(SoundChange::Device(device)) => sound.use_device(Direction::Input, &device),
            None => {}
        }
    }
}
