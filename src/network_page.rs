//! The page for wired networks, tunnels and the proxy.

use rlibadwaita::widgets::{Page, RowContent};
use runome_settings_daemon::client::{
    tunnels::TunnelRequest,
    wired::{WiredDevice, WiredRequest},
};

use crate::{
    app::{Ask, SubPage},
    forms::Asked,
    proxy::Proxy,
    services::Services,
};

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

/// Shows the private networks, with a way to add one.
fn show_tunnels(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let tunnels = services.tunnels.state().clone();
    let mut ask = None;
    if page.group_with_button("VPN", tunnels.len().max(1), "list-add-symbolic") {
        ask = Some(Ask::AddTunnel);
    }
    if tunnels.is_empty() {
        page.nothing("Not set up");
    }
    for tunnel in tunnels {
        let is_on = tunnel.is_on();
        let (is_flipped, is_edited) = page.switch_with_more(&tunnel.name, named(&tunnel.name), is_on);
        if is_flipped && !services.tunnels.is_busy() {
            services.tunnels.request(TunnelRequest::Switch(tunnel, !is_on));
        } else if is_edited {
            ask = Some(Ask::Form(Asked::Tunnel(tunnel)));
        }
    }
    ask
}

fn show_proxy(page: &mut Page, proxy: &Proxy) -> Option<Ask> {
    page.group("Proxy", 1);
    let content = RowContent {
        symbol: Some("preferences-system-network-proxy-symbolic"),
        title: "Proxy",
        ..RowContent::default()
    };
    if !proxy.is_available() {
        page.value(content, "Not available");
        return None;
    }
    page.choice(content, proxy.mode().name())
        .then_some(Ask::Open(SubPage::Proxy))
}

pub fn show(page: &mut Page, services: &mut Services, proxy: &Proxy) -> Option<Ask> {
    let state = services.wired.state().clone();
    let mut ask = None;
    for device in &state.devices {
        ask = show_device(page, services, device).or(ask);
    }
    if state.is_running {
        ask = show_tunnels(page, services).or(ask);
    }
    ask = show_proxy(page, proxy).or(ask);
    if !state.is_running {
        page.note("NetworkManager does not run, so wired networks and VPNs cannot be changed here.");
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
