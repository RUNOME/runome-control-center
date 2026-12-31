//! The window with the list of pages, the chosen page and its questions.

use std::{
    env, io,
    path::{Path, PathBuf},
};

use rlibadwaita::widgets::{
    Answer, ButtonKind, Chooser, ChooserEvent, FilePicker, HeaderBar, Page, PickerEvent, PickerKind, Question,
    ScrollArea, Style, StyleWatch, Thumbnails,
};
use rtk::{
    Color, Point, Rect,
    window::{App, Keysym, Modifiers, Request, Ui, Waker},
};
use runome_settings_daemon::client::{
    bluetooth::{BluetoothDevice, BluetoothRequest},
    date_time::DateTimeRequest,
    pairing::PairingEvent,
    permissions::Permission,
    tunnels::{Tunnel, TunnelRequest},
    users::{User, UsersRequest},
    wifi::{Network, WifiRequest},
};
use runome_settings_daemon::shortcuts::Owner;

use crate::{
    about::Computer,
    appearance::{self, Backgrounds},
    apps_page::AppsPage,
    choice::{Choice, Installed},
    date_time,
    default_apps::{self, Candidate, DefaultApps, Role},
    devices,
    displays::{self, KeepQuestion, ScreenChoice},
    dock,
    form::{Form, FormEvent},
    forms::Asked,
    hardware::Pointers,
    keyboard, network_page,
    panel::Panel,
    pointers::{self, TestPlace},
    power, preferences, privacy,
    proxy::{self, Proxy},
    services::Services,
    shortcuts::Recorder,
    sidebar::Sidebar,
    users_page,
};

const NO_PICTURE: &str = "This file is not a picture that can be shown.";
const SIDEBAR_WIDTH: f32 = 240.0;

/// A page that is reached through a row of another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubPage {
    Proxy,
}

impl SubPage {
    fn title(self) -> &'static str {
        match self {
            SubPage::Proxy => "Proxy",
        }
    }
}

/// What a page needs from the user before it can go on.
pub enum Ask {
    Open(SubPage),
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
    Wallpaper,
    Form(Asked),
    /// Other keys for a shortcut.
    Shortcut(Owner),
    /// A device with this name is paired and may ask something.
    Pairing(String),
    UserPicture(User),
    RemoveUser(User),
    Problem(String),
    ForgetNetwork(Network),
    ForgetDevice(BluetoothDevice),
}

/// What lies over the window.
enum Dialog {
    ProxyMode(Chooser),
    AddTunnel(Chooser),
    TunnelFile(FilePicker),
    RemoveTunnel(Tunnel),
    Chooser(Choice, Chooser),
    ScreenChooser(ScreenChoice, Chooser),
    KeepScreens(KeepQuestion),
    AppChooser(Role, Vec<Candidate>, Chooser),
    PermissionChooser(Permission, Chooser),
    ZoneChooser(Vec<String>, Chooser),
    Wallpaper(FilePicker),
    Form(Asked, Box<Form>),
    Shortcut(Recorder),
    UserPicture(User, FilePicker),
    RemoveUser(User),
    ForgetNetwork(Network),
    ForgetDevice(BluetoothDevice),
    Problem(String),
}

pub struct SettingsWindow {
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
    /// The name of the device that is paired.
    paired_name: String,
    panel: Panel,
    /// The page that covers the one of the panel.
    sub_page: Option<SubPage>,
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

/// Returns the path of a file that holds a picture.
fn usable_picture(file: &Path) -> Option<&str> {
    file.to_str().filter(|_| rtk::icons::load_thumbnail(file, 1).is_some())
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
            style: StyleWatch::start(waker.clone()),
            services: Services::start(waker)?,
            thumbnails: Thumbnails::start(waker.clone())?,
            computer: Computer::read(),
            installed: Installed::read(),
            default_apps: None,
            apps_page: None,
            proxy: None,
            paired_name: String::new(),
            panel,
            sub_page: None,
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
        if self.panel != panel || self.sub_page.is_some() {
            self.panel = panel;
            self.sub_page = None;
            self.proxy = None;
            // Applications may have been installed since the page was shown.
            self.default_apps = None;
            self.apps_page = None;
            self.scroll = ScrollArea::default();
            ui.refresh();
        }
    }

    fn open_sub_page(&mut self, ui: &mut Ui, sub_page: Option<SubPage>) {
        self.sub_page = sub_page;
        self.scroll = ScrollArea::default();
        ui.refresh();
    }

    fn follow_keys(&mut self, ui: &mut Ui) {
        let goes_back = ui.shortcut(Modifiers::ALT, Keysym::Left) || ui.shortcut(Modifiers::NONE, Keysym::Escape);
        if goes_back && self.sub_page.is_some() {
            self.open_sub_page(ui, None);
        }
        let panels = self.panels();
        let position = panels.iter().position(|panel| *panel == self.panel).unwrap_or(0);
        let count = panels.len();
        if ui.shortcut(Modifiers::CTRL, Keysym::Page_Down) {
            self.open(ui, panels[(position + 1) % count]);
        }
        if ui.shortcut(Modifiers::CTRL, Keysym::Page_Up) {
            self.open(ui, panels[(position + count - 1) % count]);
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
            panel,
            sub_page,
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
                Panel::Network if *sub_page == Some(SubPage::Proxy) => {
                    let is_asked = proxy.get_or_insert_with(Proxy::load).show(&mut page);
                    is_asked.then_some(Ask::ProxyMode)
                }
                Panel::Wifi => devices::show_wifi(&mut page, services),
                Panel::Network => {
                    let proxy = proxy.get_or_insert_with(Proxy::load);
                    network_page::show(&mut page, services, proxy)
                }
                Panel::Users => users_page::show(&mut page, services),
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
            Ask::Open(sub_page) => {
                self.open_sub_page(ui, Some(sub_page));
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
            Ask::Wallpaper => Dialog::Wallpaper(FilePicker::new(PickerKind::Open, pictures_folder(), "")),
            Ask::Form(asked) => {
                let form = asked.form(&self.paired_name);
                Dialog::Form(asked, Box::new(form))
            }
            Ask::Shortcut(owner) => Dialog::Shortcut(Recorder::new(owner)),
            Ask::Pairing(name) => {
                self.paired_name = name;
                return;
            }
            Ask::UserPicture(user) => {
                let picker = FilePicker::new(PickerKind::Open, pictures_folder(), "");
                Dialog::UserPicture(user, picker)
            }
            Ask::RemoveUser(user) => Dialog::RemoveUser(user),
            Ask::Problem(text) => Dialog::Problem(text),
            Ask::ForgetNetwork(network) => Dialog::ForgetNetwork(network),
            Ask::ForgetDevice(device) => Dialog::ForgetDevice(device),
        });
        ui.refresh();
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
                    self.dialog = Some(Dialog::TunnelFile(FilePicker::new(PickerKind::Open, None, "")));
                    ui.refresh();
                    false
                }
                event => event.is_some(),
            },
            Some(Dialog::TunnelFile(picker)) => {
                let event = picker.show(ui, style);
                if let Some(PickerEvent::Chosen(file)) = &event {
                    services.tunnels.request(TunnelRequest::Import(file.clone()));
                }
                event.is_some()
            }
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
            Some(Dialog::Wallpaper(picker)) => match picker.show(ui, style) {
                Some(PickerEvent::Chosen(file)) => {
                    let Some(name) = usable_picture(&file) else {
                        self.dialog = Some(Dialog::Problem(NO_PICTURE.to_owned()));
                        ui.refresh();
                        return false;
                    };
                    services
                        .settings
                        .change(|settings| settings.wallpaper = name.to_owned());
                    true
                }
                event => event.is_some(),
            },
            Some(Dialog::Form(asked, form)) => {
                asked.arrange(form);
                let problem = asked.problem(form);
                let event = form.show(ui, style, problem);
                match event {
                    Some(FormEvent::Confirmed) => asked.confirm(form, services),
                    Some(FormEvent::Cancelled) => asked.cancel(),
                    Some(FormEvent::Removed) => {
                        if let Asked::Tunnel(tunnel) = asked {
                            self.dialog = Some(Dialog::RemoveTunnel(tunnel.clone()));
                            ui.refresh();
                            return false;
                        }
                    }
                    None => {}
                }
                event.is_some()
            }
            Some(Dialog::Shortcut(recorder)) => recorder.show(ui, style, services),
            Some(Dialog::UserPicture(user, picker)) => {
                let event = picker.show(ui, style);
                if let Some(PickerEvent::Chosen(file)) = &event {
                    let Some(name) = usable_picture(file) else {
                        self.dialog = Some(Dialog::Problem(NO_PICTURE.to_owned()));
                        ui.refresh();
                        return false;
                    };
                    services
                        .users
                        .request(UsersRequest::SetPicture(user.clone(), name.to_owned()));
                }
                event.is_some()
            }
            Some(Dialog::RemoveUser(user)) => {
                let answer = ask_to_remove(ui, style, user);
                if let Some(Some(removes_files)) = answer {
                    services
                        .users
                        .request(UsersRequest::Delete(user.clone(), removes_files));
                }
                answer.is_some()
            }
            Some(Dialog::ForgetNetwork(network)) => {
                let body = "The password is deleted, and the computer does not connect by itself any more.";
                let decision = ask_to_forget(ui, style, &network.name, body);
                if decision == Some(true) {
                    services.wifi.request(WifiRequest::Forget(network.clone()));
                }
                decision.is_some()
            }
            Some(Dialog::ForgetDevice(device)) => {
                let body = "The device has to be paired again before it can be used.";
                let decision = ask_to_forget(ui, style, &device.name, body);
                if decision == Some(true) {
                    services.bluetooth.request(BluetoothRequest::Forget(device.clone()));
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
            .map(devices::login_question)
        else {
            return;
        };
        self.wanted_network = None;
        if let Some(ask) = ask {
            self.open_dialog(ui, ask);
        }
    }

    fn content(&mut self, ui: &mut Ui, style: &Style) -> Option<Ask> {
        let (sidebar, rest) = ui.area.split_left(SIDEBAR_WIDTH);
        let panels = self.panels();
        if let Some(panel) = self.sidebar.show(ui, style, sidebar, &panels, self.panel) {
            self.open(ui, panel);
        }
        let (mut header, page) = HeaderBar::new(ui, style, rest, true);
        if self.sub_page.is_some()
            && header
                .start_button(ui, style, "back", "go-previous-symbolic")
                .is_clicked
        {
            self.open_sub_page(ui, None);
        }
        let title = self.sub_page.map_or_else(|| self.panel.title(), SubPage::title);
        header.finish(ui, style, title, None);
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
        self.follow_pairing(ui);
        self.follow_wanted_network(ui);
        let style = self.style.style();
        let is_covered = self.dialog.is_some();
        let ask = ui.covered(is_covered, |ui| self.content(ui, &style));
        if self.show_dialog(ui, &style) {
            self.dialog = None;
            ui.refresh();
        }
        if let Some(ask) = ask {
            self.open_dialog(ui, ask);
        }
    }
}
