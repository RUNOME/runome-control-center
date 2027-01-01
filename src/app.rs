//! The window with the list of pages, the chosen page and its questions.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::channel,
};

use rlibadwaita::{
    single_window::{SingleWindow, Wish},
    widgets::{
        About, AboutSheet, Answer, ButtonKind, Chooser, ChooserEvent, HeaderBar, Menu, MenuItem, Page, Question,
        RowContent, ScrollArea, ShortcutGroup, ShortcutSheet, Style, StyleWatch, Thumbnails,
    },
};
use rtk::{
    Color, Point, Rect, apps, recent,
    uri::path_from_uri,
    window::{App, Keysym, Modifiers, Request, Ui, Waker},
};
use runome_settings_daemon::client::{
    accounts::{AccountsRequest, OnlineAccount},
    bluetooth::{BluetoothDevice, BluetoothRequest},
    date_time::DateTimeRequest,
    files::{Answer as FileAnswer, FileQuestion, FileRequest, Filter, Wanted},
    pairing::PairingEvent,
    permissions::Permission,
    search::SearchProvider,
    tunnels::{Tunnel, TunnelRequest},
    users::{User, UsersRequest},
    wifi::{SavedNetwork, SharedLogin, WifiRequest},
};
use runome_settings_daemon::{settings::Background, shortcuts::Owner};

use crate::{
    BUS_NAME, SHOW_PAGE,
    about::Computer,
    accounts_page,
    appearance::{self, Backgrounds},
    apps_page::AppsPage,
    choice::{Choice, Installed},
    date_time,
    default_apps::{self, Candidate, DefaultApps, Role},
    devices,
    displays::{self, KeepQuestion, ScreenChoice},
    dock, file_history,
    form::{Form, FormEvent},
    forms::Asked,
    hardware::Pointers,
    keyboard, network_page,
    panel::Panel,
    places::{PlaceFinder, PlaceUse},
    pointers::{self, TestPlace},
    power, preferences,
    printers::{Printer, PrinterRequest, Printers},
    printers_page::{self, AddPrinterSheet},
    privacy,
    proxy::{self, Proxy},
    region::{Region, RegionChoice},
    remote_login_page::RemoteLoginPage,
    search_page,
    services::Services,
    share::ShareSheet,
    shortcuts::Recorder,
    sidebar::{Sidebar, SidebarEvent},
    users_page,
    wellbeing_page::WellbeingPage,
    wifi_page,
};

const NO_PICTURE: &str = "This file is not a picture that can be shown.";
const SIDEBAR_WIDTH: f32 = 240.0;
const PICTURES: &[Filter] = &[(
    "Pictures",
    &["*.png", "*.jpg", "*.jpeg", "*.webp", "*.PNG", "*.JPG", "*.JPEG"],
)];
const TUNNEL_FILES: &[Filter] = &[("WireGuard Settings", &["*.conf"]), ("All Files", &["*"])];

/// The keys as the user reads them.
const SHORTCUT_GROUPS: &[ShortcutGroup] = &[(
    "Settings",
    &[
        ("Search", "Ctrl+F"),
        ("Main Menu", "F10"),
        ("Next Page", "Ctrl+Page Down"),
        ("Previous Page", "Ctrl+Page Up"),
        ("Back", "Alt+Left"),
        ("Keyboard Shortcuts", "Ctrl+?"),
        ("Quit", "Ctrl+Q"),
    ],
)];

/// Says which menu is open, where there is only one.
#[derive(Clone, Copy, PartialEq, Eq)]
struct MainMenu;

#[derive(Clone, Copy)]
enum MenuAction {
    Shortcuts,
    About,
}

/// A dialog that only has to be closed.
enum Sheet {
    Shortcuts(ShortcutSheet),
    About(AboutSheet),
}

/// Shows a row for every page that is reached through another one.
pub fn show_children(page: &mut Page, parent: Panel) -> Option<Ask> {
    let children: Vec<Panel> = Panel::ALL
        .into_iter()
        .filter(|panel| panel.parent() == Some(parent))
        .collect();
    page.group("", children.len());
    let mut wanted = None;
    for child in children {
        let content = RowContent {
            symbol: Some(child.symbol()),
            title: child.title(),
            subtitle: child.summary(),
            ..RowContent::default()
        };
        if page.choice(content, "") {
            wanted = Some(Ask::Open(child));
        }
    }
    wanted
}

/// What a page needs from the user before it can go on.
pub enum Ask {
    Open(Panel),
    /// The ways to find a proxy.
    ProxyMode,
    /// The ways to add a private network.
    AddTunnel,
    Choose(Choice),
    Screen(ScreenChoice),
    /// The applications for a role, the usual one first.
    ChooseApp(Role, Vec<Candidate>),
    Permission(Permission),
    /// All time zones and the one in use.
    TimeZone(Vec<String>, String),
    /// A city for the menu of the clock.
    FindPlace(PlaceUse),
    Wallpaper,
    Form(Asked),
    /// Other keys for a shortcut.
    Shortcut(Owner),
    /// A device with this name is paired and may ask something.
    Pairing(String),
    UserPicture(User),
    RemoveUser(User),
    AddPrinter,
    RemovePrinter(Printer),
    /// One more folder in which files are looked for.
    SearchFolder,
    /// Another place for the results of an application.
    MoveSearchApp(String),
    Problem(String),
    SavedNetworks(Vec<SavedNetwork>),
    Share(SharedLogin),
    Region(RegionChoice),
    ClearHistory,
    EmptyTrash,
    ForgetDevice(BluetoothDevice),
    RemoveAccount(OnlineAccount),
}

/// What lies over the window.
enum Dialog {
    ProxyMode(Chooser),
    AddTunnel(Chooser),
    TunnelFile(FileQuestion),
    RemoveTunnel(Tunnel),
    Chooser(Choice, Chooser),
    ScreenChooser(ScreenChoice, Chooser),
    KeepScreens(KeepQuestion),
    AppChooser(Role, Vec<Candidate>, Chooser),
    PermissionChooser(Permission, Chooser),
    ZoneChooser(Vec<String>, Chooser),
    PlaceFinder(Box<PlaceFinder>),
    Wallpaper(FileQuestion),
    Form(Asked, Box<Form>),
    Shortcut(Recorder),
    UserPicture(User, FileQuestion),
    RemoveUser(User),
    AddPrinter(AddPrinterSheet),
    SearchFolder(FileQuestion),
    MoveSearchApp(String, Chooser),
    RemovePrinter(Printer),
    ForgetNetwork(SavedNetwork),
    SavedNetworks(Vec<SavedNetwork>, Chooser),
    Share(ShareSheet),
    Region(RegionChoice, Chooser),
    ClearHistory,
    EmptyTrash,
    ForgetDevice(BluetoothDevice),
    RemoveAccount(OnlineAccount),
    Problem(String),
}

pub struct SettingsWindow {
    waker: Waker,
    /// Takes the pages that later starts ask for.
    receiver: SingleWindow,
    style: StyleWatch,
    services: Services,
    thumbnails: Thumbnails,
    computer: Computer,
    installed: Installed,
    /// Read when its page is shown.
    default_apps: Option<DefaultApps>,
    /// Read when its page is shown.
    apps_page: Option<AppsPage>,
    /// Read when its page is shown.
    proxy: Option<Proxy>,
    /// Followed while its page is shown.
    printers: Option<Printers>,
    /// Read when their page is shown.
    search_providers: Option<Vec<SearchProvider>>,
    wellbeing: Option<WellbeingPage>,
    remote_login: RemoteLoginPage,
    /// Read when its page is shown.
    region: Option<Region>,
    /// The name of the device that is paired.
    paired_name: String,
    panel: Panel,
    /// The page that covers the one of the panel.
    menu: Menu<MainMenu>,
    sheet: Option<Sheet>,
    scroll: ScrollArea,
    sidebar: Sidebar,
    pointers: Pointers,
    test_place: TestPlace,
    /// Found when its page is shown.
    backgrounds: Option<Backgrounds>,
    /// Where a screen was taken to put it elsewhere.
    dragged_from: Option<Point>,
    /// How tall the page was when it was last drawn.
    page_height: f32,
    dialog: Option<Dialog>,
    /// The network whose login is asked for as soon as it is found.
    wanted_network: Option<String>,
}

fn pictures_folder() -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME")?);
    let pictures = home.join("Pictures");
    Some(if pictures.is_dir() { pictures } else { home })
}

/// Asks for one file in the file window of the desktop.
fn ask_for_file(
    waker: &Waker,
    title: &'static str,
    folder: Option<PathBuf>,
    filters: &'static [Filter],
) -> FileQuestion {
    let request = FileRequest {
        title,
        wanted: Wanted::OpenFile,
        folder,
        parent: waker.window_name(),
        filters,
    };
    let waker = waker.clone();
    FileQuestion::ask(request, move || waker.wake())
}

/// Returns the file the user picked, if they did not change their mind.
fn picked_file(answer: FileAnswer) -> Result<Option<PathBuf>, String> {
    let files = answer.map_err(|problem| format!("The file window cannot be opened: {problem}"))?;
    Ok(files.first().and_then(|address| path_from_uri(address)))
}

/// Returns the path of the picture the user picked.
fn picked_picture(answer: FileAnswer) -> Result<Option<String>, String> {
    let Some(file) = picked_file(answer)? else {
        return Ok(None);
    };
    let is_picture = rtk::icons::load_thumbnail(&file, 1).is_some();
    let name = file.to_str().filter(|_| is_picture).ok_or(NO_PICTURE)?;
    Ok(Some(name.to_owned()))
}

/// Asks before a user is removed and returns whether the files go too, or nothing to keep the user.
fn ask_to_remove(ui: &mut Ui, style: &Style, user: &User) -> Option<Option<bool>> {
    let title = format!("Remove {}?", user.shown_name());
    let answer = |label, kind, action| Answer { label, kind, action };
    let question = Question {
        title: &title,
        body: "Files that are removed cannot be brought back.",
        answers: &[
            answer("Cancel", ButtonKind::Normal, None),
            answer("Keep Files", ButtonKind::Normal, Some(false)),
            answer("Remove Files", ButtonKind::Destructive, Some(true)),
        ],
    };
    question.show(ui, style)
}

/// Asks before something is forgotten and returns the decision.
fn ask_to_forget(ui: &mut Ui, style: &Style, name: &str, body: &str) -> Option<bool> {
    ask_to_delete(ui, style, &format!("Forget “{name}”?"), body, "Forget")
}

fn ask_to_delete(ui: &mut Ui, style: &Style, title: &str, body: &str, confirm: &'static str) -> Option<bool> {
    let question = Question {
        title,
        body,
        answers: &[
            Answer {
                label: "Cancel",
                kind: ButtonKind::Normal,
                action: false,
            },
            Answer {
                label: confirm,
                kind: ButtonKind::Destructive,
                action: true,
            },
        ],
    };
    question.show(ui, style)
}

impl SettingsWindow {
    /// Opens on a page, and asks for the login of a network if there is a name of one.
    pub fn new(waker: &Waker, panel: Panel, network: Option<String>) -> io::Result<Self> {
        Ok(Self {
            waker: waker.clone(),
            receiver: SingleWindow::start(BUS_NAME, waker.clone()),
            style: StyleWatch::start(waker.clone()),
            services: Services::start(waker)?,
            thumbnails: Thumbnails::start(waker.clone())?,
            computer: Computer::read(),
            installed: Installed::read(),
            default_apps: None,
            apps_page: None,
            proxy: None,
            printers: None,
            search_providers: None,
            wellbeing: None,
            remote_login: RemoteLoginPage::default(),
            region: None,
            paired_name: String::new(),
            panel,
            menu: Menu::default(),
            sheet: None,
            scroll: ScrollArea::default(),
            sidebar: Sidebar::default(),
            pointers: Pointers::default(),
            test_place: TestPlace::default(),
            backgrounds: None,
            dragged_from: None,
            page_height: 0.0,
            dialog: None,
            wanted_network: network,
        })
    }

    fn open(&mut self, ui: &mut Ui, panel: Panel) {
        if self.panel != panel {
            self.panel = panel;
            self.proxy = None;
            self.printers = None;
            self.wellbeing = None;
            self.remote_login = RemoteLoginPage::default();
            // Applications may have been installed since the page was shown.
            self.search_providers = None;
            self.default_apps = None;
            self.apps_page = None;
            self.scroll = ScrollArea::default();
            ui.refresh();
        }
    }

    /// Shows the page that another start asked for, unless a question is open.
    fn follow_wishes(&mut self, ui: &mut Ui) {
        for wish in self.receiver.follow(ui) {
            let Wish::Do(action, details) = wish else {
                continue;
            };
            let panel = details.first().and_then(|name| Panel::from_name(name));
            let may_go = action == SHOW_PAGE && self.dialog.is_none() && self.sheet.is_none();
            if let Some(panel) = panel.filter(|_| may_go) {
                self.open(ui, panel);
                self.wanted_network = details.into_iter().nth(1).filter(|_| panel == Panel::Wifi);
            }
        }
    }

    fn follow_keys(&mut self, ui: &mut Ui) {
        let back = [
            (Modifiers::ALT, Keysym::Left),
            (Modifiers::NONE, Keysym::XF86_Back),
            (Modifiers::NONE, Keysym::Escape),
        ];
        let goes_back = back.into_iter().any(|(modifiers, key)| ui.shortcut(modifiers, key));
        if let Some(parent) = self.panel.parent().filter(|_| goes_back) {
            self.open(ui, parent);
        }
        let mut panels = self.panels();
        panels.retain(|panel| panel.parent().is_none());
        let position = panels.iter().position(|panel| *panel == self.panel.top()).unwrap_or(0);
        let count = panels.len();
        if ui.shortcut(Modifiers::CTRL, Keysym::Page_Down) {
            self.open(ui, panels[(position + 1) % count]);
        }
        if ui.shortcut(Modifiers::CTRL, Keysym::Page_Up) {
            self.open(ui, panels[(position + count - 1) % count]);
        }
        if ui.shortcut(Modifiers::CTRL_SHIFT, Keysym::question) {
            self.sheet = Some(Sheet::Shortcuts(ShortcutSheet::default()));
        }
        if ui.shortcut(Modifiers::CTRL, Keysym::q) || ui.shortcut(Modifiers::CTRL, Keysym::w) {
            ui.request(Request::Close);
        }
    }

    /// Lists the pages for what this computer has.
    fn panels(&self) -> Vec<Panel> {
        let has_what_it_needs = |panel: &Panel| match panel {
            Panel::Wifi => self.services.wifi.state().has_card,
            Panel::Bluetooth => self.services.bluetooth.state().adapter.is_some(),
            _ => true,
        };
        let mut panels = Panel::ALL.to_vec();
        panels.retain(|panel| has_what_it_needs(panel) || *panel == self.panel);
        panels
    }

    /// Draws the chosen page and returns what it asks for.
    fn page(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Option<Ask> {
        let Self {
            services,
            thumbnails,
            computer,
            installed,
            default_apps,
            apps_page,
            proxy,
            printers,
            search_providers,
            wellbeing,
            remote_login,
            region,
            panel,
            waker,
            scroll,
            page_height,
            pointers,
            test_place,
            backgrounds,
            dragged_from,
            ..
        } = self;
        if matches!(panel, Panel::Mouse | Panel::Multitasking) {
            *pointers = Pointers::read();
        }
        if *panel == Panel::Mouse {
            test_place.take_scroll(ui, area);
        }
        let shown_height = *page_height;
        let (ask, height) = scroll.show(ui, style, area, shown_height, |ui, content| {
            let mut page = Page::new(ui, style, content);
            let ask = match panel {
                Panel::Proxy => {
                    let is_asked = proxy.get_or_insert_with(Proxy::load).show(&mut page);
                    is_asked.then_some(Ask::ProxyMode)
                }
                Panel::Wifi => wifi_page::show(&mut page, services),
                Panel::Network => {
                    let proxy = proxy.get_or_insert_with(Proxy::load);
                    network_page::show(&mut page, services, proxy)
                }
                Panel::Accounts => accounts_page::show(&mut page, services),
                Panel::Users => users_page::show(&mut page, services),
                Panel::RemoteLogin => {
                    remote_login.show(&mut page, services);
                    None
                }
                Panel::Search => {
                    let providers = search_providers.get_or_insert_with(|| search_page::read_providers(installed));
                    search_page::show(&mut page, services, installed, providers)
                }
                Panel::Wellbeing => wellbeing
                    .get_or_insert_with(WellbeingPage::load)
                    .show(&mut page, services),
                Panel::Printers => {
                    let printers = printers.get_or_insert_with(|| Printers::start(waker.clone()));
                    printers_page::show(&mut page, printers)
                }
                Panel::Apps => apps_page.get_or_insert_with(AppsPage::load).show(&mut page, services),
                Panel::Bluetooth => devices::show_bluetooth(&mut page, services),
                Panel::Appearance => {
                    let backgrounds = backgrounds.get_or_insert_with(Backgrounds::load);
                    appearance::show(&mut page, services, thumbnails, backgrounds)
                }
                Panel::Dock => {
                    dock::show(&mut page, services);
                    None
                }
                Panel::Notifications => {
                    preferences::show_notifications(&mut page, services, installed);
                    None
                }
                Panel::Sound => {
                    devices::show_sound(&mut page, services);
                    None
                }
                Panel::Power => power::show(&mut page, services),
                Panel::Displays => {
                    let ask = displays::show_displays(&mut page, services, dragged_from);
                    ask.or(date_time::show_night_light(&mut page, services))
                }
                Panel::DateTime => date_time::show(&mut page, services),
                Panel::Multitasking => {
                    preferences::show_multitasking(&mut page, services, *pointers);
                    None
                }
                Panel::Accessibility => preferences::show_accessibility(&mut page, services),
                Panel::Mouse => {
                    pointers::show(&mut page, services, *pointers, test_place);
                    None
                }
                Panel::Keyboard => keyboard::show(&mut page, services, installed),
                Panel::DefaultApps => default_apps.get_or_insert_with(DefaultApps::load).show(&mut page),
                Panel::Privacy => privacy::show(&mut page, services, &installed.apps),
                Panel::About => {
                    computer.show(&mut page);
                    None
                }
                Panel::System => show_children(&mut page, Panel::System),
                Panel::Region => region.get_or_insert_with(Region::load).show(&mut page, services),
                Panel::FileHistory => file_history::show(&mut page, services),
            };
            if !services.settings.is_running() {
                page.note("The settings service does not run, so changes are lost when the desktop closes.");
            }
            (ask, page.height())
        });
        // The height is known only after drawing, so a change needs another look.
        if height != shown_height {
            *page_height = height;
            ui.refresh();
        }
        ask
    }

    fn open_dialog(&mut self, ui: &mut Ui, ask: Ask) {
        self.dialog = Some(match ask {
            Ask::Open(panel) => {
                self.open(ui, panel);
                return;
            }
            Ask::ProxyMode => {
                let wanted = self.proxy.as_ref().map(Proxy::wanted);
                let used = proxy::Mode::CHOICES.iter().position(|(mode, _)| Some(*mode) == wanted);
                let names = proxy::Mode::CHOICES.map(|(_, name)| name.to_owned()).into();
                Dialog::ProxyMode(Chooser::new("Configuration", names, used).at_control(ui))
            }
            Ask::AddTunnel => {
                let names = ["WireGuard…", "Import From File…"].map(str::to_owned).into();
                Dialog::AddTunnel(Chooser::new("Add VPN", names, None).at_control(ui))
            }
            Ask::Choose(choice) => {
                let (items, used) = choice.items(self.services.settings.settings(), &self.installed);
                let chooser = Chooser::new(choice.title(), items, used);
                let is_searched = matches!(choice, Choice::KeyboardLayout | Choice::AnotherLayout);
                let chooser = if is_searched { chooser } else { chooser.at_control(ui) };
                Dialog::Chooser(choice, chooser)
            }
            Ask::Screen(choice) => {
                let (items, used) = choice.items(self.services.settings.settings(), &ui.input.screens);
                let chooser = Chooser::new(choice.title(), items, used).at_control(ui);
                Dialog::ScreenChooser(choice, chooser)
            }
            Ask::ChooseApp(role, candidates) => {
                let names = candidates.iter().map(|app| app.name.clone()).collect();
                let chooser = Chooser::new(role.title(), names, Some(0)).at_control(ui);
                Dialog::AppChooser(role, candidates, chooser)
            }
            Ask::Permission(permission) => {
                let (items, used) = privacy::items(&permission);
                let chooser = Chooser::new(privacy::title(permission.access), items, used).at_control(ui);
                Dialog::PermissionChooser(permission, chooser)
            }
            Ask::TimeZone(zones, used) => {
                let names = zones.iter().map(|zone| date_time::zone_text(zone)).collect();
                let position = zones.iter().position(|zone| *zone == used);
                Dialog::ZoneChooser(zones, Chooser::new("Time Zone", names, position))
            }
            Ask::FindPlace(purpose) => Dialog::PlaceFinder(Box::new(PlaceFinder::new(purpose))),
            Ask::Wallpaper => Dialog::Wallpaper(self.ask_for_picture("Select a Picture")),
            Ask::Form(asked) => {
                let form = asked.form(&self.paired_name);
                Dialog::Form(asked, Box::new(form))
            }
            Ask::Shortcut(owner) => Dialog::Shortcut(Recorder::new(owner)),
            Ask::Pairing(name) => {
                self.paired_name = name;
                return;
            }
            Ask::UserPicture(user) => Dialog::UserPicture(user, self.ask_for_picture("Select a Picture")),
            Ask::RemoveUser(user) => Dialog::RemoveUser(user),
            Ask::AddPrinter => {
                if let Some(printers) = &mut self.printers {
                    printers.search();
                }
                Dialog::AddPrinter(AddPrinterSheet::default())
            }
            Ask::RemovePrinter(printer) => Dialog::RemovePrinter(printer),
            Ask::SearchFolder => {
                let request = FileRequest {
                    title: "Add a Folder",
                    wanted: Wanted::OpenFolder,
                    folder: std::env::home_dir(),
                    parent: self.waker.window_name(),
                    filters: &[],
                };
                let waker = self.waker.clone();
                Dialog::SearchFolder(FileQuestion::ask(request, move || waker.wake()))
            }
            Ask::MoveSearchApp(app) => {
                let moves = ["Move Up", "Move Down"].map(str::to_owned).to_vec();
                Dialog::MoveSearchApp(app, Chooser::new("Move", moves, None).at_control(ui))
            }
            Ask::Problem(text) => Dialog::Problem(text),
            Ask::SavedNetworks(saved) => {
                let chooser = Chooser::new("Saved Networks", wifi_page::saved_names(&saved), None);
                Dialog::SavedNetworks(saved, chooser)
            }
            Ask::Region(choice) => {
                let settings = self.services.settings.settings();
                let used = match choice {
                    RegionChoice::Language => &settings.language,
                    RegionChoice::Formats => &settings.formats,
                };
                let (names, position) = self.region.get_or_insert_with(Region::load).items(choice, used);
                Dialog::Region(choice, Chooser::new(choice.title(), names, position))
            }
            Ask::Share(login) => Dialog::Share(ShareSheet::new(login)),
            Ask::ClearHistory => Dialog::ClearHistory,
            Ask::EmptyTrash => Dialog::EmptyTrash,
            Ask::ForgetDevice(device) => Dialog::ForgetDevice(device),
            Ask::RemoveAccount(account) => Dialog::RemoveAccount(account),
        });
        ui.refresh();
    }

    fn ask_for_picture(&self, title: &'static str) -> FileQuestion {
        ask_for_file(&self.waker, title, pictures_folder(), PICTURES)
    }

    /// Shows what went wrong in place of the open question, which is not done yet.
    fn explain(&mut self, ui: &mut Ui, problem: String) -> bool {
        self.dialog = Some(Dialog::Problem(problem));
        ui.refresh();
        false
    }

    /// Draws the open question and returns whether it is done.
    fn show_dialog(&mut self, ui: &mut Ui, style: &Style) -> bool {
        let services = &mut self.services;
        match &mut self.dialog {
            None => false,
            Some(Dialog::ProxyMode(chooser)) => {
                let event = chooser.show(ui, style);
                if let (Some(ChooserEvent::Chosen(position)), Some(proxy)) = (event, &mut self.proxy) {
                    proxy.choose(proxy::Mode::CHOICES[position].0);
                }
                event.is_some()
            }
            Some(Dialog::AddTunnel(chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(0)) => {
                    self.open_dialog(ui, Ask::Form(Asked::NewTunnel));
                    false
                }
                Some(ChooserEvent::Chosen(_)) => {
                    let question = ask_for_file(&self.waker, "Select File to Import", None, TUNNEL_FILES);
                    self.dialog = Some(Dialog::TunnelFile(question));
                    ui.refresh();
                    false
                }
                event => event.is_some(),
            },
            Some(Dialog::TunnelFile(question)) => match question.take_answer().map(picked_file) {
                Some(Ok(file)) => {
                    if let Some(file) = file {
                        services.tunnels.request(TunnelRequest::Import(file));
                    }
                    true
                }
                Some(Err(problem)) => self.explain(ui, problem),
                None => false,
            },
            Some(Dialog::RemoveTunnel(tunnel)) => {
                let title = format!("Remove “{}”?", tunnel.name);
                let body = "Its keys and passwords are deleted.";
                let decision = ask_to_delete(ui, style, &title, body, "Remove");
                if decision == Some(true) {
                    services.tunnels.request(TunnelRequest::Remove(tunnel.clone()));
                }
                decision.is_some()
            }
            Some(Dialog::Chooser(choice, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    let installed = &self.installed;
                    services
                        .settings
                        .change(|settings| choice.apply(settings, installed, position));
                    true
                }
                event => event.is_some(),
            },
            Some(Dialog::ZoneChooser(zones, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    let zone = zones[position].clone();
                    services.date_time.request(DateTimeRequest::SetZone(zone));
                    true
                }
                event => event.is_some(),
            },
            Some(Dialog::PlaceFinder(finder)) => match finder.show(ui, style) {
                Some(Some(place)) => {
                    let purpose = finder.purpose;
                    services.settings.change(|settings| purpose.add(settings, place));
                    true
                }
                answer => answer.is_some(),
            },
            Some(Dialog::ScreenChooser(choice, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    let before = services.settings.settings().screens.clone();
                    services
                        .settings
                        .change(|settings| choice.apply(settings, &ui.input.screens, position));
                    let is_risky = choice.is_risky() && services.settings.settings().screens != before;
                    if is_risky {
                        self.dialog = Some(Dialog::KeepScreens(KeepQuestion::new(before, ui.input.now)));
                        ui.refresh();
                    }
                    !is_risky
                }
                event => event.is_some(),
            },
            Some(Dialog::KeepScreens(question)) => {
                let answer = question.show(ui, style);
                if let Some(Some(before)) = &answer {
                    services.settings.change(|settings| settings.screens.clone_from(before));
                }
                answer.is_some()
            }
            Some(Dialog::AppChooser(role, candidates, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    let chosen = default_apps::choose(*role, &candidates[position].id);
                    self.default_apps = None;
                    let Err(error) = chosen else {
                        return true;
                    };
                    self.dialog = Some(Dialog::Problem(format!("The choice cannot be saved: {error}.")));
                    ui.refresh();
                    false
                }
                event => event.is_some(),
            },
            Some(Dialog::PermissionChooser(permission, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    services.permissions.request(privacy::request(permission, position));
                    true
                }
                event => event.is_some(),
            },
            Some(Dialog::Wallpaper(question)) => match question.take_answer().map(picked_picture) {
                Some(Ok(picture)) => {
                    if let Some(picture) = picture {
                        let picture = Background::Picture(Path::new(&picture));
                        services.settings.change(|settings| settings.set_background(picture));
                    }
                    true
                }
                Some(Err(problem)) => self.explain(ui, problem),
                None => false,
            },
            Some(Dialog::SearchFolder(question)) => match question.take_answer().map(picked_file) {
                Some(Ok(folder)) => {
                    if let Some(folder) = folder.and_then(|folder| folder.into_os_string().into_string().ok()) {
                        services
                            .settings
                            .change(|settings| search_page::add_folder(&mut settings.search_folders, folder));
                    }
                    true
                }
                Some(Err(problem)) => self.explain(ui, problem),
                None => false,
            },
            Some(Dialog::MoveSearchApp(app, chooser)) => {
                let event = chooser.show(ui, style);
                if let (Some(ChooserEvent::Chosen(index)), Some(providers)) = (&event, &self.search_providers) {
                    let step = if *index == 0 { -1 } else { 1 };
                    search_page::move_app(services, providers, app, step);
                }
                event.is_some()
            }
            Some(Dialog::Form(asked, form)) => {
                asked.arrange(form);
                let problem = asked.problem(form);
                let event = form.show(ui, style, problem);
                match event {
                    Some(FormEvent::Confirmed) => asked.confirm(form, services),
                    Some(FormEvent::Cancelled) => asked.cancel(),
                    Some(FormEvent::Shared) => {
                        if let Asked::NetworkDetails(saved, ..) = asked {
                            let (told, answer) = channel();
                            services.wifi.request(WifiRequest::Share(saved.clone(), told));
                            self.dialog = Some(Dialog::Share(ShareSheet::waiting(answer)));
                            ui.refresh();
                            return false;
                        }
                    }
                    Some(FormEvent::Removed) => {
                        let question = match asked {
                            Asked::Tunnel(tunnel) => Some(Dialog::RemoveTunnel(tunnel.clone())),
                            Asked::NetworkDetails(saved, ..) => Some(Dialog::ForgetNetwork(saved.clone())),
                            _ => None,
                        };
                        if question.is_some() {
                            self.dialog = question;
                            ui.refresh();
                            return false;
                        }
                    }
                    None => {}
                }
                event.is_some()
            }
            Some(Dialog::Shortcut(recorder)) => recorder.show(ui, style, services),
            Some(Dialog::UserPicture(user, question)) => match question.take_answer().map(picked_picture) {
                Some(Ok(picture)) => {
                    if let Some(picture) = picture {
                        services.users.request(UsersRequest::SetPicture(user.clone(), picture));
                    }
                    true
                }
                Some(Err(problem)) => self.explain(ui, problem),
                None => false,
            },
            Some(Dialog::RemoveUser(user)) => {
                let answer = ask_to_remove(ui, style, user);
                if let Some(Some(removes_files)) = answer {
                    services
                        .users
                        .request(UsersRequest::Delete(user.clone(), removes_files));
                }
                answer.is_some()
            }
            Some(Dialog::AddPrinter(sheet)) => match &mut self.printers {
                Some(printers) => sheet.show(ui, style, printers),
                None => true,
            },
            Some(Dialog::RemovePrinter(printer)) => {
                let title = format!("Remove “{}”?", printer.title);
                let body = "Documents that wait for this printer are deleted.";
                let decision = ask_to_delete(ui, style, &title, body, "Remove");
                if let (Some(true), Some(printers)) = (decision, &mut self.printers) {
                    printers.request(PrinterRequest::Remove(printer.name.clone()));
                }
                decision.is_some()
            }
            Some(Dialog::ForgetNetwork(network)) => {
                let body = "The password is deleted, and the computer does not connect by itself any more.";
                let decision = ask_to_forget(ui, style, &network.name, body);
                if decision == Some(true) {
                    services.wifi.request(WifiRequest::ForgetSaved(network.clone()));
                }
                decision.is_some()
            }
            Some(Dialog::SavedNetworks(saved, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    let asked = Asked::NetworkDetails(saved[position].clone(), None, None);
                    let form = asked.form("");
                    self.dialog = Some(Dialog::Form(asked, Box::new(form)));
                    ui.refresh();
                    false
                }
                event => event.is_some(),
            },
            Some(Dialog::Region(choice, chooser)) => match chooser.show(ui, style) {
                Some(ChooserEvent::Chosen(position)) => {
                    let code = self
                        .region
                        .as_ref()
                        .map(|region| region.code(position))
                        .unwrap_or_default();
                    services.settings.change(|settings| match choice {
                        RegionChoice::Language => settings.language = code,
                        RegionChoice::Formats => settings.formats = code,
                    });
                    true
                }
                event => event.is_some(),
            },
            Some(Dialog::Share(sheet)) => sheet.show(ui, style),
            Some(Dialog::ClearHistory) => {
                let body = "The files stay, but the list of recent files is empty afterwards.";
                let decision = ask_to_delete(ui, style, "Clear File History?", body, "Clear");
                match (decision == Some(true)).then(recent::clear) {
                    Some(Err(error)) => self.explain(ui, format!("The list cannot be cleared: {error}")),
                    _ => decision.is_some(),
                }
            }
            Some(Dialog::EmptyTrash) => {
                let body = "All files in the trash are deleted for good.";
                let decision = ask_to_delete(ui, style, "Empty Trash?", body, "Empty");
                let empty = || apps::start(Command::new("rnautilus").arg("--empty-trash"));
                match (decision == Some(true)).then(empty) {
                    Some(Err(error)) => self.explain(ui, format!("The trash cannot be emptied: {error}")),
                    _ => decision.is_some(),
                }
            }
            Some(Dialog::ForgetDevice(device)) => {
                let body = "The device has to be paired again before it can be used.";
                let decision = ask_to_forget(ui, style, &device.name, body);
                if decision == Some(true) {
                    services.bluetooth.request(BluetoothRequest::Forget(device.clone()));
                }
                decision.is_some()
            }
            Some(Dialog::RemoveAccount(account)) => {
                let title = format!("Remove “{}”?", account.name);
                let body = "Its mail, calendars and files are no longer shown here. Nothing is deleted online.";
                let decision = ask_to_delete(ui, style, &title, body, "Remove");
                if decision == Some(true) {
                    services.accounts.request(AccountsRequest::Remove(account.clone()));
                }
                decision.is_some()
            }
            Some(Dialog::Problem(text)) => {
                let question = Question {
                    title: "This Did Not Work",
                    body: text,
                    answers: &[Answer {
                        label: "OK",
                        kind: ButtonKind::Normal,
                        action: (),
                    }],
                };
                question.show(ui, style).is_some()
            }
        }
    }

    /// Brings up what a new Bluetooth device wants to know.
    fn follow_pairing(&mut self, ui: &mut Ui) {
        while let Ok(event) = self.services.pairing.try_recv() {
            // Everything after a new question belongs to it.
            self.dialog
                .take_if(|dialog| matches!(dialog, Dialog::Form(Asked::Pairing(_), _)));
            if let PairingEvent::Asked(question) = event {
                self.open_dialog(ui, Ask::Form(Asked::Pairing(question)));
            }
        }
    }

    /// Asks for the login of the network that the window was opened for, as soon as it is found.
    fn follow_wanted_network(&mut self, ui: &mut Ui) {
        let Some(name) = &self.wanted_network else {
            return;
        };
        let networks = &self.services.wifi.state().networks;
        let Some(ask) = networks
            .iter()
            .find(|network| network.name == *name)
            .map(wifi_page::login_question)
        else {
            return;
        };
        self.wanted_network = None;
        if let Some(ask) = ask {
            self.open_dialog(ui, ask);
        }
    }

    fn show_menu(&mut self, ui: &mut Ui, style: &Style) {
        if !self.menu.is_open() {
            return;
        }
        let items = [
            MenuItem::new("Keyboard Shortcuts", "Ctrl+?", MenuAction::Shortcuts),
            MenuItem::new("About Settings", "", MenuAction::About),
        ];
        if let Some(action) = self.menu.show(ui, style, &items) {
            self.sheet = Some(match action {
                MenuAction::Shortcuts => Sheet::Shortcuts(ShortcutSheet::default()),
                MenuAction::About => Sheet::About(AboutSheet::default()),
            });
            ui.refresh();
        }
    }

    fn show_sheet(&mut self, ui: &mut Ui, style: &Style) {
        let is_closed = match &mut self.sheet {
            None => return,
            Some(Sheet::Shortcuts(sheet)) => sheet.show(ui, style, SHORTCUT_GROUPS),
            Some(Sheet::About(sheet)) => {
                let about = About {
                    name: "Settings",
                    icon: "org.runome.Settings",
                    version: env!("CARGO_PKG_VERSION"),
                    summary: "Changes how the desktop looks and works.",
                };
                sheet.show(ui, style, about)
            }
        };
        if is_closed {
            self.sheet = None;
            ui.refresh();
        }
    }

    fn content(&mut self, ui: &mut Ui, style: &Style) -> Option<Ask> {
        let (sidebar, rest) = ui.area.split_left(SIDEBAR_WIDTH);
        let panels = self.panels();
        match self.sidebar.show(ui, style, sidebar, &panels, self.panel.top()) {
            Some(SidebarEvent::Open(panel)) => self.open(ui, panel),
            Some(SidebarEvent::OpenMenu(button)) => {
                self.menu.toggle_below(MainMenu, button);
                ui.refresh();
            }
            None => {}
        }
        let (mut header, page) = HeaderBar::new(ui, style, rest, true);
        if let Some(parent) = self.panel.parent()
            && header
                .start_button(ui, style, "back", "go-previous-symbolic")
                .is_clicked
        {
            self.open(ui, parent);
        }
        header.finish(ui, style, self.panel.title(), None);
        let ask = self.page(ui, style, page);
        self.follow_keys(ui);
        ask
    }
}

impl App for SettingsWindow {
    /// Stays open until the user can surely see the screens.
    fn may_close(&mut self) -> bool {
        !matches!(self.dialog, Some(Dialog::KeepScreens(_)))
    }

    fn title(&self) -> String {
        self.panel.title().to_owned()
    }

    fn background(&self) -> Color {
        self.style.style().palette.window
    }

    fn show(&mut self, ui: &mut Ui) {
        self.thumbnails.update();
        if let Some(problem) = self.services.refresh() {
            self.dialog = Some(Dialog::Problem(problem));
        }
        if let Some(problem) = self.printers.as_mut().and_then(Printers::refresh) {
            self.dialog = Some(Dialog::Problem(problem));
        }
        self.follow_pairing(ui);
        self.follow_wishes(ui);
        self.follow_wanted_network(ui);
        let style = self.style.style();
        let is_covered = self.dialog.is_some() || self.menu.is_open() || self.sheet.is_some();
        let ask = ui.covered(is_covered, |ui| self.content(ui, &style));
        self.show_menu(ui, &style);
        self.show_sheet(ui, &style);
        if self.show_dialog(ui, &style) {
            self.dialog = None;
            ui.refresh();
        }
        if let Some(ask) = ask {
            self.open_dialog(ui, ask);
        }
    }
}
