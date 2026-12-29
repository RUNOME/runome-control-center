//! Puts headings and rows of settings under each other.

use rlibadwaita::widgets::{
    ButtonKind, HEADING_HEIGHT, RowContent, Style, button, card, heading, list_row, slider, switch,
};
use rtk::{
    Align, Rect, Size,
    window::{Id, Response, Ui},
};

pub const MARGIN: f32 = 24.0;
const MAX_WIDTH: f32 = 620.0;
/// More than any page needs.
const MAX_HEIGHT: f32 = 100_000.0;
const GAP: f32 = 12.0;
const SLIDER_WIDTH: f32 = 220.0;
const BUTTON_HEIGHT: f32 = 32.0;
const MARK_SIZE: f32 = 16.0;
const NOTE_LINES: usize = 4;
/// Share of a row that its value may take.
const VALUE_SHARE: f32 = 0.55;

pub struct Page<'a, 'b> {
    pub ui: &'a mut Ui<'b>,
    pub style: &'a Style,
    /// What is still free below.
    rest: Rect,
    top: f32,
    rows: std::vec::IntoIter<Rect>,
    /// Keeps apart rows with the same title in different groups.
    group_title: String,
}

/// A button at the end of a row.
#[derive(Clone, Copy, Debug)]
pub struct RowButton<'a> {
    pub label: &'a str,
    pub kind: ButtonKind,
    pub width: f32,
}

impl<'a, 'b> Page<'a, 'b> {
    /// Starts at the top of an area, in a column that is easy to read.
    pub fn new(ui: &'a mut Ui<'b>, style: &'a Style, area: Rect) -> Self {
        let width = (area.width - MARGIN * 2.0).min(MAX_WIDTH);
        let x = area.x + (area.width - width) / 2.0;
        Self {
            ui,
            style,
            // The scroll area cuts off what does not fit, and the height is known only after drawing.
            rest: Rect::new(x, area.y + GAP, width, MAX_HEIGHT),
            top: area.y,
            rows: Vec::new().into_iter(),
            group_title: String::new(),
        }
    }

    /// Returns how much of the area was used.
    pub fn height(&self) -> f32 {
        self.rest.y - self.top + MARGIN
    }

    /// Takes free space for something special.
    pub fn space(&mut self, height: f32) -> Rect {
        let (place, rest) = self.rest.split_top(height);
        (_, self.rest) = rest.split_top(GAP);
        place
    }

    /// Starts a group of rows, with a heading unless it is empty.
    pub fn group(&mut self, title: &str, row_count: usize) {
        if !title.is_empty() {
            self.rest = heading(self.ui, self.style, self.rest, title);
        }
        let (rows, rest) = card(self.ui, self.style, self.rest, row_count);
        self.rows = rows.into_iter();
        self.group_title = title.to_owned();
        (_, self.rest) = rest.split_top(GAP);
    }

    fn id(&self, kind: &str, title: &str) -> Id {
        Id::new((kind, &self.group_title, title))
    }

    pub fn note(&mut self, text: &str) {
        let style = self.style.small();
        let height = self.ui.text.paragraph_height(text, style, self.rest.width, NOTE_LINES);
        let place = self.space(height);
        self.ui
            .text
            .draw_paragraph(self.ui.canvas, text, place, style, NOTE_LINES);
    }

    /// Shows a text in the middle of a page that has nothing else.
    pub fn message(&mut self, title: &str, text: &str) {
        let place = self.space(HEADING_HEIGHT * 2.0);
        let title_style = self.style.title().align(Align::Center);
        self.ui.text.draw(self.ui.canvas, title, place, title_style);
        let place = self.space(HEADING_HEIGHT * 2.0);
        let text_style = self.style.text().align(Align::Center);
        self.ui
            .text
            .draw_paragraph(self.ui.canvas, text, place, text_style, NOTE_LINES);
    }

    /// Draws the next row of the group and returns what happens to it with its inside.
    pub fn row(&mut self, id: Id, content: RowContent) -> (Response, Rect) {
        let row = self.rows.next().unwrap_or_default();
        list_row(self.ui, self.style, id, row, content)
    }

    /// Draws a row with a switch and returns whether the user flipped it.
    pub fn switch(&mut self, content: RowContent, is_on: bool) -> bool {
        let row = self.rows.next().unwrap_or_default();
        let inside = Rect::new(row.x, row.y, row.width - GAP, row.height);
        let switch_id = self.id("switch", content.title);
        let is_flipped = switch(self.ui, self.style, switch_id, inside, is_on);
        let row_id = self.id("row", content.title);
        let (response, _) = list_row(self.ui, self.style, row_id, row, content);
        is_flipped || response.is_clicked
    }

    /// Draws a row with a slider and returns the value the user chose from 0 to 1.
    pub fn slider(&mut self, content: RowContent, value: f32) -> Option<f32> {
        let row_id = self.id("row", content.title);
        let (_, inside) = self.row(row_id, content);
        let width = SLIDER_WIDTH.min(inside.width * VALUE_SHARE);
        let place = Rect::new(inside.right() - width, inside.y, width, inside.height);
        let slider_id = self.id("slider", content.title);
        slider(self.ui, self.style, slider_id, place, value)
    }

    /// Draws a row with a text at its end.
    pub fn value(&mut self, content: RowContent, value: &str) {
        let row_id = self.id("row", content.title);
        let (_, inside) = self.row(row_id, content);
        self.end_text(inside, value);
    }

    fn end_text(&mut self, inside: Rect, value: &str) {
        let width = inside.width * VALUE_SHARE;
        let place = Rect::new(inside.right() - width, inside.y, width, inside.height);
        let style = rtk::TextStyle {
            color: self.style.palette.dim_text,
            ..self.style.text().align(Align::End)
        };
        self.ui.text.draw(self.ui.canvas, value, place, style);
    }

    /// Draws a row that leads to more choices and returns whether it was used.
    pub fn choice(&mut self, content: RowContent, value: &str) -> bool {
        let row = self.rows.next().unwrap_or_default();
        let id = self.id("choice", content.title);
        let control = self.ui.control(id, row);
        let color = self.style.control_color(control, rtk::Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, GAP, color);
        self.style.focus_ring(self.ui, control, row, GAP);
        let row_id = self.id("row", content.title);
        let (_, inside) = list_row(self.ui, self.style, row_id, row, content);
        let arrow = Rect::new(inside.right() - MARK_SIZE, inside.y, MARK_SIZE, inside.height);
        self.style
            .symbol(self.ui, "go-next-symbolic", arrow, self.style.palette.dim_text);
        let (text, _) = inside.split_left(inside.width - MARK_SIZE - GAP);
        self.end_text(text, value);
        control.is_clicked
    }

    /// Draws a row that is one of several choices and returns whether it was picked.
    pub fn option(&mut self, content: RowContent, is_chosen: bool) -> bool {
        let row = self.rows.next().unwrap_or_default();
        let option_id = self.id("option", content.title);
        let control = self.ui.control(option_id, row);
        let color = self.style.control_color(control, rtk::Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, GAP, color);
        self.style.focus_ring(self.ui, control, row, GAP);
        let row_id = self.id("row", content.title);
        let (_, inside) = list_row(self.ui, self.style, row_id, row, content);
        if is_chosen {
            let mark = Rect::new(inside.right() - MARK_SIZE, inside.y, MARK_SIZE, inside.height);
            self.style
                .symbol(self.ui, "object-select-symbolic", mark, self.style.palette.text);
        }
        control.is_clicked && !is_chosen
    }

    /// Draws a row with buttons at its end and returns which one was used.
    pub fn buttons(&mut self, name: &str, content: RowContent, buttons: &[RowButton]) -> Option<usize> {
        let row = self.rows.next().unwrap_or_default();
        let mut end = row.right() - GAP;
        let mut used = None;
        for (index, wanted) in buttons.iter().enumerate().rev() {
            let center_y = row.center().y;
            let size = Size::new(wanted.width, BUTTON_HEIGHT);
            let place = Rect::new(end - size.width, center_y - size.height / 2.0, size.width, size.height);
            end = place.x - GAP / 2.0;
            let id = Id::new(("row button", name, index));
            if button(self.ui, self.style, id, place, wanted.label, wanted.kind).is_clicked {
                used = Some(index);
            }
        }
        let text = Rect::new(row.x, row.y, end - row.x, row.height);
        list_row(self.ui, self.style, Id::new(("row", name)), text, content);
        used
    }
}
