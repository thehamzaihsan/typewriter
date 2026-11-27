//! The sheet of paper: a grid of strikes with a carriage position. OWNER: agent "data".

#[derive(Clone, Debug)]
pub struct Strike {
    pub ch: char,
    /// Small random offsets (px, roughly ±0.6) for an uneven, inked look.
    pub dx: f32,
    pub dy: f32,
    /// Ink density 0.72..=0.98.
    pub alpha: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Carriage advanced. `bell` = the margin bell position was just reached.
    Advanced { bell: bool },
    /// At the right margin: carriage is locked, nothing typed.
    Locked,
}

#[derive(Clone, Debug)]
pub struct Page {
    /// rows[row][col] = strikes at that cell (several = overstrike). Rows/cols grow on demand.
    pub rows: Vec<Vec<Vec<Strike>>>,
    pub row: usize,
    pub col: usize,
    pub columns: usize,
}

/// Tab stops every this many columns.
const TAB_STOP: usize = 5;
/// The margin bell rings this many columns before the right margin.
const BELL_BEFORE: usize = 7;

/// Deterministic xorshift64* PRNG.
struct XorShift(u64);

impl XorShift {
    fn seeded(parts: &[u64]) -> Self {
        // SplitMix-style mixing so that nearby seeds diverge quickly.
        let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
        for &p in parts {
            s ^= p.wrapping_add(0x9E37_79B9_7F4A_7C15).wrapping_add(s << 6).wrapping_add(s >> 2);
            s = s.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            s ^= s >> 31;
        }
        Self(if s == 0 { 0x2545_F491_4F6C_DD1D } else { s })
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn make_strike(ch: char, row: usize, col: usize, layer: usize) -> Strike {
    let mut rng = XorShift::seeded(&[row as u64, col as u64, layer as u64, ch as u64]);
    let dx = (rng.unit() * 2.0 - 1.0) * 0.6;
    let dy = (rng.unit() * 2.0 - 1.0) * 0.6;
    let alpha = if rng.next_u64() % 25 == 0 {
        // An occasional weak strike, as from a light finger.
        0.58 + rng.unit() * 0.06
    } else {
        0.72 + rng.unit() * 0.26
    };
    Strike { ch, dx, dy, alpha: alpha.min(0.98) }
}

impl Page {
    pub fn new(columns: usize) -> Self { Self { rows: vec![], row: 0, col: 0, columns } }

    fn bell_col(&self) -> usize { self.columns.saturating_sub(BELL_BEFORE) }

    /// Move the carriage from `col` to `to` (> col), reporting whether the bell position was crossed.
    fn advance_to(&mut self, to: usize) -> Outcome {
        let bell_col = self.bell_col();
        let from = self.col;
        self.col = to;
        Outcome::Advanced { bell: from < bell_col && to >= bell_col }
    }

    fn cell_mut(&mut self, row: usize, col: usize) -> &mut Vec<Strike> {
        if self.rows.len() <= row {
            self.rows.resize_with(row + 1, Vec::new);
        }
        let line = &mut self.rows[row];
        if line.len() <= col {
            line.resize_with(col + 1, Vec::new);
        }
        &mut line[col]
    }

    /// Strike a printable character at the carriage, then advance.
    pub fn strike(&mut self, ch: char) -> Outcome {
        if self.col >= self.columns {
            return Outcome::Locked;
        }
        let (row, col) = (self.row, self.col);
        let cell = self.cell_mut(row, col);
        let layer = cell.len();
        cell.push(make_strike(ch, row, col, layer));
        self.advance_to(col + 1)
    }
    /// Advance without printing.
    pub fn space(&mut self) -> Outcome {
        if self.col >= self.columns {
            return Outcome::Locked;
        }
        self.advance_to(self.col + 1)
    }
    /// Advance to the next tab stop (every 5 columns).
    pub fn tab(&mut self) -> Outcome {
        if self.col >= self.columns {
            return Outcome::Locked;
        }
        let next = ((self.col / TAB_STOP) + 1) * TAB_STOP;
        self.advance_to(next.min(self.columns))
    }
    /// Move back one column; with `erase`, also clear that cell. Returns false at column 0.
    pub fn backspace(&mut self, erase: bool) -> bool {
        if self.col == 0 {
            return false;
        }
        self.col -= 1;
        if erase {
            if let Some(cell) = self.rows.get_mut(self.row).and_then(|r| r.get_mut(self.col)) {
                cell.clear();
            }
        }
        true
    }
    /// col = 0, row += 1.
    pub fn carriage_return(&mut self) {
        self.col = 0;
        self.row += 1;
    }
    /// row += 1 (platen knob turned).
    pub fn line_feed(&mut self) { self.row += 1; }
    /// row -= 1 if possible.
    pub fn reverse_feed(&mut self) { self.row = self.row.saturating_sub(1); }
    /// Change line width (keeps text; clamps carriage).
    pub fn set_columns(&mut self, columns: usize) {
        self.columns = columns;
        self.col = self.col.min(columns);
    }
    pub fn is_empty(&self) -> bool {
        !self.rows.iter().flatten().flatten().any(|s| !s.ch.is_whitespace())
    }
    /// Number of rows that exist (for sizing the sheet).
    pub fn line_count(&self) -> usize { self.rows.len() }
    /// Plain text (last strike wins per cell), trailing spaces/lines trimmed, '\n' endings.
    pub fn to_markdown(&self) -> String {
        let mut lines: Vec<String> = self
            .rows
            .iter()
            .map(|row| {
                let line: String = row.iter().map(|cell| cell.last().map_or(' ', |s| s.ch)).collect();
                line.trim_end_matches(' ').to_string()
            })
            .collect();
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        if lines.is_empty() {
            return String::new();
        }
        let mut out = lines.join("\n");
        out.push('\n');
        out
    }
    /// Parse text into a page; lines longer than `columns` are hard-wrapped. Carriage at end of last line.
    pub fn from_markdown(text: &str, columns: usize) -> Self {
        let mut page = Self::new(columns);
        let width = columns.max(1);
        let mut row = 0usize;
        let mut last_len = 0usize; // length of the last physical row written
        let mut any = false;
        for raw in text.lines() {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            // Expand tabs relative to the logical line.
            let mut cells: Vec<char> = Vec::with_capacity(line.len());
            for ch in line.chars() {
                if ch == '\t' {
                    let next = (cells.len() / TAB_STOP + 1) * TAB_STOP;
                    cells.resize(next, ' ');
                } else if ch.is_control() {
                    continue;
                } else {
                    cells.push(ch);
                }
            }
            if any {
                row += 1;
            }
            any = true;
            if cells.is_empty() {
                last_len = 0;
                continue;
            }
            for (i, chunk) in cells.chunks(width).enumerate() {
                if i > 0 {
                    row += 1;
                }
                for (col, &ch) in chunk.iter().enumerate() {
                    if ch != ' ' {
                        page.cell_mut(row, col).push(make_strike(ch, row, col, 0));
                    }
                }
                last_len = chunk.len();
            }
        }
        // Make sure every row up to the carriage's row exists (blank lines included).
        if any && page.rows.len() <= row {
            page.rows.resize_with(row + 1, Vec::new);
        }
        if last_len >= width && columns > 0 {
            page.row = row + 1;
            page.col = 0;
        } else {
            page.row = row;
            page.col = last_len.min(columns);
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_str(p: &mut Page, s: &str) {
        for ch in s.chars() {
            match ch {
                '\n' => p.carriage_return(),
                ' ' => {
                    p.space();
                }
                '\t' => {
                    p.tab();
                }
                c => {
                    p.strike(c);
                }
            }
        }
    }

    #[test]
    fn typing_and_markdown() {
        let mut p = Page::new(60);
        assert!(p.is_empty());
        assert_eq!(p.to_markdown(), "");
        type_str(&mut p, "Hello world   \n\nSecond line\n\n\n");
        assert!(!p.is_empty());
        assert_eq!(p.to_markdown(), "Hello world\n\nSecond line\n");
        assert_eq!((p.row, p.col), (5, 0));
    }

    #[test]
    fn spaces_only_is_empty() {
        let mut p = Page::new(60);
        type_str(&mut p, "     \n  ");
        assert!(p.is_empty());
        assert_eq!(p.to_markdown(), "");
    }

    #[test]
    fn strike_jitter_in_range() {
        let mut p = Page::new(80);
        for i in 0..2000 {
            if i % 80 == 0 && i > 0 {
                p.carriage_return();
            }
            p.strike('x');
        }
        let mut light = 0;
        for s in p.rows.iter().flatten().flatten() {
            assert!(s.dx.abs() <= 0.6 && s.dy.abs() <= 0.6);
            assert!((0.55..=0.98).contains(&s.alpha));
            if s.alpha < 0.72 {
                light += 1;
            }
        }
        assert!(light > 20 && light < 200, "light = {light}");
    }

    #[test]
    fn margin_lock_and_bell() {
        let mut p = Page::new(10);
        let mut bells = vec![];
        for _ in 0..10 {
            match p.strike('a') {
                Outcome::Advanced { bell } => bells.push(bell),
                Outcome::Locked => panic!("locked early"),
            }
        }
        // bell col = 3: reached on the 3rd strike only.
        assert_eq!(bells.iter().filter(|b| **b).count(), 1);
        assert!(bells[2]);
        assert_eq!(p.col, 10);
        assert_eq!(p.strike('b'), Outcome::Locked);
        assert_eq!(p.space(), Outcome::Locked);
        assert_eq!(p.tab(), Outcome::Locked);
        assert_eq!(p.to_markdown(), "aaaaaaaaaa\n");
    }

    #[test]
    fn tab_stops_and_bell_crossing() {
        let mut p = Page::new(60); // bell at 53
        assert_eq!(p.tab(), Outcome::Advanced { bell: false });
        assert_eq!(p.col, 5);
        p.col = 7;
        p.tab();
        assert_eq!(p.col, 10);
        p.col = 51;
        assert_eq!(p.tab(), Outcome::Advanced { bell: true });
        assert_eq!(p.col, 55);
        p.tab();
        assert_eq!(p.col, 60);
        let mut q = Page::new(72); // bell at 65, tabs land at 70 -> cap 72
        q.col = 70;
        assert_eq!(q.tab(), Outcome::Advanced { bell: false });
        assert_eq!(q.col, 72);
    }

    #[test]
    fn backspace_overstrike_and_erase() {
        let mut p = Page::new(60);
        assert!(!p.backspace(true));
        type_str(&mut p, "ab");
        assert!(p.backspace(false));
        p.strike('X');
        assert_eq!(p.rows[0][1].len(), 2);
        assert_eq!(p.to_markdown(), "aX\n");
        assert!(p.backspace(true));
        assert_eq!(p.to_markdown(), "a\n");
        assert_eq!(p.col, 1);
    }

    #[test]
    fn feeds_and_columns() {
        let mut p = Page::new(60);
        p.reverse_feed();
        assert_eq!(p.row, 0);
        p.line_feed();
        p.line_feed();
        p.reverse_feed();
        assert_eq!(p.row, 1);
        type_str(&mut p, &"z".repeat(55));
        p.set_columns(50);
        assert_eq!(p.col, 50);
        assert_eq!(p.to_markdown(), format!("\n{}\n", "z".repeat(55)));
    }

    #[test]
    fn markdown_round_trip() {
        let text = "Dear Ann,\n\n  It was a dark night.\n\nYours, B.\n";
        let p = Page::from_markdown(text, 60);
        assert_eq!(p.to_markdown(), text);
        assert_eq!((p.row, p.col), (4, 9));
        assert_eq!(p.line_count(), 5);
        let p2 = Page::from_markdown(&p.to_markdown(), 60);
        assert_eq!(p2.to_markdown(), text);
    }

    #[test]
    fn from_markdown_empty() {
        let p = Page::from_markdown("", 60);
        assert!(p.is_empty());
        assert_eq!((p.row, p.col), (0, 0));
        let p = Page::from_markdown("\n\n", 60);
        assert_eq!(p.to_markdown(), "");
    }

    #[test]
    fn from_markdown_wraps_and_tabs() {
        let long = "x".repeat(25);
        let p = Page::from_markdown(&long, 10);
        assert_eq!(p.to_markdown(), "xxxxxxxxxx\nxxxxxxxxxx\nxxxxx\n");
        assert_eq!((p.row, p.col), (2, 5));

        let full = "y".repeat(20);
        let p = Page::from_markdown(&full, 10);
        assert_eq!((p.row, p.col), (2, 0));

        let p = Page::from_markdown("a\tb\r\nab\tc", 60);
        assert_eq!(p.to_markdown(), "a    b\nab   c\n");
        assert_eq!((p.row, p.col), (1, 6));
    }

    #[test]
    fn from_markdown_then_continue_typing() {
        let mut p = Page::from_markdown("abc\n", 60);
        type_str(&mut p, "d");
        assert_eq!(p.to_markdown(), "abcd\n");
    }

    #[test]
    fn unicode_cells() {
        let p = Page::from_markdown("héllo — ünïcode", 60);
        assert_eq!(p.to_markdown(), "héllo — ünïcode\n");
        assert_eq!(p.col, 15);
    }
}
