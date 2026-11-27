//! Live typing speed, shown as one large number in the top-left corner.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use gpui::{AnyElement, SharedString, div, hsla, prelude::*, px};

/// Strikes counted towards the live speed.
const WINDOW: Duration = Duration::from_secs(12);

pub struct Stats {
    strikes: VecDeque<Instant>,
    display_wpm: f32,
    last_tick: Instant,
}

impl Stats {
    pub fn new() -> Self {
        Self { strikes: VecDeque::new(), display_wpm: 0.0, last_tick: Instant::now() }
    }

    /// A character or space was typed.
    pub fn record(&mut self) {
        let now = Instant::now();
        self.strikes.push_back(now);
        self.trim(now);
    }

    fn trim(&mut self, now: Instant) {
        while self.strikes.front().is_some_and(|t| now - *t > WINDOW) {
            self.strikes.pop_front();
        }
    }

    /// Standard words-per-minute (5 keystrokes = 1 word) over the recent window.
    fn target_wpm(&self, now: Instant) -> f32 {
        let Some(first) = self.strikes.front() else { return 0.0 };
        if self.strikes.len() < 3 {
            return 0.0;
        }
        // Measure over the span actually typed (min 4 s so bursts don't spike);
        // it falls off naturally once typing stops.
        let span = (now - *first).as_secs_f32().clamp(4.0, WINDOW.as_secs_f32());
        (self.strikes.len() as f32 / 5.0) / (span / 60.0)
    }

    /// Ease the number towards the live speed. Returns true while it should keep animating.
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().min(0.1);
        self.last_tick = now;
        self.trim(now);
        let target = self.target_wpm(now);
        self.display_wpm += (target - self.display_wpm) * (1.0 - (-3.5 * dt).exp());
        if self.display_wpm < 0.4 && target == 0.0 {
            self.display_wpm = 0.0;
        }
        !self.strikes.is_empty() || self.display_wpm > 0.0
    }
}

/// Large WPM figure, top-left, in the typewriter font.
pub fn render(stats: &Stats, font: SharedString, top: f32) -> AnyElement {
    let wpm = stats.display_wpm.round() as i32;
    // Brighter while typing, settles back to a quiet presence when idle.
    let alpha = if wpm > 0 { 0.92 } else { 0.38 };
    div()
        .absolute()
        .top(px(top))
        .left(px(28.))
        .flex()
        .flex_col()
        .child(
            div()
                .font_family(font)
                .text_size(px(72.))
                .line_height(px(74.))
                .text_color(hsla(0.11, 0.45, 0.88, alpha))
                .child(wpm.to_string()),
        )
        .child(
            div()
                .pl(px(4.))
                .text_size(px(12.))
                .text_color(hsla(0.1, 0.45, 0.62, alpha * 0.9))
                .child("WPM"),
        )
        .into_any_element()
}
