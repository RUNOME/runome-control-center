//! Settings that are picked from a list.

use rtk::apps::{App, AppSystem};
use runome_settings_daemon::{
    Settings,
    layouts::{self, Layout},
    settings::{HOURS_PER_DAY, MAX_SCALE_PERCENT, MIN_SCALE_PERCENT, MoveSchedule, hour_text, length_text},
};

use crate::{file_history::days_text, wellbeing_page::schedule_text};

const NEVER: u32 = 0;
const LOCK_MINUTES: [u32; 9] = [NEVER, 1, 2, 3, 5, 10, 15, 30, 60];
const SUSPEND_MINUTES: [u32; 8] = [NEVER, 5, 15, 30, 45, 60, 90, 120];
const FOREVER: u32 = 0;
const HISTORY_DAYS: [u32; 4] = [1, 7, 30, FOREVER];
const TRASH_DAYS: [u32; 5] = [1, 7, 14, 30, 90];
const LIMIT_MINUTES: [u32; 14] = [15, 30, 60, 90, 120, 150, 180, 240, 300, 360, 420, 480, 600, 720];
const AUTOMATIC_SCALE: u32 = 0;
const SCALE_STEP_PERCENT: usize = 25;

/// What this computer has to choose from.
pub struct Installed {
    pub layouts: Vec<Layout>,
    pub input_methods: Vec<App>,
    /// All applications, with those that only open files.
    pub apps: Vec<App>,
    /// The applications people know, sorted by name.
    pub shown_apps: Vec<App>,
}

impl Installed {
    pub fn read() -> Self {
        let apps = AppSystem::load_all();
        let input_methods = apps.apps().iter().filter(|app| app.is_input_method);
        Self {
            layouts: layouts::read(),
            input_methods: input_methods.cloned().collect(),
            shown_apps: apps.shown().cloned().collect(),
            apps: apps.apps().to_vec(),
        }
    }
}

/// A setting that is picked from a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    LockAfter,
    SuspendAfter,
    SuspendOnBattery,
    Scale,
    KeyboardLayout,
    /// One more layout to switch to.
    AnotherLayout,
    InputMethod,
    NightLightStart,
    NightLightEnd,
    HistoryDays,
    TrashDays,
    ScreenLimit,
    MoveSchedule,
}

pub fn minutes_text(minutes: u32) -> String {
    match minutes {
        NEVER => "Never".to_owned(),
        1 => "After 1 minute".to_owned(),
        _ => format!("After {minutes} minutes"),
    }
}

pub fn scale_text(percent: u32) -> String {
    match percent {
        AUTOMATIC_SCALE => "Automatic".to_owned(),
        _ => format!("{percent}%"),
    }
}

pub fn scales() -> Vec<u32> {
    let steps = (MIN_SCALE_PERCENT..=MAX_SCALE_PERCENT).step_by(SCALE_STEP_PERCENT);
    std::iter::once(AUTOMATIC_SCALE).chain(steps).collect()
}

/// Returns the hour at a position of a list with all hours of a day.
fn hour_at(position: usize) -> u8 {
    u8::try_from(position).unwrap_or_default()
}

/// Lists names after one that stands for no value, with the position of the value in use.
fn with_none<'a>(
    none: &str,
    values: impl Iterator<Item = (&'a String, &'a String)>,
    used: &str,
) -> (Vec<String>, Option<usize>) {
    let (mut names, mut codes) = (vec![none.to_owned()], vec![""]);
    for (name, code) in values {
        names.push(name.clone());
        codes.push(code);
    }
    (names, codes.iter().position(|code| *code == used))
}

impl Choice {
    pub const NO_INPUT_METHOD: &'static str = "None";

    pub fn title(self) -> &'static str {
        match self {
            Choice::LockAfter => "Lock the Screen",
            Choice::SuspendAfter | Choice::SuspendOnBattery => "Go to Sleep",
            Choice::Scale => "Scale",
            Choice::KeyboardLayout => "Keyboard Layout",
            Choice::AnotherLayout => "Add a Keyboard Layout",
            Choice::InputMethod => "Input Method",
            Choice::NightLightStart => "Night Light From",
            Choice::NightLightEnd => "Night Light To",
            Choice::HistoryDays => "Keep For",
            Choice::TrashDays => "Delete After",
            Choice::ScreenLimit => "Daily Limit",
            Choice::MoveSchedule => "Movement Break Schedule",
        }
    }

    /// Lists the names to pick from with the position of the one in use.
    pub fn items(self, settings: &Settings, installed: &Installed) -> (Vec<String>, Option<usize>) {
        let with_position = |values: &[u32], used: u32, text: fn(u32) -> String| {
            let names = values.iter().map(|value| text(*value)).collect();
            (names, values.iter().position(|value| *value == used))
        };
        let hours = |used: u8| {
            let names = (0..HOURS_PER_DAY).map(|hour| hour_text(hour, settings.is_clock_24h));
            (names.collect(), Some(usize::from(used)))
        };
        match self {
            Choice::LockAfter => with_position(&LOCK_MINUTES, settings.lock_after_minutes, minutes_text),
            Choice::SuspendAfter => with_position(&SUSPEND_MINUTES, settings.suspend_after_minutes, minutes_text),
            Choice::SuspendOnBattery => {
                with_position(&SUSPEND_MINUTES, settings.suspend_on_battery_minutes, minutes_text)
            }
            Choice::Scale => with_position(&scales(), settings.scale_percent, scale_text),
            Choice::NightLightStart => hours(settings.night_light_start_hour),
            Choice::NightLightEnd => hours(settings.night_light_end_hour),
            Choice::HistoryDays => with_position(&HISTORY_DAYS, settings.history_days, days_text),
            Choice::TrashDays => with_position(&TRASH_DAYS, settings.trash_days, days_text),
            Choice::ScreenLimit => with_position(&LIMIT_MINUTES, settings.screen_limit_minutes, length_text),
            Choice::MoveSchedule => {
                let names = MoveSchedule::ALL.map(schedule_text).to_vec();
                (
                    names,
                    MoveSchedule::ALL
                        .iter()
                        .position(|schedule| *schedule == settings.move_schedule),
                )
            }
            Choice::KeyboardLayout => {
                let layouts = installed.layouts.iter().map(|layout| (&layout.name, &layout.code));
                with_none(layouts::OWN_LAYOUT, layouts, &settings.keyboard_layout)
            }
            Choice::AnotherLayout => {
                let names = installed.layouts.iter().map(|layout| layout.name.clone());
                (names.collect(), None)
            }
            Choice::InputMethod => {
                let methods = installed.input_methods.iter().map(|app| (&app.name, &app.id));
                with_none(Self::NO_INPUT_METHOD, methods, &settings.input_method)
            }
        }
    }

    /// Uses the value at a position of the list.
    pub fn apply(self, settings: &mut Settings, installed: &Installed, position: usize) {
        match self {
            Choice::LockAfter => settings.lock_after_minutes = LOCK_MINUTES[position],
            Choice::SuspendAfter => settings.suspend_after_minutes = SUSPEND_MINUTES[position],
            Choice::SuspendOnBattery => settings.suspend_on_battery_minutes = SUSPEND_MINUTES[position],
            Choice::Scale => settings.scale_percent = scales()[position],
            Choice::NightLightStart => settings.night_light_start_hour = hour_at(position),
            Choice::NightLightEnd => settings.night_light_end_hour = hour_at(position),
            Choice::HistoryDays => settings.history_days = HISTORY_DAYS[position],
            Choice::TrashDays => settings.trash_days = TRASH_DAYS[position],
            Choice::ScreenLimit => settings.screen_limit_minutes = LIMIT_MINUTES[position],
            Choice::MoveSchedule => settings.move_schedule = MoveSchedule::ALL[position],
            Choice::KeyboardLayout => {
                let layout = position.checked_sub(1).and_then(|index| installed.layouts.get(index));
                settings.keyboard_layout = layout.map(|layout| layout.code.clone()).unwrap_or_default();
            }
            Choice::AnotherLayout => {
                if let Some(layout) = installed.layouts.get(position) {
                    settings.add_layout(&layout.code);
                }
            }
            Choice::InputMethod => {
                let method = position
                    .checked_sub(1)
                    .and_then(|index| installed.input_methods.get(index));
                settings.input_method = method.map(|app| app.id.clone()).unwrap_or_default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_value_is_the_one_in_use_afterwards() {
        let layouts = [("us", "English"), ("de", "German")].map(|(code, name)| Layout {
            code: code.to_owned(),
            name: name.to_owned(),
        });
        let input_methods = ["one", "two"].map(|id| {
            let mut app = App::default();
            app.id = id.to_owned();
            app
        });
        let installed = Installed {
            apps: Vec::new(),
            shown_apps: Vec::new(),
            layouts: layouts.into(),
            input_methods: input_methods.into(),
        };
        let mut settings = Settings::default();
        for choice in [
            Choice::LockAfter,
            Choice::SuspendAfter,
            Choice::SuspendOnBattery,
            Choice::Scale,
            Choice::KeyboardLayout,
            Choice::InputMethod,
            Choice::NightLightStart,
            Choice::NightLightEnd,
            Choice::HistoryDays,
            Choice::TrashDays,
            Choice::ScreenLimit,
            Choice::MoveSchedule,
        ] {
            let (names, used) = choice.items(&settings, &installed);
            assert!(used.is_some(), "{choice:?} has no default");
            for position in 0..names.len() {
                choice.apply(&mut settings, &installed, position);
                assert_eq!(choice.items(&settings, &installed).1, Some(position), "{choice:?}");
            }
        }
    }
}
