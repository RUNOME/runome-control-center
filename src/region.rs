//! The page for the language of applications and the way they write dates and numbers.

use std::{process::Command, time::Duration};

use rlibadwaita::widgets::{Page, RowContent};
use rtk::{languages, programs::output_within};
use tracing::warn;

use crate::{app::Ask, services::Services};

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
            let name = languages::name_of(&code).unwrap_or_else(|| code.clone());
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
        const LIMIT: Duration = Duration::from_secs(5);
        let listing = output_within(Command::new("locale").arg("-a"), "", LIMIT);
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
