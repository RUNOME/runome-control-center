//! The page for the battery, the power mode and sleep.

use rlibadwaita::widgets::{Page, RowContent};
use rtk::{Align, Point, Rect, Size, TextStyle};
use runome_settings_daemon::client::battery::BatteryState;

use crate::{
    app::Ask,
    choice::{Choice, minutes_text},
    preferences::{row, toggle},
    services::Services,
};

const SECONDS_PER_MINUTE: i64 = 60;
const MINUTES_PER_HOUR: i64 = 60;
/// Below this charge the bar has a warning color.
const LOW_PERCENT: f64 = 20.0;

fn battery_text(battery: BatteryState) -> String {
    let minutes = battery.seconds_left / SECONDS_PER_MINUTE;
    let time = format!("{}:{:02}", minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR);
    match (battery.is_full, battery.is_charging, minutes > 0) {
        (true, ..) => "Full".to_owned(),
        (false, true, true) => format!("{time} until full"),
        (false, true, false) => "Charging".to_owned(),
        (false, false, true) => format!("{time} left"),
        (false, false, false) => "In use".to_owned(),
    }
}

fn battery_symbol(battery: BatteryState) -> String {
    const STEP: f64 = 10.0;
    let level = (battery.percent / STEP).round() * STEP;
    let charging = if battery.is_charging { "-charging" } else { "" };
    format!("battery-level-{level:.0}{charging}-symbolic")
}

/// Draws the charge as a number and as a bar.
fn draw_battery(page: &mut Page, battery: BatteryState) {
    const HEIGHT: f32 = 92.0;
    const RADIUS: f32 = 12.0;
    const PADDING: f32 = 18.0;
    const SYMBOL_SIZE: f32 = 32.0;
    const TEXT_HEIGHT: f32 = 34.0;
    const BAR_HEIGHT: f32 = 8.0;
    page.title("Battery");
    let place = page.space(HEIGHT);
    let palette = page.style.palette;
    page.ui.canvas.fill_rounded(place, RADIUS, palette.card);
    page.ui
        .canvas
        .stroke_rounded(place, RADIUS, 1.0, palette.popover_border);
    let inside = place.inset(PADDING);
    let symbol_center = Point::new(inside.x + SYMBOL_SIZE / 2.0, inside.y + TEXT_HEIGHT / 2.0);
    let symbol = Rect::centered_at(symbol_center, Size::new(SYMBOL_SIZE, SYMBOL_SIZE));
    let name = battery_symbol(battery);
    page.style.picture(page.ui, &name, symbol, Some(palette.text));
    let (line, _) = inside.split_top(TEXT_HEIGHT);
    let (_, line) = line.split_left(SYMBOL_SIZE + PADDING);
    let percent = format!("{:.0}%", battery.percent);
    page.ui.text.draw(page.ui.canvas, &percent, line, page.style.title());
    let detail = TextStyle {
        color: palette.dim_text,
        ..page.style.text().align(Align::End)
    };
    page.ui.text.draw(page.ui.canvas, &battery_text(battery), line, detail);
    let bar = Rect::new(inside.x, inside.bottom() - BAR_HEIGHT, inside.width, BAR_HEIGHT);
    page.ui
        .canvas
        .fill_rounded(bar, BAR_HEIGHT / 2.0, palette.control_hover);
    let share = (battery.percent / 100.0).clamp(0.0, 1.0) as f32;
    let filled = Rect::new(bar.x, bar.y, (bar.width * share).max(BAR_HEIGHT), BAR_HEIGHT);
    let is_low = battery.percent < LOW_PERCENT && !battery.is_charging;
    let color = if is_low { palette.destructive } else { palette.accent };
    page.ui.canvas.fill_rounded(filled, BAR_HEIGHT / 2.0, color);
}

pub fn show(page: &mut Page, services: &mut Services) -> Option<Ask> {
    let battery = *services.battery.state();
    if let Some(battery) = battery {
        draw_battery(page, battery);
        page.group("", 1);
        let subtitle = "The top bar shows the charge as a number";
        toggle(page, services, "Show Battery Percentage", subtitle, |settings| {
            &mut settings.has_battery_percentage
        });
    }
    let modes = services.power_modes.state().clone();
    if !modes.available.is_empty() {
        page.group("Power Mode", modes.available.len());
        for mode in modes.available {
            let content = RowContent {
                symbol: Some(mode.symbol()),
                ..row(mode.name())
            };
            if page.option(content, modes.active == Some(mode)) {
                services.power_modes.request(mode);
            }
        }
    }
    let settings = services.settings.settings();
    let mut ask = None;
    page.group("When Nobody Uses the Computer", if battery.is_some() { 3 } else { 2 });
    if page.drop_down(row("Lock the Screen"), &minutes_text(settings.lock_after_minutes)) {
        ask = Some(Ask::Choose(Choice::LockAfter));
    }
    let title = if battery.is_some() {
        "Go to Sleep When Plugged In"
    } else {
        "Go to Sleep"
    };
    if page.drop_down(row(title), &minutes_text(settings.suspend_after_minutes)) {
        ask = Some(Ask::Choose(Choice::SuspendAfter));
    }
    if battery.is_some() {
        let time = minutes_text(settings.suspend_on_battery_minutes);
        if page.drop_down(row("Go to Sleep on Battery"), &time) {
            ask = Some(Ask::Choose(Choice::SuspendOnBattery));
        }
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battery_says_how_long_it_lasts() {
        let battery = BatteryState {
            percent: 54.0,
            is_charging: false,
            is_full: false,
            seconds_left: 5400,
        };
        assert_eq!(battery_text(battery), "1:30 left");
        assert_eq!(battery_symbol(battery), "battery-level-50-symbolic");
        let charging = BatteryState {
            is_charging: true,
            seconds_left: 0,
            ..battery
        };
        assert_eq!(battery_text(charging), "Charging");
        assert_eq!(battery_symbol(charging), "battery-level-50-charging-symbolic");
    }
}
