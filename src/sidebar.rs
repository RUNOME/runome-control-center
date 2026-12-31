//! The list of pages with the search above it.

use rlibadwaita::widgets::{FieldEvent, ScrollArea, Style, TextField, symbol_button};
use rtk::{
    Align, Color, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use crate::{
    panel::Panel,
    search::{self, Found},
};

const HEADER_HEIGHT: f32 = 46.0;
const HEADER_BUTTON: f32 = 34.0;
const SEARCH_HEIGHT: f32 = 34.0;
const ITEM_HEIGHT: f32 = 38.0;
/// A found setting has a second line with its page.
const FOUND_HEIGHT: f32 = 50.0;
const SEPARATOR_HEIGHT: f32 = 13.0;
const ITEM_RADIUS: f32 = 8.0;
const PADDING: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;
/// The space on both sides of a symbol.
const ICON_GAP: f32 = 12.0;

/// One line of the list.
#[derive(Clone, Copy)]
struct Item {
    panel: Panel,
    title: &'static str,
    /// The page of a found setting, or nothing for a page itself.
    detail: &'static str,
    top: f32,
    height: f32,
    has_line_above: bool,
}

/// What the user did in the list.
pub enum SidebarEvent {
    Open(Panel),
    /// The main menu is wanted below this button.
    OpenMenu(Rect),
}

#[derive(Default)]
pub struct Sidebar {
    scroll: ScrollArea,
    search: TextField,
    has_search: bool,
    /// The page whose name was brought into view last.
    revealed: Option<Panel>,
}

fn page_items(panels: &[Panel]) -> Vec<Item> {
    let mut top = 0.0;
    let place = |(index, panel): (usize, &Panel)| {
        let has_line_above = index > 0 && panel.starts_group();
        top += if has_line_above { SEPARATOR_HEIGHT } else { 0.0 };
        let item = Item {
            panel: *panel,
            title: panel.title(),
            detail: "",
            top,
            height: ITEM_HEIGHT,
            has_line_above,
        };
        top += ITEM_HEIGHT;
        item
    };
    panels.iter().enumerate().map(place).collect()
}

fn found_items(found: &[Found]) -> Vec<Item> {
    let place = |(index, found): (usize, &Found)| {
        let is_page = found.title == found.panel.title();
        Item {
            panel: found.panel,
            title: found.title,
            detail: if is_page { "" } else { found.panel.title() },
            top: index as f32 * FOUND_HEIGHT,
            height: FOUND_HEIGHT,
            has_line_above: false,
        }
    };
    found.iter().enumerate().map(place).collect()
}

fn draw_item(ui: &mut Ui, style: &Style, row: Rect, item: Item) {
    let icon = Rect::new(row.x + ICON_GAP, row.y, ICON_SIZE, row.height);
    style.symbol(ui, item.panel.symbol(), icon, style.palette.text);
    let text_x = icon.right() + ICON_GAP;
    let text = Rect::new(text_x, row.y, row.right() - text_x, row.height);
    if item.detail.is_empty() {
        ui.text.draw(ui.canvas, item.title, text, style.text());
        return;
    }
    let (top, bottom) = text.inset(PADDING / 2.0).split_top(text.height / 2.0 - PADDING / 2.0);
    let left = |line: Rect| Rect::new(text_x, line.y, text.width, line.height);
    ui.text.draw(ui.canvas, item.title, left(top), style.text());
    ui.text.draw(ui.canvas, item.detail, left(bottom), style.small());
}

impl Sidebar {
    const SEARCH_FIELD: &str = "search settings";

    /// Shows the field for searching, or takes it away again.
    pub fn toggle_search(&mut self, ui: &mut Ui) {
        if self.has_search {
            self.clear(ui);
        } else {
            self.has_search = true;
            ui.focus(Id::new(Self::SEARCH_FIELD));
            ui.refresh();
        }
    }

    /// Draws the field for searching and returns whether its first result is wanted.
    fn show_search(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> bool {
        let field = Id::new(Self::SEARCH_FIELD);
        let place = Rect::new(area.x + PADDING, area.y, area.width - PADDING * 2.0, SEARCH_HEIGHT);
        match self.search.show(ui, style, field, place, "Search Settings") {
            Some(FieldEvent::Changed) => {
                self.scroll = ScrollArea::default();
                ui.refresh();
                false
            }
            Some(FieldEvent::Dismissed) => {
                self.clear(ui);
                false
            }
            Some(FieldEvent::Submitted) => true,
            None => false,
        }
    }

    fn clear(&mut self, ui: &mut Ui) {
        self.search.set_text("");
        self.has_search = false;
        self.scroll = ScrollArea::default();
        self.revealed = None;
        ui.refresh();
    }

    /// Draws the title with a button on each side, and returns whether the menu is wanted at which place.
    fn show_header(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Option<Rect> {
        let place = |x: f32| Rect::centered_at(Point::new(x, area.center().y), Size::new(HEADER_BUTTON, HEADER_BUTTON));
        let search = place(area.x + PADDING + HEADER_BUTTON / 2.0);
        let menu = place(area.right() - PADDING - HEADER_BUTTON / 2.0);
        ui.name_next("Search");
        let toggle = symbol_button(
            ui,
            style,
            Id::new("search"),
            search,
            "edit-find-symbolic",
            self.has_search,
        );
        if toggle.is_clicked || ui.shortcut(Modifiers::CTRL, Keysym::f) {
            self.toggle_search(ui);
        }
        ui.text
            .draw(ui.canvas, "Settings", area, style.bold().align(Align::Center));
        ui.name_next("Main Menu");
        let opener = symbol_button(ui, style, Id::new("main menu"), menu, "open-menu-symbolic", false);
        (opener.is_clicked || ui.shortcut(Modifiers::NONE, Keysym::F10)).then_some(menu)
    }

    /// Draws the list and returns what the user wants.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        area: Rect,
        panels: &[Panel],
        shown: Panel,
    ) -> Option<SidebarEvent> {
        ui.canvas.fill(area, style.palette.sidebar);
        let edge = Rect::new(area.right() - 1.0, area.y, 1.0, area.height);
        ui.canvas.fill(edge, style.palette.popover_border);
        let (title, rest) = area.split_top(HEADER_HEIGHT);
        if let Some(menu) = self.show_header(ui, style, title) {
            return Some(SidebarEvent::OpenMenu(menu));
        }
        let search_height = if self.has_search { SEARCH_HEIGHT + PADDING } else { 0.0 };
        let (search_area, list) = rest.split_top(search_height);
        let wants_first = self.has_search && self.show_search(ui, style, search_area);
        self.show_list(ui, style, list, panels, (shown, wants_first))
            .map(SidebarEvent::Open)
    }

    fn show_list(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        list: Rect,
        panels: &[Panel],
        (shown, wants_first): (Panel, bool),
    ) -> Option<Panel> {
        let is_searching = !self.search.text().trim().is_empty();
        let items = if is_searching {
            found_items(&search::find(self.search.text(), panels))
        } else {
            let listed: Vec<Panel> = panels
                .iter()
                .copied()
                .filter(|panel| panel.parent().is_none())
                .collect();
            page_items(&listed)
        };
        if items.is_empty() {
            let (line, _) = list.split_top(ITEM_HEIGHT * 2.0);
            let text_style = rtk::TextStyle {
                color: style.palette.dim_text,
                ..style.text().align(Align::Center)
            };
            ui.text.draw(ui.canvas, "Nothing found", line, text_style);
            return None;
        }
        if !is_searching && self.revealed.replace(shown) != Some(shown) {
            let item = items.iter().find(|item| item.panel == shown);
            let top = item.map_or(0.0, |item| item.top);
            self.scroll.reveal(top, ITEM_HEIGHT + PADDING, list.height);
        }
        let mut chosen = (is_searching && wants_first).then_some(items[0].panel);
        let height = items.last().map_or(0.0, |last| last.top + last.height) + PADDING;
        self.scroll.show(ui, style, list, height, |ui, content| {
            for (index, item) in items.iter().enumerate() {
                let y = content.y + item.top;
                let row = Rect::new(content.x + PADDING, y, content.width - PADDING * 2.0, item.height - 2.0);
                if item.has_line_above {
                    let line = Rect::new(row.x, y - SEPARATOR_HEIGHT / 2.0, row.width, 1.0);
                    ui.canvas.fill(line, style.palette.popover_border);
                }
                let id = Id::new(("panel", item.title, index));
                let response = ui.control(id, row);
                let is_shown = !is_searching && item.panel == shown;
                ui.describe(id, row, PartKind::Tab(is_shown), item.title);
                let at_rest = if is_shown {
                    style.palette.control
                } else {
                    Color::TRANSPARENT
                };
                let color = style.control_color(response, at_rest);
                ui.canvas.fill_rounded(row, ITEM_RADIUS, color);
                style.focus_ring(ui, response, row, ITEM_RADIUS);
                draw_item(ui, style, row, *item);
                if response.is_clicked {
                    chosen = Some(item.panel);
                }
            }
        });
        if chosen.is_some() && is_searching {
            self.clear(ui);
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_stand_only_between_groups() {
        let items = page_items(&[Panel::Displays, Panel::Sound, Panel::Apps]);
        let lines: Vec<bool> = items.iter().map(|item| item.has_line_above).collect();
        assert_eq!(lines, [false, false, true]);
        assert_eq!(items[2].top, ITEM_HEIGHT * 2.0 + SEPARATOR_HEIGHT);
    }
}
