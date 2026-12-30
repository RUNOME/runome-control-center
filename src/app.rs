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
    Color, Rect,
    window::{App, Id, Keysym, Modifiers, Ui, Waker},
};
use runome_settings_daemon::client::{
    bluetooth::{BluetoothDevice, BluetoothRequest},
    date_time::DateTimeRequest,
    pairing::PairingEvent,
    permissions::Permission,
    users::{User, UsersRequest},
    wifi::{Network, WifiRequest},
};

use crate::{
    about::Computer,
    apps_page::AppsPage,
    date_time,
    default_apps::{self, Candidate, DefaultApps, Role},
    devices,
    displays::{self, KeepQuestion, ScreenChoice},
    form::{Form, FormEvent},
    forms::Asked,
    network_page,
    panel::Panel,
    preferences::{self, Choice, Installed},
    privacy,
    services::Services,
    users_page,
};

const NO_PICTURE: &str = "This file is not a picture that can be shown.";
const SIDEBAR_WIDTH: f32 = 220.0;
const HEADER_HEIGHT: f32 = 46.0;
const ITEM_HEIGHT: f32 = 38.0;
const ITEM_RADIUS: f32 = 8.0;
const PADDING: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;
/// The space on both sides of a symbol in the list of pages.
const ICON_GAP: f32 = 12.0;

/// What a page needs from the user before it can go on.
pub enum Ask {
    Choose(Choice),
    Screen(ScreenChoice),
    /// The applications for a role, the usual one first.
    ChooseApp(Role, Vec<Candidate>),
    Permission(Permission),
    /// All time zones and the one in use.
    TimeZone(Vec<String>, String),
    Wallpaper,
    Form(Asked),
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
    Chooser(Choice, Chooser),
    ScreenChooser(ScreenChoice, Chooser),
    KeepScreens(KeepQuestion),
    AppChooser(Role, Vec<Candidate>, Chooser),
    PermissionChooser(Permission, Chooser),
    ZoneChooser(Vec<String>, Chooser),
    Wallpaper(FilePicker),
    Form(Asked, Form),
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
    /// The name of the device that is paired.
    paired_name: String,
    panel: Panel,
    scroll: ScrollArea,
    sidebar_scroll: ScrollArea,
    /// The page whose name was brought into view last.
    revealed: Option<Panel>,
    /// How tall the page was when it was last drawn.
    page_height: f32,
    dialog: Option<Dialog>,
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
    let title = format!("Forget “{name}”?");
    let question = Question {
        title: &title,
        body,
        answers: &[
            Answer {
                label: "Cancel",
                kind: ButtonKind::Normal,
                action: false,
            },
            Answer {
                label: "Forget",
                kind: ButtonKind::Destructive,
                action: true,
            },
        ],
    };
    question.show(ui, style)
}

impl SettingsWindow {
    pub fn new(waker: &Waker, panel: Panel) -> io::Result<Self> {
        Ok(Self {
            style: StyleWatch::start(waker.clone()),
            services: Services::start(waker)?,
            thumbnails: Thumbnails::start(waker.clone())?,
            computer: Computer::read(),
            installed: Installed::read(),
            default_apps: None,
            apps_page: None,
            paired_name: String::new(),
            panel,
            scroll: ScrollArea::default(),
            sidebar_scroll: ScrollArea::default(),
            revealed: None,
            page_height: 0.0,
            dialog: None,
        })
    }

    fn open(&mut self, ui: &mut Ui, panel: Panel) {
        if self.panel != panel {
            self.panel = panel;
            // Applications may have been installed since the page was shown.
            self.default_apps = None;
            self.apps_page = None;
            self.scroll = ScrollArea::default();
            ui.refresh();
        }
    }

    fn follow_keys(&mut self, ui: &mut Ui) {
        let position = Panel::ALL.iter().position(|panel| *panel == self.panel).unwrap_or(0);
        let count = Panel::ALL.len();
        if ui.shortcut(Modifiers::CTRL, Keysym::Page_Down) {
            self.open(ui, Panel::ALL[(position + 1) % count]);
        }
        if ui.shortcut(Modifiers::CTRL, Keysym::Page_Up) {
            self.open(ui, Panel::ALL[(position + count - 1) % count]);
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, style: &Style, area: Rect) {
        ui.canvas.fill(area, style.palette.window);
        let edge = Rect::new(area.right() - 1.0, area.y, 1.0, area.height);
        let (title, list) = area.split_top(HEADER_HEIGHT);
        let title_style = style.bold().align(rtk::Align::Center);
        ui.text.draw(ui.canvas, "Settings", title, title_style);
        let mut chosen = None;
        let height = Panel::ALL.len() as f32 * ITEM_HEIGHT + PADDING;
        let panel = self.panel;
        if self.revealed.replace(panel) != Some(panel) {
            let position = Panel::ALL.iter().position(|item| *item == panel).unwrap_or(0);
            let top = position as f32 * ITEM_HEIGHT;
            self.sidebar_scroll.reveal(top, ITEM_HEIGHT + PADDING, list.height);
        }
        self.sidebar_scroll.show(ui, style, list, height, |ui, content| {
            for (index, item) in Panel::ALL.into_iter().enumerate() {
                let y = content.y + index as f32 * ITEM_HEIGHT;
                let row = Rect::new(content.x + PADDING, y, content.width - PADDING * 2.0, ITEM_HEIGHT - 2.0);
                let response = ui.control(Id::new(("panel", index)), row);
                let at_rest = if item == panel {
                    style.palette.control
                } else {
                    Color::TRANSPARENT
                };
                let color = style.control_color(response, at_rest);
                ui.canvas.fill_rounded(row, ITEM_RADIUS, color);
                style.focus_ring(ui, response, row, ITEM_RADIUS);
                let icon = Rect::new(row.x + ICON_GAP, row.y, ICON_SIZE, row.height);
                style.symbol(ui, item.symbol(), icon, style.palette.text);
                let text_x = icon.right() + ICON_GAP;
                let text = Rect::new(text_x, row.y, row.right() - text_x, row.height);
                ui.text.draw(ui.canvas, item.title(), text, style.text());
                if response.is_clicked {
                    chosen = Some(item);
                }
            }
        });
        ui.canvas.fill(edge, style.palette.popover_border);
        if let Some(panel) = chosen {
            self.open(ui, panel);
        }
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
            panel,
            scroll,
            page_height,
            ..
        } = self;
        let shown_height = *page_height;
        let (ask, height) = scroll.show(ui, style, area, shown_height, |ui, content| {
            let mut page = Page::new(ui, style, content);
            let ask = match panel {
                Panel::Wifi => devices::show_wifi(&mut page, services),
                Panel::Network => network_page::show(&mut page, services),
                Panel::Users => users_page::show(&mut page, services),
                Panel::Apps => apps_page.get_or_insert_with(AppsPage::load).show(&mut page, services),
                Panel::Bluetooth => devices::show_bluetooth(&mut page, services),
                Panel::Appearance => preferences::show_appearance(&mut page, services, thumbnails),
                Panel::Dock => {
                    preferences::show_dock(&mut page, services);
                    None
                }
                Panel::Notifications => {
                    preferences::show_notifications(&mut page, services);
                    None
                }
                Panel::Sound => {
                    devices::show_sound(&mut page, services);
                    None
                }
                Panel::Power => devices::show_power(&mut page, services),
                Panel::Displays => {
                    let ask = displays::show_displays(&mut page, services);
                    ask.or(date_time::show_night_light(&mut page, services))
                }
                Panel::DateTime => date_time::show(&mut page, services),
                Panel::Multitasking => {
                    preferences::show_multitasking(&mut page, services);
                    None
                }
                Panel::Accessibility => preferences::show_accessibility(&mut page, services),
                Panel::Mouse => {
                    preferences::show_mouse(&mut page, services);
                    None
                }
                Panel::Keyboard => preferences::show_keyboard(&mut page, services, installed),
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
            Ask::Choose(choice) => {
                let (items, used) = choice.items(self.services.settings.settings(), &self.installed);
                Dialog::Chooser(choice, Chooser::new(choice.title(), items, used))
            }
            Ask::Screen(choice) => {
                let (items, used) = choice.items(self.services.settings.settings(), &ui.input.screens);
                let chooser = Chooser::new(choice.title(), items, used);
                Dialog::ScreenChooser(choice, chooser)
            }
            Ask::ChooseApp(role, candidates) => {
                let names = candidates.iter().map(|app| app.name.clone()).collect();
                Dialog::AppChooser(role, candidates, Chooser::new(role.title(), names, Some(0)))
            }
            Ask::Permission(permission) => {
                let (items, used) = privacy::items(&permission);
                let chooser = Chooser::new(privacy::title(permission.access), items, used);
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
                Dialog::Form(asked, form)
            }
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
                    None => {}
                }
                event.is_some()
            }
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

    fn content(&mut self, ui: &mut Ui, style: &Style) -> Option<Ask> {
        let (sidebar, rest) = ui.area.split_left(SIDEBAR_WIDTH);
        self.sidebar(ui, style, sidebar);
        let (header, page) = HeaderBar::new(ui, style, rest, true);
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
        self.follow_pairing(ui);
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
