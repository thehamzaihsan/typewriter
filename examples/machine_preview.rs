//! Visual preview of the typewriter head. `cargo run --example machine_preview`
//! Env: LIFT=0..1 (ribbon), COL=n (carriage column), W/H window size.
#[path = "../src/machine.rs"]
#[allow(dead_code)]
mod machine;

use gpui::{
    div, prelude::*, px, rgb, size, App, Application, Bounds, Context, Window, WindowBounds,
    WindowOptions,
};

struct Preview {
    lift: f32,
    col: usize,
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let (sx, sy) = machine::strike_point(vw, vh);
        let char_w = 11.0;
        let columns = 68;
        let margin_left = 64.0;
        let paper_width = columns as f32 * char_w + 2.0 * margin_left;
        let paper_left = sx - margin_left - char_w * (self.col as f32 + 0.5);
        let g = machine::Geom {
            viewport_w: vw,
            viewport_h: vh,
            strike_x: sx,
            strike_y: sy,
            paper_left,
            paper_width,
            margin_left,
            char_w,
            columns,
            ribbon_lift: self.lift,
            paper_rgb: 0xf6f1e4,
        };
        let clip = machine::paper_clip_bottom(&g);
        let line_h = 22.0;
        let lines = [
            "Dear reader,",
            "",
            "The quick brown fox jumps over the lazy dog. Pack my box with",
            "five dozen liquor jugs. How vexingly quick daft zebras jump!",
            "Sphinx of black quartz, judge my vow.",
        ];
        let cur = "This is the current line being typed with a";
        let mut paper = div()
            .absolute()
            .left(px(paper_left))
            .top(px(sy - 600.0))
            .w(px(paper_width))
            .h(px(clip - (sy - 600.0)))
            .bg(rgb(0xf6f1e4))
            .font_family("DejaVu Sans Mono")
            .text_size(px(17.0))
            .text_color(rgb(0x222222));
        let n = lines.len();
        for (i, l) in lines.iter().enumerate() {
            let y = 600.0 - (n - i) as f32 * line_h - 11.0;
            paper = paper.child(div().absolute().left(px(margin_left)).top(px(y)).child(l.to_string()));
        }
        let s: String = cur.chars().take(self.col).collect();
        paper = paper.child(div().absolute().left(px(margin_left)).top(px(600.0 - 11.0)).child(s));
        div()
            .size_full()
            .relative()
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(rgb(0x5a4632), 0.0),
                gpui::linear_color_stop(rgb(0x3a2b1e), 1.0),
            ))
            .child(machine::behind_paper(&g))
            .child(paper)
            .child(machine::over_paper(&g))
            .child(machine::body(&g))
    }
}

fn main() {
    let lift: f32 = std::env::var("LIFT").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let col: usize = std::env::var("COL").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    let w: f32 = std::env::var("W").ok().and_then(|s| s.parse().ok()).unwrap_or(1200.0);
    let h: f32 = std::env::var("H").ok().and_then(|s| s.parse().ok()).unwrap_or(860.0);
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            |_, cx| cx.new(|_| Preview { lift, col }),
        )
        .unwrap();
        cx.activate(true);
    });
}
