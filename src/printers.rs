//! The printers of the computer, which the programs of CUPS know and change.

use std::{
    io::{self, Write},
    process::{Command, Output, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::Duration,
};

use rtk::window::Waker;
use tracing::warn;

/// How often the printers are looked at while their page is open.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// How long printers in the network have time to answer.
const SEARCH_SECONDS: &str = "10";
/// Where printers without a driver of their own take documents.
const USUAL_PATH: &str = "/ipp/print";
/// What the service adds to the model of printers without a driver of their own.
const SELF_DESCRIBED: &str = " - IPP Everywhere";
const SCHEMES: [&str; 8] = ["ipp", "ipps", "dnssd", "socket", "lpd", "usb", "http", "https"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PrinterStatus {
    #[default]
    Ready,
    Printing,
    /// With the reason, if there is one.
    Stopped(String),
}

/// A document that waits for a printer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The printer with a number, such as `Office-12`.
    pub id: String,
    pub owner: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Printer {
    /// What programs call it.
    pub name: String,
    /// What people call it.
    pub title: String,
    pub model: String,
    pub location: String,
    pub address: String,
    pub status: PrinterStatus,
    pub is_default: bool,
    pub jobs: Vec<Job>,
}

/// A printer that can be added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundPrinter {
    pub address: String,
    pub title: String,
    pub model: String,
    pub location: String,
    /// What the printer says about itself, which helps to find a driver.
    pub device: String,
}

/// What is known, where no list means that the printing service does not run.
pub type KnownPrinters = Option<Vec<Printer>>;

#[derive(Debug)]
pub enum PrinterRequest {
    UseByDefault(String),
    Resume(String),
    CancelJob(String),
    Remove(String),
    Add(FoundPrinter),
    /// Prints a PDF on the printer.
    TestPage(String, Vec<u8>),
}

enum Report {
    Known(KnownPrinters),
    Found(Vec<FoundPrinter>),
    Problem(String),
    Finished,
}

/// Returns the reason in the output of a program without the name of the program.
fn reason(program: &str, output: &Output) -> String {
    let text = String::from_utf8_lossy(&output.stderr);
    let last = text.lines().rev().map(str::trim).find(|line| !line.is_empty());
    let last = last.unwrap_or("the program gave no reason");
    let own_name = format!("{program}: ");
    last.strip_prefix(&own_name).unwrap_or(last).to_owned()
}

/// Runs a program of CUPS and returns what it says, or why it failed.
fn run(program: &str, arguments: &[&str], input: &[u8]) -> Result<String, String> {
    let work = || -> io::Result<Output> {
        let mut child = Command::new(program)
            .args(arguments)
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let written = child.stdin.take().map_or(Ok(()), |mut pipe| pipe.write_all(input));
        let output = child.wait_with_output()?;
        // A program that ends early tells its reason instead of reading on.
        match written {
            Err(error) if output.status.success() => Err(error),
            _ => Ok(output),
        }
    };
    let output = work().map_err(|error| format!("{program} cannot be used: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(reason(program, &output))
    }
}

/// Reads a line such as `printer Office is idle.  enabled since …` with the lines that belong to it.
fn read_printer(block: &str) -> Option<Printer> {
    let mut lines = block.lines();
    let (name, state) = lines.next()?.split_once(' ')?;
    let details: Vec<&str> = lines.map(str::trim).collect();
    let detail = |key: &str| {
        let value = details.iter().find_map(|line| line.strip_prefix(key));
        value.unwrap_or_default().trim().to_owned()
    };
    let status = if state.starts_with("disabled") {
        let reason = details
            .first()
            .filter(|line| !line.ends_with(':') && !line.contains(": "));
        let reason = reason.filter(|reason| !matches!(**reason, "Paused" | "reason unknown"));
        PrinterStatus::Stopped(reason.map(|reason| (*reason).to_owned()).unwrap_or_default())
    } else if state.starts_with("now printing") {
        PrinterStatus::Printing
    } else {
        PrinterStatus::Ready
    };
    let title = Some(detail("Description:")).filter(|title| !title.is_empty());
    Some(Printer {
        name: name.to_owned(),
        title: title.unwrap_or_else(|| name.to_owned()),
        location: detail("Location:"),
        status,
        ..Printer::default()
    })
}

fn read_printers(listing: &str) -> Vec<Printer> {
    let mut blocks: Vec<String> = Vec::new();
    for line in listing.lines() {
        match (line.strip_prefix("printer "), blocks.last_mut()) {
            (Some(first), _) => blocks.push(first.to_owned()),
            (None, Some(block)) => {
                block.push('\n');
                block.push_str(line);
            }
            (None, None) => {}
        }
    }
    blocks.iter().filter_map(|block| read_printer(block)).collect()
}

/// Reads a line such as `Office-12  ada  1024  Thu Jan 1 12:00:00 2026`.
fn read_job(line: &str) -> Option<Job> {
    let mut words = line.split_whitespace();
    Some(Job {
        id: words.next()?.to_owned(),
        owner: words.next()?.to_owned(),
        size_bytes: words.next()?.parse().ok()?,
    })
}

/// Returns a value such as the one of `printer-make-and-model='Laser 5'` from a list of options.
fn option<'a>(options: &'a str, key: &str) -> Option<&'a str> {
    let start = options.find(&format!("{key}="))? + key.len() + 1;
    let value = &options[start..];
    match value.strip_prefix('\'') {
        Some(quoted) => quoted.split('\'').next(),
        None => value.split_whitespace().next(),
    }
}

/// Asks for everything about the printers.
fn read_known() -> KnownPrinters {
    let say = |arguments: &[&str]| run("lpstat", arguments, &[]).unwrap_or_default();
    if !say(&["-r"]).starts_with("scheduler is running") {
        return None;
    }
    // Without any printer this fails, which is no problem.
    let mut printers = read_printers(&say(&["-l", "-p"]));
    let addresses = say(&["-v"]);
    let default = say(&["-d"]);
    let default = default.trim().strip_prefix("system default destination: ");
    let jobs: Vec<Job> = say(&["-o"]).lines().filter_map(read_job).collect();
    for printer in &mut printers {
        let start = format!("device for {}: ", printer.name);
        let address = addresses.lines().find_map(|line| line.strip_prefix(&start));
        printer.address = address.unwrap_or_default().to_owned();
        printer.is_default = default == Some(printer.name.as_str());
        let own = |job: &&Job| job.id.rsplit_once('-').is_some_and(|(name, _)| name == printer.name);
        printer.jobs = jobs.iter().filter(own).cloned().collect();
        let options = run("lpoptions", &["-p", &printer.name], &[]).unwrap_or_default();
        let model = option(&options, "printer-make-and-model").unwrap_or_default();
        printer.model = model.trim_end_matches(SELF_DESCRIBED).to_owned();
    }
    Some(printers)
}

/// Reads the printers that `lpinfo` found, without the ways to connect that have no printer.
fn read_found(listing: &str) -> Vec<FoundPrinter> {
    let mut found: Vec<FoundPrinter> = Vec::new();
    for line in listing.lines() {
        let line = line.trim();
        let line = match line.strip_prefix("Device: ") {
            Some(first) => {
                found.push(FoundPrinter::default());
                first
            }
            None => line,
        };
        let (Some(printer), Some((key, value))) = (found.last_mut(), line.split_once(" = ")) else {
            continue;
        };
        let value = value.trim().to_owned();
        match key {
            "uri" => printer.address = value,
            "info" => printer.title = value,
            "make-and-model" => printer.model = value,
            "location" => printer.location = value,
            "device-id" => printer.device = value,
            _ => {}
        }
    }
    found.retain(|printer| printer.address.contains("://") && printer.title != "Unknown");
    found
}

/// Returns the address in full, where a name or number alone means a printer in the network.
pub fn full_address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let is_plain = !typed.is_empty() && !typed.starts_with('-') && !typed.contains(char::is_whitespace);
    if !is_plain {
        return None;
    }
    match typed.split_once("://") {
        Some((scheme, rest)) => {
            let is_known = SCHEMES.contains(&scheme.to_ascii_lowercase().as_str());
            (is_known && !rest.is_empty()).then(|| typed.to_owned())
        }
        None if typed.contains('/') => Some(format!("ipp://{typed}")),
        None => Some(format!("ipp://{typed}{USUAL_PATH}")),
    }
}

/// Returns a name that programs accept and that no other printer has.
fn free_name(title: &str, used: &[Printer]) -> String {
    let letter = |letter: char| if letter.is_ascii_alphanumeric() { letter } else { '_' };
    let plain: String = title.chars().map(letter).collect();
    let plain = Some(plain.trim_matches('_')).filter(|name| !name.is_empty());
    let plain = plain.unwrap_or("Printer").to_owned();
    let is_free = |name: &String| !used.iter().any(|printer| printer.name.eq_ignore_ascii_case(name));
    let numbered = (2..).map(|number| format!("{plain}_{number}"));
    std::iter::once(plain.clone())
        .chain(numbered)
        .find(is_free)
        .unwrap_or(plain)
}

/// Finds how the computer talks to a printer, where modern ones describe themselves.
fn driver_for(printer: &FoundPrinter) -> Result<String, String> {
    const DESCRIBES_ITSELF: [&str; 4] = ["ipp://", "ipps://", "dnssd://", "http"];
    let is_modern = DESCRIBES_ITSELF.iter().any(|start| printer.address.starts_with(start));
    if is_modern && !printer.address.contains("_pdl-datastream") && !printer.address.contains("_printer.") {
        return Ok("everywhere".to_owned());
    }
    let (kind, wanted) = if printer.device.is_empty() {
        ("--make-and-model", printer.model.as_str())
    } else {
        ("--device-id", printer.device.as_str())
    };
    let drivers = if wanted.is_empty() {
        String::new()
    } else {
        run("lpinfo", &[kind, wanted, "-m"], &[]).unwrap_or_default()
    };
    let first = drivers.lines().find_map(|line| line.split_whitespace().next());
    first
        .map(str::to_owned)
        .ok_or_else(|| "No driver for this printer is installed.".to_owned())
}

fn add(printer: &FoundPrinter) -> Result<(), String> {
    let driver = driver_for(printer)?;
    let name = free_name(&printer.title, &read_known().unwrap_or_default());
    let mut arguments = vec!["-p", &name, "-v", &printer.address, "-m", &driver, "-D", &printer.title];
    if !printer.location.is_empty() {
        arguments.extend(["-L", &printer.location]);
    }
    // The printer takes documents only after this option at the end.
    arguments.push("-E");
    run("lpadmin", &arguments, &[])?;
    if printer.model.is_empty() {
        call_by_model(&name)?;
    }
    Ok(())
}

/// Calls a printer, of which only the address was known before, by what it told about itself.
fn call_by_model(name: &str) -> Result<(), String> {
    let known = read_known().unwrap_or_default();
    let model = known
        .iter()
        .find(|printer| printer.name == name)
        .map(|printer| &printer.model);
    match model.filter(|model| !model.is_empty()) {
        Some(model) => run("lpadmin", &["-p", name, "-D", model], &[]).map(|_| ()),
        None => Ok(()),
    }
}

fn apply(request: &PrinterRequest) -> Result<(), String> {
    let done = match request {
        PrinterRequest::UseByDefault(name) => run("lpadmin", &["-d", name], &[]),
        PrinterRequest::Resume(name) => run("cupsenable", &[name], &[]).and_then(|_| run("cupsaccept", &[name], &[])),
        PrinterRequest::CancelJob(id) => run("cancel", &[id], &[]),
        PrinterRequest::Remove(name) => run("lpadmin", &["-x", name], &[]),
        PrinterRequest::TestPage(name, page) => run("lp", &["-d", name, "-t", "Test Page"], page),
        PrinterRequest::Add(printer) => return add(printer),
    };
    done.map(|_| ())
}

/// Carries out requests and tells what changed until the page is closed.
fn work(requests: &Receiver<PrinterRequest>, reports: &Sender<Report>, waker: &Waker) {
    let mut last = None;
    loop {
        let known = read_known();
        if last.as_ref() != Some(&known) {
            if reports.send(Report::Known(known.clone())).is_err() {
                return;
            }
            waker.wake();
            last = Some(known);
        }
        match requests.recv_timeout(LOOK_AGAIN) {
            Ok(request) => {
                let result = apply(&request);
                let problem = result.err().map(Report::Problem);
                let told = problem.into_iter().chain([Report::Finished]);
                if told.map(|report| reports.send(report)).any(|sent| sent.is_err()) {
                    return;
                }
                waker.wake();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Follows the printers as long as somebody looks at them.
pub struct Printers {
    waker: Waker,
    known: KnownPrinters,
    /// Whether the first look is over.
    is_read: bool,
    found: Vec<FoundPrinter>,
    is_searching: bool,
    problem: Option<String>,
    waiting: usize,
    /// Whether a new printer is set up, which takes a while.
    is_adding: bool,
    requests: Sender<PrinterRequest>,
    reports: Receiver<Report>,
    reporter: Sender<Report>,
}

impl Printers {
    pub fn start(waker: Waker) -> Self {
        let (requests, received) = channel();
        let (reporter, reports) = channel();
        let (sender, wake) = (reporter.clone(), waker.clone());
        let started = thread::Builder::new()
            .name("printers".to_owned())
            .spawn(move || work(&received, &sender, &wake));
        Self {
            waker,
            known: None,
            is_read: false,
            found: Vec::new(),
            is_searching: false,
            problem: started
                .err()
                .map(|error| format!("The printers cannot be read: {error}")),
            waiting: 0,
            is_adding: false,
            requests,
            reports,
            reporter,
        }
    }

    /// Takes in all changes and returns why something did not work.
    pub fn refresh(&mut self) -> Option<String> {
        while let Ok(report) = self.reports.try_recv() {
            match report {
                Report::Known(known) => {
                    self.known = known;
                    self.is_read = true;
                }
                Report::Found(found) => {
                    self.found = found;
                    self.is_searching = false;
                }
                Report::Problem(problem) => self.problem = Some(problem),
                Report::Finished => {
                    self.waiting = self.waiting.saturating_sub(1);
                    self.is_adding &= self.waiting > 0;
                }
            }
        }
        self.problem.take()
    }

    pub fn known(&self) -> &KnownPrinters {
        &self.known
    }

    pub fn is_read(&self) -> bool {
        self.is_read
    }

    /// Returns the printers that the search found and that are not added yet.
    pub fn found(&self) -> Vec<FoundPrinter> {
        let is_new = |found: &&FoundPrinter| {
            let mut known = self.known.iter().flatten();
            !known.any(|printer| printer.address == found.address)
        };
        self.found.iter().filter(is_new).cloned().collect()
    }

    pub fn is_searching(&self) -> bool {
        self.is_searching
    }

    pub fn is_busy(&self) -> bool {
        self.waiting > 0
    }

    pub fn is_adding(&self) -> bool {
        self.is_adding
    }

    pub fn request(&mut self, request: PrinterRequest) {
        self.is_adding |= matches!(request, PrinterRequest::Add(_));
        if self.requests.send(request).is_ok() {
            self.waiting += 1;
        }
    }

    /// Looks for printers in the network and at the ports of the computer.
    pub fn search(&mut self) {
        if self.is_searching {
            return;
        }
        let (reporter, waker) = (self.reporter.clone(), self.waker.clone());
        let started = thread::Builder::new().name("printer-search".to_owned()).spawn(move || {
            let found = run("lpinfo", &["--timeout", SEARCH_SECONDS, "-l", "-v"], &[]);
            let found = found.unwrap_or_else(|problem| {
                warn!(%problem, "Printers cannot be looked for");
                String::new()
            });
            // The page may be closed before the search is over.
            if reporter.send(Report::Found(read_found(&found))).is_ok() {
                waker.wake();
            }
        });
        match started {
            Ok(_) => self.is_searching = true,
            Err(error) => self.problem = Some(format!("Printers cannot be looked for: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "printer Office is idle.  enabled since Thu Jan  1 12:00:00 2026\n\
        \tForm mounted:\n\tContent types: any\n\tDescription: Office Printer\n\tAlerts: none\n\tLocation: 2nd floor\n\
        printer Old disabled since Thu Jan  1 12:00:00 2026 -\n\tOut of paper\n\tForm mounted:\n\tDescription: \n\
        printer Busy now printing Busy-7.  enabled since Thu Jan  1 12:00:00 2026\n\tDescription: Busy\n";

    #[test]
    fn printers_have_names_places_and_states() {
        let printers = read_printers(LISTING);
        let titles: Vec<&str> = printers.iter().map(|printer| printer.title.as_str()).collect();
        assert_eq!(titles, ["Office Printer", "Old", "Busy"]);
        assert_eq!(printers[0].location, "2nd floor");
        assert_eq!(printers[0].status, PrinterStatus::Ready);
        assert_eq!(printers[1].status, PrinterStatus::Stopped("Out of paper".to_owned()));
        assert_eq!(printers[2].status, PrinterStatus::Printing);
    }

    #[test]
    fn jobs_and_options_are_read() {
        let job = read_job("Office-12   ada   1024   Thu Jan  1 12:00:00 2026").expect("the line is a job");
        assert_eq!(
            (job.id.as_str(), job.owner.as_str(), job.size_bytes),
            ("Office-12", "ada", 1024)
        );
        assert_eq!(read_job(""), None);
        let options = "copies=1 printer-make-and-model='Laser 5 Plus' printer-state=3";
        assert_eq!(option(options, "printer-make-and-model"), Some("Laser 5 Plus"));
        assert_eq!(option(options, "printer-state"), Some("3"));
        assert_eq!(option(options, "printer-location"), None);
    }

    #[test]
    fn only_devices_with_an_address_are_found() {
        let listing = "Device: uri = socket\n        class = network\n        info = AppSocket/HP JetDirect\n\
            Device: uri = ipp://Laser._ipp._tcp.local/\n        class = network\n        info = Laser\n        \
            make-and-model = Laser 5\n        device-id = MFG:A;MDL:5;\n        location = Hall\n";
        let found = read_found(listing);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].address, "ipp://Laser._ipp._tcp.local/");
        assert_eq!((found[0].title.as_str(), found[0].location.as_str()), ("Laser", "Hall"));
        assert_eq!(driver_for(&found[0]).as_deref(), Ok("everywhere"));
    }

    #[test]
    fn typed_addresses_are_completed_and_strange_ones_refused() {
        assert_eq!(full_address(" 10.0.0.5 ").as_deref(), Some("ipp://10.0.0.5/ipp/print"));
        assert_eq!(
            full_address("printer.local:631/ipp").as_deref(),
            Some("ipp://printer.local:631/ipp")
        );
        assert_eq!(
            full_address("socket://10.0.0.5:9100").as_deref(),
            Some("socket://10.0.0.5:9100")
        );
        for wrong in ["", "-x", "file:///dev/null", "a b", "ipp://"] {
            assert_eq!(full_address(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_new_printer_gets_a_name_of_its_own() {
        let used = |name: &str| Printer {
            name: name.to_owned(),
            ..Printer::default()
        };
        assert_eq!(free_name("HP Laser (Büro)", &[]), "HP_Laser__B_ro");
        assert_eq!(free_name("Laser", &[used("laser"), used("Laser_2")]), "Laser_3");
        assert_eq!(free_name("***", &[]), "Printer");
    }

    #[test]
    fn a_failed_program_gives_its_reason() {
        let failed = run("sh", &["-c", "echo 'sh: Not allowed' >&2; exit 1"], &[]);
        assert_eq!(failed, Err("Not allowed".to_owned()));
        assert_eq!(run("cat", &[], b"text").as_deref(), Ok("text"));
    }
}
