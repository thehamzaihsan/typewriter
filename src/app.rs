//! App state, input handling, paper rendering, composition. OWNER: main agent.

use std::{
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Application, BoxShadow, Bounds, Context, FocusHandle, KeyDownEvent, ModifiersChangedEvent,
    MouseButton, PromptLevel, SharedString, Task, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    hsla, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba, size,
};

use crate::{
    doc::{Outcome, Page},
    machine::{self, Geom},
    settings::{BackspaceMode, Settings},
    sound::{Sfx, Sound},
    stats::{self, Stats},
    storage::{self, DocEntry},
    toolbar::{self, Action, Menu, OnAction},
};

pub const APP_ID: &str = "dev.typewriter.Typewriter";

pub fn run() {
    Application::new().run(|cx: &mut App| {
        crate::fonts::load(cx);
        let bounds = Bounds::centered(None, size(px(1200.), px(900.)), cx);
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Typewriter".into()),
                        ..Default::default()
                    }),
                    app_id: Some(APP_ID.into()),
                    window_min_size: Some(size(px(760.), px(560.))),
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| Typewriter::new(window, cx)),
            )
            .expect("failed to open window");
        handle
            .update(cx, |view, window, cx| {
                window.focus(&view.focus_handle);
                let weak = cx.entity().downgrade();
                window.on_window_should_close(cx, move |window, cx| {
                    weak.update(cx, |this, cx| this.request(After::Close, window, cx))
                        .unwrap_or(true)
                });
            })
            .ok();
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.activate(true);
    });
}

/// What to do once unsaved changes have been dealt with.
#[derive(Clone, Debug)]
enum After {
    Close,
    Quit,
    New,
    Open(PathBuf),
}

pub struct Typewriter {
    focus_handle: FocusHandle,
    page: Page,
    settings: Settings,
    sound: Sound,
    path: PathBuf,
    dirty: bool,
    autosave: Option<Task<()>>,
    confirming: bool,
    stats: Stats,

    toolbar_visible: bool,
    menu: Menu,
    docs: Vec<DocEntry>,
    alt_armed: bool,
    toast: Option<(SharedString, Instant)>,
    started: Instant,
    last_title: String,

    // Animated carriage position, in columns / rows.
    carriage_x: f32,
    feed_y: f32,
    returning: bool,
    last_frame: Instant,
    last_strike: Option<Instant>,
}

impl Typewriter {
    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        Self {
            focus_handle: cx.focus_handle(),
            page: Page::new(settings.columns),
            sound: Sound::new(),
            path: storage::new_doc_path(),
            dirty: false,
            autosave: None,
            confirming: false,
            stats: Stats::new(),
            toolbar_visible: false,
            menu: Menu::None,
            docs: storage::list_docs(),
            alt_armed: false,
            toast: None,
            started: Instant::now(),
            last_title: String::new(),
            // Start slightly scrolled so the sheet visibly feeds in on launch.
            carriage_x: 0.0,
            feed_y: -6.0,
            returning: false,
            last_frame: Instant::now(),
            last_strike: None,
            settings,
        }
    }

    // ---------------------------------------------------------------- sound

    fn play(&self, sfx: Sfx) {
        if self.settings.sound {
            self.sound.play(sfx, self.settings.volume);
        }
    }

    fn after_advance(&mut self, outcome: Outcome, sfx: Sfx) {
        match outcome {
            Outcome::Advanced { bell } => {
                self.play(sfx);
                if bell && self.settings.bell {
                    self.play(Sfx::Bell);
                }
            }
            Outcome::Locked => self.play(Sfx::Lock),
        }
    }

    // ---------------------------------------------------------------- files

    fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        if !self.settings.autosave {
            return;
        }
        self.autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;
            this.update(cx, |this, cx| this.save_now(cx)).ok();
        }));
    }

    fn save_now(&mut self, cx: &mut Context<Self>) {
        self.autosave = None;
        if !self.dirty {
            return;
        }
        // Don't litter the folder with blank sheets.
        if self.page.is_empty() && !self.path.exists() {
            self.dirty = false;
            return;
        }
        match storage::save(&self.path, &self.page.to_markdown()) {
            Ok(()) => self.dirty = false,
            Err(err) => self.show_toast(format!("Could not save: {err}")),
        }
        cx.notify();
    }

    fn explicit_save(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        let was_blank = self.page.is_empty() && !self.path.exists();
        self.save_now(cx);
        if was_blank {
            self.show_toast("Nothing typed yet");
        } else if !self.dirty {
            self.show_toast(format!(
                "Saved to ~/Documents/typewriter/{}",
                self.path.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
    }

    /// Unsaved work that would be lost (a blank, never-saved sheet doesn't count).
    fn has_unsaved_changes(&self) -> bool {
        self.dirty && !(self.page.is_empty() && !self.path.exists())
    }

    /// Run `after`, first asking Save / Don't Save / Cancel if there are unsaved
    /// changes. Returns true if it was carried out immediately.
    fn request(&mut self, after: After, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.settings.autosave {
            self.save_now(cx);
        }
        if !self.has_unsaved_changes() {
            self.dirty = false;
            // A window close in progress completes on its own once we return true.
            if !matches!(after, After::Close) {
                self.finish(after, window, cx);
            }
            return true;
        }
        if self.confirming {
            return false;
        }
        self.confirming = true;
        self.menu = Menu::None;
        let name = storage::display_name(&self.path);
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Save changes to \u{201c}{name}\u{201d}?"),
            Some("Your changes will be lost if you don't save them."),
            &["Save", "Don't Save", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await.ok();
            this.update_in(cx, |this, window, cx| {
                this.confirming = false;
                match answer {
                    Some(0) => {
                        this.save_now(cx);
                        if !this.dirty {
                            this.finish(after, window, cx);
                        }
                    }
                    Some(1) => {
                        this.dirty = false;
                        this.autosave = None;
                        this.finish(after, window, cx);
                    }
                    _ => window.focus(&this.focus_handle),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        false
    }

    fn finish(&mut self, after: After, window: &mut Window, cx: &mut Context<Self>) {
        match after {
            After::Close => window.remove_window(),
            After::Quit => cx.quit(),
            After::New => self.new_doc(cx),
            After::Open(path) => self.open_doc(path, cx),
        }
    }

    fn new_doc(&mut self, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.page = Page::new(self.settings.columns);
        self.path = storage::new_doc_path();
        self.dirty = false;
        // Feed a fresh sheet in from below.
        self.feed_y = -8.0;
        self.carriage_x = 0.0;
        self.play(Sfx::Return);
        self.show_toast("New sheet");
    }

    fn open_doc(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.save_now(cx);
        match storage::load(&path) {
            Ok(text) => {
                self.page = Page::from_markdown(&text, self.settings.columns);
                self.path = path;
                self.dirty = false;
                self.feed_y = self.page.row as f32 - 6.0;
                self.carriage_x = self.page.col as f32;
                self.play(Sfx::LineFeed);
            }
            Err(err) => self.show_toast(format!("Could not open: {err}")),
        }
    }

    fn export(&mut self, format: crate::export::Format) {
        if self.page.is_empty() {
            self.show_toast("Nothing to export yet");
            return;
        }
        match crate::export::export(&self.page, &self.settings, &self.path, format) {
            Ok(files) => {
                let first = files.first().cloned().unwrap_or_default();
                let more = if files.len() > 1 { format!(" (+{} more)", files.len() - 1) } else { String::new() };
                self.show_toast(format!(
                    "Exported to ~/Documents/typewriter/exports/{}{more}",
                    first.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
            Err(err) => self.show_toast(format!("Export failed: {err}")),
        }
    }

    fn refresh_docs(&mut self) {
        self.docs = storage::list_docs();
    }

    fn show_toast(&mut self, msg: impl Into<SharedString>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn set_toolbar(&mut self, visible: bool) {
        self.toolbar_visible = visible;
        if visible {
            self.refresh_docs();
        } else {
            self.menu = Menu::None;
        }
    }

    fn apply_settings(&mut self, new: Settings) {
        if new.columns != self.settings.columns {
            self.page.set_columns(new.columns);
        }
        self.settings = new;
        self.settings.save();
    }

    fn handle_action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::NewDoc => {
                self.menu = Menu::None;
                self.request(After::New, window, cx);
            }
            Action::OpenDoc(path) => {
                self.menu = Menu::None;
                self.request(After::Open(path), window, cx);
            }
            Action::Save => {
                self.menu = Menu::None;
                self.explicit_save(cx);
            }
            Action::Export(format) => {
                self.menu = Menu::None;
                self.export(format);
            }
            Action::RevealFolder => {
                self.menu = Menu::None;
                let dir = storage::docs_dir();
                let opener = if cfg!(target_os = "macos") {
                    "open"
                } else if cfg!(windows) {
                    "explorer"
                } else {
                    "xdg-open"
                };
                if let Err(err) = std::process::Command::new(opener).arg(&dir).spawn() {
                    self.show_toast(format!("Could not open folder: {err}"));
                }
            }
            Action::UpdateSettings(settings) => self.apply_settings(settings),
            Action::SetMenu(menu) => {
                if menu != Menu::None {
                    self.refresh_docs();
                }
                self.menu = menu;
            }
            Action::HideToolbar => self.set_toolbar(false),
            Action::Quit => {
                self.request(After::Quit, window, cx);
            }
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    // ---------------------------------------------------------------- input

    fn on_modifiers(&mut self, ev: &ModifiersChangedEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = ev.modifiers;
        let alt_only = m.alt && !m.control && !m.shift && !m.platform && !m.function;
        if alt_only {
            self.alt_armed = true;
        } else if !m.alt && self.alt_armed && !m.control && !m.shift && !m.platform {
            self.alt_armed = false;
            let show = !self.toolbar_visible;
            self.set_toolbar(show);
            cx.notify();
        } else {
            self.alt_armed = false;
        }
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.alt_armed = false;
        let ks = &ev.keystroke;
        let m = ks.modifiers;
        let key = ks.key.as_str();

        if m.control || m.platform {
            match key {
                "s" => self.explicit_save(cx),
                "n" => {
                    self.request(After::New, window, cx);
                }
                "o" => {
                    self.set_toolbar(true);
                    self.menu = Menu::File;
                }
                "q" => {
                    self.request(After::Quit, window, cx);
                }
                "e" => self.export(crate::export::Format::Pdf),
                "m" => {
                    let mut s = self.settings.clone();
                    s.sound = !s.sound;
                    self.show_toast(if s.sound { "Sound on" } else { "Muted" });
                    self.apply_settings(s);
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if m.alt {
            return;
        }

        let held = ev.is_held;
        let mut changed = false;
        match key {
            "escape" => {
                if self.menu != Menu::None {
                    self.menu = Menu::None;
                } else if self.toolbar_visible {
                    self.set_toolbar(false);
                }
            }
            "enter" => {
                if held {
                    return;
                }
                let sfx = if self.page.col > 0 { Sfx::Return } else { Sfx::LineFeed };
                self.page.carriage_return();
                self.returning = true;
                self.play(sfx);
                changed = true;
            }
            "backspace" => match self.settings.backspace {
                BackspaceMode::Disabled => self.play(Sfx::Lock),
                mode => {
                    if self.page.backspace(mode == BackspaceMode::Erase) {
                        self.play(Sfx::Backspace);
                        changed = mode == BackspaceMode::Erase;
                    } else {
                        self.play(Sfx::Lock);
                    }
                }
            },
            "left" => {
                // Carriage release: nudge the carriage back without erasing.
                if self.settings.backspace != BackspaceMode::Disabled && self.page.backspace(false)
                {
                    self.play(Sfx::Backspace);
                }
            }
            "right" | "space" => {
                if key == "space" && !held {
                    self.stats.record();
                }
                let o = self.page.space();
                self.after_advance(o, Sfx::Space);
            }
            "tab" => {
                if held {
                    return;
                }
                let o = self.page.tab();
                self.after_advance(o, Sfx::Space);
            }
            "down" => {
                self.page.line_feed();
                self.play(Sfx::LineFeed);
            }
            "up" => {
                self.page.reverse_feed();
                self.play(Sfx::LineFeed);
            }
            _ => {
                // Real typebars don't auto-repeat.
                if held {
                    return;
                }
                let Some(text) = ks.key_char.as_ref() else { return };
                for ch in text.chars().filter(|c| !c.is_control()) {
                    self.stats.record();
                    let o = if ch == ' ' {
                        self.page.space()
                    } else {
                        let o = self.page.strike(ch);
                        if o != Outcome::Locked {
                            self.last_strike = Some(Instant::now());
                            changed = true;
                        }
                        o
                    };
                    self.after_advance(o, if ch == ' ' { Sfx::Space } else { Sfx::Key });
                }
            }
        }
        if changed {
            self.mark_dirty(cx);
        }
        let _ = window;
        cx.stop_propagation();
        cx.notify();
    }

    // ---------------------------------------------------------------- animation

    /// Advance the carriage/feed animation. Returns true while still moving.
    fn step_animation(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;

        let tx = self.page.col as f32;
        let ty = self.page.row as f32;
        // Escapement snaps quickly; a carriage return is a heavier, slower throw.
        let kx = if self.returning { 9.0 } else { 42.0 };
        let ky = 16.0;
        self.carriage_x += (tx - self.carriage_x) * (1.0 - (-kx * dt).exp());
        self.feed_y += (ty - self.feed_y) * (1.0 - (-ky * dt).exp());
        if (tx - self.carriage_x).abs() < 0.01 {
            self.carriage_x = tx;
            self.returning = false;
        }
        if (ty - self.feed_y).abs() < 0.005 {
            self.feed_y = ty;
        }
        let ribbon_busy = self
            .last_strike
            .is_some_and(|t| t.elapsed() < Duration::from_millis(110));
        let toast_busy = self
            .toast
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() < Duration::from_millis(2600));
        let hint_busy = self.started.elapsed() < Duration::from_secs(9);
        let stats_busy = self.settings.show_stats && self.stats.tick();
        self.carriage_x != tx
            || self.feed_y != ty
            || ribbon_busy
            || toast_busy
            || hint_busy
            || stats_busy
    }

    fn ribbon_lift(&self) -> f32 {
        let Some(t) = self.last_strike else { return 0.0 };
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        if ms < 28.0 {
            ms / 28.0
        } else if ms < 100.0 {
            1.0 - (ms - 28.0) / 72.0
        } else {
            0.0
        }
    }
}

// -------------------------------------------------------------------- render

impl Render for Typewriter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.step_animation() {
            window.request_animation_frame();
        }

        let title = format!(
            "{}{} — Typewriter",
            if self.dirty { "• " } else { "" },
            storage::display_name(&self.path)
        );
        if title != self.last_title {
            window.set_window_title(&title);
            self.last_title = title;
        }

        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let s = &self.settings;

        // Pica-style proportions: line spacing is 1/6", character pitch 1/10".
        let char_w = s.font_size * 0.6;
        let line_h = (char_w * 1.667).round();
        let margin_left = char_w * 8.0;
        let margin_top = line_h * 4.0;
        let paper_width = margin_left * 2.0 + s.columns as f32 * char_w;

        let (strike_x, strike_y) = machine::strike_point(vw, vh);
        let paper_left = strike_x - margin_left - self.carriage_x * char_w - char_w / 2.0;
        let cell_top_offset = line_h * 0.64;
        let paper_top = strike_y - cell_top_offset - margin_top - self.feed_y * line_h;

        let geom = Geom {
            viewport_w: vw,
            viewport_h: vh,
            strike_x,
            strike_y,
            paper_left,
            paper_width,
            margin_left,
            char_w,
            columns: s.columns,
            ribbon_lift: self.ribbon_lift(),
            paper_rgb: s.paper.rgb(),
        };
        let clip_bottom = machine::paper_clip_bottom(&geom);
        let letter_h = paper_width * 11.0 / 8.5;
        let paper_height = letter_h
            .max(margin_top * 2.0 + (self.page.line_count() as f32 + 4.0) * line_h)
            .max(clip_bottom - paper_top + 40.0);

        // The unfed rest of the sheet stands up behind the platen, leaning on the
        // paper table. It shrinks as the front part grows.
        let platen_top = strike_y - 30.0;
        let wrap = 110.0; // paper hidden around the platen
        let fed = (strike_y - paper_top).max(0.0);
        let back_len = (letter_h - fed - wrap).max(0.0);
        let back_sheet = (back_len > 1.0).then(|| {
            let base: gpui::Hsla = rgb(s.paper.rgb()).into();
            let mut lit = base;
            lit.l *= 0.86;
            let mut dark = base;
            dark.l *= 0.62;
            // Seen slightly from above: foreshorten and narrow it a touch.
            let h = back_len * 0.82;
            let inset = 6.0;
            div()
                .absolute()
                .left(px(paper_left + inset))
                .top(px(platen_top - h))
                .w(px(paper_width - inset * 2.0))
                .h(px(h + 8.0))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(lit, 0.0),
                    linear_color_stop(dark, 1.0),
                ))
                .shadow(vec![BoxShadow {
                    color: hsla(0., 0., 0., 0.35),
                    offset: point(px(0.), px(-2.)),
                    blur_radius: px(14.),
                    spread_radius: px(0.),
                }])
        });

        // ---- the sheet and its ink
        let ink_font: SharedString = s.font.clone().into();
        let mut ink = Vec::new();
        for (r, row) in self.page.rows.iter().enumerate() {
            let y = margin_top + r as f32 * line_h;
            let abs_y = paper_top + y;
            if abs_y + line_h < -10.0 || abs_y > clip_bottom + 10.0 {
                continue;
            }
            for (c, strikes) in row.iter().enumerate() {
                let x = margin_left + c as f32 * char_w;
                for st in strikes {
                    ink.push(
                        div()
                            .absolute()
                            .left(px(x + st.dx * s.shakiness))
                            .top(px(y + st.dy * s.shakiness))
                            .w(px(char_w))
                            .h(px(line_h))
                            .flex()
                            .justify_center()
                            .items_center()
                            .text_color(hsla(0.62, 0.18, 0.09, s.strike_alpha(st.alpha)))
                            .child(SharedString::from(st.ch.to_string())),
                    );
                }
            }
        }

        let base: gpui::Hsla = rgb(s.paper.rgb()).into();
        let mut shade = base;
        shade.l *= 0.955;
        let paper = div()
            .absolute()
            .left(px(paper_left))
            .top(px(paper_top))
            .w(px(paper_width))
            .h(px(paper_height))
            .bg(linear_gradient(
                90.,
                linear_color_stop(shade, 0.0),
                linear_color_stop(base, 0.5),
            ))
            .shadow(vec![
                BoxShadow {
                    color: hsla(0., 0., 0., 0.45),
                    offset: point(px(0.), px(6.)),
                    blur_radius: px(22.),
                    spread_radius: px(0.),
                },
                BoxShadow {
                    color: hsla(0., 0., 0., 0.25),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                },
            ])
            .font_family(ink_font)
            .text_size(px(s.font_size))
            .line_height(px(line_h))
            // Subtle right-hand page gradient for a touch of paper depth.
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(hsla(0., 0., 1., 0.0), 0.6),
                linear_color_stop(hsla(0.08, 0.3, 0.3, 0.05), 1.0),
            )))
            .children(ink);

        let paper_clip = div()
            .absolute()
            .left_0()
            .top_0()
            .w(px(vw))
            .h(px(clip_bottom.max(0.0)))
            .overflow_hidden()
            .child(paper);

        // ---- toolbar, hint, toast
        let toolbar_el = self.toolbar_visible.then(|| {
            let weak = cx.entity().downgrade();
            let on_action: OnAction = Rc::new(move |action, window, cx| {
                weak.update(cx, |this, cx| this.handle_action(action, window, cx))
                    .ok();
            });
            toolbar::render(
                toolbar::Props {
                    menu: self.menu,
                    doc_name: storage::display_name(&self.path),
                    dirty: self.dirty,
                    docs: self.docs.clone(),
                    settings: self.settings.clone(),
                },
                on_action,
            )
        });

        let hint = (!self.toolbar_visible).then(|| {
            let age = self.started.elapsed().as_secs_f32();
            let alpha = if age < 6.0 { 0.75 } else { (0.75 - (age - 6.0) * 0.2).max(0.22) };
            div()
                .absolute()
                .top(px(10.))
                .right(px(14.))
                .text_size(px(12.))
                .text_color(hsla(0.1, 0.2, 0.85, alpha))
                .child("Alt — menu")
        });

        let toast = self.toast.as_ref().and_then(|(msg, t)| {
            let age = t.elapsed().as_secs_f32();
            (age < 2.6).then(|| {
                let alpha = if age > 2.0 { (2.6 - age) / 0.6 } else { 1.0 };
                div()
                    .absolute()
                    .top(px(if self.toolbar_visible { 54. } else { 14. }))
                    .left_0()
                    .w(px(vw))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(14.))
                            .py(px(6.))
                            .rounded(px(8.))
                            .bg(hsla(0.08, 0.1, 0.1, 0.85 * alpha))
                            .text_size(px(13.))
                            .text_color(hsla(0.1, 0.2, 0.95, alpha))
                            .child(msg.clone()),
                    )
            })
        });

        div()
            .id("typewriter")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key))
            .on_modifiers_changed(cx.listener(Self::on_modifiers))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
            )
            .size_full()
            .relative()
            .overflow_hidden()
            // Dark walnut desk.
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgb(0x3b2b20), 0.0),
                linear_color_stop(rgb(0x1a120d), 1.0),
            ))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(rgba(0x00000055), 0.0),
                linear_color_stop(rgba(0x00000000), 0.5),
            )))
            .children(back_sheet)
            .child(machine::behind_paper(&geom))
            .child(paper_clip)
            .child(machine::over_paper(&geom))
            .child(machine::body(&geom))
            .children(self.settings.show_stats.then(|| {
                stats::render(
                    &self.stats,
                    self.settings.font.clone().into(),
                    if self.toolbar_visible { 52. } else { 18. },
                )
            }))
            .children(hint)
            .children(toast)
            .children(toolbar_el)
    }
}
