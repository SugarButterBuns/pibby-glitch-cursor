//! The two windows that open next to the main one: Details and Credits.

use std::collections::BTreeSet;

use eframe::egui::{
    CentralPanel, Context, CursorIcon, Frame, OpenUrl, Rect, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, ViewportBuilder, ViewportCommand, ViewportId, WidgetInfo, pos2, vec2,
};
use pibby_core::credits::{MOD, MOD_CREDITS, SCRIPT};

use super::glitch::Glitch;
use super::look::{self, ACCENT, BG, BORDER, BUTTON, ButtonKind, DIM, FG, FIELD, Style, bold, regular};
use crate::backend::Detection;

const MARGIN: f32 = 14.0;

/// Shows a window of its own for as long as this is called. Returns false once it was closed.
fn side_window(
    ctx: &Context,
    id: &str,
    title: &str,
    size: Vec2,
    glitch: &mut Glitch,
    glitch_on: bool,
    content: impl FnOnce(&mut Ui, &mut Glitch) -> bool,
) -> bool {
    glitch.begin(glitch_on, ctx.input(|i| i.time));
    let builder = ViewportBuilder::default()
        .with_title(glitch.title(title))
        .with_icon(super::icon())
        .with_inner_size(size)
        .with_min_inner_size(vec2(420.0, 240.0));
    let mut content = Some(content);
    ctx.show_viewport_immediate(ViewportId::from_hash_of(id), builder, |ui, _| {
        let mut open = !ui.input(|i| i.viewport().close_requested());
        // egui may call this more than once per picture; the content is drawn the first time
        if let Some(content) = content.take() {
            CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| open &= !content(ui, glitch));
            glitch.paint_bars(ui.ctx());
        }
        open
    })
}

/// Puts `list` between a header and a row of buttons, filling the rest of the window.
fn list_area(ui: &mut Ui, id: &str, below: f32, header: impl FnOnce(&Ui, Rect), rows: impl FnOnce(&mut Ui)) {
    let row = look::row_height(ui);
    let height = (ui.available_height() - below).max(3.0 * row);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let rect = rect.shrink2(vec2(MARGIN, 0.0));
    ui.painter().rect_filled(rect, 0.0, FIELD);
    let (head, body) = rect.split_top_bottom_at_y(rect.top() + row + 2.0);
    ui.painter().rect_filled(head, 0.0, BUTTON);
    header(ui, head);
    let mut body_ui = ui.new_child(eframe::egui::UiBuilder::new().max_rect(body.shrink(1.0)));
    ScrollArea::vertical().id_salt(id).auto_shrink(false).show(&mut body_ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        rows(ui);
    });
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

/// Splits a row into cells of the given widths; the last cell gets the rest.
fn columns<const N: usize>(row: Rect, widths: [f32; N]) -> [Rect; N] {
    let mut left = row.left();
    let mut n = 0;
    widths.map(|width| {
        n += 1;
        let right = if n == N { row.right() } else { (left + width).min(row.right()) };
        let cell = Rect::from_x_y_ranges(left..=right, row.y_range());
        left = right;
        cell
    })
}

/// Every pointer of the detected cursor set, and where it comes from.
pub struct DetailsWindow {
    detection: Detection,
    glitch: Glitch,
}

impl DetailsWindow {
    const ID: &str = "details";
    const COLUMNS: [f32; 3] = [150.0, 170.0, 420.0];

    pub fn open(ctx: &Context, detection: Detection) -> Self {
        // in case the window is open already, behind others
        ctx.send_viewport_cmd_to(ViewportId::from_hash_of(Self::ID), ViewportCommand::Focus);
        Self { detection, glitch: Glitch::new(fastrand::u64(..)) }
    }

    /// Returns false once the window was closed.
    pub fn show(&mut self, ctx: &Context, glitch_on: bool) -> bool {
        let Self { detection: d, glitch } = self;
        let title = format!("Detected cursors: {}", d.name);
        let size = vec2(770.0, 140.0 + 24.0 * (d.pointers.len() + 1) as f32);
        side_window(ctx, Self::ID, &title, size, glitch, glitch_on, |ui, g| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let width = ui.available_width() - 2.0 * MARGIN;
            Frame::new().inner_margin(MARGIN).show(ui, |ui| {
                look::label(ui, g, &d.name, &Style::new(bold(16.0), FG).wrapped(width));
                ui.add_space(2.0);
                let mut text = d.summary.clone();
                if let Some(source) = &d.source {
                    text += &format!("\nFolder: {}", source.display());
                }
                look::label(ui, g, &text, &Style::new(regular(look::NORMAL), DIM).wrapped(width));
            });
            let header = |ui: &Ui, rect: Rect| {
                for (cell, name) in columns(rect, Self::COLUMNS).into_iter().zip(["Pointer", "Comes from", "File"]) {
                    look::cell(ui, cell, name, FG);
                }
            };
            list_area(ui, "pointers", 58.0, header, |ui| {
                let height = look::row_height(ui);
                for p in &d.pointers {
                    let origin = if p.exists { p.origin.clone() } else { format!("{}  (FILE MISSING)", p.origin) };
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                    let [a, b, c] = columns(rect, Self::COLUMNS);
                    look::cell(ui, a, p.label, FG);
                    look::cell(ui, b, &origin, FG);
                    let cut_off = look::cell(ui, c, &p.file, FG);
                    let all = format!("{}, {origin}, {}", p.label, p.file);
                    response.widget_info(|| WidgetInfo::labeled(Role::Row, true, &all));
                    if cut_off {
                        response.on_hover_text(&p.file);
                    }
                }
            });
            ui.add_space(14.0);
            ui.vertical_centered(|ui| look::button(ui, g, "Close", ButtonKind::Normal, true)).inner
        })
    }
}

/// Everybody who made something this cursor set is based on.
pub struct CreditsWindow {
    /// Headings whose names are folded away
    folded: BTreeSet<&'static str>,
    glitch: Glitch,
}

enum Line {
    Heading { text: String, key: &'static str },
    Person { name: &'static str, role: &'static str, url: Option<&'static str> },
}

impl CreditsWindow {
    const ID: &str = "credits";
    const COLUMNS: [f32; 2] = [240.0, 440.0];

    pub fn open(ctx: &Context) -> Self {
        ctx.send_viewport_cmd_to(ViewportId::from_hash_of(Self::ID), ViewportCommand::Focus);
        Self { folded: BTreeSet::new(), glitch: Glitch::new(fastrand::u64(..)) }
    }

    /// The list as it is unfolded right now, each line with its depth.
    fn lines(&self) -> Vec<(usize, Line)> {
        let heading = |text: String, key| Line::Heading { text, key };
        let mut out = vec![(0, heading(SCRIPT.title.into(), SCRIPT.title))];
        if !self.folded.contains(SCRIPT.title) {
            out.push((1, Line::Person { name: SCRIPT.author, role: SCRIPT.role, url: Some(SCRIPT.author_url) }));
        }
        out.push((0, heading(format!("{} Team", MOD.title), MOD.title)));
        if !self.folded.contains(MOD.title) {
            for group in MOD_CREDITS {
                out.push((1, heading(group.name.into(), group.name)));
                if !self.folded.contains(group.name) {
                    let person =
                        |p: &pibby_core::credits::Person| Line::Person { name: p.name, role: p.role, url: p.url };
                    out.extend(group.people.iter().map(|p| (2, person(p))));
                }
            }
        }
        out
    }

    /// Returns false once the window was closed.
    pub fn show(&mut self, ctx: &Context, glitch_on: bool) -> bool {
        let lines = self.lines();
        let Self { folded, glitch } = self;
        side_window(ctx, Self::ID, "Credits", vec2(710.0, 620.0), glitch, glitch_on, |ui, g| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            Frame::new().inner_margin(MARGIN).show(ui, |ui| {
                look::label(ui, g, "Credits", &Style::new(bold(17.0), FG));
                ui.add_space(4.0);
                let intro = format!(
                    "Based on the {} by {} ({}).\nCursor art from {}, licensed {}.\n\
                     Double-click a name to open their page.",
                    SCRIPT.title, SCRIPT.author, SCRIPT.role, MOD.title, MOD.license
                );
                let width = ui.available_width();
                look::label(ui, g, &intro, &Style::new(regular(look::NORMAL), DIM).wrapped(width));
            });
            let header = |ui: &Ui, rect: Rect| {
                for (cell, name) in columns(rect, Self::COLUMNS).into_iter().zip(["Name", "Role"]) {
                    look::cell(ui, cell, name, FG);
                }
            };
            list_area(ui, "people", 58.0, header, |ui| {
                for (depth, line) in lines {
                    credits_line(ui, depth, line, folded);
                }
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space(MARGIN);
                if look::button(ui, g, "Script page", ButtonKind::Normal, true) {
                    open_page(ui.ctx(), SCRIPT.url);
                }
                ui.add_space(8.0);
                if look::button(ui, g, &format!("{} page", MOD.title), ButtonKind::Normal, true) {
                    open_page(ui.ctx(), MOD.url);
                }
                ui.add_space(8.0);
                look::button(ui, g, "Close", ButtonKind::Normal, true)
            })
            .inner
        })
    }
}

fn credits_line(ui: &mut Ui, depth: usize, line: Line, folded: &mut BTreeSet<&'static str>) {
    const INDENT: f32 = 18.0;
    let size = vec2(ui.available_width(), look::row_height(ui));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 0.0, BUTTON);
    }
    let left = rect.left() + INDENT * depth as f32;
    match line {
        Line::Heading { text, key } => {
            let open = !folded.contains(key);
            let middle = pos2(left + 11.0, rect.center().y);
            let corners =
                if open { [(-4.0, -2.0), (4.0, -2.0), (0.0, 3.0)] } else { [(-2.0, -4.0), (3.0, 0.0), (-2.0, 4.0)] };
            let corners = corners.map(|(x, y)| middle + vec2(x, y)).to_vec();
            ui.painter().add(Shape::convex_polygon(corners, DIM, Stroke::NONE));
            look::cell(ui, rect.with_min_x(left + INDENT), &text, FG);
            response.widget_info(|| WidgetInfo::selected(Role::TreeItem, true, open, &text));
            if response.clicked() {
                if open {
                    folded.insert(key)
                } else {
                    folded.remove(key)
                };
            }
        }
        Line::Person { name, role, url } => {
            let [first, second] = columns(rect, CreditsWindow::COLUMNS);
            let colour = if url.is_some() { ACCENT } else { FG };
            look::cell(ui, first.with_min_x(left + INDENT), name, colour);
            look::cell(ui, second, role, DIM);
            response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, true, format!("{name}: {role}")));
            if let Some(url) = url {
                // a double-click with the mouse, or Enter with the keyboard
                let enter = response.has_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter));
                if response.double_clicked() || enter {
                    open_page(ui.ctx(), url);
                }
                response.on_hover_cursor(CursorIcon::PointingHand);
            }
        }
    }
}

/// Opens a page in the user's own browser. The app itself never goes online.
pub fn open_page(ctx: &Context, url: &str) {
    ctx.open_url(OpenUrl::new_tab(url));
}
