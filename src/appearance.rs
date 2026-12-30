//! The page for the style, the accent color and the background.

use std::path::Path;

use rlibadwaita::{
    Accent, ColorScheme, Palette,
    widgets::{Page, Thumbnails},
};
use rtk::reader::PartKind;
use rtk::{Align, Color, Point, Rect, Size, window::Id};
use runome_settings_daemon::settings::AccentColor;

use crate::{
    app::Ask,
    services::Services,
    wallpapers::{self, Wallpaper},
};

const CARD_RADIUS: f32 = 12.0;
const RING_WIDTH: f32 = 3.0;
const RING_GAP: f32 = 3.0;
const LABEL_HEIGHT: f32 = 24.0;

/// What the page knows about backgrounds.
pub struct Backgrounds {
    installed: Vec<Wallpaper>,
}

impl Backgrounds {
    pub fn load() -> Self {
        Self {
            installed: wallpapers::find(),
        }
    }
}

fn accent_of(color: AccentColor) -> Accent {
    let [red, green, blue] = color.channels();
    Accent::Other(Color::from_rgb(u32::from_be_bytes([0, red, green, blue])))
}

/// Returns the rectangle of a picture that covers a place, of which the edges are cut off.
fn covering(place: Rect, picture: &rtk::Pixmap) -> Rect {
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    let factor = (place.width / width).max(place.height / height);
    Rect::centered_at(place.center(), Size::new(width * factor, height * factor))
}

/// Fills a rounded place with a picture, or with a plain color until it is ready.
fn draw_picture(page: &mut Page, place: Rect, file: Option<&Path>, thumbnails: &mut Thumbnails) {
    // Pictures out of sight are not read, because there can be many.
    let file = file.filter(|_| page.is_visible(place));
    let picture = file.and_then(|file| {
        let changed_at = file.metadata().and_then(|data| data.modified()).ok();
        let longest_px = (place.width * page.ui.canvas.scale()).ceil() as u32;
        thumbnails.get(file, changed_at, longest_px)
    });
    let color = page.style.palette.control;
    page.ui.canvas.draw_rounded(place, CARD_RADIUS, |canvas| {
        canvas.fill(place, color);
        if let Some(picture) = picture {
            canvas.draw_picture(&picture, covering(place, &picture));
        }
    });
}

/// Draws the ring around something that is chosen or used with the keyboard and returns whether it was picked.
fn pick(page: &mut Page, id: Id, place: Rect, name: &str, is_chosen: bool) -> bool {
    let control = page.ui.control(id, place);
    page.ui.describe(id, place, PartKind::Choice(is_chosen), name);
    let ring = place.inset(-RING_GAP);
    let radius = CARD_RADIUS + RING_GAP;
    let palette = page.style.palette;
    if is_chosen {
        page.ui.canvas.stroke_rounded(ring, radius, RING_WIDTH, palette.accent);
    } else if control.is_hovered {
        page.ui
            .canvas
            .stroke_rounded(ring, radius, RING_WIDTH, palette.control_hover);
    }
    page.style
        .focus_ring(page.ui, control, ring.inset(-RING_GAP), radius + RING_GAP);
    control.is_clicked && !is_chosen
}

/// Draws two windows in the colors of a style over the background.
fn draw_windows(page: &mut Page, place: Rect, scheme: ColorScheme, accent: Accent) {
    const RADIUS: f32 = 6.0;
    const WINDOW_SHARE: f32 = 0.52;
    const BEHIND: Point = Point::new(-0.13, -0.09);
    const FRONT: Point = Point::new(0.13, 0.12);
    const TITLE_HEIGHT: f32 = 12.0;
    const LINE_HEIGHT: f32 = 5.0;
    const LINES: [f32; 3] = [0.8, 0.6, 0.35];
    let palette = Palette::new(scheme, accent);
    let size = Size::new(place.width * WINDOW_SHARE, place.height * WINDOW_SHARE);
    for (shift, is_front) in [(BEHIND, false), (FRONT, true)] {
        let center = Point::new(
            place.center().x + shift.x * place.width,
            place.center().y + shift.y * place.height,
        );
        let window = Rect::centered_at(center, size);
        let canvas = &mut *page.ui.canvas;
        canvas.fill_rounded(window, RADIUS, palette.window);
        canvas.stroke_rounded(window, RADIUS, 1.0, palette.popover_border);
        let (title, body) = window.split_top(TITLE_HEIGHT);
        canvas.fill_rounded(title, RADIUS, palette.sidebar);
        let left = body.x + TITLE_HEIGHT;
        for (index, share) in LINES.iter().enumerate() {
            let y = body.y + LINE_HEIGHT + index as f32 * LINE_HEIGHT * 2.0;
            let line = Rect::new(left, y, (body.width - TITLE_HEIGHT * 2.0) * share, LINE_HEIGHT);
            let color = if is_front && index == 0 {
                palette.accent
            } else {
                palette.control_hover
            };
            canvas.fill_rounded(line, LINE_HEIGHT / 2.0, color);
        }
    }
}

fn show_styles(page: &mut Page, services: &mut Services, thumbnails: &mut Thumbnails) {
    const HEIGHT: f32 = 168.0;
    let settings = services.settings.settings().clone();
    page.title("Style");
    let places = page.columns(2, HEIGHT + LABEL_HEIGHT);
    let styles = [("Light", ColorScheme::Light), ("Dark", ColorScheme::Dark)];
    for ((name, scheme), place) in styles.into_iter().zip(places) {
        let is_dark = scheme == ColorScheme::Dark;
        let (picture, label) = place.split_top(HEIGHT);
        let picture = picture.inset(RING_GAP + RING_WIDTH);
        draw_picture(page, picture, settings.wallpaper_file(), thumbnails);
        draw_windows(page, picture, scheme, accent_of(settings.accent));
        if pick(
            page,
            Id::new(("style", name)),
            picture,
            name,
            settings.is_dark == is_dark,
        ) {
            services.settings.change(|settings| settings.is_dark = is_dark);
        }
        let style = page.style.text().align(Align::Center);
        page.ui.text.draw(page.ui.canvas, name, label, style);
    }
}

fn show_accents(page: &mut Page, services: &mut Services) {
    const CIRCLE: f32 = 32.0;
    const HEIGHT: f32 = 44.0;
    page.title("Accent Color");
    let used = services.settings.settings().accent;
    let places = page.columns(AccentColor::ALL.len(), HEIGHT);
    for (color, place) in AccentColor::ALL.into_iter().zip(places) {
        let circle = Rect::centered_at(place.center(), Size::new(CIRCLE, CIRCLE));
        let id = Id::new(("accent", color.channels()));
        let control = page.ui.control(id, circle);
        page.ui
            .describe(id, circle, PartKind::Choice(color == used), &format!("{color:?}"));
        let shown = accent_of(color).color();
        page.ui.canvas.fill_circle(circle.center(), CIRCLE / 2.0, shown);
        let ring = circle.inset(-RING_GAP);
        let ring_radius = ring.width / 2.0;
        if color == used {
            page.ui.canvas.stroke_rounded(ring, ring_radius, RING_WIDTH, shown);
            page.style
                .symbol(page.ui, "object-select-symbolic", circle, Color::WHITE);
        } else if control.is_hovered {
            let hover = page.style.palette.control_hover;
            page.ui.canvas.stroke_rounded(ring, ring_radius, RING_WIDTH, hover);
        }
        page.style.outer_focus_ring(page.ui, control, circle, CIRCLE / 2.0);
        if control.is_clicked && color != used {
            services.settings.change(|settings| settings.accent = color);
        }
    }
}

/// Something to pick as the background.
enum Tile<'a> {
    Add,
    Plain,
    Picture(&'a Path, &'a Path),
}

fn show_backgrounds(
    page: &mut Page,
    services: &mut Services,
    thumbnails: &mut Thumbnails,
    backgrounds: &Backgrounds,
) -> Option<Ask> {
    const COLUMNS: usize = 3;
    const HEIGHT: f32 = 112.0;
    const SYMBOL_ROOM: f32 = 26.0;
    let settings = services.settings.settings().clone();
    let used = settings.wallpaper_file();
    let is_installed = |file: &Path| backgrounds.installed.iter().any(|known| known.file == file);
    let mut tiles = vec![Tile::Add, Tile::Plain];
    tiles.extend(
        used.filter(|file| !is_installed(file))
            .map(|file| Tile::Picture(file, file)),
    );
    let installed = backgrounds.installed.iter();
    tiles.extend(installed.map(|known| Tile::Picture(&known.file, &known.preview)));
    page.title("Background");
    let mut asks = false;
    for line in tiles.chunks(COLUMNS) {
        for (tile, place) in line.iter().zip(page.columns(COLUMNS, HEIGHT)) {
            let place = place.inset(RING_GAP);
            let (name, file, preview) = match tile {
                Tile::Add => ("Add Picture…", None, None),
                Tile::Plain => ("Plain Color", None, None),
                Tile::Picture(file, preview) => ("", Some(*file), Some(*preview)),
            };
            draw_picture(page, place, preview, thumbnails);
            if matches!(tile, Tile::Add) {
                let symbol = Rect::new(place.x, place.y, place.width, place.height - SYMBOL_ROOM);
                let color = page.style.palette.text;
                page.style.symbol(page.ui, "list-add-symbolic", symbol, color);
            }
            let is_add = matches!(tile, Tile::Add);
            let style = page.style.text().align(Align::Center);
            let lower = Rect::new(place.x, place.y + SYMBOL_ROOM, place.width, place.height - SYMBOL_ROOM);
            page.ui
                .text
                .draw(page.ui.canvas, name, if is_add { lower } else { place }, style);
            // Pictures show no name, so screen readers get the name of the file.
            let stem = file.and_then(|file| file.file_stem()).unwrap_or_default();
            let said = format!("{name} {}", stem.to_string_lossy());
            if pick(
                page,
                Id::new(("background", name, file)),
                place,
                &said,
                !is_add && file == used,
            ) {
                let chosen = file.map(|file| file.to_string_lossy().into_owned());
                asks |= is_add;
                if !is_add {
                    services
                        .settings
                        .change(|settings| settings.wallpaper = chosen.unwrap_or_default());
                }
            }
        }
    }
    asks.then_some(Ask::Wallpaper)
}

pub fn show(
    page: &mut Page,
    services: &mut Services,
    thumbnails: &mut Thumbnails,
    backgrounds: &Backgrounds,
) -> Option<Ask> {
    show_styles(page, services, thumbnails);
    show_accents(page, services);
    show_backgrounds(page, services, thumbnails, backgrounds)
}
