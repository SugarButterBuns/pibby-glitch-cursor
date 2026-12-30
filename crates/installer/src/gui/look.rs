//! Colours, fonts and the few widgets the app is made of. They are drawn here instead of taken
//! from egui so that every text can glitch without anything else in the window moving.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Color32, Context, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::glitch::Glitch;

pub const BG: Color32 = Color32::from_rgb(0x14, 0x19, 0x1b);
pub const FG: Color32 = Color32::from_rgb(0xe8, 0xec, 0xef);
pub const DIM: Color32 = Color32::from_rgb(0x8b, 0x97, 0x9e);
pub const ACCENT: Color32 = Color32::from_rgb(0xb4, 0xbf, 0xcb);
pub const FOOTER: Color32 = Color32::from_rgb(0x0f, 0x13, 0x14);
pub const PREVIEW: Color32 = Color32::from_rgb(0xc8, 0x78, 0xc8);
pub const FIELD: Color32 = Color32::from_rgb(0x1c, 0x22, 0x24);
pub const BUTTON: Color32 = Color32::from_rgb(0x2a, 0x32, 0x36);
const BUTTON_HOVER: Color32 = Color32::from_rgb(0x38, 0x43, 0x4a);
pub const BORDER: Color32 = Color32::from_rgb(0x3a, 0x45, 0x49);
const DISABLED: Color32 = Color32::from_rgb(0x55, 0x62, 0x6a);
const ON_ACCENT: Color32 = Color32::from_rgb(0x10, 0x14, 0x16);

const BOLD: &str = "bold";

/// Regular text; the size is in pixels at 100% scaling.
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// The usual text size.
pub const NORMAL: f32 = 12.0;

/// Uses the system's normal font. Falls back to egui's own, which also fills in missing characters.
pub fn install_fonts(ctx: &Context) {
    #[cfg(windows)]
    let candidates = {
        let folder = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
        [(folder.clone() + "segoeui.ttf", folder + "segoeuib.ttf")]
    };
    #[cfg(not(windows))]
    let candidates = [
        ("/usr/share/fonts/truetype/noto/NotoSans", "-"),
        ("/usr/share/fonts/noto/NotoSans", "-"),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans", ""),
        ("/usr/share/fonts/TTF/DejaVuSans", ""),
        ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans", ""),
        ("/usr/share/fonts/truetype/liberation/LiberationSans", "-"),
        ("/usr/share/fonts/liberation-sans/LiberationSans", "-"),
        ("/usr/share/fonts/liberation-sans-fonts/LiberationSans", "-"),
    ]
    .map(|(path, dash)| {
        let regular = if dash.is_empty() { String::new() } else { "-Regular".into() };
        (format!("{path}{regular}.ttf"), format!("{path}-Bold.ttf"))
    });

    let mut fonts = FontDefinitions::default();
    let mut fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // The monospace font knows the block characters the glitch effect uses
    fallback.extend(fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default());
    let mut families = [fallback.clone(), fallback];
    let read = |path: &String| std::fs::read(Path::new(path)).ok();
    if let Some(files) = candidates.iter().find_map(|(regular, bold)| Some([read(regular)?, read(bold)?])) {
        for ((family, data), name) in families.iter_mut().zip(files).zip(["system", "system bold"]) {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(data)));
            family.insert(0, name.into());
        }
    }
    let [regular, bold] = families;
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold);
    ctx.set_fonts(fonts);
}

/// How a piece of text looks.
#[derive(Clone)]
pub struct Style {
    pub font: FontId,
    pub colour: Color32,
    pub underline: bool,
    /// Break lines at this width
    pub width: f32,
}

impl Style {
    pub fn new(font: FontId, colour: Color32) -> Self {
        Self { font, colour, underline: false, width: f32::INFINITY }
    }

    pub fn underlined(self) -> Self {
        Self { underline: true, ..self }
    }

    pub fn wrapped(self, width: f32) -> Self {
        Self { width, ..self }
    }

    fn job(&self, text: &str) -> LayoutJob {
        let mut format = TextFormat::simple(self.font.clone(), self.colour);
        if self.underline {
            format.underline = Stroke::new(1.0, self.colour);
        }
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        job.wrap.max_width = self.width;
        job
    }

    /// One line, cut off with "…" at the style's width.
    fn single_line(&self, text: &str) -> LayoutJob {
        let mut job = self.job(text);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job
    }
}

/// Paints text at a place that was made for the unglitched text.
fn paint_text(ui: &Ui, g: &mut Glitch, rect: Rect, text: &str, style: &Style) {
    let style = Style { colour: g.colour(style.colour), ..style.clone() };
    let galley = ui.painter().layout_job(style.job(&g.text(text)));
    ui.painter().with_clip_rect(rect.expand(2.0)).galley(rect.min, galley, style.colour);
}

fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect.expand(2.0), 2.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);
    }
}

pub fn label(ui: &mut Ui, g: &mut Glitch, text: &str, style: &Style) -> Response {
    let size = ui.painter().layout_job(style.job(text)).size();
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    // Screen readers get the real text, however scrambled it is on screen
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    paint_text(ui, g, rect, text, style);
    response
}

/// Underlined text that does something. Returns whether it was clicked.
pub fn link(ui: &mut Ui, g: &mut Glitch, text: &str, style: &Style) -> bool {
    let style = style.clone().underlined();
    let size = ui.painter().layout_job(style.job(text)).size();
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, text));
    paint_text(ui, g, rect, text, &style);
    focus_ring(ui, &response);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Normal,
    /// The one most people will want
    Main,
}

/// Returns whether it was clicked.
pub fn button(ui: &mut Ui, g: &mut Glitch, text: &str, kind: ButtonKind, enabled: bool) -> bool {
    let mut style = Style::new(regular(NORMAL), FG);
    let size = ui.painter().layout_job(style.job(text)).size();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size((size + vec2(30.0, 16.0)).ceil(), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));

    let hovered = enabled && response.hovered();
    let (fill, colour) = match (enabled, kind) {
        (false, _) => (FIELD, DISABLED),
        (true, ButtonKind::Main) => (if hovered { Color32::WHITE } else { ACCENT }, ON_ACCENT),
        (true, ButtonKind::Normal) => (if hovered { BUTTON_HOVER } else { BUTTON }, FG),
    };
    style.colour = colour;
    ui.painter().rect(rect, 0.0, fill, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    // Only the letters of a button glitch, not their colour
    let galley = ui.painter().layout_job(style.job(&g.text(text)));
    let press = if response.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let at = rect.min + (rect.size() - size) / 2.0 + vec2(press, press);
    ui.painter().with_clip_rect(rect).galley(at, galley, colour);
    focus_ring(ui, &response);
    response.clicked()
}

/// Returns whether the box was just ticked or unticked.
pub fn checkbox(ui: &mut Ui, g: &mut Glitch, checked: &mut bool, text: &str, enabled: bool) -> bool {
    const BOX: f32 = 13.0;
    let style = Style::new(regular(NORMAL), if enabled { FG } else { DISABLED });
    let size = ui.painter().layout_job(style.job(text)).size();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(BOX + 7.0 + size.x, size.y.max(BOX)), sense);
    let clicked = response.clicked();
    if clicked {
        *checked = !*checked;
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *checked, text));

    let square = Rect::from_center_size(pos2(rect.left() + BOX / 2.0, rect.center().y), vec2(BOX, BOX));
    let fill = if enabled && response.hovered() { BUTTON_HOVER } else { FIELD };
    ui.painter().rect(square, 2.0, fill, Stroke::new(1.0, if enabled { DIM } else { BORDER }), StrokeKind::Inside);
    if *checked {
        let point = |x: f32, y: f32| square.min + vec2(x, y) * BOX;
        let tick = Stroke::new(2.0, style.colour);
        ui.painter().line_segment([point(0.22, 0.52), point(0.43, 0.74)], tick);
        ui.painter().line_segment([point(0.43, 0.74), point(0.8, 0.28)], tick);
    }
    let text_rect = Rect::from_min_size(pos2(rect.left() + BOX + 7.0, rect.center().y - size.y / 2.0), size);
    let galley = ui.painter().layout_job(style.job(&g.text(text)));
    ui.painter().with_clip_rect(text_rect.expand(2.0)).galley(text_rect.min, galley, style.colour);
    focus_ring(ui, &response);
    clicked
}

/// The height of a list row. It has to follow the font, or letters get cut off.
pub fn row_height(ui: &Ui) -> f32 {
    let line = ui.painter().layout_no_wrap("Ág".into(), regular(NORMAL), FG).size().y;
    (line + 8.0).max(22.0).ceil()
}

/// Text in a list's cell, cut off where the cell ends. Returns whether it was too long.
pub fn cell(ui: &Ui, rect: Rect, text: &str, colour: Color32) -> bool {
    let style = Style::new(regular(NORMAL), colour).wrapped((rect.width() - 12.0).max(1.0));
    let galley = ui.painter().layout_job(style.single_line(text));
    let at = pos2(rect.left() + 6.0, rect.center().y - galley.size().y / 2.0);
    let elided = galley.elided;
    ui.painter().galley(at, galley, colour);
    elided
}
