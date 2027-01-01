//! The cities whose time and weather are in the menu of the clock.

use rlibadwaita::widgets::{ButtonKind, Chooser, ChooserEvent, Page, RowButton, RowContent, Style};
use rtk::window::Ui;
use runome_settings_daemon::{
    Settings,
    places::{Place, Places},
    settings::TemperatureScale,
};

use crate::{app::Ask, preferences::row, services::Services};

/// More cities than this would not help anybody to choose.
const MAX_FOUND: usize = 50;

/// What a city is added for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceUse {
    Clock,
    Weather,
}

impl PlaceUse {
    fn list(self, settings: &mut Settings) -> &mut Vec<Place> {
        match self {
            Self::Clock => &mut settings.clock_places,
            Self::Weather => &mut settings.weather_places,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Clock => "Add World Clock",
            Self::Weather => "Add Weather Location",
        }
    }

    /// Adds a city unless it is there already.
    pub fn add(self, settings: &mut Settings, place: Place) {
        let places = self.list(settings);
        if !places.contains(&place) {
            places.push(place);
        }
    }
}

/// Lets the user look for a city.
pub struct PlaceFinder {
    pub purpose: PlaceUse,
    places: Places,
    /// The text that the list answers.
    searched: String,
    found: Vec<Place>,
    chooser: Chooser,
}

impl PlaceFinder {
    pub fn new(purpose: PlaceUse) -> Self {
        Self {
            purpose,
            places: Places::load(),
            searched: String::new(),
            found: Vec::new(),
            chooser: Chooser::finder(purpose.title()),
        }
    }

    fn follow_search(&mut self) -> bool {
        if self.chooser.searched() == self.searched {
            return false;
        }
        self.searched = self.chooser.searched().to_owned();
        self.found = self.places.search(&self.searched, MAX_FOUND);
        let name = |place: &Place| format!("{}, {}", place.name, place.area());
        self.chooser.set_items(self.found.iter().map(name).collect());
        true
    }

    /// Returns the city that was chosen, or that the user wants none.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> Option<Option<Place>> {
        let event = self.chooser.show(ui, style);
        if self.follow_search() {
            ui.refresh();
        }
        match event? {
            ChooserEvent::Chosen(position) => Some(self.found.get(position).cloned()),
            ChooserEvent::Cancelled => Some(None),
        }
    }
}

/// Lists the cities for one use and lets the user add and remove them.
fn show_list(page: &mut Page, services: &mut Services, purpose: PlaceUse, subtitle: &str) -> bool {
    const REMOVE: RowButton = RowButton {
        label: "Remove",
        kind: ButtonKind::Normal,
        width: 90.0,
    };
    let places = purpose.list(&mut services.settings.settings().clone()).clone();
    for (index, place) in places.iter().enumerate() {
        let area = place.area();
        let content = RowContent {
            subtitle: &area,
            ..row(&place.name)
        };
        let name = format!("{purpose:?} {index}");
        if page.buttons(&name, content, &[REMOVE]).is_some() {
            services.settings.change(|settings| {
                purpose.list(settings).retain(|known| known != place);
            });
        }
    }
    let add = RowContent {
        subtitle,
        ..row(purpose.title())
    };
    page.choice(add, "")
}

/// Shows the cities with their clocks and weather.
pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let settings = services.settings.settings().clone();
    page.group("World Clocks", settings.clock_places.len() + 1);
    let hint = "The time there is in the menu of the clock";
    if show_list(page, services, PlaceUse::Clock, hint) {
        return Some(Ask::FindPlace(PlaceUse::Clock));
    }
    let has_weather = !settings.weather_places.is_empty();
    page.group("Weather", settings.weather_places.len() + 1 + usize::from(has_weather));
    let hint = "Forecasts of the Norwegian Meteorological Institute, cities of GeoNames";
    if show_list(page, services, PlaceUse::Weather, hint) {
        return Some(Ask::FindPlace(PlaceUse::Weather));
    }
    if has_weather {
        let names = TemperatureScale::ALL.map(TemperatureScale::name);
        let chosen = TemperatureScale::ALL
            .iter()
            .position(|scale| *scale == settings.temperature_scale);
        if let Some(position) = page.toggles(row("Temperature"), &names, chosen.unwrap_or_default()) {
            services
                .settings
                .change(|settings| settings.temperature_scale = TemperatureScale::ALL[position]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_city_is_added_once_for_each_use() {
        let mut settings = Settings::default();
        let oslo = Place {
            name: "Oslo".to_owned(),
            ..Place::default()
        };
        for purpose in [PlaceUse::Clock, PlaceUse::Clock, PlaceUse::Weather] {
            purpose.add(&mut settings, oslo.clone());
        }
        assert_eq!(settings.clock_places.len(), 1);
        assert_eq!(settings.weather_places, [oslo]);
    }
}
