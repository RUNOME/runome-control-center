//! The page for the clock and the time zone.

use std::fs;

use rlibadwaita::widgets::{Page, RowContent};
use rtk::folders::shared_file;
use runome_settings_daemon::client::date_time::DateTimeRequest;

use crate::{app::Ask, choice::Choice, places, services::Services};

const ZONES_FILE: &str = "zoneinfo/tzdata.zi";
/// Names the file has for old programs only.
const PLACES: [&str; 10] = [
    "Africa/",
    "America/",
    "Antarctica/",
    "Arctic/",
    "Asia/",
    "Atlantic/",
    "Australia/",
    "Europe/",
    "Indian/",
    "Pacific/",
];

/// Finds the names of places in the list of time zones, where links name places too.
fn zones_in(text: &str) -> Vec<String> {
    let mut zones: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            match words.next()? {
                "Z" => words.next(),
                "L" => words.nth(1),
                _ => None,
            }
        })
        .filter(|name| PLACES.iter().any(|place| name.starts_with(place)))
        .map(ToOwned::to_owned)
        .collect();
    zones.push("UTC".to_owned());
    zones.sort_unstable();
    zones.dedup();
    zones
}

/// Lists the time zones this computer knows.
pub fn zones() -> Vec<String> {
    let Some(file) = shared_file(ZONES_FILE) else {
        tracing::warn!(file = ZONES_FILE, "The time zones are not installed");
        return Vec::new();
    };
    fs::read_to_string(file).map_or_else(
        |error| {
            tracing::warn!(%error, "The time zones are not known");
            Vec::new()
        },
        |text| zones_in(&text),
    )
}

/// Returns a name such as `America/New_York` the way people read it.
pub fn zone_text(zone: &str) -> String {
    let words = zone.replace('_', " ");
    match words.split_once('/') {
        Some((region, city)) => format!("{city} ({region})"),
        None => words,
    }
}

fn row<'a>(title: &'a str, subtitle: &'a str) -> RowContent<'a> {
    RowContent {
        title,
        subtitle,
        ..RowContent::default()
    }
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let state = services.date_time.state().clone();
    let mut ask = None;
    if !state.zone.is_empty() {
        page.group("", 1 + usize::from(state.can_be_automatic));
        if state.can_be_automatic {
            let content = row("Automatic Date & Time", "The clock follows the internet");
            if page.switch(content, state.is_automatic) {
                let request = DateTimeRequest::SetAutomatic(!state.is_automatic);
                services.date_time.request(request);
            }
        }
        if page.choice(row("Time Zone", ""), &zone_text(&state.zone)) {
            ask = Some(Ask::TimeZone(zones(), state.zone));
        }
    }
    let settings = services.settings.settings().clone();
    page.group("Clock", 3);
    if page.switch(row("24-Hour Clock", "13:00 instead of 1:00 PM"), settings.is_clock_24h) {
        services
            .settings
            .change(|settings| settings.is_clock_24h = !settings.is_clock_24h);
    }
    if page.switch(
        row("Weekday", "The top bar shows the day of the week"),
        settings.has_clock_weekday,
    ) {
        services
            .settings
            .change(|settings| settings.has_clock_weekday = !settings.has_clock_weekday);
    }
    if page.switch(
        row("Seconds", "The top bar shows the seconds"),
        settings.has_clock_seconds,
    ) {
        services
            .settings
            .change(|settings| settings.has_clock_seconds = !settings.has_clock_seconds);
    }
    ask.or(places::show(page, services))
}

/// The page for the colors of the evening, which is a part of the displays.
pub fn show_night_light(page: &mut Page, services: &mut Services) -> Option<Ask> {
    use runome_settings_daemon::settings::{MAX_WARMTH_KELVIN, MIN_WARMTH_KELVIN, hour_text};
    let settings = services.settings.settings().clone();
    page.group("Night Light", if settings.has_night_light { 4 } else { 1 });
    if page.switch(
        row("Warm Colors at Night", "Easier on the eyes in the evening"),
        settings.has_night_light,
    ) {
        services
            .settings
            .change(|settings| settings.has_night_light = !settings.has_night_light);
    }
    if !settings.has_night_light {
        return None;
    }
    let range = (MAX_WARMTH_KELVIN - MIN_WARMTH_KELVIN) as f32;
    let position = (MAX_WARMTH_KELVIN - settings.night_light_kelvin) as f32 / range;
    if let Some(chosen) = page.slider(row("Warmth", ""), position) {
        let kelvin = MAX_WARMTH_KELVIN - (chosen * range).round() as u32;
        services
            .settings
            .change(|settings| settings.night_light_kelvin = kelvin);
    }
    let is_24h = settings.is_clock_24h;
    let starts = page.drop_down(row("From", ""), &hour_text(settings.night_light_start_hour, is_24h));
    let ends = page.drop_down(row("To", ""), &hour_text(settings.night_light_end_hour, is_24h));
    match (starts, ends) {
        (true, _) => Some(Ask::Choose(Choice::NightLightStart)),
        (_, true) => Some(Ask::Choose(Choice::NightLightEnd)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_listed_once_and_readable() {
        let text = "# version 2026a\nR A 1 o - Jan 1 0 0 -\nZ Europe/Berlin 0:53 - LMT\n1 c CE%sT\nL Europe/Berlin \
                    Europe/Oslo\nL Asia/Tokyo Japan\nZ America/New_York -4:56 - LMT\n";
        assert_eq!(
            zones_in(text),
            ["America/New_York", "Europe/Berlin", "Europe/Oslo", "UTC"]
        );
        assert_eq!(zone_text("America/New_York"), "New York (America)");
        assert_eq!(zone_text("UTC"), "UTC");
    }
}
