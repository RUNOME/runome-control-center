//! The page for wireless networks.

use std::{
    fs::File,
    io::{self, Read},
};

use rlibadwaita::widgets::{ButtonKind, Page, RowButton, RowContent};
use runome_settings_daemon::client::wifi::{
    Hotspot, Network, Protection, SavedNetwork, SharedLogin, WifiRequest, WifiState,
};

use crate::{app::Ask, forms::Asked, services::Services};

const TURN_OFF_WIDTH: f32 = 96.0;
const LOCK_SYMBOL: &str = "network-wireless-encrypted-symbolic";
const CONNECTED_SYMBOL: &str = "object-select-symbolic";

fn named(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

fn network_detail(network: &Network) -> &'static str {
    match network.protection {
        _ if network.is_connected => "Connected",
        Protection::None => "Not protected, others can read along",
        Protection::Outdated => "Outdated protection, others can read along",
        _ if network.is_known => "Saved",
        _ => "",
    }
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

/// Makes a password that is easy to type on a phone, without letters that look alike.
pub fn new_password() -> io::Result<String> {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    const LENGTH: usize = 12;
    let mut random = [0; LENGTH];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    let letter = |byte: u8| char::from(LETTERS[usize::from(byte) % LETTERS.len()]);
    Ok(random.into_iter().map(letter).collect())
}

/// Returns the form for a network that this computer knows, with what is known about the one in use.
fn details_question(state: &WifiState, network: &Network) -> Option<Ask> {
    let saved = state.saved.iter().find(|saved| saved.is(network))?.clone();
    let details = state.details.clone().filter(|_| network.is_connected);
    let signal = Some((network.percent, network.protection));
    Some(Ask::Form(Asked::NetworkDetails(saved, signal, details)))
}

fn show_networks(page: &mut Page, services: &mut Services, state: &WifiState) -> Option<Ask> {
    let is_busy = services.wifi.is_busy();
    let title = if is_busy {
        "Visible Networks, Working…"
    } else {
        "Visible Networks"
    };
    if page.group_with_button(title, state.networks.len().max(1), "view-refresh-symbolic") && !is_busy {
        services.wifi.request(WifiRequest::Search);
    }
    if state.networks.is_empty() {
        page.nothing("None in reach");
    }
    let mut ask = None;
    for network in &state.networks {
        let content = RowContent {
            title: &network.name,
            subtitle: network_detail(network),
            ..RowContent::default()
        };
        let mut symbols = Vec::new();
        if network.is_connected {
            symbols.push(CONNECTED_SYMBOL);
        }
        if !matches!(network.protection, Protection::None | Protection::EncryptedOpen) {
            symbols.push(LOCK_SYMBOL);
        }
        symbols.push(network.symbol());
        let (is_used, wants_more) = page.button_with_more(&network.name, content, &symbols, network.is_known);
        if wants_more {
            ask = details_question(state, network);
        } else if is_used && !is_busy && !network.is_connected {
            ask = login_question(network);
            if ask.is_none() {
                services.wifi.request(WifiRequest::Connect(network.clone(), None));
            }
        }
    }
    ask
}

fn show_hotspot(page: &mut Page, services: &mut Services, hotspot: &Hotspot) -> Option<Ask> {
    page.group("Wi-Fi Hotspot", 3);
    let content = RowContent {
        symbol: Some("network-wireless-hotspot-symbolic"),
        title: &hotspot.name,
        subtitle: "Other devices use the internet of this computer",
        ..RowContent::default()
    };
    let stop = RowButton {
        label: "Turn Off",
        width: TURN_OFF_WIDTH,
        kind: ButtonKind::Destructive,
    };
    if page.buttons("hotspot", content, &[stop]).is_some() && !services.wifi.is_busy() {
        services.wifi.request(WifiRequest::StopHotspot);
    }
    page.value(named("Password"), &hotspot.password);
    let login = || SharedLogin {
        name: hotspot.name.clone(),
        password: hotspot.password.clone(),
        ..SharedLogin::default()
    };
    page.choice(named("Show Code for Phones…"), "")
        .then(|| Ask::Share(login()))
}

/// Shows the ways to join or make other networks.
fn show_others(page: &mut Page, state: &WifiState) -> Option<Ask> {
    let has_saved = !state.saved.is_empty();
    page.group("", 1 + usize::from(has_saved) + usize::from(state.can_be_hotspot));
    let mut ask = None;
    if has_saved && page.choice(named("Saved Networks"), &state.saved.len().to_string()) {
        ask = Some(Ask::SavedNetworks(state.saved.clone()));
    }
    if page.choice(named("Connect to Hidden Network…"), "") {
        ask = Some(Ask::Form(Asked::HiddenNetwork));
    }
    if state.can_be_hotspot && page.choice(named("Turn On Wi-Fi Hotspot…"), "") {
        ask = Some(Ask::Form(Asked::NewHotspot));
    }
    ask
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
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
    if page.switch(named("Wi-Fi"), state.is_on) {
        services.wifi.request(WifiRequest::Power(!state.is_on));
    }
    if !state.is_on {
        return None;
    }
    if let Some(hotspot) = &state.hotspot {
        return show_hotspot(page, services, hotspot);
    }
    let ask = show_networks(page, services, &state);
    ask.or(show_others(page, &state))
}

/// Returns the names of saved networks in the order of the list.
pub fn saved_names(saved: &[SavedNetwork]) -> Vec<String> {
    saved.iter().map(|network| network.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_password_is_long_and_always_another() {
        let [one, other] = [(); 2].map(|()| new_password().expect("the system has random numbers"));
        assert_eq!(one.len(), 12);
        assert_ne!(one, other);
        assert!(one.chars().all(|letter| letter.is_ascii_alphanumeric()));
    }
}
