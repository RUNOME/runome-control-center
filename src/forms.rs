//! What each form asks for and what happens with the answers.

use std::{net::Ipv4Addr, path::PathBuf};

use rtk::apps::{is_in_path, split_command};
use runome_settings_daemon::client::{
    pairing::{PairingQuestion, PairingStep},
    tunnels::{Tunnel, TunnelRequest},
    users::{NewUser, User, UsersRequest},
    wifi::{
        Account, AccountMethod, Hotspot, Login, Network, NetworkTrust, Protection, SavedNetwork, WifiDetails,
        WifiRequest,
    },
    wired::{ManualAddress, WiredDevice, WiredRequest},
    wireguard::{Address, Peer, WireGuard, parts},
};

use runome_settings_daemon::shortcuts::OwnShortcut;

use crate::{about, form::Form, services::Services, wifi_page};

/// The shortest and longest password that most networks allow.
const PASSWORD_BYTES: std::ops::RangeInclusive<usize> = 8..=63;
/// A key that is written out instead of a password.
const KEY_DIGITS: usize = 64;
/// The lengths of old keys as letters and as digits.
const OLD_KEY_LETTERS: [usize; 2] = [5, 13];
const OLD_KEY_DIGITS: [usize; 2] = [10, 26];
/// The shortest password of a new user.
const MIN_PASSWORD_LETTERS: usize = 6;
const MAX_LOGIN_LETTERS: usize = 32;
const MAX_PREFIX_BITS: u32 = 32;

const PASSWORD: &str = "Password";
const REPEATED: &str = "Repeat";
const CURRENT: &str = "Current";
const NAME: &str = "Full Name";
const LOGIN: &str = "User Name";
const KIND: &str = "Account";
const METHOD: &str = "Method";
const TRUST: &str = "Trust";
const DOMAIN: &str = "Domain";
const CERTIFICATE: &str = "Certificate";
const ADDRESS_FROM: &str = "Address From";
const ADDRESS: &str = "Address";
const GATEWAY: &str = "Gateway";
const NAME_SERVERS: &str = "DNS";
const CODE: &str = "Code";
const SHORTCUT_NAME: &str = "Name";
const COMMAND: &str = "Command";
const PRIVATE_KEY: &str = "Private Key of This Computer";
const TUNNEL_ADDRESS: &str = "Address in the VPN";
const SERVER: &str = "Server";
const SERVER_KEY: &str = "Public Key of the Server";
const SHARED_KEY: &str = "Shared Key, if There Is One";
const NETWORKS: &str = "Networks Behind It";
const AUTOMATIC: &str = "Connect Automatically";
const EVERYTHING: &str = "0.0.0.0/0, ::/0";
const NETWORK_NAME: &str = "Network Name";
const SECURITY: &str = "Security";
/// The protection of hidden networks, in the order of the list.
const PROTECTIONS: [(Protection, &str); 4] = [
    (Protection::Password, "WPA & WPA2 Personal"),
    (Protection::NewPassword, "WPA3 Personal"),
    (Protection::EncryptedOpen, "Enhanced Open"),
    (Protection::None, "None"),
];
/// The longest name of a network.
const MAX_NETWORK_NAME_BYTES: usize = 32;
const MHZ_PER_GHZ: f32 = 1000.0;

const BY_DOMAIN: usize = 0;
const BY_CERTIFICATE: usize = 1;
const MANUAL: usize = 1;
const ADMIN: usize = 1;

/// What is asked for.
pub enum Asked {
    NetworkPassword(Network),
    NetworkAccount(Network),
    /// A saved network with its signal in percent and its protection while it is in reach, and with more while it is used.
    NetworkDetails(SavedNetwork, Option<(u8, Protection)>, Option<WifiDetails>),
    HiddenNetwork,
    NewHotspot,
    Address(WiredDevice),
    NewTunnel,
    /// The name of a tunnel and when it starts.
    Tunnel(Tunnel),
    NewUser,
    Rename(User),
    /// The password of somebody else.
    UserPassword(User),
    OwnPassword,
    /// A command with keys, at a place in the list that may be new.
    OwnShortcut(usize, OwnShortcut),
    Pairing(PairingQuestion),
}

fn is_hexadecimal(text: &str) -> bool {
    text.chars().all(|digit| digit.is_ascii_hexdigit())
}

/// Returns whether a network could accept a password.
fn is_possible(protection: Protection, password: &str) -> bool {
    let length = password.len();
    match protection {
        Protection::NewPassword => !password.is_empty(),
        Protection::Outdated => {
            OLD_KEY_LETTERS.contains(&length) || (OLD_KEY_DIGITS.contains(&length) && is_hexadecimal(password))
        }
        _ => PASSWORD_BYTES.contains(&length) || (length == KEY_DIGITS && is_hexadecimal(password)),
    }
}

fn is_login(text: &str) -> bool {
    let is_first = |letter: char| letter.is_ascii_lowercase() || letter == '_';
    let is_later = |letter: char| is_first(letter) || letter.is_ascii_digit() || letter == '-';
    text.starts_with(is_first) && text.chars().all(is_later) && text.len() <= MAX_LOGIN_LETTERS
}

/// Returns what a signal of so many percent is worth.
fn signal_text(percent: u8) -> &'static str {
    const EXCELLENT: u8 = 80;
    const GOOD: u8 = 55;
    const FAIR: u8 = 30;
    match percent {
        EXCELLENT.. => "Excellent",
        GOOD.. => "Good",
        FAIR.. => "OK",
        _ => "Weak",
    }
}

fn protection_text(protection: Protection) -> &'static str {
    match protection {
        Protection::Account => "Enterprise",
        Protection::Outdated => "WEP, Not Safe",
        _ => {
            let known = PROTECTIONS.iter().find(|(known, _)| *known == protection);
            known.map_or("None", |(_, name)| name)
        }
    }
}

fn details_form(saved: &SavedNetwork, signal: Option<(u8, Protection)>, details: Option<&WifiDetails>) -> Form {
    let mut form = Form::new(&saved.name, "", "Apply").switch(AUTOMATIC, saved.is_automatic);
    if let Some((percent, protection)) = signal {
        form = form
            .fact("Signal Strength", signal_text(percent))
            .fact(SECURITY, protection_text(protection));
    }
    if let Some(details) = details {
        let addresses = &details.addresses;
        let facts = [
            ("Link Speed", format!("{} Mbit/s", details.speed_mbps)),
            (
                "Frequency",
                format!("{:.1} GHz", details.frequency_mhz as f32 / MHZ_PER_GHZ),
            ),
            ("IP Address", addresses.own.join(", ")),
            ("Hardware Address", details.hardware_address.clone()),
            ("Default Route", addresses.gateway.clone()),
            (NAME_SERVERS, addresses.name_servers.join(", ")),
        ];
        for (label, text) in facts {
            if !text.is_empty() {
                form = form.fact(label, text);
            }
        }
    }
    let can_share = signal.is_none_or(|(_, protection)| protection != Protection::Account);
    if can_share {
        form = form.with_sharing("Share Network…");
    }
    form.with_removal("Forget Connection")
}

fn network_name_problem(form: &Form) -> Option<&'static str> {
    let length = form.typed(NETWORK_NAME).len();
    (!(1..=MAX_NETWORK_NAME_BYTES).contains(&length)).then_some("A network name has 1 to 32 letters.")
}

/// Reads an address such as `192.0.2.7/24`.
fn address(text: &str) -> Option<(Ipv4Addr, u32)> {
    let (address, bits) = text.trim().split_once('/')?;
    let bits = bits.parse().ok().filter(|bits| (1..=MAX_PREFIX_BITS).contains(bits))?;
    Some((address.parse().ok()?, bits))
}

fn addresses(text: &str) -> Option<Vec<Ipv4Addr>> {
    let words = text.split([',', ' ']).filter(|word| !word.is_empty());
    words.map(|word| word.parse().ok()).collect()
}

fn manual_address(form: &Form) -> Result<ManualAddress, &'static str> {
    let (address, prefix_bits) = address(form.typed(ADDRESS)).ok_or("The address looks like 192.168.1.7/24.")?;
    let gateway = form.typed(GATEWAY).trim();
    let gateway = match gateway {
        "" => None,
        _ => Some(gateway.parse().map_err(|_| "The gateway looks like 192.168.1.1.")?),
    };
    let name_servers =
        addresses(form.typed(NAME_SERVERS)).ok_or("DNS servers are addresses with spaces between them.")?;
    Ok(ManualAddress {
        address,
        prefix_bits,
        gateway,
        name_servers,
    })
}

fn new_password_problem(form: &Form) -> Option<&'static str> {
    let password = form.typed(PASSWORD);
    if password.chars().count() < MIN_PASSWORD_LETTERS {
        Some("The password needs at least 6 letters.")
    } else if password != form.typed(REPEATED) {
        Some("Both passwords have to be the same.")
    } else {
        None
    }
}

fn account(form: &Form) -> Account {
    let method = if form.chosen(METHOD) == 0 {
        AccountMethod::Peap
    } else {
        AccountMethod::Ttls
    };
    let trust = match form.chosen(TRUST) {
        BY_DOMAIN => NetworkTrust::Domain(form.typed(DOMAIN).trim().to_owned()),
        BY_CERTIFICATE => NetworkTrust::Certificate(PathBuf::from(form.typed(CERTIFICATE).trim())),
        _ => NetworkTrust::Anyone,
    };
    Account {
        name: form.typed(LOGIN).trim().to_owned(),
        password: form.typed(PASSWORD).to_owned(),
        method,
        trust,
    }
}

fn account_problem(form: &Form) -> Option<&'static str> {
    let account = account(form);
    if account.name.is_empty() || account.password.is_empty() {
        return Some("Enter your user name and password.");
    }
    match account.trust {
        NetworkTrust::Domain(domain) if !domain.contains('.') => {
            Some("Enter the domain of the company or school, such as example.edu.")
        }
        NetworkTrust::Certificate(file) if !file.is_file() => Some("Enter the path of a certificate file."),
        _ => None,
    }
}

/// Puts together a tunnel from what the user typed.
fn tunnel(form: &Form) -> Result<WireGuard, &'static str> {
    let name = form.typed(SHORTCUT_NAME).trim();
    if name.is_empty() {
        return Err("The VPN needs a name.");
    }
    let addresses: Option<Vec<Address>> = parts(form.typed(TUNNEL_ADDRESS)).map(Address::parse).collect();
    let peer = Peer {
        public_key: form.typed(SERVER_KEY).trim().to_owned(),
        shared_key: form.typed(SHARED_KEY).trim().to_owned(),
        endpoint: form.typed(SERVER).trim().to_owned(),
        allowed: parts(form.typed(NETWORKS)).map(str::to_owned).collect(),
        ..Peer::default()
    };
    let mut tunnel = WireGuard {
        name: name.to_owned(),
        private_key: form.typed(PRIVATE_KEY).trim().to_owned(),
        addresses: addresses.ok_or("The address in the VPN looks like 10.7.0.2/24.")?,
        peers: vec![peer],
        ..WireGuard::default()
    };
    tunnel.read_name_servers(form.typed(NAME_SERVERS));
    tunnel.problem().map_or(Ok(tunnel), Err)
}

fn pairing_form(step: &PairingStep, device: &str) -> Form {
    let title = "Pair Device";
    match step {
        PairingStep::EnterText => {
            let body = format!("Enter the code of “{device}”. It is often 0000 or 1234.");
            Form::new(title, body, "Pair").text(CODE, "", "")
        }
        PairingStep::EnterNumber => {
            let body = format!("Enter the number that “{device}” shows.");
            Form::new(title, body, "Pair").text(CODE, "", "")
        }
        PairingStep::Compare(code) => {
            let body = format!("Does “{device}” show the number {code}?");
            Form::new(title, body, "Yes")
        }
        PairingStep::TypeThere(code) => {
            let body = format!("Type {code} on “{device}” and press Enter there.");
            Form::new(title, body, "Done")
        }
        PairingStep::Allow => Form::new(title, format!("Pair with “{device}”?"), "Pair"),
    }
}

impl Asked {
    /// Makes the form, where the device is the one that is paired right now.
    pub fn form(&self, device: &str) -> Form {
        match self {
            Asked::NetworkPassword(network) => {
                let body = if network.protection == Protection::Outdated {
                    format!("Enter the key of “{}”. Its protection is easy to break.", network.name)
                } else {
                    format!("Enter the password for “{}”.", network.name)
                };
                Form::new("Password Needed", body, "Connect").secret(PASSWORD)
            }
            Asked::NetworkAccount(network) => {
                let body = format!("Enter your account for “{}”.", network.name);
                Form::new("Account Needed", body, "Connect")
                    .text(LOGIN, "", "")
                    .secret(PASSWORD)
                    .choice(METHOD, &["Protected EAP (PEAP)", "Tunneled TLS (TTLS)"], 0)
                    .choice(
                        TRUST,
                        &["Known Authorities", "Certificate File", "Any Network (Not Safe)"],
                        BY_DOMAIN,
                    )
                    .text(DOMAIN, "", "example.edu")
                    .text(CERTIFICATE, "", "/home/…/network.pem")
            }
            Asked::NetworkDetails(saved, signal, details) => details_form(saved, *signal, details.as_ref()),
            Asked::HiddenNetwork => Form::new("Connect to Hidden Network", "", "Connect")
                .text(NETWORK_NAME, "", "")
                .choice(SECURITY, &PROTECTIONS.map(|(_, name)| name), 0)
                .secret(PASSWORD),
            Asked::NewHotspot => {
                let body = "Other devices can use the internet of this computer. Its own Wi-Fi connection ends.";
                let password = wifi_page::new_password().unwrap_or_else(|error| {
                    tracing::warn!(%error, "There is no suggestion for a password");
                    String::new()
                });
                Form::new("Turn On Wi-Fi Hotspot", body, "Turn On")
                    .text(NETWORK_NAME, &about::device_name(), "")
                    .text(PASSWORD, &password, "")
            }
            Asked::Address(device) => {
                let first = device.addresses.first().map_or("", String::as_str);
                Form::new(
                    "Network Address",
                    format!("How “{}” gets its address.", device.name),
                    "Apply",
                )
                .choice(
                    ADDRESS_FROM,
                    &["The Network", "Typed Here"],
                    usize::from(device.is_manual),
                )
                .text(ADDRESS, first, "192.168.1.7/24")
                .text(GATEWAY, &device.gateway, "192.168.1.1")
                .text(NAME_SERVERS, &device.name_servers.join(" "), "192.168.1.1")
            }
            Asked::NewTunnel => Form::new("Add WireGuard VPN", "", "Add")
                .text(SHORTCUT_NAME, "", "")
                .secret(PRIVATE_KEY)
                .text(TUNNEL_ADDRESS, "", "10.7.0.2/24")
                .text(NAME_SERVERS, "", "")
                .text(SERVER, "", "vpn.example.com:51820")
                .text(SERVER_KEY, "", "")
                .secret(SHARED_KEY)
                .text(NETWORKS, EVERYTHING, ""),
            Asked::Tunnel(tunnel) => Form::new(&tunnel.name, "", "Apply")
                .text(SHORTCUT_NAME, &tunnel.name, "")
                .switch(AUTOMATIC, tunnel.is_automatic)
                .with_removal("Remove VPN"),
            Asked::NewUser => Form::new("Add User", "The new user can sign in right away.", "Add")
                .text(NAME, "", "")
                .text(LOGIN, "", "ada")
                .choice(KIND, &["Standard", "Administrator"], 0)
                .secret(PASSWORD)
                .secret(REPEATED),
            Asked::Rename(user) => Form::new("Change Name", "", "Change").text(NAME, user.shown_name(), ""),
            Asked::UserPassword(user) => {
                let body = format!("Choose a new password for {}.", user.shown_name());
                Form::new("Change Password", body, "Change")
                    .secret(PASSWORD)
                    .secret(REPEATED)
            }
            Asked::OwnPassword => Form::new("Change Password", "Enter your current password first.", "Change")
                .secret(CURRENT)
                .secret(PASSWORD)
                .secret(REPEATED),
            Asked::OwnShortcut(_, own) => {
                let title = if own.command.is_empty() {
                    "Add a Shortcut"
                } else {
                    "Change the Shortcut"
                };
                Form::new(title, "You choose the keys after this.", "Save")
                    .text(SHORTCUT_NAME, &own.name, "")
                    .text(COMMAND, &own.command, "firefox --private-window")
            }
            Asked::Pairing(question) => pairing_form(&question.step, device),
        }
    }

    /// Hides the lines that do not matter for the other answers.
    pub fn arrange(&self, form: &mut Form) {
        match self {
            Asked::NetworkAccount(_) => {
                form.show_line(DOMAIN, form.chosen(TRUST) == BY_DOMAIN);
                form.show_line(CERTIFICATE, form.chosen(TRUST) == BY_CERTIFICATE);
            }
            Asked::HiddenNetwork => {
                let (protection, _) = PROTECTIONS[form.chosen(SECURITY)];
                form.show_line(PASSWORD, protection.needs_password());
            }
            Asked::Address(_) => {
                for label in [ADDRESS, GATEWAY, NAME_SERVERS] {
                    form.show_line(label, form.chosen(ADDRESS_FROM) == MANUAL);
                }
            }
            _ => {}
        }
    }

    /// Says what has to change before the answers can be used.
    pub fn problem(&self, form: &Form) -> Option<&'static str> {
        match self {
            Asked::NetworkPassword(network) => {
                let is_ready = is_possible(network.protection, form.typed(PASSWORD));
                (!is_ready).then_some("The password is not complete yet.")
            }
            Asked::NetworkAccount(_) => account_problem(form),
            Asked::NetworkDetails(..) => None,
            Asked::HiddenNetwork | Asked::NewHotspot => {
                let protection = match self {
                    Asked::HiddenNetwork => PROTECTIONS[form.chosen(SECURITY)].0,
                    _ => Protection::Password,
                };
                let is_ready = !protection.needs_password() || is_possible(protection, form.typed(PASSWORD));
                network_name_problem(form).or((!is_ready).then_some("The password needs at least 8 letters."))
            }
            Asked::Address(_) if form.chosen(ADDRESS_FROM) == MANUAL => manual_address(form).err(),
            Asked::Address(_) => None,
            Asked::NewTunnel => tunnel(form).err(),
            Asked::Tunnel(_) => (form.typed(SHORTCUT_NAME).trim().is_empty()).then_some("The VPN needs a name."),
            Asked::NewUser if !is_login(form.typed(LOGIN)) => {
                Some("A user name has small letters and digits, and starts with a letter.")
            }
            Asked::NewUser | Asked::UserPassword(_) => new_password_problem(form),
            Asked::Rename(_) => form
                .typed(NAME)
                .trim()
                .is_empty()
                .then_some("The name must not be empty."),
            Asked::OwnPassword if form.typed(CURRENT).is_empty() => Some("Enter your current password."),
            Asked::OwnPassword => new_password_problem(form),
            Asked::OwnShortcut(..) if form.typed(SHORTCUT_NAME).trim().is_empty() => Some("The shortcut needs a name."),
            Asked::OwnShortcut(..) => {
                let words = split_command(form.typed(COMMAND));
                let is_known = words.first().is_some_and(|program| is_in_path(program));
                (!is_known).then_some("The command must start with a program that is installed.")
            }
            Asked::Pairing(question) => match question.step {
                PairingStep::EnterText if form.typed(CODE).is_empty() => Some("Enter the code."),
                PairingStep::EnterNumber if form.typed(CODE).trim().parse::<u32>().is_err() => {
                    Some("The code has only digits.")
                }
                _ => None,
            },
        }
    }

    /// Does what the user confirmed.
    pub fn confirm(&self, form: &Form, services: &mut Services) {
        let password = || form.typed(PASSWORD).to_owned();
        match self {
            Asked::NetworkPassword(network) => {
                let login = Login::Password(password());
                services
                    .wifi
                    .request(WifiRequest::Connect(network.clone(), Some(login)));
            }
            Asked::NetworkAccount(network) => {
                let login = Login::Account(account(form));
                services
                    .wifi
                    .request(WifiRequest::Connect(network.clone(), Some(login)));
            }
            Asked::NetworkDetails(saved, ..) => {
                let is_automatic = form.is_on(AUTOMATIC);
                if is_automatic != saved.is_automatic {
                    let request = WifiRequest::SetAutomatic(saved.clone(), is_automatic);
                    services.wifi.request(request);
                }
            }
            Asked::HiddenNetwork => {
                let (protection, _) = PROTECTIONS[form.chosen(SECURITY)];
                let login = protection.needs_password().then(|| Login::Password(password()));
                let network = Network::hidden(form.typed(NETWORK_NAME), protection);
                services.wifi.request(WifiRequest::Connect(network, login));
            }
            Asked::NewHotspot => services.wifi.request(WifiRequest::StartHotspot(Hotspot {
                name: form.typed(NETWORK_NAME).to_owned(),
                password: password(),
            })),
            Asked::Address(device) => {
                let address = (form.chosen(ADDRESS_FROM) == MANUAL).then(|| manual_address(form));
                let address = address.and_then(Result::ok);
                services
                    .wired
                    .request(WiredRequest::SetAddress(device.clone(), address));
            }
            Asked::NewTunnel => {
                if let Ok(tunnel) = tunnel(form) {
                    services.tunnels.request(TunnelRequest::Add(Box::new(tunnel)));
                }
            }
            Asked::Tunnel(tunnel) => {
                let name = form.typed(SHORTCUT_NAME).trim().to_owned();
                let is_automatic = form.is_on(AUTOMATIC);
                if name != tunnel.name || is_automatic != tunnel.is_automatic {
                    let request = TunnelRequest::Change(tunnel.clone(), name, is_automatic);
                    services.tunnels.request(request);
                }
            }
            Asked::NewUser => services.users.request(UsersRequest::Create(NewUser {
                login: form.typed(LOGIN).to_owned(),
                name: form.typed(NAME).trim().to_owned(),
                password: password(),
                is_admin: form.chosen(KIND) == ADMIN,
            })),
            Asked::Rename(user) => {
                let name = form.typed(NAME).trim().to_owned();
                services.users.request(UsersRequest::Rename(user.clone(), name));
            }
            Asked::UserPassword(user) => {
                let request = UsersRequest::SetPassword(user.clone(), password());
                services.users.request(request);
            }
            Asked::OwnPassword => services.own_password.change(form.typed(CURRENT), form.typed(PASSWORD)),
            Asked::OwnShortcut(place, own) => {
                let changed = OwnShortcut {
                    name: form.typed(SHORTCUT_NAME).trim().to_owned(),
                    command: form.typed(COMMAND).trim().to_owned(),
                    keys: own.keys.clone(),
                };
                services
                    .settings
                    .change(|settings| match settings.own_shortcuts.get_mut(*place) {
                        Some(known) => *known = changed,
                        None => settings.own_shortcuts.push(changed),
                    });
            }
            Asked::Pairing(question) => {
                // The device itself says when its keys were typed.
                if !matches!(question.step, PairingStep::TypeThere(_)) {
                    question.accept(form.typed(CODE).to_owned());
                }
            }
        }
    }

    pub fn cancel(&self) {
        if let Asked::Pairing(question) = self {
            question.refuse();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impossible_passwords_are_not_sent() {
        assert!(!is_possible(Protection::Password, "1234567"));
        assert!(is_possible(Protection::Password, "12345678"));
        assert!(is_possible(Protection::Password, &"a".repeat(KEY_DIGITS)));
        assert!(!is_possible(Protection::Password, &"z".repeat(KEY_DIGITS)));
        assert!(is_possible(Protection::NewPassword, "1"));
        assert!(!is_possible(Protection::NewPassword, ""));
        assert!(is_possible(Protection::Outdated, "hello") && is_possible(Protection::Outdated, "0123456789"));
        assert!(!is_possible(Protection::Outdated, "hello-hell"));
    }

    #[test]
    fn user_names_work_everywhere() {
        assert!(["ada", "_x", "ada-2"].into_iter().all(is_login));
        assert!(!["", "2ada", "Ada", "a b", "-a"].into_iter().any(is_login));
    }

    #[test]
    fn addresses_need_their_network() {
        assert_eq!(address("192.0.2.7/24"), Some((Ipv4Addr::new(192, 0, 2, 7), 24)));
        for wrong in ["192.0.2.7", "192.0.2.7/33", "192.0.2/24", "192.0.2.7/0"] {
            assert_eq!(address(wrong), None, "{wrong}");
        }
        assert_eq!(addresses("1.1.1.1, 9.9.9.9").map(|list| list.len()), Some(2));
        assert_eq!(addresses("1.1.1"), None);
    }

    #[test]
    fn an_account_needs_a_way_to_know_the_network() {
        let network = Asked::NetworkAccount(Network::default());
        assert_eq!(
            network.problem(&network.form("")),
            Some("Enter your user name and password.")
        );
        let filled = |domain: &str| {
            Form::new("", "", "")
                .text(LOGIN, "ada", "")
                .text(PASSWORD, "secret", "")
                .text(DOMAIN, domain, "")
        };
        assert!(network.problem(&filled("")).is_some());
        assert_eq!(network.problem(&filled("example.edu")), None);
    }
}
