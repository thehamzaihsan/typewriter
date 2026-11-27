//! Export the sheet as it looks on screen: paper colour and grain, the chosen
//! typewriter font, uneven ink and overstrikes. SVG is generated directly; PDF
//! and PNG are rendered from it with `rsvg-convert` (librsvg).

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{doc::Page, fonts, settings::Settings, storage};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Pdf,
    Png,
    Svg,
}

/// Same proportions as the on-screen sheet (see app.rs).
struct Layout {
    char_w: f32,
    line_h: f32,
    margin_left: f32,
    margin_top: f32,
    width: f32,
    height: f32,
    lines_per_page: usize,
}

fn layout(s: &Settings) -> Layout {
    let char_w = s.font_size * 0.6;
    let line_h = (char_w * 1.667).round();
    let margin_left = char_w * 8.0;
    let margin_top = line_h * 4.0;
    let width = margin_left * 2.0 + s.columns as f32 * char_w;
    let height = width * 11.0 / 8.5;
    let lines_per_page = (((height - margin_top * 2.0) / line_h).floor() as usize).max(1);
    Layout { char_w, line_h, margin_left, margin_top, width, height, lines_per_page }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn xml_escape(ch: char, out: &mut String) {
    match ch {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&apos;"),
        c => out.push(c),
    }
}

/// Darken a 0xRRGGBB colour by `f` (0..1) for paper shading.
fn shade(rgb: u32, f: f32) -> String {
    let c = |shift: u32| (((rgb >> shift) & 0xff) as f32 * f).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(16), c(8), c(0))
}

/// One SVG document per physical page.
fn page_svgs(page: &Page, s: &Settings) -> Vec<String> {
    let l = layout(s);
    let last_row = page
        .rows
        .iter()
        .rposition(|row| row.iter().any(|cell| cell.iter().any(|st| st.ch != ' ')))
        .map_or(0, |r| r + 1);
    let pages = last_row.div_ceil(l.lines_per_page).max(1);
    let font_css = fonts::font_bytes(&s.font)
        .map(|bytes| {
            format!(
                "@font-face{{font-family:'TW';src:url(data:font/ttf;base64,{}) format('truetype');}}",
                base64(bytes)
            )
        })
        .unwrap_or_default();
    let paper = format!("#{:06x}", s.paper.rgb());
    let edge = shade(s.paper.rgb(), 0.955);

    (0..pages)
        .map(|p| {
            let mut svg = String::new();
            let _ = write!(
                svg,
                r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
<defs>
<style>{font_css}
text{{font-family:'TW','{family}',monospace;font-size:{fs}px;text-anchor:middle;fill:#13161c}}</style>
<linearGradient id="pg" x1="0" y1="0" x2="1" y2="0">
<stop offset="0" stop-color="{edge}"/><stop offset="0.5" stop-color="{paper}"/><stop offset="1" stop-color="{paper}"/>
</linearGradient>
<filter id="grain" x="0" y="0" width="100%" height="100%">
<feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="{seed}" result="n"/>
<feColorMatrix in="n" type="matrix" values="0 0 0 0 0.35  0 0 0 0 0.28  0 0 0 0 0.18  0 0 0 0.07 0"/>
</filter>
<filter id="ink" x="-5%" y="-5%" width="110%" height="110%">
<feGaussianBlur stdDeviation="0.22"/>
</filter>
</defs>
<rect width="100%" height="100%" fill="url(#pg)"/>
<rect width="100%" height="100%" filter="url(#grain)"/>
<g filter="url(#ink)">
"#,
                w = l.width,
                h = l.height,
                family = s.font,
                fs = s.font_size,
                seed = p + 3,
            );
            let first = p * l.lines_per_page;
            let rows = page.rows.iter().enumerate().skip(first).take(l.lines_per_page);
            for (r, row) in rows {
                let y0 = l.margin_top + (r - first) as f32 * l.line_h;
                let baseline = y0 + l.line_h * 0.5 + s.font_size * 0.33;
                for (c, cell) in row.iter().enumerate() {
                    let x = l.margin_left + c as f32 * l.char_w + l.char_w / 2.0;
                    for st in cell.iter().filter(|st| st.ch != ' ') {
                        let _ = write!(
                            svg,
                            r#"<text x="{:.2}" y="{:.2}" fill-opacity="{:.2}">"#,
                            x + st.dx * s.shakiness,
                            baseline + st.dy * s.shakiness,
                            s.strike_alpha(st.alpha)
                        );
                        xml_escape(st.ch, &mut svg);
                        svg.push_str("</text>\n");
                    }
                }
            }
            svg.push_str("</g>\n</svg>\n");
            svg
        })
        .collect()
}

/// fontconfig setup so rsvg-convert can find the bundled font by name even
/// though it isn't installed system-wide.
fn fontconfig_for(dir: &Path, s: &Settings) -> Option<PathBuf> {
    let bytes = fonts::font_bytes(&s.font)?;
    std::fs::write(dir.join("font.ttf"), bytes).ok()?;
    let conf = dir.join("fonts.conf");
    std::fs::write(
        &conf,
        format!(
            r#"<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig><include ignore_missing="yes">/etc/fonts/fonts.conf</include><dir>{}</dir><cachedir>{}</cachedir></fontconfig>"#,
            dir.display(),
            dir.join("cache").display()
        ),
    )
    .ok()?;
    Some(conf)
}

fn out_path(doc: &Path, suffix: &str, ext: &str) -> PathBuf {
    let dir = storage::docs_dir().join("exports");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{}{}.{}", storage::display_name(doc), suffix, ext))
}

/// Export and return the written file(s). `doc` names the outputs.
pub fn export(page: &Page, s: &Settings, doc: &Path, fmt: Format) -> Result<Vec<PathBuf>, String> {
    let svgs = page_svgs(page, s);
    let multi = svgs.len() > 1;
    let suffix = |i: usize| if multi { format!(" - page {}", i + 1) } else { String::new() };

    if fmt == Format::Svg {
        let mut out = Vec::new();
        for (i, svg) in svgs.iter().enumerate() {
            let path = out_path(doc, &suffix(i), "svg");
            std::fs::write(&path, svg).map_err(|e| e.to_string())?;
            out.push(path);
        }
        return Ok(out);
    }

    let tmp = std::env::temp_dir().join(format!("typewriter-export-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| {
        let conf = fontconfig_for(&tmp, s);
        let mut inputs = Vec::new();
        for (i, svg) in svgs.iter().enumerate() {
            let p = tmp.join(format!("page{i}.svg"));
            std::fs::write(&p, svg).map_err(|e| e.to_string())?;
            inputs.push(p);
        }
        let run = |args: &[&std::ffi::OsStr]| -> Result<(), String> {
            let mut cmd = Command::new("rsvg-convert");
            cmd.args(args);
            if let Some(conf) = &conf {
                cmd.env("FONTCONFIG_FILE", conf);
            }
            let out = cmd.output().map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    "rsvg-convert not found (install librsvg) — try SVG export".to_string()
                } else {
                    e.to_string()
                }
            })?;
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        };
        match fmt {
            Format::Pdf => {
                // rsvg-convert writes several inputs as a multi-page PDF.
                let path = out_path(doc, "", "pdf");
                let mut args: Vec<&std::ffi::OsStr> = vec!["-f".as_ref(), "pdf".as_ref(), "-o".as_ref(), path.as_os_str()];
                args.extend(inputs.iter().map(|p| p.as_os_str()));
                run(&args)?;
                Ok(vec![path])
            }
            Format::Png => {
                // ~1700 px wide: crisp at 200 dpi letter size.
                let zoom = format!("{:.3}", 1700.0 / layout(s).width);
                let mut out = Vec::new();
                for (i, input) in inputs.iter().enumerate() {
                    let path = out_path(doc, &suffix(i), "png");
                    run(&[
                        "-z".as_ref(),
                        zoom.as_ref(),
                        "-o".as_ref(),
                        path.as_os_str(),
                        input.as_os_str(),
                    ])?;
                    out.push(path);
                }
                Ok(out)
            }
            Format::Svg => unreachable!(),
        }
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_reference() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    /// Renders real files; run with `HOME=/some/tmp cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn export_all_formats() {
        let s = Settings { font: "Special Elite".into(), ..Settings::default() };
        let mut page = Page::from_markdown(
            "Dear reader,\n\nThe quick brown fox jumps over the lazy dog.\nTyped on a machine that never was.\n",
            s.columns,
        );
        page.reverse_feed();
        page.strike('_');
        let doc = std::path::PathBuf::from("Sample.md");
        for f in [Format::Svg, Format::Png, Format::Pdf] {
            let out = export(&page, &s, &doc, f).expect("export");
            assert!(out.iter().all(|p| p.exists()), "{f:?}");
        }
    }

    #[test]
    fn svg_has_text_and_splits_pages() {
        let s = Settings::default();
        let mut text = String::from("Hello <world> & \"friends\"\n");
        let svgs = page_svgs(&Page::from_markdown(&text, s.columns), &s);
        assert_eq!(svgs.len(), 1);
        assert!(svgs[0].contains("&lt;"));
        assert!(svgs[0].contains("@font-face"));
        for _ in 0..80 {
            text.push_str("line\n");
        }
        let svgs = page_svgs(&Page::from_markdown(&text, s.columns), &s);
        assert!(svgs.len() >= 2);
    }
}
