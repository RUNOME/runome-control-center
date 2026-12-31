//! The page for the screens.

use std::time::{Duration, Instant};

use rlibadwaita::widgets::{Answer, ButtonKind, Page, Question, RowContent, Style};
use rtk::{
    Align, Rect, Size,
    reader::PartKind,
    window::{CursorIcon, Id, Screen, ScreenMode, Ui},
};
use runome_settings_daemon::{
    Settings,
    screens::{PictureMode, ScreenSettings, Side, Turn, change_screen, screen_named},
};

use crate::{
    app::Ask,
    choice::{scale_text, scales},
    services::Services,
};

/// How connectors of built-in screens are named.
const BUILT_IN_SCREENS: [&str; 3] = ["eDP", "LVDS", "DSI"];
const MILLIHERTZ_PER_HERTZ: f64 = 1000.0;
const PREVIEW_HEIGHT: f32 = 190.0;
const PREVIEW_PADDING: f32 = 20.0;
const PREVIEW_RADIUS: f32 = 12.0;
const SCREEN_RADIUS: f32 = 6.0;
/// Shows the edge between two screens that touch.
const SCREEN_GAP: f32 = 2.0;
/// How long the user has to say that a changed screen can be read.
const TIME_TO_KEEP: Duration = Duration::from_secs(20);
const ONE_SECOND: Duration = Duration::from_secs(1);

const SIDES: [(Side, &str); 4] = [
    (Side::Left, "Left of the Main Screen"),
    (Side::Right, "Right of the Main Screen"),
    (Side::Above, "Above the Main Screen"),
    (Side::Below, "Below the Main Screen"),
];
const TURNS: [(Turn, &str); 4] = [
    (Turn::None, "Landscape"),
    (Turn::Left, "Portrait, Turned Left"),
    (Turn::Right, "Portrait, Turned Right"),
    (Turn::UpsideDown, "Landscape, Upside Down"),
];

fn is_built_in(name: &str) -> bool {
    BUILT_IN_SCREENS.iter().any(|kind| name.starts_with(kind))
}

fn title_of(name: &str) -> String {
    if is_built_in(name) {
        "Built-in Screen".to_owned()
    } else {
        format!("Screen on {name}")
    }
}

/// Returns the name of the main screen, which the compositor picks in the same way.
fn main_screen<'a>(screens: &'a [Screen], choices: &[ScreenSettings]) -> &'a str {
    let is_chosen = |screen: &&Screen| screen_named(choices, &screen.name).is_main;
    let chosen = screens.iter().find(is_chosen);
    let built_in = || screens.iter().find(|screen| is_built_in(&screen.name));
    let main = chosen.or_else(built_in).or(screens.first());
    main.map_or("", |screen| &screen.name)
}

/// Returns the scale of a screen, where the main one follows the one for the whole desktop.
fn scale_percent(settings: &Settings, name: &str, main: &str) -> u32 {
    let own = screen_named(&settings.screens, name).scale_percent;
    if own == 0 && name == main {
        settings.scale_percent
    } else {
        own
    }
}

fn mode_text(mode: &ScreenMode) -> String {
    let refresh_hz = f64::from(mode.refresh_mhz) / MILLIHERTZ_PER_HERTZ;
    let rounded = format!("{refresh_hz:.2}");
    let refresh = rounded.trim_end_matches('0').trim_end_matches('.');
    format!("{} × {}, {refresh} Hz", mode.width_px, mode.height_px)
}

fn name_of<T: PartialEq>(names: &[(T, &'static str)], value: &T) -> &'static str {
    let known = names.iter().find(|(known, _)| known == value);
    known.map_or("", |(_, name)| name)
}

/// Something about a screen that is picked from a list.
#[derive(Clone, Debug, PartialEq)]
pub enum ScreenChoice {
    /// Which of these screens has the panel.
    Main(Vec<String>),
    Side(String),
    Turn(String),
    Scale(String),
    Mode(String, Vec<ScreenMode>),
}

impl ScreenChoice {
    pub fn title(&self) -> &'static str {
        match self {
            ScreenChoice::Main(_) => "Main Screen",
            ScreenChoice::Side(_) => "Position",
            ScreenChoice::Turn(_) => "Orientation",
            ScreenChoice::Scale(_) => "Scale",
            ScreenChoice::Mode(..) => "Resolution",
        }
    }

    /// Lists the names to pick from with the position of the one in use.
    pub fn items(&self, settings: &Settings, screens: &[Screen]) -> (Vec<String>, Option<usize>) {
        let choices = &settings.screens;
        let texts = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        match self {
            ScreenChoice::Main(names) => {
                let main = main_screen(screens, choices);
                let titles = names.iter().map(|name| title_of(name)).collect();
                (titles, names.iter().position(|name| name == main))
            }
            ScreenChoice::Side(name) => {
                let used = screen_named(choices, name).side;
                let position = SIDES.iter().position(|(side, _)| *side == used);
                (texts(&SIDES.map(|(_, name)| name)), position)
            }
            ScreenChoice::Turn(name) => {
                let used = screen_named(choices, name).turn;
                let position = TURNS.iter().position(|(turn, _)| *turn == used);
                (texts(&TURNS.map(|(_, name)| name)), position)
            }
            ScreenChoice::Scale(name) => {
                let used = scale_percent(settings, name, main_screen(screens, choices));
                let position = scales().iter().position(|scale| *scale == used);
                (scales().into_iter().map(scale_text).collect(), position)
            }
            ScreenChoice::Mode(_, modes) => {
                let names = modes.iter().map(mode_text).collect();
                (names, modes.iter().position(|mode| mode.is_used))
            }
        }
    }

    pub fn apply(&self, settings: &mut Settings, screens: &[Screen], position: usize) {
        if matches!(self, ScreenChoice::Scale(name) if name == main_screen(screens, &settings.screens)) {
            // From now on the choice for the screen itself counts.
            settings.scale_percent = 0;
        }
        let choices = &mut settings.screens;
        match self {
            ScreenChoice::Main(names) => change_screen(choices, &names[position], |screen| screen.is_main = true),
            ScreenChoice::Side(name) => change_screen(choices, name, |screen| screen.side = SIDES[position].0),
            ScreenChoice::Turn(name) => {
                change_screen(choices, name, |screen| screen.turn = TURNS[position].0);
                // The sensor of a tablet would turn it back.
                settings.is_rotation_locked |= is_built_in(name);
            }
            ScreenChoice::Scale(name) => {
                change_screen(choices, name, |screen| screen.scale_percent = scales()[position]);
            }
            ScreenChoice::Mode(name, modes) => {
                let mode = modes[position];
                // What the screen prefers is not kept, so another screen on this connector gets its own.
                let chosen = (!mode.is_preferred).then_some(PictureMode {
                    width_px: mode.width_px,
                    height_px: mode.height_px,
                    refresh_mhz: mode.refresh_mhz,
                });
                change_screen(choices, name, |screen| screen.mode = chosen);
            }
        }
    }

    /// Returns whether the screen may be unreadable afterwards.
    pub fn is_risky(&self) -> bool {
        matches!(self, ScreenChoice::Turn(_) | ScreenChoice::Mode(..))
    }
}

/// Goes back to the old screens unless the user can still see them.
pub struct KeepQuestion {
    before: Vec<ScreenSettings>,
    until: Instant,
}

impl KeepQuestion {
    pub fn new(before: Vec<ScreenSettings>, now: Instant) -> Self {
        Self {
            before,
            until: now + TIME_TO_KEEP,
        }
    }

    /// Draws the question and returns the settings to go back to, or an empty answer to keep the new ones.
    pub fn show(&self, ui: &mut Ui, style: &Style) -> Option<Option<Vec<ScreenSettings>>> {
        let left = self.until.saturating_duration_since(ui.input.now);
        if left.is_zero() {
            return Some(Some(self.before.clone()));
        }
        ui.redraw_after(left.min(ONE_SECOND));
        let seconds = left.as_secs_f32().ceil();
        let body = format!("The old settings come back in {seconds} seconds.");
        let question = Question {
            title: "Keep These Settings?",
            body: &body,
            answers: &[
                Answer {
                    label: "Go Back",
                    kind: ButtonKind::Normal,
                    action: false,
                },
                Answer {
                    label: "Keep",
                    kind: ButtonKind::Suggested,
                    action: true,
                },
            ],
        };
        let is_kept = question.show(ui, style)?;
        Some((!is_kept).then(|| self.before.clone()))
    }
}

/// Returns where the screens are drawn, as large as an area allows.
fn preview_places(screens: &[Screen], area: Rect) -> Vec<Rect> {
    let edge = |side: fn(&Rect) -> f32| screens.iter().map(move |screen| side(&screen.area));
    let (left, top) = (
        edge(|area| area.x).fold(f32::INFINITY, f32::min),
        edge(|area| area.y).fold(f32::INFINITY, f32::min),
    );
    let width = edge(Rect::right).fold(0.0, f32::max) - left;
    let height = edge(Rect::bottom).fold(0.0, f32::max) - top;
    let factor = (area.width / width.max(1.0)).min(area.height / height.max(1.0));
    let desktop = Rect::centered_at(area.center(), Size::new(width * factor, height * factor));
    let place = |screen: &Screen| {
        let (x, y) = ((screen.area.x - left) * factor, (screen.area.y - top) * factor);
        let size = (screen.area.width * factor, screen.area.height * factor);
        Rect::new(desktop.x + x, desktop.y + y, size.0, size.1)
    };
    screens.iter().map(place).collect()
}

/// Returns the side of the main screen where another one lies.
fn side_of(main: Rect, other: Rect) -> Side {
    let (x, y) = (other.center().x - main.center().x, other.center().y - main.center().y);
    // Two wide screens above each other are closer than next to each other.
    let is_beside = x.abs() / (main.width + other.width) > y.abs() / (main.height + other.height);
    match (is_beside, x < 0.0, y < 0.0) {
        (true, true, _) => Side::Left,
        (true, false, _) => Side::Right,
        (false, _, true) => Side::Above,
        (false, _, false) => Side::Below,
    }
}

/// Draws all screens and returns the one the user dragged with its new side.
fn show_arrangement(
    page: &mut Page,
    screens: &[Screen],
    main: &str,
    dragged_from: &mut Option<rtk::Point>,
) -> Option<(String, Side)> {
    let mut moved = None;
    let area = page.space(PREVIEW_HEIGHT);
    let palette = page.style.palette;
    page.ui.canvas.fill_rounded(area, PREVIEW_RADIUS, palette.card);
    let places = preview_places(screens, area.inset(PREVIEW_PADDING));
    let main_place = screens.iter().zip(&places).find(|(screen, _)| screen.name == main);
    let main_place = main_place.map(|(_, place)| *place).unwrap_or_default();
    for (screen, place) in screens.iter().zip(places) {
        let is_main = screen.name == main;
        let mut place = place;
        if !is_main {
            let id = Id::new(("screen", &screen.name));
            let response = page.ui.sense(id, place);
            page.ui.describe(id, place, PartKind::Button, &screen.name);
            if let Some((at, _)) = response.pressed {
                *dragged_from = Some(at);
            }
            if response.is_hovered || response.is_held {
                page.ui.set_cursor(CursorIcon::Grab);
            }
            let held = (response.is_held || response.is_released).then_some(*dragged_from);
            if let Some((start, at)) = held.flatten().zip(page.ui.input.pointer) {
                place.x += at.x - start.x;
                place.y += at.y - start.y;
            }
            let side = side_of(main_place, place);
            if response.is_released && side != screen_side(screens, screen, main) {
                moved = Some((screen.name.clone(), side));
            }
        }
        let (fill, ink) = if is_main {
            (palette.accent, palette.accent_text)
        } else {
            (palette.control, palette.text)
        };
        let place = place.inset(SCREEN_GAP);
        page.ui.canvas.fill_rounded(place, SCREEN_RADIUS, fill);
        let style = rtk::TextStyle {
            color: ink,
            ..page.style.small().align(Align::Center)
        };
        let label = if is_built_in(&screen.name) {
            "Built-in"
        } else {
            &screen.name
        };
        page.ui.text.draw(page.ui.canvas, label, place, style);
    }
    page.note("Drag a screen to the side of the main one where it stands on your desk.");
    moved
}

/// Returns the side of the main screen where a screen is now.
fn screen_side(screens: &[Screen], screen: &Screen, main: &str) -> Side {
    let main = screens.iter().find(|known| known.name == main);
    side_of(main.map(|main| main.area).unwrap_or_default(), screen.area)
}

fn row(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Shows the rows of one screen and returns the one that was used.
fn show_screen(page: &mut Page, screen: &Screen, settings: &Settings, main: &str) -> Option<ScreenChoice> {
    let choice = screen_named(&settings.screens, &screen.name);
    let has_side = screen.name != main;
    let mut asked = None;
    if has_side && page.drop_down(row("Position"), name_of(&SIDES, &choice.side)) {
        asked = Some(ScreenChoice::Side(screen.name.clone()));
    }
    let used = screen.modes.iter().find(|mode| mode.is_used).map(mode_text);
    let used = used.unwrap_or_default();
    if screen.modes.len() < 2 {
        page.value(row("Resolution"), &used);
    } else if page.drop_down(row("Resolution"), &used) {
        asked = Some(ScreenChoice::Mode(screen.name.clone(), screen.modes.clone()));
    }
    if page.drop_down(row("Orientation"), name_of(&TURNS, &choice.turn)) {
        asked = Some(ScreenChoice::Turn(screen.name.clone()));
    }
    let content = RowContent {
        subtitle: "The size of text, windows and pictures",
        ..row("Scale")
    };
    if page.drop_down(content, &scale_text(scale_percent(settings, &screen.name, main))) {
        asked = Some(ScreenChoice::Scale(screen.name.clone()));
    }
    asked
}

pub fn show_displays(page: &mut Page, services: &mut Services, dragged_from: &mut Option<rtk::Point>) -> Option<Ask> {
    const SCREEN_ROWS: usize = 4;
    let screens = page.ui.input.screens.clone();
    let settings = services.settings.settings().clone();
    let main = main_screen(&screens, &settings.screens);
    let has_several = screens.len() > 1;
    let mut asked = None;
    if has_several && !settings.is_mirroring {
        let moved = show_arrangement(page, &screens, main, dragged_from);
        if let Some((name, side)) = moved {
            services
                .settings
                .change(|settings| change_screen(&mut settings.screens, &name, |screen| screen.side = side));
        }
    }
    if has_several {
        page.group("", 2);
        let content = RowContent {
            subtitle: "Shows the same on all screens",
            ..row("Mirror")
        };
        if page.switch(content, settings.is_mirroring) {
            services
                .settings
                .change(|settings| settings.is_mirroring = !settings.is_mirroring);
        }
    }
    if has_several && page.drop_down(row("Main Screen"), &title_of(main)) {
        let names = screens.iter().map(|screen| screen.name.clone()).collect();
        asked = Some(Ask::Screen(ScreenChoice::Main(names)));
    }
    let used_switch = "Use This Screen";
    for screen in &screens {
        let is_other = screen.name != main;
        // The main screen has neither a side nor a switch.
        page.group(&title_of(&screen.name), SCREEN_ROWS + 2 * usize::from(is_other));
        let choice = screen_named(&settings.screens, &screen.name);
        if let Some(used) = show_screen(page, screen, &settings, main) {
            asked = Some(Ask::Screen(used));
        }
        let content = RowContent {
            subtitle: "Smoother games in full screen, if the screen can do it",
            ..row("Variable Refresh Rate")
        };
        if page.switch(content, !choice.has_fixed_refresh) {
            services.settings.change(|settings| {
                change_screen(&mut settings.screens, &screen.name, |screen| {
                    screen.has_fixed_refresh = !screen.has_fixed_refresh;
                });
            });
        }
        if is_other && page.switch(row(used_switch), true) {
            services
                .settings
                .change(|settings| change_screen(&mut settings.screens, &screen.name, |screen| screen.is_off = true));
        }
    }
    let is_connected = |name: &str| screens.iter().any(|screen| screen.name == name);
    for off in settings
        .screens
        .iter()
        .filter(|screen| screen.is_off && !is_connected(&screen.name))
    {
        page.group(&title_of(&off.name), 1);
        if page.switch(row(used_switch), false) {
            services
                .settings
                .change(|settings| change_screen(&mut settings.screens, &off.name, |screen| screen.is_off = false));
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(name: &str, area: Rect) -> Screen {
        let mode = |width_px, refresh_mhz, is_used| ScreenMode {
            width_px,
            height_px: 1080,
            refresh_mhz,
            is_used,
            is_preferred: is_used,
        };
        Screen {
            name: name.to_owned(),
            area,
            modes: vec![mode(1920, 60_000, true), mode(1280, 59_940, false)],
        }
    }

    fn screens() -> [Screen; 2] {
        [
            screen("DP-1", Rect::new(0.0, 0.0, 1920.0, 1080.0)),
            screen("eDP-1", Rect::new(1920.0, 0.0, 1280.0, 800.0)),
        ]
    }

    #[test]
    fn a_picked_value_is_used_afterwards() {
        let mut settings = Settings::default();
        let names = screens().map(|screen| screen.name).into();
        for choice in [
            ScreenChoice::Main(names),
            ScreenChoice::Side("DP-1".to_owned()),
            ScreenChoice::Turn("DP-1".to_owned()),
            ScreenChoice::Scale("DP-1".to_owned()),
            ScreenChoice::Scale("eDP-1".to_owned()),
        ] {
            let count = choice.items(&settings, &screens()).0.len();
            for position in 0..count {
                choice.apply(&mut settings, &screens(), position);
                assert_eq!(choice.items(&settings, &screens()).1, Some(position), "{choice:?}");
            }
        }
    }

    #[test]
    fn only_a_size_the_screen_does_not_prefer_is_kept() {
        let mut settings = Settings::default();
        let choice = ScreenChoice::Mode("DP-1".to_owned(), screens()[0].modes.clone());
        choice.apply(&mut settings, &screens(), 1);
        let kept = |settings: &Settings| screen_named(&settings.screens, "DP-1").mode;
        assert_eq!(kept(&settings).map(|mode| mode.width_px), Some(1280));
        choice.apply(&mut settings, &screens(), 0);
        assert_eq!(kept(&settings), None);
    }

    #[test]
    fn the_built_in_screen_is_the_main_one_until_another_is_chosen() {
        let mut choices = Vec::new();
        assert_eq!(main_screen(&screens(), &choices), "eDP-1");
        change_screen(&mut choices, "DP-1", |screen| screen.is_main = true);
        assert_eq!(main_screen(&screens(), &choices), "DP-1");
    }

    #[test]
    fn a_dragged_screen_goes_to_the_nearest_side() {
        let main = Rect::new(100.0, 100.0, 160.0, 90.0);
        let at = |x: f32, y: f32| side_of(main, Rect::new(x, y, 160.0, 90.0));
        assert_eq!(at(-60.0, 90.0), Side::Left);
        assert_eq!(at(270.0, 120.0), Side::Right);
        assert_eq!(at(130.0, 5.0), Side::Above);
        assert_eq!(at(150.0, 180.0), Side::Below);
    }

    #[test]
    fn refresh_rates_are_short() {
        let texts = screens()[0].modes.iter().map(mode_text).collect::<Vec<_>>();
        assert_eq!(texts, ["1920 × 1080, 60 Hz", "1280 × 1080, 59.94 Hz"]);
    }

    #[test]
    fn the_preview_keeps_the_shape_of_the_desktop() {
        let places = preview_places(&screens(), Rect::new(0.0, 0.0, 320.0, 200.0));
        assert_eq!(places[0], Rect::new(0.0, 46.0, 192.0, 108.0));
        assert_eq!(places[1], Rect::new(192.0, 46.0, 128.0, 80.0));
    }
}
