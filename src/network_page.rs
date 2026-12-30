//! The page for wired networks and tunnels.

use rlibadwaita::widgets::{Page, RowContent};
use runome_settings_daemon::client::wired::{WiredDevice, WiredRequest};

use crate::{app::Ask, forms::Asked, services::Services};

const MBPS_PER_GBPS: u32 = 1000;

fn speed_text(mbps: u32) -> String {
    if mbps >= MBPS_PER_GBPS && mbps.is_multiple_of(MBPS_PER_GBPS / 10) {
        return format!("{} Gbit/s", f64::from(mbps) / f64::from(MBPS_PER_GBPS));
    }
    format!("{mbps} Mbit/s")
}

fn device_state(device: &WiredDevice) -> String {
    match (device.is_connected, device.has_cable) {
        (true, _) if device.speed_mbps > 0 => format!("Connected, {}", speed_text(device.speed_mbps)),
        (true, _) => "Connected".to_owned(),
        (false, true) => "Not connected".to_owned(),
        (false, false) => "No cable".to_owned(),
    }
}

fn named(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Lists what is known about a network with its names.
fn details(device: &WiredDevice) -> Vec<(&'static str, String)> {
    let rows = [
        ("Gateway", device.gateway.clone()),
        ("DNS", device.name_servers.join(", ")),
        ("Hardware Address", device.hardware_address.clone()),
    ];
    rows.into_iter().filter(|(_, value)| !value.is_empty()).collect()
}

fn show_device(page: &mut Page, services: &mut Services, device: &WiredDevice) -> Option<Ask> {
    let details = details(device);
    let address_rows = usize::from(device.is_connected);
    page.group(&format!("Wired ({})", device.name), 1 + address_rows + details.len());
    let state = device_state(device);
    let content = RowContent {
        symbol: Some("network-wired-symbolic"),
        title: "Connection",
        subtitle: &state,
        ..RowContent::default()
    };
    if page.switch(content, device.is_connected) && !services.wired.is_busy() {
        let request = if device.is_connected {
            WiredRequest::Disconnect(device.clone())
        } else {
            WiredRequest::Connect(device.clone())
        };
        services.wired.request(request);
    }
    let mut ask = None;
    if device.is_connected {
        let source = if device.is_manual {
            "Typed by hand"
        } else {
            "Given by the network"
        };
        let content = RowContent {
            title: "Address",
            subtitle: source,
            ..RowContent::default()
        };
        if page.choice(content, &device.addresses.join(", ")) {
            ask = Some(Ask::Form(Asked::Address(device.clone())));
        }
    }
    for (title, value) in details {
        page.value(named(title), &value);
    }
    ask
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let state = services.wired.state().clone();
    if state.devices.is_empty() && state.tunnels.is_empty() {
        let text = "There is no network card for a cable, or NetworkManager does not run.";
        page.message("network-wired-disconnected-symbolic", "No Wired Network", text);
        return None;
    }
    let mut ask = None;
    for device in &state.devices {
        ask = show_device(page, services, device).or(ask);
    }
    if !state.tunnels.is_empty() {
        page.group("VPN", state.tunnels.len());
        for tunnel in state.tunnels {
            let is_on = tunnel.is_on();
            if page.switch(named(&tunnel.name.clone()), is_on) && !services.wired.is_busy() {
                services.wired.request(WiredRequest::Tunnel(tunnel, !is_on));
            }
        }
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_are_short() {
        let texts = [100, 1000, 2500].map(speed_text);
        assert_eq!(texts, ["100 Mbit/s", "1 Gbit/s", "2.5 Gbit/s"]);
    }
}
