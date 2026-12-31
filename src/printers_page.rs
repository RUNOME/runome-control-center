//! The page for printers and the documents that wait for them.

use rlibadwaita::widgets::{
    ButtonKind, Dialog, FieldEvent, Page, RowButton, RowContent, SheetBar, SheetEvent, SheetRoom, Style, TextField,
};
use rtk::{
    Color, Rect, Size, TextEngine, TextStyle,
    print::{Paper, PrintJob, PrintLine},
    window::Ui,
};

use crate::{
    app::Ask,
    printers::{FoundPrinter, Job, Printer, PrinterRequest, PrinterStatus, Printers, full_address},
};

const BUTTON_WIDTH: f32 = 92.0;
const PRINTER_SYMBOL: &str = "printer-symbolic";

fn button(label: &str, kind: ButtonKind) -> RowButton<'_> {
    RowButton {
        label,
        width: BUTTON_WIDTH,
        kind,
    }
}

/// Draws a page that shows whether letters, lines and colors come out right.
fn test_page(engine: &mut TextEngine, printer: &Printer) -> Result<Vec<u8>, String> {
    /// A sheet that is as narrow as A4 and as short as US Letter, so that it fits on both.
    const SHEET: Size = Size::new(595.0, 792.0);
    const MARGIN: f32 = 54.0;
    const FONT_SIZE: f32 = 12.0;
    const BAR_LETTERS: usize = 30;
    const COLORS: [(&str, u32); 6] = [
        ("Black", 0x00_00_00),
        ("Red", 0xc0_1c_28),
        ("Green", 0x26_a2_69),
        ("Blue", 0x1c_71_d8),
        ("Yellow", 0xc8_8b_00),
        ("Rust", 0xb7_41_0e),
    ];
    let plain = [
        "This page shows that the printer works.",
        "",
        &printer.title,
        &printer.model,
        &printer.location,
        "",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "abcdefghijklmnopqrstuvwxyz",
        "0123456789 .,;:!? ()[]{} +-*/= äöü éèê ñ ß €",
        "",
    ];
    let plain = plain.into_iter().map(|text| PrintLine {
        text: text.to_owned(),
        parts: Vec::new(),
    });
    let colored = COLORS.into_iter().map(|(name, color)| {
        let text = format!("{name} {}", "█".repeat(BAR_LETTERS));
        PrintLine {
            parts: vec![(0..text.len(), Color::from_rgb(color))],
            text,
        }
    });
    let lines: Vec<PrintLine> = plain.chain(colored).collect();
    engine.print(&PrintJob {
        title: "Test Page",
        paper: Paper {
            size: SHEET,
            inside: Rect::from_size(SHEET).inset(MARGIN),
        },
        style: TextStyle::new(FONT_SIZE, Color::BLACK).monospace(),
        tab_width: 1,
        has_line_numbers: false,
        lines: &lines,
        pages: None,
    })
}

/// Shows whether the printer works and returns whether it should go on.
fn show_status(page: &mut Page, printer: &Printer) -> bool {
    let status = |subtitle| RowContent {
        symbol: Some(PRINTER_SYMBOL),
        title: "Status",
        subtitle,
        ..RowContent::default()
    };
    match &printer.status {
        PrinterStatus::Ready => page.value(status(""), "Ready"),
        PrinterStatus::Printing => page.value(status(""), "Printing"),
        PrinterStatus::Stopped(reason) => {
            let text = if reason.is_empty() {
                "Stopped".to_owned()
            } else {
                format!("Stopped: {reason}")
            };
            let resume = button("Resume", ButtonKind::Normal);
            return page.buttons("resume", status(&text), &[resume]).is_some();
        }
    }
    false
}

/// Shows a waiting document and returns whether it should be dropped.
fn show_job(page: &mut Page, job: &Job) -> bool {
    const BYTES_PER_KILOBYTE: u64 = 1000;
    let number = job.id.rsplit('-').next().unwrap_or(&job.id);
    let title = format!("Document {number}");
    let size = job.size_bytes.div_ceil(BYTES_PER_KILOBYTE);
    let content = RowContent {
        title: &title,
        subtitle: &format!("From {}, {size} kB", job.owner),
        ..RowContent::default()
    };
    page.buttons(&job.id, content, &[button("Cancel", ButtonKind::Normal)])
        .is_some()
}

fn show_printer(page: &mut Page, printers: &mut Printers, printer: &Printer) -> Option<Ask> {
    const FIXED_ROWS: usize = 3;
    let details = [printer.model.as_str(), printer.location.as_str()];
    let is_news = |text: &&str| !text.is_empty() && *text != printer.title;
    let details: Vec<&str> = details.into_iter().filter(is_news).collect();
    let row_count = FIXED_ROWS + printer.jobs.len();
    if details.is_empty() {
        page.group(&printer.title, row_count);
    } else {
        page.explained_group(&printer.title, &details.join(", "), row_count);
    }
    let name = || printer.name.clone();
    let is_busy = printers.is_busy();
    if show_status(page, printer) && !is_busy {
        printers.request(PrinterRequest::Resume(name()));
    }
    for job in &printer.jobs {
        if show_job(page, job) && !is_busy {
            printers.request(PrinterRequest::CancelJob(job.id.clone()));
        }
    }
    let default = RowContent {
        title: "Use by Default",
        subtitle: "New documents go to this printer",
        ..RowContent::default()
    };
    if page.switch(default, printer.is_default) && !printer.is_default && !is_busy {
        printers.request(PrinterRequest::UseByDefault(name()));
    }
    let address = RowContent {
        title: "Address",
        subtitle: &printer.address,
        ..RowContent::default()
    };
    let buttons = [
        button("Test Page", ButtonKind::Normal),
        button("Remove…", ButtonKind::Destructive),
    ];
    match page.buttons("printer", address, &buttons) {
        Some(0) if !is_busy => match test_page(page.ui.text, printer) {
            Ok(sheet) => printers.request(PrinterRequest::TestPage(name(), sheet)),
            Err(problem) => return Some(Ask::Problem(problem)),
        },
        Some(1) => return Some(Ask::RemovePrinter(printer.clone())),
        _ => {}
    }
    None
}

pub fn show(page: &mut Page, printers: &mut Printers) -> Option<Ask> {
    if !printers.is_read() {
        page.message(PRINTER_SYMBOL, "Printers", "Looking for printers…");
        return None;
    }
    let Some(known) = printers.known().clone() else {
        let text = "The printing service does not run. It is part of the package cups.";
        page.message(PRINTER_SYMBOL, "No Printers", text);
        return None;
    };
    let mut ask = None;
    for printer in &known {
        ask = show_printer(page, printers, printer).or(ask);
    }
    page.group("", 1);
    let content = RowContent {
        symbol: Some(PRINTER_SYMBOL),
        title: "New Printer",
        subtitle: match (printers.is_adding(), known.is_empty()) {
            (true, _) => "The printer is being set up…",
            (false, true) => "No printer is set up yet",
            (false, false) => "In the network or at this computer",
        },
        ..RowContent::default()
    };
    if page
        .buttons("add", content, &[button("Add…", ButtonKind::Normal)])
        .is_some()
        && !printers.is_adding()
    {
        ask = Some(Ask::AddPrinter);
    }
    ask
}

/// The window that lists printers to add.
#[derive(Default)]
pub struct AddPrinterSheet {
    dialog: Dialog,
    address: TextField,
    /// Whether the typed address cannot be one.
    is_wrong: bool,
}

impl AddPrinterSheet {
    /// Draws the list last, over everything else, and returns whether the user is done with it.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, printers: &mut Printers) -> bool {
        let bar = SheetBar {
            title: "Add Printer",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let found = printers.found();
        let is_searching = printers.is_searching();
        let (address, is_wrong) = (&mut self.address, self.is_wrong);
        let ((chosen, is_typed), event) = self.dialog.show_sheet(ui, style, bar, |page| {
            let chosen = show_found(page, &found, is_searching);
            page.group("Other Printer", 2);
            let entered = page.entry("Address", address);
            let is_typed = page.button_row("Add", ButtonKind::Suggested) || entered == Some(FieldEvent::Submitted);
            if is_wrong {
                page.problem("This is not the address of a printer. Type a name such as printer.local or a number.");
            } else {
                page.note("The name or number of the printer in the network.");
            }
            (chosen, is_typed)
        });
        let typed = is_typed.then(|| full_address(self.address.text()));
        if let Some(None) = typed {
            self.is_wrong = true;
            ui.refresh();
        }
        let typed = typed.flatten().map(|address| FoundPrinter {
            title: self.address.text().trim().to_owned(),
            address,
            ..FoundPrinter::default()
        });
        let wanted = chosen.map(|index| found[index].clone()).or(typed);
        let is_done = wanted.is_some();
        if let Some(printer) = wanted {
            printers.request(PrinterRequest::Add(printer));
        }
        is_done || event == Some(SheetEvent::Closed)
    }
}

/// Lists the printers that answered and returns which one was chosen.
fn show_found(page: &mut Page, found: &[FoundPrinter], is_searching: bool) -> Option<usize> {
    if found.is_empty() {
        page.group("Found Printers", 1);
        page.nothing(if is_searching {
            "Looking for printers…"
        } else {
            "No printer answered"
        });
        return None;
    }
    page.group("Found Printers", found.len());
    let mut chosen = None;
    for (index, printer) in found.iter().enumerate() {
        let content = RowContent {
            symbol: Some(PRINTER_SYMBOL),
            title: &printer.title,
            subtitle: &printer.model,
            ..RowContent::default()
        };
        if page.choice(content, "Add") {
            chosen = Some(index);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_page_is_one_sheet() {
        let printer = Printer {
            title: "Office".to_owned(),
            ..Printer::default()
        };
        let sheet = test_page(&mut TextEngine::new(), &printer).expect("the page is drawn");
        assert!(sheet.starts_with(b"%PDF"));
    }
}
