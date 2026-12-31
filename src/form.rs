//! A question with several lines to fill in.

use rlibadwaita::widgets::{
    ButtonKind, Chooser, ChooserEvent, Dialog, DialogBar, DialogEvent, Page, RowContent, Style, TextField,
};
use rtk::window::Ui;

enum Content {
    Text {
        field: TextField,
        /// What a typed text can look like.
        example: String,
    },
    Choice {
        answers: Vec<&'static str>,
        chosen: usize,
    },
    Switch(bool),
    /// Something the user can only read.
    Fact(String),
}

struct Line {
    label: &'static str,
    content: Content,
    is_shown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormEvent {
    Confirmed,
    /// The user wants to delete what the form is about.
    Removed,
    /// The user wants to give it to somebody else.
    Shared,
    Cancelled,
}

pub struct Form {
    title: String,
    body: String,
    confirm: &'static str,
    lines: Vec<Line>,
    /// The text of the button that deletes what the form is about.
    remove: Option<&'static str>,
    /// The text of the button that gives it to somebody else.
    share: Option<&'static str>,
    dialog: Dialog,
    /// The line whose answers are listed now.
    open: Option<(usize, Chooser)>,
    is_new: bool,
}

impl Form {
    pub fn new(title: impl Into<String>, body: impl Into<String>, confirm: &'static str) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            confirm,
            lines: Vec::new(),
            remove: None,
            share: None,
            dialog: Dialog::default(),
            open: None,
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

    pub fn text(self, label: &'static str, text: &str, example: impl Into<String>) -> Self {
        let field = TextField::new(text);
        let example = example.into();
        self.line(label, Content::Text { field, example })
    }

    /// Adds a line whose letters nobody can read.
    pub fn secret(self, label: &'static str) -> Self {
        let field = TextField::secret();
        let example = String::new();
        self.line(label, Content::Text { field, example })
    }

    pub fn choice(self, label: &'static str, answers: &[&'static str], chosen: usize) -> Self {
        let answers = answers.to_vec();
        self.line(label, Content::Choice { answers, chosen })
    }

    pub fn switch(self, label: &'static str, is_on: bool) -> Self {
        self.line(label, Content::Switch(is_on))
    }

    pub fn fact(self, label: &'static str, text: impl Into<String>) -> Self {
        self.line(label, Content::Fact(text.into()))
    }

    pub fn with_removal(self, label: &'static str) -> Self {
        Self {
            remove: Some(label),
            ..self
        }
    }

    pub fn with_sharing(self, label: &'static str) -> Self {
        Self {
            share: Some(label),
            ..self
        }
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

    pub fn is_on(&self, label: &str) -> bool {
        matches!(self.find(label), Some(Content::Switch(true)))
    }

    /// Shows a line only while it matters.
    pub fn show_line(&mut self, label: &str, is_shown: bool) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.label == label) {
            line.is_shown = is_shown;
        }
    }

    /// Draws the form last, over everything else, with what is still wrong in it.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, problem: Option<&str>) -> Option<FormEvent> {
        let Self {
            title,
            body,
            confirm,
            lines,
            remove,
            share,
            dialog,
            open,
            is_new,
        } = self;
        let bar = DialogBar {
            title,
            accept: confirm,
            kind: ButtonKind::Suggested,
            is_ready: problem.is_none(),
        };
        let mut other = None;
        let (wanted, event) = ui.covered(open.is_some(), |ui| {
            dialog.show(ui, style, bar, |page| {
                if !body.is_empty() {
                    page.explanation(body);
                }
                if std::mem::take(is_new) {
                    page.focus_next();
                }
                let wanted = show_lines(page, lines, problem);
                let buttons = [
                    (*share, ButtonKind::Normal, FormEvent::Shared),
                    (*remove, ButtonKind::Destructive, FormEvent::Removed),
                ];
                for (label, kind, event) in buttons {
                    if let Some(label) = label {
                        page.group("", 1);
                        other = page.button_row(label, kind).then_some(event).or(other);
                    }
                }
                wanted
            })
        });
        if let Some(line) = wanted
            && let Content::Choice { answers, chosen } = &lines[line].content
        {
            let names = answers.iter().map(|answer| (*answer).to_owned()).collect();
            let chooser = Chooser::new(lines[line].label, names, Some(*chosen)).at_control(ui);
            *open = Some((line, chooser));
            ui.refresh();
        }
        if let Some((line, chooser)) = open
            && let Some(event) = chooser.show(ui, style)
        {
            if let (ChooserEvent::Chosen(position), Content::Choice { chosen, .. }) = (event, &mut lines[*line].content)
            {
                *chosen = position;
            }
            *open = None;
            ui.refresh();
            return None;
        }
        if other.is_some() {
            return other;
        }
        event.map(|event| match event {
            DialogEvent::Accepted => FormEvent::Confirmed,
            DialogEvent::Cancelled => FormEvent::Cancelled,
        })
    }
}

fn named(title: &str) -> RowContent<'_> {
    RowContent {
        title,
        ..RowContent::default()
    }
}

/// Draws the lines that matter now and returns the one whose answers the user wants to see.
fn show_lines(page: &mut Page, lines: &mut [Line], problem: Option<&str>) -> Option<usize> {
    let mut wanted = None;
    let count = lines.iter().filter(|line| line.is_shown).count();
    if count > 0 {
        page.group("", count);
    }
    for (index, line) in lines.iter_mut().enumerate().filter(|(_, line)| line.is_shown) {
        match &mut line.content {
            Content::Text { field, example } => {
                let label = if example.is_empty() {
                    line.label.to_owned()
                } else {
                    format!("{}, such as {example}", line.label)
                };
                page.entry(&label, field);
            }
            Content::Fact(text) => page.value(named(line.label), text),
            Content::Switch(is_on) => *is_on ^= page.switch(named(line.label), *is_on),
            Content::Choice { answers, chosen } => {
                if page.drop_down(named(line.label), answers[*chosen]) {
                    wanted = Some(index);
                }
            }
        }
    }
    // An untouched form is not wrong yet, so what is missing is only said.
    page.note(problem.unwrap_or_default());
    wanted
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
