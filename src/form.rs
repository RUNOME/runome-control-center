//! A question with several lines to fill in.

use rlibadwaita::widgets::{ButtonKind, FieldEvent, Style, TextField, button};
use rtk::{
    Align, Color, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

const WIDTH: f32 = 460.0;
const LABEL_WIDTH: f32 = 130.0;
const PADDING: f32 = 24.0;
const RADIUS: f32 = 15.0;
const LINE_HEIGHT: f32 = 34.0;
const GAP: f32 = 12.0;
const SHADE_OPACITY: f32 = 0.45;
const BODY_LINES: usize = 4;

enum Content {
    Text {
        field: TextField,
        hint: String,
    },
    /// Answers that a click goes through.
    Choice {
        answers: Vec<&'static str>,
        chosen: usize,
    },
}

struct Line {
    label: &'static str,
    content: Content,
    is_shown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormEvent {
    Confirmed,
    Cancelled,
}

pub struct Form {
    title: String,
    body: String,
    confirm: &'static str,
    lines: Vec<Line>,
    is_new: bool,
}

impl Form {
    pub fn new(title: impl Into<String>, body: impl Into<String>, confirm: &'static str) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            confirm,
            lines: Vec::new(),
            is_new: true,
        }
    }

    fn line(mut self, label: &'static str, content: Content) -> Self {
        self.lines.push(Line {
            label,
            content,
            is_shown: true,
        });
        self
    }

    pub fn text(self, label: &'static str, text: &str, hint: impl Into<String>) -> Self {
        let field = TextField::new(text);
        self.line(
            label,
            Content::Text {
                field,
                hint: hint.into(),
            },
        )
    }

    /// Adds a line whose letters nobody can read.
    pub fn secret(self, label: &'static str) -> Self {
        let field = TextField::secret();
        let hint = String::new();
        self.line(label, Content::Text { field, hint })
    }

    pub fn choice(self, label: &'static str, answers: &[&'static str], chosen: usize) -> Self {
        let answers = answers.to_vec();
        self.line(label, Content::Choice { answers, chosen })
    }

    fn find(&self, label: &str) -> Option<&Content> {
        let line = self.lines.iter().find(|line| line.label == label);
        line.map(|line| &line.content)
    }

    /// Returns what the user typed into a line.
    pub fn typed(&self, label: &str) -> &str {
        match self.find(label) {
            Some(Content::Text { field, .. }) => field.text(),
            _ => "",
        }
    }

    /// Returns the answer in use, counted from zero.
    pub fn chosen(&self, label: &str) -> usize {
        match self.find(label) {
            Some(Content::Choice { chosen, .. }) => *chosen,
            _ => 0,
        }
    }

    /// Shows a line only while it matters.
    pub fn show_line(&mut self, label: &str, is_shown: bool) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.label == label) {
            line.is_shown = is_shown;
        }
    }

    /// Draws the form last, over everything else, with what is still wrong in it.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, problem: Option<&str>) -> Option<FormEvent> {
        let area = ui.area;
        ui.canvas.fill(area, Color::BLACK.with_opacity(SHADE_OPACITY));
        let width = WIDTH.min(area.width - PADDING * 2.0);
        let body_width = width - PADDING * 2.0;
        let body_style = style.text().align(Align::Center);
        let body_height = ui.text.paragraph_height(&self.body, body_style, body_width, BODY_LINES);
        let line_count = self.lines.iter().filter(|line| line.is_shown).count() as f32;
        // The title, the problem and the buttons take one line each.
        let height = PADDING * 2.0 + (LINE_HEIGHT + GAP) * (line_count + 3.0) - GAP + body_height + GAP;
        let rect = Rect::centered_at(area.center(), Size::new(width, height));
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        ui.describe_more(Id::new("form"), rect, PartKind::Dialog, &self.title, &self.body);
        ui.describe_text(rect, PartKind::Message, problem.unwrap_or_default());
        let (title, rest) = rect.inset(PADDING).split_top(LINE_HEIGHT);
        let title_style = style.title().align(Align::Center);
        ui.text.draw(ui.canvas, &self.title, title, title_style);
        let (body, rest) = rest.split_top(body_height + GAP);
        ui.text
            .draw_paragraph(ui.canvas, &self.body, body, body_style, BODY_LINES);
        let (_, mut rest) = rest.split_top(GAP);
        let mut is_submitted = false;
        let mut is_dismissed = false;
        for (index, line) in self.lines.iter_mut().enumerate().filter(|(_, line)| line.is_shown) {
            let (row, below) = rest.split_top(LINE_HEIGHT);
            (_, rest) = below.split_top(GAP);
            let (label, place) = row.split_left(LABEL_WIDTH);
            ui.text.draw(ui.canvas, line.label, label, style.text());
            let id = Id::new(("form", index));
            if std::mem::take(&mut self.is_new) {
                ui.focus(id);
            }
            match &mut line.content {
                Content::Text { field, hint } => {
                    ui.name_next(line.label);
                    let event = field.show(ui, style, id, place, hint);
                    if event == Some(FieldEvent::Changed) {
                        // What is still wrong was found before this letter.
                        ui.refresh();
                    }
                    is_submitted |= event == Some(FieldEvent::Submitted);
                    is_dismissed |= event == Some(FieldEvent::Dismissed);
                }
                Content::Choice { answers, chosen } => {
                    ui.name_next(&format!("{} {}", line.label, answers[*chosen]));
                    if button(ui, style, id, place, answers[*chosen], ButtonKind::Normal).is_clicked {
                        *chosen = (*chosen + 1) % answers.len();
                        ui.refresh();
                    }
                }
            }
        }
        let (note, rest) = rest.split_top(LINE_HEIGHT);
        let note_style = style.small().align(Align::Center);
        ui.text.draw(ui.canvas, problem.unwrap_or_default(), note, note_style);
        let (_, rest) = rest.split_top(GAP);
        let (buttons, _) = rest.split_top(LINE_HEIGHT);
        let (left, right) = buttons.split_left((buttons.width - GAP) / 2.0);
        let (_, right) = right.split_left(GAP);
        let cancel = Id::new("form-cancel");
        let cancel = button(ui, style, cancel, left, "Cancel", ButtonKind::Normal);
        let kind = if problem.is_none() {
            ButtonKind::Suggested
        } else {
            ButtonKind::Normal
        };
        let confirm = button(ui, style, Id::new("form-confirm"), right, self.confirm, kind);
        if cancel.is_clicked || is_dismissed || ui.shortcut(Modifiers::NONE, Keysym::Escape) {
            return Some(FormEvent::Cancelled);
        }
        // Enter works without a field too, for which no control may have used it.
        let is_entered = [Keysym::Return, Keysym::KP_Enter]
            .into_iter()
            .any(|key| ui.shortcut(Modifiers::NONE, key));
        let is_wanted = confirm.is_clicked || is_submitted || is_entered;
        (is_wanted && problem.is_none()).then_some(FormEvent::Confirmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_found_by_their_label() {
        let mut form = Form::new("Title", "", "OK")
            .text("Name", "Ada", "")
            .choice("Kind", &["One", "Two"], 1);
        assert_eq!((form.typed("Name"), form.chosen("Kind")), ("Ada", 1));
        assert_eq!((form.typed("Kind"), form.typed("Gone")), ("", ""));
        form.show_line("Kind", false);
        assert!(!form.lines[1].is_shown);
    }
}
