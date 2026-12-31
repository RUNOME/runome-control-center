//! The page for the language of applications and the way they write dates and numbers.

use std::{fs, path::Path, process::Command};

use rlibadwaita::widgets::{Page, RowContent};
use tracing::warn;

use crate::{app::Ask, services::Services};

/// The descriptions of all languages that the system could have.
const DESCRIPTIONS: &str = "/usr/share/i18n/locales";
const OWN_LANGUAGE: &str = "Of This Computer";
const OWN_FORMATS: &str = "Like the Language";

/// A language of one country.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locale {
    /// What programs call it, such as `de_DE.UTF-8`.
    pub code: String,
    pub name: String,
}

/// What a list of languages is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionChoice {
    Language,
    Formats,
}

impl RegionChoice {
    pub fn title(self) -> &'static str {
        match self {
            RegionChoice::Language => "Language",
            RegionChoice::Formats => "Formats",
        }
    }

    /// Returns the name for no choice.
    fn usual(self) -> &'static str {
        match self {
            RegionChoice::Language => OWN_LANGUAGE,
            RegionChoice::Formats => OWN_FORMATS,
        }
    }
}

pub struct Region {
    locales: Vec<Locale>,
}

/// Reads a value such as `territory "Germany"` from the description of a language.
fn described<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let line = text.lines().find_map(|line| line.strip_prefix(key))?;
    let value = line.trim().trim_matches('"');
    (!value.is_empty()).then_some(value)
}

/// Returns the name of a language with its country, or the code when nothing is known about it.
fn name_of(code: &str, description: Option<&str>) -> String {
    let parts = description.and_then(|text| Some((described(text, "language")?, described(text, "territory")?)));
    match parts {
        Some((language, country)) => format!("{language} ({country})"),
        None => code.to_owned(),
    }
}

/// Writes the name of an encoding the way programs expect it.
fn full_code(listed: &str) -> Option<String> {
    let (place, encoding) = listed.split_once('.')?;
    let is_unicode = encoding.eq_ignore_ascii_case("utf8") || encoding.eq_ignore_ascii_case("utf-8");
    (is_unicode && place.contains('_')).then(|| format!("{place}.UTF-8"))
}

fn installed(listing: &str) -> Vec<Locale> {
    let codes = listing.lines().filter_map(full_code);
    let mut locales: Vec<Locale> = codes
        .map(|code| {
            let place = code.split('.').next().unwrap_or(&code);
            let description = fs::read_to_string(Path::new(DESCRIPTIONS).join(place)).ok();
            let name = name_of(&code, description.as_deref());
            Locale { code, name }
        })
        .collect();
    locales.sort_by(|a, b| a.name.cmp(&b.name));
    locales.dedup();
    locales
}

fn row<'a>(title: &'a str, subtitle: &'a str) -> RowContent<'a> {
    RowContent {
        title,
        subtitle,
        ..RowContent::default()
    }
}

impl Region {
    pub fn load() -> Self {
        let listing = Command::new("locale").arg("-a").output();
        let listing = listing.map_or_else(
            |error| {
                warn!(%error, "The installed languages are not known");
                String::new()
            },
            |output| String::from_utf8_lossy(&output.stdout).into_owned(),
        );
        Self {
            locales: installed(&listing),
        }
    }

    fn name<'a>(&'a self, code: &'a str, choice: RegionChoice) -> &'a str {
        if code.is_empty() {
            return choice.usual();
        }
        let known = self.locales.iter().find(|locale| locale.code == code);
        known.map_or(code, |locale| &locale.name)
    }

    /// Lists the names to pick from with the position of the one in use.
    pub fn items(&self, choice: RegionChoice, used: &str) -> (Vec<String>, Option<usize>) {
        let names = self.locales.iter().map(|locale| locale.name.clone());
        let names = std::iter::once(choice.usual().to_owned()).chain(names).collect();
        let known = self.locales.iter().position(|locale| locale.code == used);
        let position = if used.is_empty() {
            Some(0)
        } else {
            known.map(|index| index + 1)
        };
        (names, position)
    }

    /// Returns the code at a position of the list, which is empty for no choice.
    pub fn code(&self, position: usize) -> String {
        let locale = position.checked_sub(1).and_then(|index| self.locales.get(index));
        locale.map(|locale| locale.code.clone()).unwrap_or_default()
    }

    pub fn show(&self, page: &mut Page, services: &Services) -> Option<Ask> {
        let settings = services.settings.settings();
        let mut ask = None;
        page.group("Your Account", 2);
        let language = row("Language", "The language of menus and messages");
        if page.choice(language, self.name(&settings.language, RegionChoice::Language)) {
            ask = Some(Ask::Region(RegionChoice::Language));
        }
        let formats = row("Formats", "Dates, numbers, money and units");
        if page.choice(formats, self.name(&settings.formats, RegionChoice::Formats)) {
            ask = Some(Ask::Region(RegionChoice::Formats));
        }
        page.note("Changes are used after the next login. The list has the languages that are installed.");
        ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_names_people_know() {
        let text = "title \"x\"\nlanguage   \"German\"\nterritory  \"Germany\"\n";
        assert_eq!(name_of("de_DE.UTF-8", Some(text)), "German (Germany)");
        assert_eq!(name_of("de_DE.UTF-8", None), "de_DE.UTF-8");
    }

    #[test]
    fn only_real_languages_are_listed() {
        let codes: Vec<_> = ["C", "C.utf8", "POSIX", "en_US.utf8", "de_DE", "de_DE.iso88591"]
            .into_iter()
            .filter_map(full_code)
            .collect();
        assert_eq!(codes, ["en_US.UTF-8"]);
    }

    #[test]
    fn the_first_position_is_no_choice() {
        let locale = Locale {
            code: "de_DE.UTF-8".to_owned(),
            name: "German (Germany)".to_owned(),
        };
        let region = Region { locales: vec![locale] };
        let (names, used) = region.items(RegionChoice::Formats, "de_DE.UTF-8");
        assert_eq!((names.len(), used), (2, Some(1)));
        assert_eq!((region.code(0).as_str(), region.code(1).as_str()), ("", "de_DE.UTF-8"));
        assert_eq!(region.items(RegionChoice::Language, "xx_XX.UTF-8").1, None);
    }
}
