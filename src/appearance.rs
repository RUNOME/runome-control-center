//! The page for the style, the accent color and the background.

use rlibadwaita::{
    Accent, ColorScheme, Palette, draw_dunes,
    widgets::{Page, Thumbnails},
};
use rtk::reader::PartKind;
use rtk::{Align, Color, Point, Rect, Size, window::Id};
use runome_settings_daemon::settings::{AccentColor, Background};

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

/// Fills a rounded place with a background, where a picture is a plain color until it is ready.
fn draw_background(
    page: &mut Page,
    place: Rect,
    background: Background,
    scheme: ColorScheme,
    thumbnails: &mut Thumbnails,
) {
    // Pictures out of sight are not read, because there can be many.
    let file = match background {
        Background::Picture(file) if page.is_visible(place) => Some(file),
        _ => None,
    };
    let picture = file.and_then(|file| {
        let changed_at = file.metadata().and_then(|data| data.modified()).ok();
        let longest_px = (place.width * page.ui.canvas.scale()).ceil() as u32;
        thumbnails.get(file, changed_at, longest_px)
    });
    let color = page.style.palette.control;
    page.ui.canvas.draw_rounded(place, CARD_RADIUS, |canvas| {
        if background == Background::Standard {
            draw_dunes(canvas, place, scheme);
            return;
        }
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
        draw_background(page, picture, settings.background(), scheme, thumbnails);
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
    /// A background and what stands for it in the list.
    Choice(Background<'a>, Background<'a>),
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
    let used = settings.background();
    let same = |background| Tile::Choice(background, background);
    let mut tiles = vec![Tile::Add, same(Background::Standard), same(Background::Plain)];
    if let Background::Picture(file) = used
        && backgrounds.installed.iter().all(|known| known.file != file)
    {
        tiles.push(same(used));
    }
    let installed = backgrounds.installed.iter();
    tiles.extend(
        installed.map(|known| Tile::Choice(Background::Picture(&known.file), Background::Picture(&known.preview))),
    );
    page.title("Background");
    let mut asks = false;
    for line in tiles.chunks(COLUMNS) {
        for (tile, place) in line.iter().zip(page.columns(COLUMNS, HEIGHT)) {
            let place = place.inset(RING_GAP);
            let (background, preview) = match tile {
                Tile::Add => (None, Background::Plain),
                Tile::Choice(background, preview) => (Some(*background), *preview),
            };
            draw_background(page, place, preview, page.style.scheme, thumbnails);
            let name = match background {
                None => "Add Picture…",
                Some(Background::Plain) => "Plain Color",
                _ => "",
            };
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
            let said = match background {
                Some(Background::Picture(file)) => file.file_stem().unwrap_or_default().to_string_lossy(),
                Some(Background::Standard) => "Dunes".into(),
                _ => name.into(),
            };
            let id = Id::new(("background", format!("{background:?}")));
            if pick(page, id, place, &said, background == Some(used)) {
                match background {
                    Some(background) => services.settings.change(|settings| settings.set_background(background)),
                    None => asks = true,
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
