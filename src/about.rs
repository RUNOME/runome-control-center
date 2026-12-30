//! What this computer is and what runs on it.

use std::fs;

use rlibadwaita::widgets::{Page, RowContent};
use rtk::{Color, Pixmap, Rect, Size, icons::decode_bitmap};

/// The name of the desktop as a picture, with letters that need a dark place.
const LOGO: &[u8] = include_bytes!("../data/logo.png");
const LOGO_SIZE: Size = Size::new(390.0, 54.0);
const LOGO_PLACE_HEIGHT: f32 = 120.0;
const LOGO_RADIUS: f32 = 12.0;
const LOGO_BACKGROUND: Color = Color::from_rgb(0x1E_1E_1E);
const BYTES_PER_KIB: u64 = 1024;

pub struct Computer {
    logo: Option<Pixmap>,
    /// Names with what belongs to them, for each group of rows.
    hardware: Vec<(&'static str, String)>,
    software: Vec<(&'static str, String)>,
}

/// Returns a size the way people read it, such as `15.6 GiB`.
fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["MiB", "GiB", "TiB", "PiB"];
    const STEP: f64 = 1024.0;
    let mut size = bytes as f64 / (STEP * STEP);
    let mut unit = 0;
    while size >= STEP && unit + 1 < UNITS.len() {
        size /= STEP;
        unit += 1;
    }
    format!("{size:.1} {}", UNITS[unit])
}

/// Returns the value after a name in a file of names and values.
fn value_of(text: &str, name: &str, separator: char) -> Option<String> {
    let line = text.lines().find_map(|line| {
        let (key, value) = line.split_once(separator)?;
        (key.trim() == name).then_some(value)
    })?;
    Some(line.trim().trim_matches('"').to_owned())
}

fn memory() -> Option<String> {
    let total = value_of(&fs::read_to_string("/proc/meminfo").ok()?, "MemTotal", ':')?;
    let size_kib: u64 = total.split_whitespace().next()?.parse().ok()?;
    Some(size_text(size_kib * BYTES_PER_KIB))
}

fn processor() -> Option<String> {
    value_of(&fs::read_to_string("/proc/cpuinfo").ok()?, "model name", ':')
}

fn system_name() -> Option<String> {
    value_of(&fs::read_to_string("/etc/os-release").ok()?, "PRETTY_NAME", '=')
}

fn disk() -> Option<String> {
    let disk = rustix::fs::statvfs("/").ok()?;
    let free = size_text(disk.f_bavail * disk.f_frsize);
    Some(format!("{free} free of {}", size_text(disk.f_blocks * disk.f_frsize)))
}

impl Computer {
    pub fn read() -> Self {
        let kernel = rustix::system::uname();
        let release = kernel.release().to_string_lossy();
        let known = |rows: Vec<(&'static str, Option<String>)>| {
            let rows = rows.into_iter();
            rows.filter_map(|(name, value)| Some((name, value?))).collect()
        };
        Self {
            logo: decode_bitmap(LOGO),
            hardware: known(vec![
                ("Device Name", Some(kernel.nodename().to_string_lossy().into_owned())),
                ("Processor", processor()),
                ("Memory", memory()),
                ("Disk", disk()),
            ]),
            software: known(vec![
                ("Operating System", system_name()),
                ("Kernel", Some(format!("Linux {release}"))),
                ("RUNOME Version", Some(env!("CARGO_PKG_VERSION").to_owned())),
            ]),
        }
    }

    pub fn show(&self, page: &mut Page) {
        if let Some(logo) = &self.logo {
            let place = page.space(LOGO_PLACE_HEIGHT);
            let canvas = &mut *page.ui.canvas;
            canvas.fill_rounded(place, LOGO_RADIUS, LOGO_BACKGROUND);
            canvas.draw_picture(logo, Rect::centered_at(place.center(), LOGO_SIZE));
        }
        for (title, rows) in [("Hardware", &self.hardware), ("Software", &self.software)] {
            page.group(title, rows.len());
            for (name, value) in rows {
                let content = RowContent {
                    title: name,
                    ..RowContent::default()
                };
                page.value(content, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_found_by_name() {
        let release = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux \"\n";
        assert_eq!(value_of(release, "PRETTY_NAME", '=').as_deref(), Some("Arch Linux "));
        assert_eq!(
            value_of("model name\t: A CPU\n", "model name", ':').as_deref(),
            Some("A CPU")
        );
        assert_eq!(value_of(release, "ID", '='), None);
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(size_text(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(size_text(512 * 1024 * 1024), "512.0 MiB");
    }
}
