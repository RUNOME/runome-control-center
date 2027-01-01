//! The page for a proxy, a computer that fetches everything for this one.

use std::{
    io,
    process::Command,
    sync::mpsc::{Receiver, Sender, channel},
    thread::{self, JoinHandle},
    time::Duration,
};

use rlibadwaita::widgets::{Page, RowContent, TextField};
use rtk::programs::output_within;
use tracing::warn;

/// Where programs of every toolkit look for the proxy.
const SCHEMA: &str = "org.gnome.system.proxy";
const HTTP: &str = "org.gnome.system.proxy.http";
const HTTPS: &str = "org.gnome.system.proxy.https";
const SOCKS: &str = "org.gnome.system.proxy.socks";
/// The usual port of a proxy.
const USUAL_PORT: u16 = 8080;

/// How programs find the proxy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// A script on the network says which proxy to use.
    Automatic,
    Manual,
}

impl Mode {
    /// The ways to find a proxy, in the order of the list.
    pub const CHOICES: [(Mode, &str); 2] = [(Mode::Automatic, "Automatic"), (Mode::Manual, "Manual")];

    fn code(self) -> &'static str {
        match self {
            Mode::Off => "none",
            Mode::Automatic => "auto",
            Mode::Manual => "manual",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Off => "Off",
            Mode::Automatic => "Automatic",
            Mode::Manual => "Manual",
        }
    }
}

/// Returns the text between the quotes that settings are written with.
fn unquoted(value: &str) -> String {
    let inside = value.trim().trim_matches(['\'', '"']);
    inside.replace("\\'", "'").replace("\\\\", "\\")
}

fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Returns the entries of a written list such as `['one', 'two']`.
fn entries(value: &str) -> Vec<String> {
    let inside = value.trim().trim_start_matches("@as").trim().trim_matches(['[', ']']);
    let parts = inside.split(',').map(unquoted);
    parts.filter(|part| !part.is_empty()).collect()
}

/// Splits `host:port`, where the port may be missing.
fn server(text: &str) -> (String, u16) {
    let text = text.trim().trim_end_matches('/');
    let text = text.split_once("://").map_or(text, |(_, rest)| rest);
    if text.is_empty() {
        return (String::new(), 0);
    }
    match text.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(':') => (host.to_owned(), port.parse().unwrap_or(USUAL_PORT)),
        _ => (text.to_owned(), USUAL_PORT),
    }
}

fn server_text(host: &str, port: u16) -> String {
    if host.is_empty() {
        return String::new();
    }
    format!("{host}:{port}")
}

/// The place, name and written value of a setting.
type Setting = (&'static str, &'static str, String);

/// Everything about the proxy as text, the way the page shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Values {
    mode: Mode,
    script: String,
    http: String,
    https: String,
    socks: String,
    ignored: String,
}

impl Values {
    /// Reads what `gsettings list-recursively` prints.
    fn from_listing(listing: &str) -> Self {
        let find = |schema: &str, key: &str| {
            let start = format!("{schema} {key} ");
            listing
                .lines()
                .find_map(|line| line.strip_prefix(&start))
                .unwrap_or_default()
        };
        let server_of = |schema: &str| {
            let port = find(schema, "port").parse().unwrap_or_default();
            server_text(&unquoted(find(schema, "host")), port)
        };
        let mode = unquoted(find(SCHEMA, "mode"));
        Self {
            mode: [Mode::Automatic, Mode::Manual]
                .into_iter()
                .find(|known| known.code() == mode)
                .unwrap_or_default(),
            script: unquoted(find(SCHEMA, "autoconfig-url")),
            http: server_of(HTTP),
            https: server_of(HTTPS),
            socks: server_of(SOCKS),
            ignored: entries(find(SCHEMA, "ignore-hosts")).join(", "),
        }
    }

    /// Lists the settings that are different from others.
    fn changes_since(&self, before: &Self) -> Vec<Setting> {
        let before = before.settings();
        let settings = self.settings().into_iter();
        settings.filter(|setting| !before.contains(setting)).collect()
    }

    /// Lists every setting with the value that programs read.
    fn settings(&self) -> Vec<Setting> {
        let ignored: Vec<String> = self
            .ignored
            .split([',', ' '])
            .filter(|host| !host.is_empty())
            .map(quoted)
            .collect();
        let mut settings = vec![
            (SCHEMA, "autoconfig-url", quoted(self.script.trim())),
            (SCHEMA, "ignore-hosts", format!("[{}]", ignored.join(", "))),
        ];
        for (schema, text) in [(HTTP, &self.http), (HTTPS, &self.https), (SOCKS, &self.socks)] {
            let (host, port) = server(text);
            settings.push((schema, "host", quoted(&host)));
            settings.push((schema, "port", port.to_string()));
        }
        // Programs switch over once everything else is in place.
        settings.push((SCHEMA, "mode", quoted(self.mode.code())));
        settings
    }
}

/// How long reading or writing one setting may take.
const LIMIT: Duration = Duration::from_secs(5);

fn read() -> io::Result<Values> {
    let output = output_within(Command::new("gsettings").args(["list-recursively", SCHEMA]), "", LIMIT)?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(Values::from_listing(&String::from_utf8_lossy(&output.stdout)))
}

/// Writes every change, where the last of several quick ones is enough.
fn write_all(mut written: Values, wanted: &Receiver<Values>) {
    while let Ok(values) = wanted.recv() {
        let values = wanted.try_iter().last().unwrap_or(values);
        for (schema, key, value) in values.changes_since(&written) {
            match output_within(Command::new("gsettings").args(["set", schema, key, &value]), "", LIMIT) {
                Ok(output) if output.status.success() => {}
                Ok(output) => warn!(status = %output.status, schema, key, "The proxy setting was refused"),
                Err(error) => warn!(%error, "The proxy settings cannot be written"),
            }
        }
        written = values;
    }
}

/// Writes the settings one after another without stopping the window.
struct Writer {
    /// Empty once nothing more is written.
    wanted: Option<Sender<Values>>,
    worker: Option<JoinHandle<()>>,
}

impl Writer {
    fn start(saved: Values) -> io::Result<Self> {
        let (wanted, received) = channel();
        let work = move || write_all(saved, &received);
        let worker = thread::Builder::new().name("proxy".to_owned()).spawn(work)?;
        Ok(Self {
            wanted: Some(wanted),
            worker: Some(worker),
        })
    }

    fn write(&self, values: Values) {
        if self.wanted.as_ref().is_none_or(|wanted| wanted.send(values).is_err()) {
            warn!("The proxy settings are not written anymore");
        }
    }
}

impl Drop for Writer {
    /// Waits until the last letter is saved.
    fn drop(&mut self) {
        self.wanted = None;
        if self.worker.take().is_some_and(|worker| worker.join().is_err()) {
            warn!("The proxy settings were not written to the end");
        }
    }
}

/// The proxy with the fields the user types into.
pub struct Proxy {
    saved: Values,
    /// The way that is used when the proxy is switched on.
    wanted: Mode,
    /// Missing where the settings of the desktop cannot be read.
    writer: Option<Writer>,
    script: TextField,
    http: TextField,
    https: TextField,
    socks: TextField,
    ignored: TextField,
}

fn named(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

fn field(text: &str) -> TextField {
    let mut field = TextField::new(text);
    field.select(text.len(), text.len());
    field
}

impl Proxy {
    pub fn load() -> Self {
        let started = read().and_then(|saved| Ok((Writer::start(saved.clone())?, saved)));
        let (writer, saved) = match started {
            Ok((writer, saved)) => (Some(writer), saved),
            Err(error) => {
                warn!(%error, "The proxy settings cannot be read");
                (None, Values::default())
            }
        };
        Self {
            wanted: if saved.mode == Mode::Manual {
                Mode::Manual
            } else {
                Mode::Automatic
            },
            writer,
            script: field(&saved.script),
            http: field(&saved.http),
            https: field(&saved.https),
            socks: field(&saved.socks),
            ignored: field(&saved.ignored),
            saved,
        }
    }

    pub fn is_available(&self) -> bool {
        self.writer.is_some()
    }

    pub fn mode(&self) -> Mode {
        self.saved.mode
    }

    /// Returns the way in use, or the one that a switched off proxy would have.
    pub fn wanted(&self) -> Mode {
        self.wanted
    }

    /// Finds the proxy in another way from now on.
    pub fn choose(&mut self, mode: Mode) {
        self.wanted = mode;
        if self.saved.mode != Mode::Off {
            self.save(mode);
        }
    }

    fn save(&mut self, mode: Mode) {
        let values = Values {
            mode,
            script: self.script.text().to_owned(),
            http: self.http.text().to_owned(),
            https: self.https.text().to_owned(),
            socks: self.socks.text().to_owned(),
            ignored: self.ignored.text().to_owned(),
        };
        if values != self.saved
            && let Some(writer) = &self.writer
        {
            writer.write(values.clone());
        }
        self.saved = values;
    }

    /// Shows the page and returns whether the user wants to see the ways to find a proxy.
    pub fn show(&mut self, page: &mut Page) -> bool {
        let is_on = self.saved.mode != Mode::Off;
        page.group("", 1);
        if page.switch(named("Network Proxy"), is_on) {
            self.save(if is_on { Mode::Off } else { self.wanted });
        }
        page.group("", 1);
        let is_asked = page.drop_down(named("Configuration"), self.wanted.name());
        let mut is_changed = false;
        if self.wanted == Mode::Manual {
            let servers = [
                ("HTTP Proxy", &mut self.http),
                ("HTTPS Proxy", &mut self.https),
                ("SOCKS Host", &mut self.socks),
            ];
            page.group("Servers", servers.len());
            for (label, field) in servers {
                is_changed |= page.entry(label, field).is_some();
            }
            page.note("A server is a name or address with a port, such as proxy.example.com:8080.");
            page.group("Ignored Hosts", 1);
            is_changed |= page.entry("Hosts Reached Directly", &mut self.ignored).is_some();
            page.note("Names and networks with commas between them, such as localhost, 192.168.0.0/16.");
        } else {
            page.group("", 1);
            is_changed |= page.entry("Configuration URL", &mut self.script).is_some();
            page.note(
                "Without an address, the network is asked for one. This is not recommended for public networks that you do not trust.",
            );
        }
        if is_changed {
            self.save(self.saved.mode);
        }
        is_asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "org.gnome.system.proxy autoconfig-url ''\norg.gnome.system.proxy ignore-hosts ['localhost', '::1']\n\
        org.gnome.system.proxy mode 'manual'\norg.gnome.system.proxy.http host 'proxy.example.com'\n\
        org.gnome.system.proxy.http port 3128\norg.gnome.system.proxy.https host ''\norg.gnome.system.proxy.https port 0\n";

    #[test]
    fn settings_are_read_and_written_the_same() {
        let values = Values::from_listing(LISTING);
        assert_eq!(values.mode, Mode::Manual);
        assert_eq!(
            (values.http.as_str(), values.https.as_str()),
            ("proxy.example.com:3128", "")
        );
        assert_eq!(values.ignored, "localhost, ::1");
        let settings = values.settings();
        assert!(settings.contains(&(HTTP, "port", "3128".to_owned())));
        assert!(settings.contains(&(SCHEMA, "ignore-hosts", "['localhost', '::1']".to_owned())));
        assert_eq!(
            settings.last(),
            Some(&(SCHEMA, "mode", "'manual'".to_owned())),
            "the mode comes last"
        );
    }

    #[test]
    fn servers_are_understood_in_every_form() {
        assert_eq!(server("proxy.example.com:81"), ("proxy.example.com".to_owned(), 81));
        assert_eq!(
            server("http://proxy.example.com:81/"),
            ("proxy.example.com".to_owned(), 81)
        );
        assert_eq!(
            server("proxy.example.com"),
            ("proxy.example.com".to_owned(), USUAL_PORT)
        );
    }

    #[test]
    fn a_server_without_a_port_gets_the_usual_one() {
        assert_eq!(
            server("proxy.example.com:"),
            ("proxy.example.com".to_owned(), USUAL_PORT)
        );
        assert_eq!(server(" "), (String::new(), 0));
        let before = Values::from_listing(LISTING);
        let after = Values {
            https: "proxy.example.com".to_owned(),
            ..before.clone()
        };
        let host = (HTTPS, "host", "'proxy.example.com'".to_owned());
        assert_eq!(after.changes_since(&before), [host, (HTTPS, "port", "8080".to_owned())]);
    }

    #[test]
    fn quotes_in_a_text_end_nothing() {
        let text = "it's \\ here";
        assert_eq!(unquoted(&quoted(text)), text);
        assert!(entries("@as []").is_empty());
    }
}
