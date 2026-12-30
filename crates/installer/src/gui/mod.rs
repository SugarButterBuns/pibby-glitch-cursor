//! The app's window.

mod glitch;
mod lists;
mod look;
mod worker;

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    CentralPanel, Color32, ColorImage, Context, CursorIcon, Frame, IconData, Id, Key, Modal, Rect, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2, ViewportBuilder, ViewportCommand, pos2, vec2,
};
use pibby_core::credits::{MOD, SCRIPT};
use pibby_core::pointers;

use self::glitch::Glitch;
use self::lists::{CreditsWindow, DetailsWindow, open_page};
use self::look::{ACCENT, BG, ButtonKind, DIM, FG, FOOTER, Style, bold, regular};
use self::worker::{Action, Event, Worker};
use crate::backend::{Settings, Snapshot, System};
use crate::{APP_NAME, VERSION};

/// Left and right of everything.
const MARGIN: f32 = 22.0;
/// Width of the texts next to the preview.
const TEXT_WIDTH: f32 = 290.0;
/// The preview shows the arrow (24x32) at 4 times its size, with some room around it.
const PREVIEW_SCALE: f32 = 4.0;
const PREVIEW_SIZE: Vec2 = vec2(24.0 * 4.0 + 16.0, 32.0 * 4.0 + 16.0);
const FIRST_SIZE: Vec2 = vec2(486.0, 350.0);
/// One picture per game update at 60 fps, like the original cursor script.
const FRAME_TIME: f64 = 1.0 / pibby_core::FPS as f64;

/// Opens the window and returns when it is closed.
pub fn run(system: System, first: Snapshot) -> eframe::Result {
    let title = title();
    let mut options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(&title)
            .with_app_id("PibbyGlitchCursorInstaller")
            .with_icon(icon())
            .with_inner_size(FIRST_SIZE)
            .with_resizable(false)
            .with_maximize_button(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    // Waiting for the screen in every window would divide the frame rate by the number of windows.
    // `App::ui` asks for 60 pictures per second itself.
    options.glow_options.vsync = false;
    eframe::run_native(&title, options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, system, first)))))
}

fn title() -> String {
    format!("{APP_NAME} Installer v{VERSION}")
}

fn icon() -> Arc<IconData> {
    static ICON: std::sync::LazyLock<Arc<IconData>> = std::sync::LazyLock::new(|| {
        let icon = pointers::icon().enlarged(2);
        let (width, height) = (icon.width() as u32, icon.height() as u32);
        Arc::new(IconData { rgba: icon.bytes().to_vec(), width, height })
    });
    ICON.clone()
}

/// A question or message in front of the window.
enum Dialog {
    /// Yes starts the action
    Ask {
        text: String,
        action: Action,
    },
    Tell {
        text: String,
    },
}

pub struct App {
    worker: Worker,
    settings: Settings,
    snapshot: Snapshot,
    back_up: bool,
    glitch_on: bool,
    glitch: Glitch,
    dialog: Option<Dialog>,
    details: Option<DetailsWindow>,
    credits: Option<CreditsWindow>,
    preview: Preview,
    window_size: Vec2,
    shown_title: String,
}

impl App {
    pub fn new(ctx: &Context, system: System, first: Snapshot) -> Self {
        look::install_fonts(ctx);
        ctx.set_theme(eframe::egui::Theme::Dark);
        let settings = Settings::new(&system.data_dir());
        let waker = ctx.clone();
        Self {
            worker: Worker::start(system, first.clone(), move || waker.request_repaint()),
            glitch_on: settings.glitch_windows(),
            settings,
            back_up: first.has_custom && !first.installed,
            snapshot: first,
            glitch: Glitch::new(fastrand::u64(..)),
            dialog: None,
            details: None,
            credits: None,
            preview: Preview::new(ctx),
            window_size: Vec2::ZERO,
            shown_title: title(),
        }
    }

    fn handle_events(&mut self) {
        while let Some(event) = self.worker.next_event() {
            match event {
                Event::Changed(now) => {
                    self.back_up = now.has_custom && !now.installed;
                    self.snapshot = now;
                }
                Event::Finished { action, error, now } => {
                    if let Some(now) = now {
                        self.back_up &= !now.installed;
                        self.snapshot = now;
                    }
                    let text = match (error, action) {
                        (Some(error), _) => format!("Something went wrong:\n\n{error}"),
                        (None, Action::Install { .. }) if cfg!(windows) => "Installed Successfully!".into(),
                        (None, Action::Install { .. }) => "Installed Successfully!\n\n\
                             Log out and back in if some apps still show the old cursor."
                            .into(),
                        (None, Action::Restore) => "Your previous cursors are back.".into(),
                        (None, Action::Uninstall) => continue,
                    };
                    self.dialog = Some(Dialog::Tell { text });
                }
                Event::Lost => {
                    let text = "Something went wrong:\n\nPlease close the app and start it again.".into();
                    self.dialog = Some(Dialog::Tell { text });
                }
            }
        }
    }

    fn start_install(&mut self) {
        let action = Action::Install { backup_first: self.back_up && !self.snapshot.installed };
        match &self.snapshot.backup {
            Some(old) if action == (Action::Install { backup_first: true }) => {
                let text = format!(
                    "Replace your existing backup (\"{}\", {}) with your current cursors?",
                    old.name, old.created
                );
                self.dialog = Some(Dialog::Ask { text, action });
            }
            _ => self.worker.start_action(action),
        }
    }

    fn ask_uninstall(&mut self) {
        let mut text = "Remove the Pibby Glitch Cursor and switch to the standard system cursors?".to_owned();
        if self.snapshot.backup.is_some() {
            text += "\n\nYour backup is kept: use Restore to get your old cursors back.";
        }
        self.dialog = Some(Dialog::Ask { text, action: Action::Uninstall });
    }

    fn ask_restore(&mut self) {
        if let Some(backup) = &self.snapshot.backup {
            let text = format!("Restore \"{}\" from {}?", backup.name, backup.created);
            self.dialog = Some(Dialog::Ask { text, action: Action::Restore });
        }
    }

    /// Draws everything and returns how much room it takes.
    fn contents(&mut self, ui: &mut Ui) -> Vec2 {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let origin = ui.max_rect().min;
        let mut right: f32 = 0.0;
        let mut row = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            let response = ui.horizontal_top(|ui| {
                ui.add_space(MARGIN);
                add(ui);
            });
            right = right.max(response.response.rect.right() + MARGIN);
        };

        ui.add_space(20.0);
        row(ui, &mut |ui| {
            self.preview.show(ui);
            ui.add_space(18.0);
            ui.vertical(|ui| self.information(ui));
        });

        let ready = !self.worker.is_busy();
        ui.add_space(14.0);
        row(ui, &mut |ui| {
            let enabled = ready && !self.snapshot.installed;
            let text = "Back up my current cursors before installing";
            look::checkbox(ui, &mut self.glitch, &mut self.back_up, text, enabled);
        });
        ui.add_space(7.0);
        row(ui, &mut |ui| {
            if look::checkbox(ui, &mut self.glitch, &mut self.glitch_on, "Glitch effect on every window", true) {
                self.settings.set_glitch_windows(self.glitch_on);
            }
        });
        ui.add_space(14.0);
        row(ui, &mut |ui| {
            let g = &mut self.glitch;
            let install = if self.snapshot.installed { "Reinstall" } else { "Install" };
            let install = look::button(ui, g, install, ButtonKind::Main, ready);
            ui.add_space(8.0);
            let uninstall = look::button(ui, g, "Uninstall", ButtonKind::Normal, ready && self.snapshot.installed);
            ui.add_space(8.0);
            let has_backup = self.snapshot.backup.is_some();
            let restore = look::button(ui, g, "Restore backup", ButtonKind::Normal, ready && has_backup);
            if install {
                self.start_install();
            } else if uninstall {
                self.ask_uninstall();
            } else if restore {
                self.ask_restore();
            }
        });
        ui.add_space(14.0);

        // credits footer, on a darker strip that reaches the bottom of the window
        let strip = Rect::from_min_max(pos2(origin.x, ui.cursor().top()), ui.max_rect().max);
        ui.painter().rect_filled(strip, 0.0, FOOTER);
        let plain = Style::new(regular(10.7), DIM);
        let linked = Style::new(regular(10.7), ACCENT);
        let strong = Style::new(bold(10.7), ACCENT);
        ui.add_space(8.0);
        row(ui, &mut |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let g = &mut self.glitch;
            look::label(ui, g, "Based on the", &plain);
            if look::link(ui, g, SCRIPT.title, &linked) {
                open_page(ui.ctx(), SCRIPT.url);
            }
            look::label(ui, g, "by", &plain);
            if look::link(ui, g, SCRIPT.author, &strong) {
                open_page(ui.ctx(), SCRIPT.author_url);
            }
        });
        ui.add_space(3.0);
        row(ui, &mut |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let g = &mut self.glitch;
            look::label(ui, g, "Cursor art from", &plain);
            if look::link(ui, g, MOD.title, &strong) {
                open_page(ui.ctx(), MOD.url);
            }
            look::label(ui, g, "by the Pibby: Apocalypse Team · CC BY-NC 4.0 ·", &plain);
            if look::link(ui, g, "Credits…", &strong) {
                self.credits = Some(CreditsWindow::open(ui.ctx()));
            }
        });
        ui.add_space(9.0);
        vec2((right - origin.x).max(FIRST_SIZE.x), ui.cursor().top() - origin.y)
    }

    /// Name, version and what was detected.
    fn information(&mut self, ui: &mut Ui) {
        let (g, d) = (&mut self.glitch, &self.snapshot.detection);
        let dim = Style::new(regular(look::NORMAL), DIM);
        let wrapped = dim.clone().wrapped(TEXT_WIDTH);
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            look::label(ui, g, APP_NAME, &Style::new(bold(21.3), FG));
            ui.add_space(6.0);
            look::label(ui, g, &format!("v{VERSION}"), &dim);
        });
        look::label(ui, g, "Fully glitched animated pointer set", &dim);
        ui.add_space(12.0);
        look::label(ui, g, "DETECTED", &Style::new(bold(10.7), DIM));
        look::label(ui, g, &d.name, &Style::new(bold(14.7), FG).wrapped(TEXT_WIDTH));
        look::label(ui, g, &d.summary, &wrapped);
        ui.add_space(2.0);
        if look::link(ui, g, "Details…", &Style::new(regular(look::NORMAL), ACCENT)) {
            self.details = Some(DetailsWindow::open(ui.ctx(), d.clone()));
        }
        ui.add_space(8.0);
        let backup = match &self.snapshot.backup {
            Some(b) => format!("Backup: \"{}\" from {}", b.name, b.created),
            None => "No backup yet.".into(),
        };
        look::label(ui, g, &backup, &wrapped);
    }

    fn show_dialog(&mut self, ctx: &Context) {
        let Some(dialog) = &self.dialog else { return };
        let g = &mut self.glitch;
        let frame = Frame::new().fill(BG).stroke(Stroke::new(1.0, ACCENT)).inner_margin(18.0);
        let modal = Modal::new(Id::unique("dialog")).frame(frame).backdrop_color(Color32::from_black_alpha(150));
        // Some(true): yes, Some(false): no or OK
        let answer = modal.show(ctx, |ui| {
            let (Dialog::Ask { text, .. } | Dialog::Tell { text }) = dialog;
            look::label(ui, g, text, &Style::new(regular(13.0), FG).wrapped(340.0));
            ui.add_space(16.0);
            let enter = ui.input(|i| i.key_pressed(Key::Enter)) && ui.memory(|m| m.focused().is_none());
            ui.horizontal(|ui| match dialog {
                Dialog::Ask { .. } => {
                    let yes = look::button(ui, g, "Yes", ButtonKind::Main, true) || enter;
                    ui.add_space(8.0);
                    let no = look::button(ui, g, "No", ButtonKind::Normal, true);
                    if yes { Some(true) } else { no.then_some(false) }
                }
                Dialog::Tell { .. } => (look::button(ui, g, "OK", ButtonKind::Main, true) || enter).then_some(false),
            })
            .inner
        });
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let Some(yes) = answer.inner.or(escape.then_some(false)) else {
            return;
        };
        if let Some(Dialog::Ask { action, .. }) = self.dialog.take()
            && yes
        {
            self.worker.start_action(action);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_events();
        self.glitch.begin(self.glitch_on, ctx.input(|i| i.time));

        let needed = CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| self.contents(ui)).inner;
        self.show_dialog(&ctx);
        self.glitch.paint_bars(&ctx);

        // The window can't be resized by hand: it always fits what is in it
        let needed = needed.ceil();
        if needed != self.window_size {
            self.window_size = needed;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(needed));
        }
        let normal_title = title();
        let new_title = self.glitch.title(&normal_title);
        if new_title != self.shown_title {
            self.shown_title = new_title.into_owned();
            ctx.send_viewport_cmd(ViewportCommand::Title(self.shown_title.clone()));
        }

        if self.details.as_mut().is_some_and(|w| !w.show(&ctx, self.glitch_on)) {
            self.details = None;
        }
        if self.credits.as_mut().is_some_and(|w| !w.show(&ctx, self.glitch_on)) {
            self.credits = None;
        }

        if self.worker.is_busy() {
            ctx.set_cursor_icon(CursorIcon::Wait);
        }
        ctx.request_repaint_after(Duration::from_secs_f64(FRAME_TIME));
    }
}

/// The animated arrow.
struct Preview {
    frames: Vec<TextureHandle>,
    current: usize,
    next_at: f64,
}

impl Preview {
    fn new(ctx: &Context) -> Self {
        let frames = pointers::arrow_frames().into_iter().enumerate().map(|(i, frame)| {
            let image = ColorImage::from_rgba_unmultiplied([frame.width(), frame.height()], frame.bytes());
            ctx.load_texture(format!("arrow {i}"), image, TextureOptions::NEAREST)
        });
        Self { frames: frames.collect(), current: 0, next_at: 0.0 }
    }

    fn show(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if now >= self.next_at {
            self.current = (self.current + 1) % self.frames.len();
            // on time for the next one, but without rushing to catch up after a pause
            self.next_at = (self.next_at + FRAME_TIME).max(now);
        }
        let (rect, _) = ui.allocate_exact_size(PREVIEW_SIZE, Sense::hover());
        ui.painter().rect_filled(rect, 0.0, look::PREVIEW);
        let texture = &self.frames[self.current];
        // Whole screen pixels per art pixel, or some would come out bigger than others
        let pixels = ui.ctx().pixels_per_point();
        let scale = (PREVIEW_SCALE * pixels).round().max(1.0) / pixels;
        let size = texture.resolution_vec2() * scale;
        let corner = ((rect.center() - size / 2.0) * pixels).round() / pixels;
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), Rect::from_min_size(corner, size), whole, Color32::WHITE);
    }
}
