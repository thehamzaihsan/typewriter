//! The typewriter head drawn at the bottom of the window. OWNER: agent "machine".
//! Every function returns a full-window absolute overlay (`div().absolute().inset_0()`).
//!
//! Everything is built from absolutely positioned divs with two-stop linear gradients
//! (stacked into strips to fake multi-stop cylindrical shading), box shadows, and a few
//! canvas paths for the shapes divs cannot express (return lever, ribbon, index pointer).
#![allow(dead_code)]

use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, AnyElement, Bounds,
    BoxShadow, Div, Hsla, PathBuilder, Pixels, Point,
};

#[derive(Clone, Copy, Debug)]
pub struct Geom {
    pub viewport_w: f32,
    pub viewport_h: f32,
    /// Fixed printing point (centre of the current character cell, on the type baseline area).
    pub strike_x: f32,
    pub strike_y: f32,
    /// Paper left edge and width in window px (moves with the carriage).
    pub paper_left: f32,
    pub paper_width: f32,
    /// Left text margin inside the paper and character advance (for the scale).
    pub margin_left: f32,
    pub char_w: f32,
    pub columns: usize,
    /// 0 = ribbon resting below line, 1 = fully raised (key strike).
    pub ribbon_lift: f32,
    /// Paper base colour 0xRRGGBB (for shading the curl over the platen).
    pub paper_rgb: u32,
}

/// Distance from the bottom of the window to the printing line.
pub const STRIKE_FROM_BOTTOM: f32 = 190.0;
/// Platen cylinder extends this far beyond each paper edge.
pub const PLATEN_OVERHANG: f32 = 46.0;
/// Platen cylinder height (diameter as seen from the front).
pub const PLATEN_H: f32 = 70.0;
/// Paper bail bar height above the strike line.
pub const BAIL_ABOVE: f32 = 72.0;
/// Top edge of the fixed machine cover, relative to strike_y.
pub const BODY_TOP: f32 = 34.0;

/// Where the printing point sits for a given window size: (strike_x, strike_y).
pub fn strike_point(viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    (viewport_w / 2.0, viewport_h - STRIKE_FROM_BOTTOM)
}

/// y (window px) below which the paper is hidden inside the machine. Paper is clipped here.
pub fn paper_clip_bottom(g: &Geom) -> f32 {
    g.strike_y + 40.0
}

/// Vertical centre of the platen cylinder.
pub fn platen_center_y(g: &Geom) -> f32 {
    g.strike_y + 15.0
}

/// Horizontal extent of the moving carriage (outer edges of both knobs).
pub fn carriage_extent(g: &Geom) -> (f32, f32) {
    let (l, r) = platen_x(g);
    (l - 60.0, r + 60.0)
}

// ---------------------------------------------------------------------------------------------
// Small drawing helpers
// ---------------------------------------------------------------------------------------------

fn c(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

fn ca(hex: u32, a: f32) -> Hsla {
    let mut h: Hsla = gpui::rgb(hex).into();
    h.a = a;
    h
}

fn white(a: f32) -> Hsla {
    ca(0xffffff, a)
}

fn black(a: f32) -> Hsla {
    ca(0x000000, a)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |v: u32, s: u32| ((v >> s) & 0xff) as f32;
    let m = |s: u32| ((ch(a, s) * (1.0 - t) + ch(b, s) * t).round().clamp(0.0, 255.0) as u32) << s;
    m(16) | m(8) | m(0)
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().absolute().left(px(x)).top(px(y)).w(px(w.max(0.0))).h(px(h.max(0.0)))
}

fn grad(angle: f32, a: Hsla, b: Hsla) -> gpui::Background {
    linear_gradient(angle, linear_color_stop(a, 0.0), linear_color_stop(b, 1.0))
}

fn shadow(color: Hsla, dx: f32, dy: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(dx), px(dy)),
        blur_radius: px(blur),
        spread_radius: px(spread),
    }
}

/// Multi-stop vertical gradient (top -> bottom) built from stacked strips.
/// `r` rounds the outer corners (top of first strip, bottom of last).
fn vgrad(out: &mut Vec<AnyElement>, x: f32, y: f32, w: f32, h: f32, stops: &[(f32, Hsla)], r: f32) {
    let n = stops.len();
    for i in 0..n.saturating_sub(1) {
        let (p0, c0) = stops[i];
        let (p1, c1) = stops[i + 1];
        let y0 = y + h * p0;
        let hh = h * (p1 - p0) + if i + 2 < n { 0.6 } else { 0.0 };
        let mut d = rect(x, y0, w, hh).bg(grad(180.0, c0, c1));
        if r > 0.0 {
            if i == 0 {
                d = d.rounded_t(px(r.min(hh)));
            }
            if i + 2 == n {
                d = d.rounded_b(px(r.min(hh)));
            }
        }
        out.push(d.into_any_element());
    }
}

/// Multi-stop horizontal gradient (left -> right) built from side-by-side strips.
fn hgrad(out: &mut Vec<AnyElement>, x: f32, y: f32, w: f32, h: f32, stops: &[(f32, Hsla)], r: f32) {
    let n = stops.len();
    for i in 0..n.saturating_sub(1) {
        let (p0, c0) = stops[i];
        let (p1, c1) = stops[i + 1];
        let x0 = x + w * p0;
        let ww = w * (p1 - p0) + if i + 2 < n { 0.6 } else { 0.0 };
        let mut d = rect(x0, y, ww, h).bg(grad(90.0, c0, c1));
        if r > 0.0 {
            if i == 0 {
                d = d.rounded_l(px(r.min(ww)));
            }
            if i + 2 == n {
                d = d.rounded_r(px(r.min(ww)));
            }
        }
        out.push(d.into_any_element());
    }
}

/// Polished chrome, lit from above (for horizontal bars).
fn chrome_stops() -> Vec<(f32, Hsla)> {
    vec![
        (0.0, c(0x8d939a)),
        (0.12, c(0xf6f8fa)),
        (0.34, c(0xc4c9cf)),
        (0.52, c(0x5f656c)),
        (0.66, c(0x9aa0a7)),
        (0.84, c(0xe3e6e9)),
        (1.0, c(0x6a7077)),
    ]
}

/// Chrome for vertical posts (lit from the upper left).
fn chrome_h_stops() -> Vec<(f32, Hsla)> {
    vec![
        (0.0, c(0x737980)),
        (0.22, c(0xeef1f4)),
        (0.45, c(0xb3b9bf)),
        (0.7, c(0x5a6067)),
        (1.0, c(0x9ea4ab)),
    ]
}

fn chrome_bar(out: &mut Vec<AnyElement>, x: f32, y: f32, w: f32, h: f32, r: f32) {
    vgrad(out, x, y, w, h, &chrome_stops(), r);
}

fn chrome_post(out: &mut Vec<AnyElement>, x: f32, y: f32, w: f32, h: f32, r: f32) {
    hgrad(out, x, y, w, h, &chrome_h_stops(), r);
}

/// A small slotted chrome screw head.
fn screw(out: &mut Vec<AnyElement>, cx: f32, cy: f32, d: f32) {
    out.push(
        rect(cx - d / 2.0, cy - d / 2.0, d, d)
            .rounded(px(d / 2.0))
            .bg(grad(160.0, c(0xf0f2f4), c(0x5c6168)))
            .shadow(vec![shadow(black(0.55), 0.0, 1.0, 1.5, 0.0)])
            .into_any_element(),
    );
    out.push(
        rect(cx - d * 0.36, cy - 0.6, d * 0.72, 1.2)
            .bg(ca(0x30343a, 0.85))
            .into_any_element(),
    );
}

fn overlay(children: Vec<AnyElement>) -> AnyElement {
    div().absolute().inset_0().children(children).into_any_element()
}

fn platen_x(g: &Geom) -> (f32, f32) {
    (g.paper_left - PLATEN_OVERHANG, g.paper_left + g.paper_width + PLATEN_OVERHANG)
}

/// Fixed machine cover width (centred on the strike point).
fn body_width(g: &Geom) -> f32 {
    (g.paper_width + 170.0).max(760.0).min(g.viewport_w + 120.0)
}

// ---------------------------------------------------------------------------------------------
// Canvas path helpers
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Poly {
    pts: Vec<(f32, f32)>,
    fill: gpui::Background,
}

/// A canvas covering the whole window that fills the given polygons (window coordinates).
fn polys(list: Vec<Poly>) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _| {
            let ox = bounds.origin.x;
            let oy = bounds.origin.y;
            for p in &list {
                if p.pts.len() < 3 {
                    continue;
                }
                let mut b = PathBuilder::fill();
                let to = |(x, y): (f32, f32)| -> Point<Pixels> { point(ox + px(x), oy + px(y)) };
                b.move_to(to(p.pts[0]));
                for &q in &p.pts[1..] {
                    b.line_to(to(q));
                }
                b.close();
                if let Ok(path) = b.build() {
                    window.paint_path(path, p.fill);
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn circle_pts(cx: f32, cy: f32, rx: f32, ry: f32, n: usize) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            (cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect()
}

/// A thick polyline as a polygon (miter-free; fine for gentle bends).
fn thick_line(pts: &[(f32, f32)], half: &[f32]) -> Vec<(f32, f32)> {
    let n = pts.len();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let (ax, ay) = pts[i.saturating_sub(1)];
        let (bx, by) = pts[(i + 1).min(n - 1)];
        let (dx, dy) = (bx - ax, by - ay);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / len, dx / len);
        let h = half[i.min(half.len() - 1)];
        left.push((pts[i].0 + nx * h, pts[i].1 + ny * h));
        right.push((pts[i].0 - nx * h, pts[i].1 - ny * h));
    }
    right.reverse();
    left.extend(right);
    left
}

// ---------------------------------------------------------------------------------------------
// behind_paper: rails, paper table, platen, end plates, knobs
// ---------------------------------------------------------------------------------------------

/// Drawn BEFORE the paper: carriage parts behind it (platen cylinder, knobs, rails).
pub fn behind_paper(g: &Geom) -> AnyElement {
    let mut v: Vec<AnyElement> = Vec::with_capacity(160);
    let sy = g.strike_y;
    let pl = g.paper_left;
    let pr = g.paper_left + g.paper_width;
    let (xl, xr) = platen_x(g);
    let cy = platen_center_y(g);
    let ptop = cy - PLATEN_H / 2.0;

    // --- Rear carriage rail (a long chrome rod behind everything) + its shadow on the desk.
    let rail_y = sy - 112.0;
    v.push(
        rect(xl - 24.0, rail_y + 6.0, xr - xl + 48.0, 10.0)
            .rounded(px(5.0))
            .bg(black(0.0))
            .shadow(vec![shadow(black(0.3), 0.0, 6.0, 8.0, 0.0)])
            .into_any_element(),
    );
    chrome_bar(&mut v, xl - 24.0, rail_y, xr - xl + 48.0, 9.0, 4.5);

    // --- Slim wire paper rest behind the sheet: a thin chrome rod on two small end supports.
    let rest_y = sy - 150.0;
    for x in [pl - 22.0, pr + 16.0] {
        chrome_post(&mut v, x, rest_y, 6.0, rail_y - rest_y + 4.0, 3.0);
    }
    v.push(
        rect(pl - 24.0, rest_y + 3.0, pr - pl + 48.0, 5.0)
            .rounded(px(2.5))
            .bg(black(0.0))
            .shadow(vec![shadow(black(0.3), 0.0, 4.0, 5.0, 0.0)])
            .into_any_element(),
    );
    chrome_bar(&mut v, pl - 24.0, rest_y, pr - pl + 48.0, 6.0, 3.0);

    // --- Platen shadow on the paper table.
    v.push(
        rect(xl, ptop - 4.0, xr - xl, PLATEN_H)
            .rounded(px(10.0))
            .bg(black(0.0))
            .shadow(vec![shadow(black(0.35), 0.0, -4.0, 10.0, 0.0)])
            .into_any_element(),
    );

    // --- The platen: black rubber cylinder.
    let platen = [
        (0.0, c(0x050505)),
        (0.06, c(0x1b1b1c)),
        (0.17, c(0x3a3a3c)),
        (0.23, c(0x505053)),
        (0.29, c(0x2c2c2e)),
        (0.45, c(0x18181a)),
        (0.68, c(0x0d0d0e)),
        (0.86, c(0x09090a)),
        (0.93, c(0x1c1c1e)),
        (1.0, c(0x040404)),
    ];
    vgrad(&mut v, xl, ptop, xr - xl, PLATEN_H, &platen, 6.0);
    // specular streak along the cylinder
    v.push(
        rect(xl + 6.0, ptop + PLATEN_H * 0.205, xr - xl - 12.0, 2.0)
            .bg(grad(90.0, white(0.04), white(0.16)))
            .into_any_element(),
    );
    // faint fine texture lines (rubber grain)
    for k in 0..3 {
        let yy = ptop + PLATEN_H * (0.52 + k as f32 * 0.1);
        v.push(rect(xl + 4.0, yy, xr - xl - 8.0, 1.0).bg(white(0.025)).into_any_element());
    }

    // --- Ends: collar, end plate, hub, knob — mirrored on both sides.
    for side in [-1.0f32, 1.0] {
        let edge = if side < 0.0 { xl } else { xr };
        // x position of an element of width w at distance d outward from the platen end
        let at = |d: f32, w: f32| if side < 0.0 { edge - d - w } else { edge + d };

        // metal collar (platen end cap)
        let cw = 7.0;
        vgrad(
            &mut v,
            at(-2.0, cw),
            cy - 30.0,
            cw,
            60.0,
            &[
                (0.0, c(0x55595e)),
                (0.2, c(0xd8dce0)),
                (0.45, c(0x8a9097)),
                (0.75, c(0x3b3f44)),
                (1.0, c(0x6a6f75)),
            ],
            2.0,
        );

        // carriage end plate (painted steel, seen edge-on), with a shadow on the desk
        let ew = 11.0;
        let ex = at(5.0, ew);
        let e_top = sy - 96.0;
        let e_h = 166.0;
        v.push(
            rect(ex, e_top, ew, e_h)
                .rounded(px(3.0))
                .bg(black(0.0))
                .shadow(vec![shadow(black(0.5), side * 4.0, 8.0, 12.0, 0.0)])
                .into_any_element(),
        );
        hgrad(
            &mut v,
            ex,
            e_top,
            ew,
            e_h,
            &[
                (0.0, c(0x2e3135)),
                (0.3, c(0x5c6066)),
                (0.55, c(0x26282b)),
                (1.0, c(0x121315)),
            ],
            3.0,
        );
        v.push(
            rect(ex + 1.0, e_top, ew - 2.0, 2.0)
                .rounded(px(1.0))
                .bg(white(0.35))
                .into_any_element(),
        );
        screw(&mut v, ex + ew / 2.0, e_top + 16.0, 7.0);
        screw(&mut v, ex + ew / 2.0, cy, 8.0);

        // chrome hub (axle) between end plate and knob
        let hw = 9.0;
        let hx = at(16.0, hw);
        chrome_bar(&mut v, hx, cy - 11.0, hw, 22.0, 2.0);

        // knob: black bakelite with knurled grip, chrome ring on the inner face
        let kw = 32.0;
        let kh = 84.0;
        let kx = at(24.0, kw);
        let ky = cy - kh / 2.0;
        v.push(
            rect(kx, ky, kw, kh)
                .rounded(px(8.0))
                .bg(black(0.0))
                .shadow(vec![shadow(black(0.55), side * 3.0, 7.0, 10.0, 0.0)])
                .into_any_element(),
        );
        vgrad(
            &mut v,
            kx,
            ky,
            kw,
            kh,
            &[
                (0.0, c(0x050505)),
                (0.1, c(0x1d1d1f)),
                (0.26, c(0x3b3b3e)),
                (0.38, c(0x1c1c1e)),
                (0.7, c(0x0b0b0c)),
                (0.9, c(0x151516)),
                (1.0, c(0x030303)),
            ],
            8.0,
        );
        // knurling: ridges parallel to the axle, foreshortened toward top & bottom
        let n = 26;
        let rr = kh / 2.0 - 2.0;
        for i in 0..n {
            let th = -std::f32::consts::FRAC_PI_2 + (i as f32 + 0.5) * std::f32::consts::PI / n as f32;
            let yy = cy + rr * th.sin();
            let face = th.cos(); // 1 at front, 0 at top/bottom
            let lit = (th + 0.75).cos().max(0.0).powf(2.0);
            let thick = (face * 1.5).max(0.5);
            v.push(
                rect(kx + 5.0, yy - thick / 2.0, kw - 10.0, thick)
                    .bg(white(0.03 + 0.2 * lit * face))
                    .into_any_element(),
            );
            v.push(
                rect(kx + 5.0, yy + thick / 2.0, kw - 10.0, (thick * 0.8).max(0.5))
                    .bg(black(0.45 * face))
                    .into_any_element(),
            );
        }
        // smooth bevelled rims at both faces of the knob
        for (rx, rw) in [(kx, 5.0), (kx + kw - 5.0, 5.0)] {
            v.push(
                rect(rx, ky + 3.0, rw, kh - 6.0)
                    .rounded(px(2.5))
                    .bg(grad(180.0, ca(0x2a2a2c, 0.95), ca(0x050505, 0.95)))
                    .into_any_element(),
            );
        }
        // chrome ring on the inner face (towards the platen)
        let ring_x = if side < 0.0 { kx + kw - 4.0 } else { kx };
        vgrad(
            &mut v,
            ring_x,
            ky + 10.0,
            4.0,
            kh - 20.0,
            &[
                (0.0, c(0x4d5258)),
                (0.18, c(0xf2f4f6)),
                (0.4, c(0xa9aeb4)),
                (0.7, c(0x41464b)),
                (1.0, c(0x7d838a)),
            ],
            2.0,
        );
        // chrome cap on the outer face
        let cap_x = if side < 0.0 { kx - 3.0 } else { kx + kw - 1.0 };
        vgrad(
            &mut v,
            cap_x,
            cy - 15.0,
            4.0,
            30.0,
            &[
                (0.0, c(0x5a5f65)),
                (0.25, c(0xe8ebee)),
                (0.6, c(0x6f757c)),
                (1.0, c(0x3d4146)),
            ],
            2.0,
        );
    }

    overlay(v)
}

// ---------------------------------------------------------------------------------------------
// over_paper: paper curl, bail + rollers + scale, return lever, ribbon, type guide
// ---------------------------------------------------------------------------------------------

/// Drawn AFTER the paper: paper curl shading, paper bail + rollers, return lever, scale, ribbon & type guide.
pub fn over_paper(g: &Geom) -> AnyElement {
    let mut v: Vec<AnyElement> = Vec::with_capacity(260);
    let sx = g.strike_x;
    let sy = g.strike_y;
    let pl = g.paper_left;
    let pw = g.paper_width;
    let pr = pl + pw;
    let (xl, xr) = platen_x(g);
    let cy = platen_center_y(g);
    let ptop = cy - PLATEN_H / 2.0;
    let clip = paper_clip_bottom(g);
    let paper = g.paper_rgb;
    let lift = g.ribbon_lift.clamp(0.0, 1.0);

    // --- Paper curvature over the platen.
    // slight shade where the sheet leaves the paper table and starts to wrap
    v.push(rect(pl, ptop - 46.0, pw, 34.0).bg(grad(180.0, black(0.0), black(0.05))).into_any_element());
    // the crown of the cylinder catches light
    v.push(rect(pl, ptop - 12.0, pw, 14.0).bg(grad(180.0, black(0.05), ca(mix(paper, 0xffffff, 0.6), 0.28))).into_any_element());
    v.push(rect(pl, ptop + 2.0, pw, 14.0).bg(grad(180.0, ca(mix(paper, 0xffffff, 0.6), 0.28), black(0.0))).into_any_element());
    // turning away underneath
    v.push(rect(pl, sy + 6.0, pw, clip - sy - 6.0).bg(grad(180.0, black(0.0), ca(mix(paper, 0x000000, 0.75), 0.45))).into_any_element());
    // the platen shows faintly through the paper edges as a thin dark line
    v.push(rect(pl, ptop, 1.0, clip - ptop).bg(black(0.18)).into_any_element());
    v.push(rect(pr - 1.0, ptop, 1.0, clip - ptop).bg(black(0.18)).into_any_element());

    // --- Paper bail: arms from the platen ends up to a chrome bar with rubber rollers.
    let by = sy - BAIL_ABOVE;
    let bar_h = 6.0;
    let bx0 = xl + 8.0;
    let bx1 = xr - 8.0;
    for (ax, s) in [(bx0, -1.0f32), (bx1 - 8.0, 1.0)] {
        // arm (flat chrome strap)
        v.push(
            rect(ax, by, 8.0, cy - by + 4.0)
                .rounded(px(3.0))
                .bg(black(0.0))
                .shadow(vec![shadow(black(0.45), s * 2.0, 3.0, 4.0, 0.0)])
                .into_any_element(),
        );
        chrome_post(&mut v, ax, by, 8.0, cy - by + 4.0, 3.0);
        // pivot boss on the platen end
        v.push(
            rect(ax - 4.0, cy - 6.0, 16.0, 16.0)
                .rounded(px(8.0))
                .bg(grad(160.0, c(0xf3f5f7), c(0x50555b)))
                .shadow(vec![shadow(black(0.6), 0.0, 2.0, 3.0, 0.0)])
                .into_any_element(),
        );
        screw(&mut v, ax + 4.0, cy + 2.0, 7.0);
    }
    // bar shadow on the paper
    v.push(
        rect(bx0, by + 2.0, bx1 - bx0, bar_h)
            .rounded(px(3.0))
            .bg(black(0.0))
            .shadow(vec![shadow(black(0.28), 0.0, 5.0, 5.0, 0.0)])
            .into_any_element(),
    );
    chrome_bar(&mut v, bx0, by, bx1 - bx0, bar_h, 3.0);

    // --- Line / margin scale strip hanging just under the bail bar.
    let sc_y = by + bar_h - 0.5;
    let sc_h = 13.0;
    let sc_x0 = pl - 6.0;
    let sc_x1 = pr + 6.0;
    v.push(
        rect(sc_x0, sc_y, sc_x1 - sc_x0, sc_h)
            .rounded_b(px(2.0))
            .bg(grad(180.0, c(0xf3ead3), c(0xd9cba7)))
            .border_b_1()
            .border_color(ca(0x6d5f40, 0.6))
            .shadow(vec![shadow(black(0.25), 0.0, 3.0, 4.0, 0.0)])
            .into_any_element(),
    );
    let cw = g.char_w.max(1.0);
    let x_start = pl + g.margin_left;
    let max_cols = g.columns.max(1);
    for i in 0..=max_cols {
        let x = x_start + i as f32 * cw;
        if x < sc_x0 + 1.0 || x > sc_x1 - 1.0 {
            continue;
        }
        let (th, tw) = if i % 10 == 0 {
            (6.0, 1.2)
        } else if i % 5 == 0 {
            (4.5, 1.0)
        } else {
            (2.8, 0.8)
        };
        v.push(rect(x - tw / 2.0, sc_y, tw, th).bg(ca(0x2b2415, 0.85)).into_any_element());
        if i % 10 == 0 && i > 0 {
            v.push(
                rect(x - 10.0, sc_y + 4.2, 20.0, 9.0)
                    .flex()
                    .justify_center()
                    .text_size(px(7.5))
                    .line_height(px(9.0))
                    .text_color(ca(0x2b2415, 0.9))
                    .child(format!("{i}"))
                    .into_any_element(),
            );
        }
    }

    // rubber rollers on the bail (quarter points of the sheet)
    for f in [0.25f32, 0.75] {
        let rx = pl + pw * f;
        let rw = 30.0;
        let rh = 16.0;
        v.push(
            rect(rx - rw / 2.0, by + bar_h / 2.0 - rh / 2.0, rw, rh)
                .rounded(px(5.0))
                .bg(black(0.0))
                .shadow(vec![shadow(black(0.4), 0.0, 4.0, 5.0, 0.0)])
                .into_any_element(),
        );
        vgrad(
            &mut v,
            rx - rw / 2.0,
            by + bar_h / 2.0 - rh / 2.0,
            rw,
            rh,
            &[
                (0.0, c(0x0a0a0a)),
                (0.22, c(0x3c3c3f)),
                (0.4, c(0x1c1c1e)),
                (0.8, c(0x070707)),
                (1.0, c(0x151515)),
            ],
            5.0,
        );
        // small chrome retainers either side
        for s in [-1.0f32, 1.0] {
            let x = rx + s * (rw / 2.0 + 1.5) - 1.5;
            chrome_post(&mut v, x, by - 1.0, 3.0, bar_h + 2.0, 1.0);
        }
    }

    // --- Carriage-return lever (left end of the carriage).
    let mut lever: Vec<Poly> = Vec::new();
    let px0 = xl - 18.0; // pivot (sits over the left end plate)
    let py0 = sy - 52.0;
    let path = [
        (px0 + 6.0, py0),
        (px0 - 30.0, py0 - 14.0),
        (px0 - 72.0, py0 - 34.0),
        (px0 - 104.0, py0 - 44.0),
        (px0 - 124.0, py0 - 46.0),
    ];
    let halfs = [5.5, 5.0, 4.4, 4.0, 4.0];
    // drop shadow of the lever onto the desk/paper
    let sh: Vec<(f32, f32)> = path.iter().map(|&(x, y)| (x + 3.0, y + 8.0)).collect();
    lever.push(Poly { pts: thick_line(&sh, &[6.5, 6.0, 5.5, 5.0, 5.0]), fill: black(0.28).into() });
    lever.push(Poly { pts: circle_pts(px0 - 124.0 + 3.0, py0 - 46.0 + 8.0, 15.0, 11.0, 28), fill: black(0.25).into() });
    // arm body
    lever.push(Poly { pts: thick_line(&path, &halfs), fill: grad(180.0, c(0xf2f4f6), c(0x5b6168)) });
    // highlight along the upper edge
    let hl: Vec<(f32, f32)> = path.iter().map(|&(x, y)| (x, y - 2.2)).collect();
    lever.push(Poly { pts: thick_line(&hl, &[1.0]), fill: white(0.7).into() });
    // rounded paddle tip
    let tx = px0 - 126.0;
    let ty = py0 - 46.0;
    lever.push(Poly { pts: circle_pts(tx, ty, 14.0, 10.5, 32), fill: grad(170.0, c(0xfafbfc), c(0x51565c)) });
    lever.push(Poly { pts: circle_pts(tx - 1.0, ty - 0.5, 11.0, 7.5, 28), fill: grad(170.0, c(0xc9ced3), c(0x8a9097)) });
    lever.push(Poly { pts: circle_pts(tx - 4.0, ty - 3.5, 4.5, 2.2, 16), fill: white(0.75).into() });
    v.push(polys(lever));
    // pivot block on the end plate
    v.push(
        rect(px0 - 6.0, py0 - 10.0, 22.0, 20.0)
            .rounded(px(5.0))
            .bg(grad(160.0, c(0xe9ecef), c(0x484d53)))
            .shadow(vec![shadow(black(0.55), 1.0, 3.0, 4.0, 0.0)])
            .into_any_element(),
    );
    screw(&mut v, px0 + 5.0, py0, 9.0);

    // --- Ribbon (two-tone, black over red), raised over the strike point by the vibrator.
    let rib_h = 26.0;
    let rest_top = sy + 13.0;
    let up_top = sy - 12.0;
    let r_top = rest_top + (up_top - rest_top) * lift;
    let half_v = (1.8 * cw + 6.0).max(20.0);
    let ramp = 30.0;
    let rl = sx - 168.0;
    let rrx = sx + 168.0;
    let band = |off0: f32, off1: f32| -> Vec<(f32, f32)> {
        let xs = [rl, sx - half_v - ramp, sx - half_v, sx + half_v, sx + half_v + ramp, rrx];
        let ys = [rest_top, rest_top, r_top, r_top, rest_top, rest_top];
        let mut pts: Vec<(f32, f32)> = xs.iter().zip(ys.iter()).map(|(&x, &y)| (x, y + off0)).collect();
        let mut bottom: Vec<(f32, f32)> = xs.iter().zip(ys.iter()).map(|(&x, &y)| (x, y + off1)).collect();
        bottom.reverse();
        pts.extend(bottom);
        pts
    };
    let half = rib_h / 2.0;
    let mut rib: Vec<Poly> = Vec::new();
    // shadow of the ribbon on the paper
    let mut shadow_band = band(2.0, rib_h + 4.0);
    for p in shadow_band.iter_mut() {
        p.1 += 1.5;
    }
    rib.push(Poly { pts: shadow_band, fill: black(0.22).into() });
    rib.push(Poly { pts: band(0.0, half), fill: grad(180.0, c(0x2a2a2d), c(0x0c0c0e)) });
    rib.push(Poly { pts: band(half, rib_h), fill: grad(180.0, c(0xb3201f), c(0x7a1012)) });
    rib.push(Poly { pts: band(0.6, 1.6), fill: white(0.12).into() });
    rib.push(Poly { pts: band(half - 0.4, half + 0.4), fill: black(0.35).into() });
    v.push(polys(rib));

    // ribbon guides at both ends (fixed)
    for s in [-1.0f32, 1.0] {
        let gx = sx + s * 160.0;
        chrome_post(&mut v, gx - 3.0, rest_top - 4.0, 6.0, rib_h + 10.0, 2.0);
        v.push(
            rect(gx - 7.0, rest_top + rib_h + 3.0, 14.0, 6.0)
                .rounded(px(2.0))
                .bg(grad(180.0, c(0xd5d9dd), c(0x4a4f55)))
                .into_any_element(),
        );
    }

    // vibrator fork (moves with the ribbon)
    for s in [-1.0f32, 1.0] {
        let fx = sx + s * (half_v + 3.0) - 2.0;
        chrome_post(&mut v, fx, r_top - 3.0, 4.0, rib_h + 6.0, 1.5);
    }
    // vibrator stem down into the machine
    let stem_top = r_top + rib_h + 2.0;
    chrome_post(&mut v, sx - 3.0, stem_top, 6.0, (clip + 4.0 - stem_top).max(0.0), 1.0);
    v.push(
        rect(sx - half_v - 5.0, r_top + rib_h + 1.0, 2.0 * half_v + 10.0, 3.0)
            .rounded(px(1.5))
            .bg(grad(180.0, c(0xe8ebee), c(0x5d636a)))
            .into_any_element(),
    );

    // --- Type guide: fixed chrome U around the printing point with card-holder wings.
    let gi = (1.6 * cw).max(14.0); // inner half-width of the opening
    let post_w = 4.0;
    let g_top = sy - 13.0;
    let g_bot = sy + 15.0;
    let bar_top = sy + 9.0;
    // card-holder wings (thin chrome plates lying on the paper)
    for s in [-1.0f32, 1.0] {
        let wx = if s < 0.0 { sx - gi - post_w - 64.0 } else { sx + gi + post_w };
        v.push(
            rect(wx, bar_top, 64.0, 7.0)
                .rounded(px(2.5))
                .bg(black(0.0))
                .shadow(vec![shadow(black(0.35), 0.0, 3.0, 3.0, 0.0)])
                .into_any_element(),
        );
        chrome_bar(&mut v, wx, bar_top, 64.0, 7.0, 2.5);
        // little upturned lip at the outer end
        let lx = if s < 0.0 { wx } else { wx + 64.0 - 4.0 };
        chrome_post(&mut v, lx, bar_top - 5.0, 4.0, 12.0, 2.0);
    }
    // bottom of the U
    chrome_bar(&mut v, sx - gi - post_w, bar_top, 2.0 * (gi + post_w), g_bot - bar_top, 2.0);
    // posts
    for s in [-1.0f32, 1.0] {
        let x = if s < 0.0 { sx - gi - post_w } else { sx + gi };
        v.push(
            rect(x, g_top, post_w, g_bot - g_top)
                .rounded(px(2.0))
                .bg(black(0.0))
                .shadow(vec![shadow(black(0.35), 0.0, 2.0, 3.0, 0.0)])
                .into_any_element(),
        );
        chrome_post(&mut v, x, g_top, post_w, g_bot - g_top, 2.0);
    }
    // centre notch marking the print position
    v.push(rect(sx - 0.75, bar_top, 1.5, 4.0).bg(ca(0x22252a, 0.8)).into_any_element());

    overlay(v)
}

// ---------------------------------------------------------------------------------------------
// body: the fixed top cover
// ---------------------------------------------------------------------------------------------

/// Drawn last: the fixed machine body (top cover, spool covers) at the very bottom.
pub fn body(g: &Geom) -> AnyElement {
    let mut v: Vec<AnyElement> = Vec::with_capacity(140);
    let sx = g.strike_x;
    let sy = g.strike_y;
    let top = sy + BODY_TOP;
    let bw = body_width(g);
    let bx = sx - bw / 2.0;
    let bh = (g.viewport_h - top + 80.0).max(120.0);
    let rad = 48.0;
    let enamel_hi = 0x3b3e43;
    let enamel_mid = 0x15171a;
    let enamel_lo = 0x060708;

    // Soft drop shadow cast up onto the paper / platen.
    v.push(
        rect(bx, top, bw, bh)
            .rounded_t(px(rad))
            .bg(c(enamel_lo))
            .shadow(vec![
                shadow(black(0.55), 0.0, -3.0, 18.0, 0.0),
                shadow(black(0.5), 0.0, -1.0, 4.0, 0.0),
            ])
            .into_any_element(),
    );
    // Main glossy enamel: rounded top band + body.
    v.push(
        rect(bx, top, bw, 60.0)
            .rounded_t(px(rad))
            .bg(grad(180.0, c(enamel_hi), c(enamel_mid)))
            .into_any_element(),
    );
    vgrad(
        &mut v,
        bx,
        top + 59.0,
        bw,
        bh - 59.0,
        &[
            (0.0, c(enamel_mid)),
            (0.25, c(0x0c0d0f)),
            (0.45, c(0x1b1d21)),
            (0.6, c(0x0a0b0c)),
            (1.0, c(enamel_lo)),
        ],
        0.0,
    );
    // Bevel: crisp highlight along the rounded top edge and a soft glow under it.
    v.push(
        rect(bx + rad * 0.55, top + 0.5, bw - rad * 1.1, 1.5)
            .rounded(px(1.0))
            .bg(grad(90.0, white(0.1), white(0.1)))
            .into_any_element(),
    );
    v.push(
        rect(bx + rad * 0.8, top + 1.0, bw - rad * 1.6, 1.5)
            .bg(white(0.45))
            .into_any_element(),
    );
    v.push(
        rect(bx + rad * 0.5, top + 2.5, bw - rad, 12.0)
            .bg(grad(180.0, white(0.13), white(0.0)))
            .into_any_element(),
    );
    // Broad window reflection across the cover.
    v.push(
        rect(bx + 30.0, top + 54.0, bw - 60.0, 26.0)
            .rounded(px(13.0))
            .bg(grad(180.0, white(0.0), white(0.045)))
            .into_any_element(),
    );
    // One soft diagonal window reflection on the left of the cover.
    v.push(
        rect(bx + bw * 0.1, top + 30.0, 90.0, 60.0)
            .rounded(px(30.0))
            .bg(grad(160.0, white(0.035), white(0.0)))
            .into_any_element(),
    );

    // Centre segment cover / hump with the typebar opening.
    let hw = 260.0;
    let hx = sx - hw / 2.0;
    let hy = top + 6.0;
    let hh = 74.0;
    v.push(
        rect(hx, hy, hw, hh)
            .rounded_t(px(30.0))
            .rounded_b(px(18.0))
            .bg(grad(180.0, c(0x303338), c(0x0e0f11)))
            .border_1()
            .border_color(white(0.05))
            .shadow(vec![shadow(black(0.55), 0.0, 3.0, 4.0, 0.0)])
            .into_any_element(),
    );
    v.push(rect(hx + 26.0, hy + 1.0, hw - 52.0, 1.5).bg(white(0.4)).into_any_element());
    v.push(rect(hx + 18.0, hy + 3.0, hw - 36.0, 14.0).bg(grad(180.0, white(0.1), white(0.0))).into_any_element());
    // the dark opening where the typebars rise
    let ow = 170.0;
    let ox = sx - ow / 2.0;
    let oy = top - 1.0;
    let oh = 16.0;
    v.push(
        rect(ox, oy, ow, oh)
            .rounded_b(px(8.0))
            .bg(grad(180.0, c(0x000000), c(0x111214)))
            .into_any_element(),
    );
    // resting typebars, fanned: tops lit, converging toward the centre
    let nbars = 34;
    for i in 0..nbars {
        let t = (i as f32 + 0.5) / nbars as f32 * 2.0 - 1.0; // -1..1
        let x = sx + t * (ow / 2.0 - 10.0);
        let depth = 1.0 - t.abs();
        v.push(
            rect(x - 0.6, oy + 3.0 + 6.0 * (1.0 - depth), 1.4, 6.0 + 4.0 * depth)
                .bg(grad(180.0, ca(0xbfc4ca, 0.25 + 0.35 * depth), ca(0x5a5f66, 0.0)))
                .into_any_element(),
        );
    }
    v.push(rect(ox, oy + oh - 3.0, ow, 3.0).rounded_b(px(8.0)).bg(grad(180.0, white(0.0), white(0.08))).into_any_element());

    // Centre chrome plate with the red index pointer at the strike point.
    let plate_w = 54.0;
    let plate_y = top + 17.0;
    v.push(
        rect(sx - plate_w / 2.0, plate_y, plate_w, 10.0)
            .rounded(px(3.0))
            .bg(black(0.0))
            .shadow(vec![shadow(black(0.6), 0.0, 2.0, 3.0, 0.0)])
            .into_any_element(),
    );
    chrome_bar(&mut v, sx - plate_w / 2.0, plate_y, plate_w, 10.0, 3.0);
    screw(&mut v, sx - plate_w / 2.0 + 7.0, plate_y + 5.0, 6.0);
    screw(&mut v, sx + plate_w / 2.0 - 7.0, plate_y + 5.0, 6.0);
    v.push(polys(vec![
        Poly {
            pts: vec![(sx, plate_y - 7.0), (sx + 5.0, plate_y + 8.0), (sx - 5.0, plate_y + 8.0)],
            fill: grad(180.0, c(0xe8392f), c(0x8c1410)),
        },
        Poly { pts: vec![(sx, plate_y - 5.5), (sx + 1.2, plate_y + 1.0), (sx - 1.2, plate_y + 1.0)], fill: white(0.45).into() },
    ]));

    // Ribbon spool covers (domed with chrome rims), left and right.
    let spool_dx = (bw * 0.33).clamp(220.0, 330.0);
    let sd = 112.0;
    let scy = top + 72.0;
    for s in [-1.0f32, 1.0] {
        let scx = sx + s * spool_dx;
        // recess shadow
        v.push(
            rect(scx - sd / 2.0 - 4.0, scy - sd / 2.0 - 4.0, sd + 8.0, sd + 8.0)
                .rounded(px(sd / 2.0 + 4.0))
                .bg(grad(180.0, c(0x000000), c(0x1f2125)))
                .shadow(vec![shadow(black(0.5), 0.0, 4.0, 10.0, 0.0)])
                .into_any_element(),
        );
        // chrome rim
        v.push(
            rect(scx - sd / 2.0, scy - sd / 2.0, sd, sd)
                .rounded(px(sd / 2.0))
                .bg(grad(165.0, c(0xf7f8fa), c(0x464b51)))
                .into_any_element(),
        );
        v.push(
            rect(scx - sd / 2.0 + 3.0, scy - sd / 2.0 + 3.0, sd - 6.0, sd - 6.0)
                .rounded(px(sd / 2.0 - 3.0))
                .bg(grad(345.0, c(0xe6e9ec), c(0x5c6168)))
                .into_any_element(),
        );
        // domed enamel cover
        let dd = sd - 14.0;
        v.push(
            rect(scx - dd / 2.0, scy - dd / 2.0, dd, dd)
                .rounded(px(dd / 2.0))
                .bg(grad(160.0, c(0x45484e), c(0x050506)))
                .shadow(vec![shadow(black(0.6), 0.0, 1.0, 2.0, 0.0)])
                .into_any_element(),
        );
        // dome highlight (soft upper-left crescent) + specular dot
        v.push(
            rect(scx - dd * 0.36, scy - dd * 0.42, dd * 0.6, dd * 0.36)
                .rounded(px(dd * 0.2))
                .bg(grad(180.0, white(0.2), white(0.0)))
                .into_any_element(),
        );
        v.push(
            rect(scx - dd * 0.26, scy - dd * 0.33, dd * 0.18, dd * 0.08)
                .rounded(px(dd * 0.05))
                .bg(white(0.35))
                .into_any_element(),
        );
        // concentric groove
        v.push(
            rect(scx - dd * 0.3, scy - dd * 0.3, dd * 0.6, dd * 0.6)
                .rounded(px(dd * 0.3))
                .border_1()
                .border_color(white(0.06))
                .into_any_element(),
        );
        // centre chrome button
        let cbd = 18.0;
        v.push(
            rect(scx - cbd / 2.0, scy - cbd / 2.0, cbd, cbd)
                .rounded(px(cbd / 2.0))
                .bg(grad(160.0, c(0xf4f6f8), c(0x4b5056)))
                .shadow(vec![shadow(black(0.6), 0.0, 2.0, 3.0, 0.0)])
                .into_any_element(),
        );
        v.push(
            rect(scx - 3.5, scy - 5.5, 5.0, 3.0)
                .rounded(px(1.5))
                .bg(white(0.8))
                .into_any_element(),
        );
    }

    // A thin chrome trim line low on the cover, running between the spool covers.
    let trim_y = top + 104.0;
    let trim_x0 = sx - spool_dx + sd / 2.0 + 18.0;
    let trim_x1 = sx + spool_dx - sd / 2.0 - 18.0;
    if trim_x1 > trim_x0 + 20.0 && trim_y < g.viewport_h - 4.0 {
        chrome_bar(&mut v, trim_x0, trim_y, trim_x1 - trim_x0, 4.0, 2.0);
    }

    overlay(v)
}
