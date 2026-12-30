//! The devices for pointing that are connected.

use std::{fs, path::Path};

/// Where the system describes every input device.
const DEVICES: &str = "/run/udev/data";
const INPUT_PREFIX: &str = "c13:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointers {
    pub has_mouse: bool,
    pub has_touchpad: bool,
    pub has_touchscreen: bool,
}

impl Pointers {
    pub fn read() -> Self {
        Self::read_from(Path::new(DEVICES))
    }

    fn read_from(folder: &Path) -> Self {
        let mut found = Self::default();
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if !entry.file_name().to_string_lossy().starts_with(INPUT_PREFIX) {
                continue;
            }
            // A device that was unplugged just now has no description any more.
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            let is = |kind: &str| text.lines().any(|line| line == format!("E:ID_INPUT_{kind}=1"));
            found.has_touchpad |= is("TOUCHPAD");
            found.has_mouse |= is("MOUSE") && !is("TOUCHPAD");
            found.has_touchscreen |= is("TOUCHSCREEN");
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_are_told_apart() {
        let folder = std::env::temp_dir().join(format!("runome-hardware-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let write = |name: &str, text: &str| fs::write(folder.join(name), text).expect("a file");
        write("c13:64", "E:ID_INPUT=1\nE:ID_INPUT_TOUCHPAD=1\nE:ID_INPUT_MOUSE=1\n");
        write("c13:65", "E:ID_INPUT=1\nE:ID_INPUT_KEYBOARD=1\n");
        write("b8:0", "E:ID_INPUT_TOUCHSCREEN=1\n");
        let found = Pointers::read_from(&folder);
        write("c13:66", "E:ID_INPUT_MOUSE=1\n");
        let with_mouse = Pointers::read_from(&folder);
        fs::remove_dir_all(&folder).expect("the folder is removed");
        assert!(found.has_touchpad && !found.has_mouse && !found.has_touchscreen);
        assert!(with_mouse.has_mouse);
    }
}
