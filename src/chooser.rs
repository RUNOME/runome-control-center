//! A list over the window to pick one of many values.

use rlibadwaita::widgets::{ButtonKind, FieldEvent, ScrollArea, Style, TextField, button};
use rtk::{
    Align, Color, Rect, Size,
    window::{Id, Keysym, Modifiers, Ui},
};

const WIDTH: f32 = 400.0;
const MAX_HEIGHT: f32 = 460.0;
const EDGE_GAP: f32 = 16.0;
const PADDING: f32 = 14.0;
const RADIUS: f32 = 15.0;
const TITLE_HEIGHT: f32 = 34.0;
const ROW_HEIGHT: f32 = 36.0;
const ROW_RADIUS: f32 = 8.0;
const MARK_SIZE: f32 = 16.0;
const SHADE_OPACITY: f32 = 0.45;
/// Longer lists can be searched.
const MAX_PLAIN_ROWS: usize = 12;

/// What the user decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooserEvent {
    /// The position in the whole list.
    Chosen(usize),
    Cancelled,
}

#[derive(Debug)]
pub struct Chooser {
    title: &'static str,
    items: Vec<String>,
    chosen: Option<usize>,
    /// The row the keyboard is at, among those that are shown.
    cursor: usize,
    search: TextField,
    scroll: ScrollArea,
    is_new: bool,
}

/// Returns the positions of the items that contain a text.
fn matching(items: &[String], text: &str) -> Vec<usize> {
    let text = text.trim().to_lowercase();
    let is_wanted = |item: &String| item.to_lowercase().contains(&text);
    (0..items.len()).filter(|index| is_wanted(&items[*index])).collect()
}

impl Chooser {
    pub fn new(title: &'static str, items: Vec<String>, chosen: Option<usize>) -> Self {
        Self {
            title,
            items,
            chosen,
            cursor: chosen.unwrap_or_default(),
            search: TextField::default(),
            scroll: ScrollArea::default(),
            is_new: true,
        }
    }

    /// Draws the list last, over everything else.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> Option<ChooserEvent> {
        let can_search = self.items.len() > MAX_PLAIN_ROWS;
        let bars = TITLE_HEIGHT * if can_search { 3.0 } else { 2.0 } + PADDING * 4.0;
        let area = ui.area;
        ui.canvas.fill(area, Color::BLACK.with_opacity(SHADE_OPACITY));
        let height = (self.items.len() as f32 * ROW_HEIGHT + bars).min(MAX_HEIGHT);
        let size = Size::new(
            WIDTH.min(area.width - EDGE_GAP * 2.0),
            height.min(area.height - EDGE_GAP * 2.0),
        );
        let rect = Rect::centered_at(area.center(), size);
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        let (title, mut rest) = rect.inset(PADDING).split_top(TITLE_HEIGHT);
        ui.text
            .draw(ui.canvas, self.title, title, style.bold().align(Align::Center));

        self.follow_arrows(ui);
        let field = Id::new("chooser-search");
        let is_new = std::mem::take(&mut self.is_new);
        let mut is_accepted = false;
        let mut is_cancelled = false;
        if can_search {
            if is_new {
                ui.focus(field);
            }
            let (place, below) = rest.split_top(TITLE_HEIGHT);
            (_, rest) = below.split_top(PADDING);
            match self.search.show(ui, style, field, place, "Search") {
                Some(FieldEvent::Submitted) => is_accepted = true,
                Some(FieldEvent::Dismissed) => is_cancelled = true,
                Some(FieldEvent::Changed) => {
                    self.cursor = 0;
                    self.scroll = ScrollArea::default();
                }
                None => {}
            }
        }
        let (list, bottom) = rest.split_top(rest.height - TITLE_HEIGHT - PADDING);
        let (_, bottom) = bottom.split_top(PADDING);
        let shown = matching(&self.items, self.search.text());
        self.cursor = self.cursor.min(shown.len().saturating_sub(1));
        if is_new {
            self.reveal(list.height);
        }
        let picked = self.show_rows(ui, style, list, &shown);

        let cancel = button(
            ui,
            style,
            Id::new("chooser-cancel"),
            bottom,
            "Cancel",
            ButtonKind::Normal,
        );
        is_accepted |= ui.shortcut(Modifiers::NONE, Keysym::Return);
        is_cancelled |= cancel.is_clicked || ui.shortcut(Modifiers::NONE, Keysym::Escape);
        if is_cancelled {
            return Some(ChooserEvent::Cancelled);
        }
        let accepted = shown.get(self.cursor).copied().filter(|_| is_accepted);
        picked.or(accepted).map(ChooserEvent::Chosen)
    }

    fn reveal(&mut self, height: f32) {
        self.scroll.reveal(self.cursor as f32 * ROW_HEIGHT, ROW_HEIGHT, height);
    }

    /// Moves through the list before the search field can take the keys.
    fn follow_arrows(&mut self, ui: &mut Ui) {
        let count = matching(&self.items, self.search.text()).len();
        let mut has_moved = false;
        while ui.shortcut(Modifiers::NONE, Keysym::Down) {
            self.cursor = (self.cursor + 1).min(count.saturating_sub(1));
            has_moved = true;
        }
        while ui.shortcut(Modifiers::NONE, Keysym::Up) {
            self.cursor = self.cursor.saturating_sub(1);
            has_moved = true;
        }
        if has_moved {
            const SHOWN_ROWS: f32 = 6.0;
            self.reveal(SHOWN_ROWS * ROW_HEIGHT);
            ui.refresh();
        }
    }

    fn show_rows(&mut self, ui: &mut Ui, style: &Style, area: Rect, shown: &[usize]) -> Option<usize> {
        let mut picked = None;
        let height = shown.len() as f32 * ROW_HEIGHT;
        let Self {
            scroll,
            items,
            chosen,
            cursor,
            ..
        } = self;
        scroll.show(ui, style, area, height, |ui, content| {
            for (position, index) in shown.iter().enumerate() {
                let y = content.y + position as f32 * ROW_HEIGHT;
                let row = Rect::new(content.x, y, content.width, ROW_HEIGHT);
                if row.intersection(&area).height <= 0.0 {
                    continue;
                }
                let response = ui.sense(Id::new(("chooser-row", *index)), row);
                let at_rest = if position == *cursor {
                    style.palette.control
                } else {
                    Color::TRANSPARENT
                };
                let color = style.control_color(response, at_rest);
                ui.canvas.fill_rounded(row, ROW_RADIUS, color);
                let inside = Rect::new(row.x + PADDING, row.y, row.width - PADDING * 2.0, row.height);
                let (text, mark) = inside.split_left(inside.width - MARK_SIZE);
                ui.text.draw(ui.canvas, &items[*index], text, style.text());
                if *chosen == Some(*index) {
                    style.symbol(ui, "object-select-symbolic", mark, style.palette.text);
                }
                if response.is_clicked {
                    picked = Some(*index);
                }
            }
        });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_keeps_the_positions_of_the_whole_list() {
        let items = ["German", "French", "German (Austria)"].map(str::to_owned);
        assert_eq!(matching(&items, " german"), [0, 2]);
        assert_eq!(matching(&items, ""), [0, 1, 2]);
        assert!(matching(&items, "x").is_empty());
    }
}
