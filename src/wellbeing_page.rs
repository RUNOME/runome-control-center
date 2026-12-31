//! The page for the time at the screen and for breaks.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use jiff::{ToSpan, ZonedDateTime, civil::Date};
use rlibadwaita::widgets::{Page, RowContent, Style};
use rtk::{
    Align, Color, Point, Rect, Size, TextStyle, Weight,
    folders::data_folders,
    reader::PartKind,
    window::{Id, Ui},
};
use runome_settings_daemon::{
    client::screen_time::{DAYS_PER_WEEK, ScreenTime, day_of, screen_time_file, week_start},
    settings::{MoveSchedule, length_text},
};
use tracing::warn;

use crate::{app::Ask, choice::Choice, services::Services};

const SECONDS_PER_MINUTE: u32 = 60;
const SECONDS_PER_HOUR: u32 = 60 * SECONDS_PER_MINUTE;
/// How often the page looks for new times while it is open.
const READ_INTERVAL: Duration = Duration::from_secs(10);
const CARD_HEIGHT: f32 = 364.0;
const CARD_RADIUS: f32 = 12.0;
const MARGIN: f32 = 18.0;

/// The recorded times and the day that the user looks at.
pub struct WellbeingPage {
    file: Option<PathBuf>,
    time: ScreenTime,
    read_at: Instant,
    /// The day the user picked, or nothing for today.
    picked: Option<Date>,
}

fn read(file: Option<&PathBuf>) -> ScreenTime {
    let time = file.map(|file| ScreenTime::load(file)).transpose();
    time.unwrap_or_else(|error| {
        warn!(%error, "The time at the screen cannot be read");
        None
    })
    .unwrap_or_default()
}

/// Writes a time as short as possible, such as `1h 15m`.
fn short_text(seconds: u32) -> String {
    let (hours, minutes) = (
        seconds / SECONDS_PER_HOUR,
        seconds % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
    );
    match (hours, minutes) {
        (0, _) => format!("{minutes}m"),
        (_, 0) => format!("{hours}h"),
        _ => format!("{hours}h {minutes}m"),
    }
}

/// Returns the hours between two lines of the chart and the number of its lines above the ground.
fn chart_lines(highest_seconds: u32) -> (u32, u32) {
    const STEPS: [u32; 5] = [1, 2, 3, 4, 6];
    const MAX_LINES: u32 = 5;
    // There is always some space over the highest bar.
    let lines = |step: u32| highest_seconds / (step * SECONDS_PER_HOUR) + 1;
    let step = STEPS.into_iter().find(|step| lines(*step) <= MAX_LINES);
    let step = step.unwrap_or(STEPS[STEPS.len() - 1]);
    (step, lines(step))
}

/// Names a week by its first day, unless it is the present one.
fn week_name(first: Date, today: Date) -> String {
    if first == week_start(today) {
        "This Week".to_owned()
    } else {
        format!("Week of {}", first.strftime("%B %-d"))
    }
}

fn day_name(day: Date, today: Date) -> String {
    if day == today {
        "Today".to_owned()
    } else {
        day.strftime("%A, %B %-d").to_string()
    }
}

/// Writes a time with its name above and the usual time below.
fn show_total(ui: &mut Ui, style: &Style, place: Rect, texts: [&str; 4]) {
    const NAME_HEIGHT: f32 = 22.0;
    const TOTAL_HEIGHT: f32 = 38.0;
    const USUAL_HEIGHT: f32 = 20.0;
    const TOTAL_SIZE: f32 = 28.0;
    let [name, total, usual_name, usual] = texts;
    let total_style = TextStyle::new(TOTAL_SIZE, style.palette.text).weight(Weight::Heavy);
    let lines = [
        (name, NAME_HEIGHT, style.text()),
        (total, TOTAL_HEIGHT, total_style),
        (usual_name, USUAL_HEIGHT, style.small()),
        (usual, USUAL_HEIGHT, style.text()),
    ];
    let mut rest = place;
    for (text, height, line_style) in lines {
        let (line, below) = rest.split_top(height);
        ui.text.draw(ui.canvas, text, line, line_style);
        rest = below;
    }
    ui.describe_text(
        place,
        PartKind::Text,
        &format!("{name}, {total}, {usual_name}, {usual}"),
    );
}

/// Draws a line of short strokes.
fn dashed_line(ui: &mut Ui, area: Rect, y: f32, color: Color) {
    const STROKE: f32 = 9.0;
    const DISTANCE: f32 = 14.0;
    const WIDTH: f32 = 2.0;
    let mut x = area.x;
    while x < area.right() {
        let stroke = Rect::new(x, y - WIDTH / 2.0, STROKE.min(area.right() - x), WIDTH);
        ui.canvas.fill(stroke, color);
        x += DISTANCE;
    }
}

/// Draws a column that is only round at its top.
fn bar(ui: &mut Ui, place: Rect, color: Color) {
    const RADIUS: f32 = 5.0;
    if place.height <= RADIUS * 2.0 {
        ui.canvas.fill(place, color);
        return;
    }
    let (top, below) = place.split_top(RADIUS * 2.0);
    ui.canvas.draw_rounded(place, RADIUS, |canvas| {
        canvas.fill(top, color);
        canvas.fill(below, color);
    });
    let (_, foot) = place.split_top(place.height - RADIUS);
    ui.canvas.fill(foot, color);
}

impl WellbeingPage {
    pub fn load() -> Self {
        let file = data_folders().first().map(|folder| screen_time_file(folder));
        Self {
            time: read(file.as_ref()),
            file,
            read_at: Instant::now(),
            picked: None,
        }
    }

    fn refresh(&mut self) {
        if self.read_at.elapsed() >= READ_INTERVAL {
            self.time = read(self.file.as_ref());
            self.read_at = Instant::now();
        }
    }

    /// Draws the days of a week with lines for the hours, and returns the day that was picked.
    fn show_chart(&self, page: &mut Page, area: Rect, (day, today): (Date, Date), limit: Option<u32>) -> Option<Date> {
        const LABEL_WIDTH: f32 = 32.0;
        const LETTER_HEIGHT: f32 = 30.0;
        const BAR_WIDTH: f32 = 50.0;
        const LINE_WIDTH: f32 = 1.0;
        const FADED_SHARE: f32 = 0.5;
        let (ui, style) = (&mut *page.ui, page.style);
        let first = week_start(day);
        let week = self.time.week(first);
        let highest = week.into_iter().chain(limit).max().unwrap_or_default();
        let (step, line_count) = chart_lines(highest);
        let plot = Rect::new(area.x, area.y, area.width - LABEL_WIDTH, area.height - LETTER_HEIGHT);
        let top_seconds = (step * line_count * SECONDS_PER_HOUR) as f32;
        let y_of = |seconds: u32| plot.bottom() - seconds as f32 / top_seconds * plot.height;
        for number in 0..=line_count {
            let hours = number * step;
            let y = y_of(hours * SECONDS_PER_HOUR);
            let line = Rect::new(plot.x, y.round(), plot.width, LINE_WIDTH);
            ui.canvas.fill(line, style.palette.control_hover);
            let label = Rect::centered_at(
                Point::new(plot.right() + LABEL_WIDTH / 2.0, y),
                Size::new(LABEL_WIDTH, LETTER_HEIGHT),
            );
            let small = style.small().align(Align::End);
            ui.text.draw(ui.canvas, &format!("{hours}h"), label, small);
        }
        let column_width = plot.width / DAYS_PER_WEEK as f32;
        let mut picked = None;
        for (number, seconds) in week.into_iter().enumerate() {
            let shown = first.saturating_add((number as i64).days());
            let column = Rect::new(plot.x + number as f32 * column_width, area.y, column_width, area.height);
            let id = Id::new(("screen time", number));
            let is_past = shown <= today;
            if is_past {
                let control = ui.control(id, column);
                let detail = short_text(seconds);
                let name = shown.strftime("%A").to_string();
                ui.describe_more(id, column, PartKind::Choice(shown == day), &name, &detail);
                style.focus_ring(ui, control, column, CARD_RADIUS);
                if control.is_clicked {
                    picked = Some(shown);
                }
            }
            let accent = style.palette.accent;
            let color = if shown == day {
                accent
            } else {
                accent.mix(style.palette.window, FADED_SHARE)
            };
            let top = y_of(seconds).round();
            let place = Rect::new(
                (column.center().x - BAR_WIDTH / 2.0).round(),
                top,
                BAR_WIDTH,
                plot.bottom().round() - top,
            );
            bar(ui, place, color);
            let letter = shown.strftime("%A").to_string();
            let letter = letter.get(..1).unwrap_or_default();
            let place = Rect::new(column.x, plot.bottom(), column.width, LETTER_HEIGHT);
            ui.text
                .draw(ui.canvas, letter, place, style.text().align(Align::Center));
        }
        if let Some(limit) = limit {
            dashed_line(ui, plot, y_of(limit).round(), style.palette.dim_text);
        }
        picked
    }

    /// Draws the buttons for the week before and after, and returns how many weeks to go.
    fn show_steps(&self, page: &mut Page, area: Rect, (first, today): (Date, Date)) -> i64 {
        const BUTTON_SIZE: f32 = 34.0;
        const DISTANCE: f32 = 22.0;
        let (ui, style) = (&mut *page.ui, page.style);
        let has_earlier = self.time.first_day().is_some_and(|oldest| oldest < first);
        let has_later = first < week_start(today);
        let mut weeks = 0;
        for (symbol, name, way, is_possible) in [
            ("go-previous-symbolic", "Previous Week", -1, has_earlier),
            ("go-next-symbolic", "Next Week", 1, has_later),
        ] {
            let center = Point::new(area.center().x + way as f32 * DISTANCE, area.center().y);
            let place = Rect::centered_at(center, Size::new(BUTTON_SIZE, BUTTON_SIZE));
            let radius = BUTTON_SIZE / 2.0;
            if !is_possible {
                ui.canvas.fill_circle(center, radius, style.palette.control);
                style.symbol(ui, symbol, place, style.palette.dim_text);
                continue;
            }
            let id = Id::new(name);
            let control = ui.control(id, place);
            ui.describe(id, place, PartKind::Button, name);
            let color = style.control_color(control, style.palette.control);
            ui.canvas.fill_circle(center, radius, color);
            style.symbol(ui, symbol, place, style.palette.text);
            style.focus_ring(ui, control, place, radius);
            if control.is_clicked {
                weeks = way;
            }
        }
        weeks
    }

    /// Draws the times of a day and its week.
    fn show_times(&mut self, page: &mut Page, limit: Option<u32>) {
        const TOTALS_HEIGHT: f32 = 118.0;
        const TOP: f32 = 12.0;
        const CHART_HEIGHT: f32 = 180.0;
        let today = day_of(&ZonedDateTime::now());
        let day = self.picked.unwrap_or(today).min(today);
        let first = week_start(day);
        let card = page.space(CARD_HEIGHT);
        let palette = page.style.palette;
        page.ui.canvas.fill_rounded(card, CARD_RADIUS, palette.card);
        let inside = Rect::new(
            card.x + MARGIN,
            card.y + TOP,
            card.width - MARGIN * 2.0,
            card.height - TOP,
        );
        let (totals, below) = inside.split_top(TOTALS_HEIGHT);
        let (on_day, whole) = totals.split_left(totals.width / 2.0);
        let (usual_day, usual_week) = self.time.averages(day);
        let day_seconds = self.time.seconds_on(day);
        let week_seconds: u32 = self.time.week(first).iter().sum();
        let usual_name = day.strftime("AVERAGE %A").to_string().to_uppercase();
        let texts = [
            &day_name(day, today),
            &short_text(day_seconds),
            &usual_name,
            &short_text(usual_day),
        ];
        show_total(page.ui, page.style, on_day, texts.map(String::as_str));
        let texts = [
            &week_name(first, today),
            &short_text(week_seconds),
            "AVERAGE WEEK",
            &short_text(usual_week),
        ];
        show_total(page.ui, page.style, whole, texts);
        let (chart, steps) = below.split_top(CHART_HEIGHT);
        if let Some(picked) = self.show_chart(page, chart, (day, today), limit) {
            self.picked = Some(picked);
            page.ui.refresh();
        }
        let weeks = self.show_steps(page, steps, (first, today));
        if weeks != 0 {
            self.picked = Some(day.saturating_add(weeks.weeks()).min(today));
            page.ui.refresh();
        }
    }

    pub fn show(&mut self, page: &mut Page, services: &mut Services) -> Option<Ask> {
        self.refresh();
        let settings = services.settings.settings();
        let is_counting = settings.counts_screen_time;
        let limit = settings.has_screen_limit.then_some(settings.screen_limit_minutes);
        page.title("Screen Time");
        if is_counting {
            let limit = limit.map(|minutes| minutes.saturating_mul(SECONDS_PER_MINUTE));
            self.show_times(page, limit);
        }
        page.group("", 1);
        let content = RowContent {
            title: "Record Screen Time",
            subtitle: "Only this computer knows the times",
            ..RowContent::default()
        };
        if page.switch(content, is_counting) {
            services
                .settings
                .change(|settings| settings.counts_screen_time = !is_counting);
        }
        let limit = if is_counting { show_limit(page, services) } else { None };
        limit.or(show_breaks(page, services))
    }
}

fn titled<'a>(title: &'a str, subtitle: &'a str) -> RowContent<'a> {
    RowContent {
        title,
        subtitle,
        ..RowContent::default()
    }
}

fn show_limit(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let settings = services.settings.settings();
    let (has_limit, minutes, is_gray) = (
        settings.has_screen_limit,
        settings.screen_limit_minutes,
        settings.is_gray_after_limit,
    );
    page.group("Screen Limits", if has_limit { 3 } else { 1 });
    let content = titled("Screen Time Limit", "Tells you when it is enough for today");
    if page.switch(content, has_limit) {
        services
            .settings
            .change(|settings| settings.has_screen_limit = !has_limit);
    }
    if !has_limit {
        return None;
    }
    let is_asked = page.drop_down(titled("Daily Limit", ""), &length_text(minutes));
    let content = titled("Grayscale", "The screen has no colors after the limit");
    if page.switch(content, is_gray) {
        services
            .settings
            .change(|settings| settings.is_gray_after_limit = !is_gray);
    }
    is_asked.then_some(Ask::Choose(Choice::ScreenLimit))
}

/// Writes how long and how often a break is.
pub fn schedule_text(schedule: MoveSchedule) -> String {
    let (work, pause) = schedule.minutes();
    format!("{pause} minutes every {work} minutes")
}

fn show_breaks(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let settings = services.settings.settings();
    let (has_eyes, has_moves) = (settings.has_eye_breaks, settings.has_move_breaks);
    let (schedule, has_sounds) = (settings.move_schedule, settings.has_break_sounds);
    let row_count = 2 + usize::from(has_moves) + usize::from(has_eyes || has_moves);
    page.group("Break Reminders", row_count);
    let content = titled("Eyesight Reminders", "Reminders to look away from the screen");
    if page.switch(content, has_eyes) {
        services.settings.change(|settings| settings.has_eye_breaks = !has_eyes);
    }
    let content = titled("Movement Reminders", "Reminders to move around");
    if page.switch(content, has_moves) {
        services
            .settings
            .change(|settings| settings.has_move_breaks = !has_moves);
    }
    let is_asked = has_moves && page.drop_down(titled("Movement Break Schedule", ""), &schedule_text(schedule));
    if has_eyes || has_moves {
        let content = titled("Sounds", "Plays a sound when a break ends");
        if page.switch(content, has_sounds) {
            services
                .settings
                .change(|settings| settings.has_break_sounds = !has_sounds);
        }
    }
    is_asked.then_some(Ask::Choose(Choice::MoveSchedule))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn times_are_short() {
        for (seconds, text) in [(0, "0m"), (59, "0m"), (4500, "1h 15m"), (18_000, "5h")] {
            assert_eq!(short_text(seconds), text);
        }
    }

    #[test]
    fn the_chart_has_few_lines_and_space_at_the_top() {
        let hours = |hours: u32| chart_lines(hours * SECONDS_PER_HOUR);
        assert_eq!(chart_lines(0), (1, 1));
        assert_eq!(hours(3), (1, 4));
        assert_eq!(hours(8), (2, 5));
        assert_eq!(hours(24), (6, 5));
        for used in 0..=24 {
            let (step, lines) = hours(used);
            assert!(step * lines > used, "{used} hours do not fit");
        }
    }

    #[test]
    fn days_and_weeks_have_names() {
        let today = date(2026, 12, 30);
        assert_eq!(day_name(today, today), "Today");
        assert_eq!(day_name(date(2026, 12, 28), today), "Monday, December 28");
        assert_eq!(week_name(date(2026, 12, 27), today), "This Week");
        assert_eq!(week_name(date(2026, 12, 20), today), "Week of December 20");
    }
}
