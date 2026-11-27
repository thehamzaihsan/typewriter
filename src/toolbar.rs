//! Alt-toggled top toolbar with File/Open/Settings menus and a mute toggle. OWNER: agent "toolbar".
use std::{
    path::PathBuf,
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui::{
    div, point, prelude::*, px, relative, rgb, rgba, AnyElement, App, BoxShadow, Div, ElementId,
    FontWeight, Hsla, SharedString, Window,
};

use crate::{
    settings::{BackspaceMode, PaperColor, Settings},
    storage::DocEntry,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu { None, File, Settings }

#[derive(Clone, Debug)]
pub enum Action {
    NewDoc,
    OpenDoc(PathBuf),
    Save,
    /// Open ~/Documents/typewriter in the system file manager.
    RevealFolder,
    /// Export the sheet as a styled PDF/PNG/SVG.
    Export(crate::export::Format),
    /// Replace settings wholesale (the app persists + applies them).
    UpdateSettings(Settings),
    SetMenu(Menu),
    HideToolbar,
    Quit,
}

pub struct Props {
    pub menu: Menu,
    pub doc_name: String,
    pub dirty: bool,
    pub docs: Vec<DocEntry>,
    pub settings: Settings,
}

pub type OnAction = Rc<dyn Fn(Action, &mut Window, &mut App)>;

// ---------------------------------------------------------------------------------------------
// Palette (warm charcoal).

const BAR_BG: u32 = 0x1c1a17eb;
const PANEL_BG: u32 = 0x221f1bf7;
const HAIRLINE: u32 = 0xffffff14;
const HOVER: u32 = 0xffffff12;
const PRESSED: u32 = 0xffffff1f;
const TEXT: u32 = 0xece6dc;
const TEXT_DIM: u32 = 0xa39a8d;
const TEXT_FAINT: u32 = 0x6f675d;
const ACCENT: u32 = 0xd9a35b;
const TRACK: u32 = 0x131110;
const SEG_ON: u32 = 0x4a4339;
const SWITCH_OFF: u32 = 0x3d3832;

const BAR_H: f32 = 40.0;
const MENU_W_FILE: f32 = 300.0;
const MENU_W_SETTINGS: f32 = 340.0;

fn shadow(alpha: f32, y: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: Hsla { h: 0.08, s: 0.2, l: 0.02, a: alpha },
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    }
}

/// Wraps an action into a click handler.
fn emit(on: &OnAction, action: Action) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |_ev, window, cx| (on)(action.clone(), window, cx)
}

fn with_settings(s: &Settings, f: impl FnOnce(&mut Settings)) -> Action {
    let mut next = s.clone();
    f(&mut next);
    Action::UpdateSettings(next)
}

/// Only called while the toolbar is visible. Returns a full-window absolute overlay
/// containing the bar at the top and any open dropdown.
pub fn render(props: Props, on_action: OnAction) -> AnyElement {
    let menu = props.menu;
    let mut root = div().absolute().inset_0().text_size(px(13.)).text_color(rgb(TEXT));

    if menu != Menu::None {
        root = root.child(
            div()
                .id("tb-backdrop")
                .absolute()
                .inset_0()
                .on_click(emit(&on_action, Action::SetMenu(Menu::None))),
        );
    }

    root = root.child(bar(&props, &on_action));

    match menu {
        Menu::File => root = root.child(file_menu(&props, &on_action)),
        Menu::Settings => root = root.child(settings_menu(&props.settings, &on_action)),
        Menu::None => {}
    }

    root.into_any_element()
}

// ---------------------------------------------------------------------------------------------
// Bar

fn bar(props: &Props, on: &OnAction) -> impl IntoElement {
    let s = &props.settings;

    let menu_button = |id: &'static str, label: &'static str, which: Menu| {
        let open = props.menu == which;
        let target = if open { Menu::None } else { which };
        div()
            .id(id)
            .px(px(10.))
            .h(px(26.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .cursor_pointer()
            .text_color(rgb(if open { TEXT } else { 0xd6cfc4 }))
            .when(open, |d| d.bg(rgba(PRESSED)))
            .hover(|d| d.bg(rgba(HOVER)).text_color(rgb(TEXT)))
            .child(label)
            .on_click(emit(on, Action::SetMenu(target)))
    };

    let title = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            div()
                .max_w(px(420.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT))
                .child(SharedString::from(props.doc_name.clone())),
        )
        .child(if props.dirty {
            div()
                .size(px(7.))
                .rounded_full()
                .bg(rgb(ACCENT))
                .into_any_element()
        } else {
            div()
                .text_size(px(11.))
                .text_color(rgb(TEXT_FAINT))
                .child("Saved")
                .into_any_element()
        });

    let sound_on = s.sound;
    let mute = div()
        .id("tb-mute")
        .flex()
        .items_center()
        .gap(px(7.))
        .h(px(26.))
        .px(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_color(rgb(if sound_on { 0xd6cfc4 } else { ACCENT }))
        .hover(|d| d.bg(rgba(HOVER)))
        .child(speaker_icon(sound_on))
        .child(if sound_on { "Sound on" } else { "Muted" })
        .on_click(emit(on, with_settings(s, |n| n.sound = !n.sound)));

    let hint = div()
        .id("tb-hide")
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(26.))
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(rgb(TEXT_FAINT))
        .hover(|d| d.bg(rgba(HOVER)).text_color(rgb(TEXT_DIM)))
        .child(kbd("Alt"))
        .child("to hide")
        .on_click(emit(on, Action::HideToolbar));

    div()
        .id("tb-bar")
        .occlude()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(BAR_H))
        .bg(rgba(BAR_BG))
        .border_b_1()
        .border_color(rgba(HAIRLINE))
        .shadow(vec![shadow(0.35, 2., 14.), shadow(0.25, 1., 2.)])
        .child(title)
        .child(
            div()
                .absolute()
                .inset_0()
                .px(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(menu_button("tb-file", "File", Menu::File))
                        .child(menu_button("tb-settings", "Settings", Menu::Settings)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(mute)
                        .child(div().w(px(1.)).h(px(16.)).bg(rgba(HAIRLINE)))
                        .child(hint),
                ),
        )
}

/// A tiny speaker drawn with divs: a body, a cone, and either sound waves or a cross.
fn speaker_icon(on: bool) -> impl IntoElement {
    let col = if on { rgb(0xd6cfc4) } else { rgb(ACCENT) };
    let body = div().w(px(3.)).h(px(5.)).bg(col).rounded(px(0.5));
    let cone = div()
        .w(px(4.))
        .h(px(10.))
        .bg(col)
        .rounded_tl(px(0.5))
        .rounded_bl(px(0.5))
        .rounded_tr(px(3.))
        .rounded_br(px(3.));
    let extra = if on {
        div()
            .flex()
            .items_center()
            .gap(px(1.5))
            .ml(px(1.5))
            .child(div().w(px(1.5)).h(px(4.)).rounded_full().bg(col))
            .child(div().w(px(1.5)).h(px(8.)).rounded_full().bg(col))
            .into_any_element()
    } else {
        div()
            .ml(px(2.))
            .text_size(px(10.))
            .line_height(px(10.))
            .font_weight(FontWeight::BOLD)
            .text_color(col)
            .child("×")
            .into_any_element()
    };
    div().w(px(16.)).flex().items_center().child(body).child(cone).child(extra)
}

fn kbd(label: &'static str) -> impl IntoElement {
    div()
        .px(px(5.))
        .h(px(17.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(rgba(0xffffff22))
        .bg(rgba(0xffffff0a))
        .text_size(px(10.5))
        .text_color(rgb(TEXT_DIM))
        .child(label)
}

// ---------------------------------------------------------------------------------------------
// Dropdown chrome

fn panel(id: &'static str, left: f32, width: f32) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .absolute()
        .top(px(BAR_H + 4.))
        .left(px(left))
        .w(px(width))
        .max_h(relative(0.86))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .p(px(5.))
        .rounded(px(9.))
        .bg(rgba(PANEL_BG))
        .border_1()
        .border_color(rgba(HAIRLINE))
        .shadow(vec![shadow(0.45, 10., 30.), shadow(0.3, 2., 6.)])
}

fn separator() -> impl IntoElement {
    div().flex_shrink_0().mx(px(6.)).my(px(5.)).h(px(1.)).bg(rgba(HAIRLINE))
}

fn section_label(label: &'static str) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px(px(10.))
        .pt(px(6.))
        .pb(px(3.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_FAINT))
        .child(label)
}

fn menu_item(
    id: impl Into<ElementId>,
    label: &'static str,
    shortcut: Option<&'static str>,
    on: &OnAction,
    action: Action,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_shrink_0()
        .h(px(30.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_between()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|d| d.bg(rgba(HOVER)))
        .active(|d| d.bg(rgba(PRESSED)))
        .child(label)
        .when_some(shortcut, |d, sc| {
            d.child(div().text_size(px(11.5)).text_color(rgb(TEXT_FAINT)).child(sc))
        })
        .on_click(emit(on, action))
}

// ---------------------------------------------------------------------------------------------
// File menu

fn file_menu(props: &Props, on: &OnAction) -> impl IntoElement {
    let now = SystemTime::now();

    let docs: AnyElement = if props.docs.is_empty() {
        div()
            .flex_shrink_0()
            .px(px(10.))
            .py(px(8.))
            .text_size(px(12.))
            .text_color(rgb(TEXT_FAINT))
            .child("No saved sheets yet. Start typing and it saves itself.")
            .into_any_element()
    } else {
        div()
            .id("tb-docs")
            .flex_shrink_0()
            .max_h(px(260.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(props.docs.iter().enumerate().map(|(i, d)| {
                let current = d.name == props.doc_name;
                div()
                    .id(("tb-doc", i))
                    .flex_shrink_0()
                    .h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(HOVER)))
                    .active(|s| s.bg(rgba(PRESSED)))
                    .child(
                        div()
                            .size(px(5.))
                            .flex_shrink_0()
                            .rounded_full()
                            .when(current, |s| s.bg(rgb(ACCENT))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(d.name.clone())),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.5))
                            .text_color(rgb(TEXT_FAINT))
                            .child(SharedString::from(relative_time(now, d.modified))),
                    )
                    .on_click(emit(on, Action::OpenDoc(d.path.clone())))
            }))
            .into_any_element()
    };

    panel("tb-file-menu", 8., MENU_W_FILE)
        .child(menu_item("tb-new", "New sheet", Some("Ctrl+N"), on, Action::NewDoc))
        .child(menu_item("tb-save", "Save", Some("Ctrl+S"), on, Action::Save))
        .child(separator())
        .child(section_label("Open…"))
        .child(docs)
        .child(separator())
        .child(separator())
        .child(menu_item("tb-export-pdf", "Export as PDF", Some("Ctrl+E"), on, Action::Export(crate::export::Format::Pdf)))
        .child(menu_item("tb-export-png", "Export as image (PNG)", None, on, Action::Export(crate::export::Format::Png)))
        .child(menu_item("tb-export-svg", "Export as SVG", None, on, Action::Export(crate::export::Format::Svg)))
        .child(separator())
        .child(menu_item("tb-reveal", "Show folder", None, on, Action::RevealFolder))
        .child(separator())
        .child(menu_item("tb-quit", "Quit", Some("Ctrl+Q"), on, Action::Quit))
}

fn relative_time(now: SystemTime, then: SystemTime) -> String {
    let secs = now.duration_since(then).unwrap_or(Duration::ZERO).as_secs();
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => {
            let h = secs / 3600;
            if h == 1 { "1 hour ago".into() } else { format!("{h} hours ago") }
        }
        86_400..=172_799 => "yesterday".into(),
        172_800..=604_799 => format!("{} days ago", secs / 86_400),
        _ => {
            let then: chrono::DateTime<chrono::Local> = then.into();
            let now: chrono::DateTime<chrono::Local> = now.into();
            if then.format("%Y").to_string() == now.format("%Y").to_string() {
                then.format("%b %-d").to_string()
            } else {
                then.format("%b %-d, %Y").to_string()
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Settings menu

fn settings_menu(s: &Settings, on: &OnAction) -> impl IntoElement {
    panel("tb-settings-menu", 62., MENU_W_SETTINGS)
        .child(paper_row(s, on))
        .child(separator())
        .child(section_label("Font"))
        .child(font_list(s, on))
        .child(separator())
        .child(setting_row("Type size", stepper(
            "tb-size",
            format!("{} pt", s.font_size.round() as i32),
            s.font_size > 14.0,
            s.font_size < 28.0,
            with_settings(s, |n| n.font_size = (n.font_size.round() - 1.0).clamp(14.0, 28.0)),
            with_settings(s, |n| n.font_size = (n.font_size.round() + 1.0).clamp(14.0, 28.0)),
            on,
        )))
        .child(setting_row("Line width", segmented(
            "tb-cols",
            [50usize, 60, 72, 80]
                .into_iter()
                .map(|c| (c.to_string(), s.columns == c, with_settings(s, |n| n.columns = c)))
                .collect(),
            on,
        )))
        .child(setting_row("Character shake", stepper(
            "tb-shake",
            format!("{}%", (s.shakiness * 100.0).round() as i32),
            s.shakiness > 0.0,
            s.shakiness < 3.0,
            with_settings(s, |n| n.shakiness = ((n.shakiness * 4.0).round() - 1.0).clamp(0.0, 12.0) / 4.0),
            with_settings(s, |n| n.shakiness = ((n.shakiness * 4.0).round() + 1.0).clamp(0.0, 12.0) / 4.0),
            on,
        )))
        .child(setting_row("Ink shake", stepper(
            "tb-ink-shake",
            format!("{}%", (s.ink_shake * 100.0).round() as i32),
            s.ink_shake > 0.0,
            s.ink_shake < 3.0,
            with_settings(s, |n| n.ink_shake = ((n.ink_shake * 4.0).round() - 1.0).clamp(0.0, 12.0) / 4.0),
            with_settings(s, |n| n.ink_shake = ((n.ink_shake * 4.0).round() + 1.0).clamp(0.0, 12.0) / 4.0),
            on,
        )))
        .child(separator())
        .child(section_label("Backspace"))
        .child(backspace_list(s, on))
        .child(separator())
        .child(setting_row("Sound", switch("tb-sound", s.sound, with_settings(s, |n| n.sound = !n.sound), on)))
        .child(setting_row("Volume", volume_control(s, on)))
        .child(setting_row("Margin bell", switch("tb-bell", s.bell, with_settings(s, |n| n.bell = !n.bell), on)))
        .child(separator())
        .child(setting_row("Autosave", switch("tb-autosave", s.autosave, with_settings(s, |n| n.autosave = !n.autosave), on)))
        .child(setting_row("Typing speed", switch("tb-stats", s.show_stats, with_settings(s, |n| n.show_stats = !n.show_stats), on)))
}

fn setting_row(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .min_h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(div().text_color(rgb(0xd6cfc4)).child(label))
        .child(control)
}

fn paper_row(s: &Settings, on: &OnAction) -> impl IntoElement {
    let swatches = div().flex().items_center().gap(px(10.)).children(PaperColor::ALL.iter().enumerate().map(|(i, p)| {
        let selected = s.paper == *p;
        let p = *p;
        div()
            .id(("tb-paper", i))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.))
            .cursor_pointer()
            .child(
                div()
                    .size(px(26.))
                    .rounded_full()
                    .p(px(2.))
                    .border_2()
                    .border_color(if selected { rgb(ACCENT).into() } else { rgba(0x00000000) })
                    .child(
                        div()
                            .size_full()
                            .rounded_full()
                            .bg(rgb(p.rgb()))
                            .border_1()
                            .border_color(rgba(0x0000002e))
                            .shadow(vec![shadow(0.35, 1., 2.)]),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(rgb(if selected { TEXT } else { TEXT_FAINT }))
                    .child(p.label()),
            )
            .hover(|d| d.opacity(0.85))
            .on_click(emit(on, with_settings(s, |n| n.paper = p)))
    }));
    div()
        .flex_shrink_0()
        .px(px(10.))
        .pt(px(6.))
        .pb(px(4.))
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_color(rgb(0xd6cfc4)).child("Paper"))
        .child(swatches)
}

fn check_row(
    id: impl Into<ElementId>,
    selected: bool,
    label: AnyElement,
    on: &OnAction,
    action: Action,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_shrink_0()
        .min_h(px(30.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .when(selected, |d| d.bg(rgba(0xffffff0a)))
        .hover(|d| d.bg(rgba(HOVER)))
        .active(|d| d.bg(rgba(PRESSED)))
        .child(radio(selected))
        .child(label)
        .on_click(emit(on, action))
}

fn radio(selected: bool) -> impl IntoElement {
    div()
        .size(px(14.))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(if selected { rgb(ACCENT).into() } else { rgba(0xffffff33) })
        .bg(rgb(TRACK))
        .flex()
        .items_center()
        .justify_center()
        .when(selected, |d| d.child(div().size(px(6.)).rounded_full().bg(rgb(ACCENT))))
}

fn font_list(s: &Settings, on: &OnAction) -> impl IntoElement {
    div().flex_shrink_0().flex().flex_col().children(crate::fonts::FONTS.iter().enumerate().map(|(i, f)| {
        let selected = s.font == f.family;
        let label = div()
            .font_family(f.family)
            .text_size(px(15.))
            .text_color(rgb(if selected { TEXT } else { 0xd6cfc4 }))
            .child(f.label)
            .into_any_element();
        check_row(("tb-font", i), selected, label, on, with_settings(s, |n| n.font = f.family.to_string()))
    }))
}

fn backspace_list(s: &Settings, on: &OnAction) -> impl IntoElement {
    div().flex_shrink_0().flex().flex_col().children(BackspaceMode::ALL.iter().enumerate().map(|(i, m)| {
        let m = *m;
        let selected = s.backspace == m;
        let label = div()
            .text_color(rgb(if selected { TEXT } else { 0xd6cfc4 }))
            .child(m.label())
            .into_any_element();
        check_row(("tb-bs", i), selected, label, on, with_settings(s, |n| n.backspace = m))
    }))
}

fn segmented(prefix: &'static str, items: Vec<(String, bool, Action)>, on: &OnAction) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(7.))
        .bg(rgb(TRACK))
        .border_1()
        .border_color(rgba(HAIRLINE))
        .children(items.into_iter().enumerate().map(|(i, (label, selected, action))| {
            div()
                .id((prefix, i))
                .h(px(22.))
                .min_w(px(36.))
                .px(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(12.))
                .map(|d| {
                    if selected {
                        d.bg(rgb(SEG_ON))
                            .text_color(rgb(TEXT))
                            .font_weight(FontWeight::MEDIUM)
                            .shadow(vec![shadow(0.4, 1., 2.)])
                    } else {
                        d.text_color(rgb(TEXT_DIM)).hover(|d| d.bg(rgba(HOVER)).text_color(rgb(TEXT)))
                    }
                })
                .child(SharedString::from(label))
                .on_click(emit(on, action))
        }))
}

fn switch(id: &'static str, value: bool, action: Action, on: &OnAction) -> impl IntoElement {
    div()
        .id(id)
        .w(px(34.))
        .h(px(20.))
        .p(px(2.))
        .flex()
        .items_center()
        .when(value, |d| d.justify_end())
        .rounded_full()
        .cursor_pointer()
        .bg(if value { rgb(ACCENT) } else { rgb(SWITCH_OFF) })
        .border_1()
        .border_color(rgba(0x0000004d))
        .hover(|d| d.opacity(0.9))
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(rgb(if value { 0xfffaf2 } else { 0xcfc7bb }))
                .shadow(vec![shadow(0.5, 1., 2.)]),
        )
        .on_click(emit(on, action))
}

fn step_button(id: impl Into<ElementId>, glyph: &'static str, enabled: bool, action: Action, on: &OnAction) -> impl IntoElement {
    div()
        .id(id)
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_size(px(15.))
        .line_height(px(15.))
        .map(|d| {
            if enabled {
                d.cursor_pointer()
                    .text_color(rgb(TEXT))
                    .hover(|d| d.bg(rgba(HOVER)))
                    .active(|d| d.bg(rgba(PRESSED)))
                    .on_click(emit(on, action))
            } else {
                d.text_color(rgb(TEXT_FAINT))
            }
        })
        .child(glyph)
}

#[allow(clippy::too_many_arguments)]
fn stepper(
    prefix: &'static str,
    value: String,
    can_dec: bool,
    can_inc: bool,
    dec: Action,
    inc: Action,
    on: &OnAction,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .p(px(2.))
        .rounded(px(7.))
        .bg(rgb(TRACK))
        .border_1()
        .border_color(rgba(HAIRLINE))
        .child(step_button((prefix, 0usize), "−", can_dec, dec, on))
        .child(
            div()
                .min_w(px(48.))
                .flex()
                .justify_center()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .child(SharedString::from(value)),
        )
        .child(step_button((prefix, 1usize), "+", can_inc, inc, on))
}

fn volume_control(s: &Settings, on: &OnAction) -> impl IntoElement {
    let level = (s.volume.clamp(0.0, 1.0) * 10.0).round() as usize;
    let set = |l: usize| with_settings(s, |n| n.volume = l as f32 / 10.0);
    let active = s.sound;
    let bar = div().flex().items_end().gap(px(2.)).h(px(18.)).children((1..=10usize).map(|i| {
        let lit = i <= level;
        // Clicking the only lit segment turns the volume to zero.
        let target = if i == level && i == 1 { 0 } else { i };
        let color = match (lit, active) {
            (true, true) => rgb(ACCENT),
            (true, false) => rgb(0x7a6f60),
            (false, _) => rgb(SWITCH_OFF),
        };
        div()
            .id(("tb-vol-seg", i))
            .h_full()
            .w(px(8.))
            .flex()
            .items_end()
            .cursor_pointer()
            .child(
                div()
                    .w_full()
                    .h(px(6. + i as f32 * 1.2))
                    .rounded(px(1.5))
                    .bg(color),
            )
            .hover(|d| d.opacity(0.8))
            .on_click(emit(on, set(target)))
    }));
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(step_button(("tb-vol", 0usize), "−", level > 0, set(level.saturating_sub(1)), on))
        .child(bar)
        .child(step_button(("tb-vol", 1usize), "+", level < 10, set((level + 1).min(10)), on))
        .child(
            div()
                .w(px(34.))
                .flex()
                .justify_end()
                .text_size(px(12.))
                .text_color(rgb(TEXT_DIM))
                .child(SharedString::from(format!("{}%", level * 10))),
        )
}
