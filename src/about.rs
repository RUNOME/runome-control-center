//! What this computer is and what runs on it.

use std::fs;

use rlibadwaita::widgets::{Page, RowContent};
use rtk::folders::shared_file;

const BYTES_PER_KIB: u64 = 1024;

pub struct Computer {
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

/// Returns the name of a device in the list of all devices for computers.
fn card_name(list: &str, vendor: &str, device: &str) -> Option<String> {
    let mut lines = list.lines().skip_while(|line| !line.starts_with(vendor));
    let vendor_name = lines.next()?.strip_prefix(vendor)?.trim();
    let devices = lines.take_while(|line| line.starts_with('\t') || line.starts_with('#'));
    let name = devices
        .filter(|line| !line.starts_with("\t\t"))
        .find_map(|line| line.trim_start().strip_prefix(device))?;
    // The name people know stands in brackets after the one of the chip.
    let known = |name: &str| {
        let inside = name.split_once('[').and_then(|(_, rest)| rest.split_once(']'));
        let name = inside.map_or(name.trim(), |(known, _)| known);
        name.trim_end_matches(" Corporation").to_owned()
    };
    Some(format!("{} {}", known(vendor_name), known(name)))
}

/// Lists the graphics cards, one name for each.
fn graphics() -> Option<String> {
    let list = fs::read(shared_file("hwdata/pci.ids")?).ok()?;
    let list = String::from_utf8_lossy(&list);
    let mut names = Vec::new();
    for card in fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let id = |name: &str| {
            let text = fs::read_to_string(card.path().join("device").join(name)).ok()?;
            Some(text.trim().trim_start_matches("0x").to_owned())
        };
        let name = id("vendor").zip(id("device"));
        let name = name.and_then(|(vendor, device)| card_name(&list, &vendor, &device));
        names.extend(name.filter(|name| !names.contains(name)));
    }
    (!names.is_empty()).then(|| names.join(", "))
}

/// Returns the name of this computer in networks.
pub fn device_name() -> String {
    rustix::system::uname().nodename().to_string_lossy().into_owned()
}

/// Returns what the maker calls this computer.
fn model() -> Option<String> {
    let read = |name: &str| {
        let text = fs::read_to_string(format!("/sys/class/dmi/id/{name}")).ok()?;
        let text = text.trim().to_owned();
        // Makers of single parts leave these fields as they were.
        (!text.is_empty() && !text.contains("O.E.M.") && !text.starts_with("System ")).then_some(text)
    };
    // Lenovo keeps the name people know in the field for the version.
    let is_lenovo = read("sys_vendor").is_some_and(|maker| maker.eq_ignore_ascii_case("lenovo"));
    let name = read(if is_lenovo { "product_version" } else { "product_name" })?;
    let maker = read("sys_vendor").filter(|maker| !name.starts_with(maker.as_str()));
    Some(maker.map_or(name.clone(), |maker| format!("{maker} {name}")))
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
            hardware: known(vec![
                ("Device Name", Some(device_name())),
                ("Model", model()),
                ("Processor", processor()),
                ("Graphics", graphics()),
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
    fn graphics_cards_have_the_name_on_the_box() {
        let list = "8086  Intel Corporation\n\t0001  Other\n10de  NVIDIA Corporation\n\t1401  GM206 [GeForce GTX 960]\n\t\t1043 8520  Strix\n\
            \t1402  GM206 [GeForce GTX 950]\n10df  Emulex\n\t1403  Else\n";
        let name = card_name(list, "10de", "1402");
        assert_eq!(name.as_deref(), Some("NVIDIA GeForce GTX 950"));
        assert_eq!(card_name(list, "10de", "1403"), None);
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(size_text(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(size_text(512 * 1024 * 1024), "512.0 MiB");
    }
}
