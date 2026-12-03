//! A small true-color character canvas.
//!
//! The Python game builds a 100x30 grid of ANSI-colored characters and writes
//! it to the terminal. This is the Rust equivalent: a flat cell buffer that can
//! be composed by drawing text, sprite art, boxes, and bars, then serialized to
//! one ANSI frame.

#[derive(Clone, Copy)]
pub struct Cell {
    pub ch: char,
    pub fg: (u8, u8, u8),
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            ch: ' ',
            fg: (208, 208, 208),
        }
    }
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    cells: Vec<Cell>,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Canvas {
            w,
            h,
            cells: vec![Cell::default(); (w * h) as usize],
        }
    }

    pub fn clear(&mut self) {
        for c in &mut self.cells {
            *c = Cell::default();
        }
    }

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            None
        } else {
            Some((y * self.w + x) as usize)
        }
    }

    pub fn put(&mut self, x: i32, y: i32, ch: char, fg: (u8, u8, u8)) {
        if let Some(i) = self.idx(x, y) {
            self.cells[i] = Cell { ch, fg };
        }
    }

    #[allow(dead_code)]
    pub fn get(&self, x: i32, y: i32) -> Option<Cell> {
        self.idx(x, y).map(|i| self.cells[i])
    }

    pub fn text(&mut self, x: i32, y: i32, s: &str, fg: (u8, u8, u8)) {
        for (i, ch) in s.chars().enumerate() {
            self.put(x + i as i32, y, ch, fg);
        }
    }

    pub fn text_center(&mut self, y: i32, s: &str, fg: (u8, u8, u8)) {
        let len = s.chars().count() as i32;
        self.text((self.w - len) / 2, y, s, fg);
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, ch: char, fg: (u8, u8, u8)) {
        for i in 0..w {
            self.put(x + i, y, ch, fg);
        }
    }

    pub fn vline(&mut self, x: i32, y: i32, h: i32, ch: char, fg: (u8, u8, u8)) {
        for i in 0..h {
            self.put(x, y + i, ch, fg);
        }
    }

    #[allow(dead_code)]
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, ch: char, fg: (u8, u8, u8)) {
        for row in 0..h {
            for col in 0..w {
                self.put(x + col, y + row, ch, fg);
            }
        }
    }

    /// Draw a double-line box with an optional title, e.g. `╔═[ Mushy ]═╗`.
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, title: &str, fg: (u8, u8, u8)) {
        if w < 4 || h < 3 {
            return;
        }
        // Panels are opaque: clear the interior so world texture does not
        // bleed through the box.
        for row in y + 1..y + h - 1 {
            for col in x + 1..x + w - 1 {
                self.put(col, row, ' ', (208, 208, 208));
            }
        }
        let (tl, tr, bl, br, hz, vt) = ('╔', '╗', '╚', '╝', '═', '║');
        self.put(x, y, tl, fg);
        self.put(x + w - 1, y, tr, fg);
        self.put(x, y + h - 1, bl, fg);
        self.put(x + w - 1, y + h - 1, br, fg);
        self.hline(x + 1, y, w - 2, hz, fg);
        self.hline(x + 1, y + h - 1, w - 2, hz, fg);
        self.vline(x, y + 1, h - 2, vt, fg);
        self.vline(x + w - 1, y + 1, h - 2, vt, fg);
        if !title.is_empty() {
            let token = format!("[ {} ]", title);
            let inner = (w - 2) as usize;
            let t: String = token.chars().take(inner).collect();
            let tx = x + 1 + ((w - 2) - t.chars().count() as i32) / 2;
            self.text(tx, y, &t, fg);
        }
    }

    /// Draw a sprite from `objects.json`/`opponents.json`: art rows plus a
    /// color mask where each mask char indexes `colors.json`.
    /// Draw a sprite using `travel_v01.draw_sprite`'s transparency rule:
    /// plain spaces are transparent, but a space whose mask key is `!` is an
    /// opaque block. That is how player clothing and the focal house interior
    /// cover the ground while tree canopies stay transparent.
    pub fn sprite(
        &mut self,
        x: i32,
        y: i32,
        art: &[String],
        mask: &[String],
        colors: &std::collections::HashMap<char, (u8, u8, u8)>,
        fallback: (u8, u8, u8),
    ) {
        for (row, line) in art.iter().enumerate() {
            let mrow = mask.get(row);
            for (col, ch) in line.chars().enumerate() {
                let key = mrow.and_then(|m| m.chars().nth(col));
                let fg = key
                    .and_then(|m| colors.get(&m).copied())
                    .unwrap_or(fallback);
                if key == Some('!') {
                    // `!` is an opaque space in `_colorize_object_rows`.
                    self.put(x + col as i32, y + row as i32, ' ', fg);
                    continue;
                }
                if ch == ' ' {
                    continue;
                }
                self.put(x + col as i32, y + row as i32, ch, fg);
            }
        }
    }

    /// Horizontal meter like `██████░░░░`.
    pub fn bar(&mut self, x: i32, y: i32, width: i32, value: i32, max: i32, fg: (u8, u8, u8)) {
        if width <= 0 || max <= 0 {
            return;
        }
        let filled = ((value.max(0) as f32 / max as f32) * width as f32).round() as i32;
        for i in 0..width {
            let ch = if i < filled { '█' } else { '░' };
            self.put(x + i, y, ch, fg);
        }
    }

    /// Serialize the buffer as one ANSI frame. Colors are only re-emitted when
    /// they change, which keeps the frame compact (~30 KB per full redraw).
    pub fn to_ansi(&self) -> String {
        let mut out = String::with_capacity((self.w * self.h * 4) as usize);
        let mut last = (255u8, 255u8, 255u8);
        for y in 0..self.h {
            out.push_str("\x1b[0m");
            for x in 0..self.w {
                let c = self.cells[(y * self.w + x) as usize];
                if c.fg != last {
                    out.push_str(&format!("\x1b[38;2;{};{};{}m", c.fg.0, c.fg.1, c.fg.2));
                    last = c.fg;
                }
                out.push(c.ch);
            }
            if y + 1 < self.h {
                out.push_str("\r\n");
            }
        }
        out.push_str("\x1b[0m");
        out
    }
}

pub fn hex(s: &str) -> (u8, u8, u8) {
    let s = s.trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(200);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(200);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(200);
        (r, g, b)
    } else {
        (200, 200, 200)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn bang_spaces_are_opaque_but_plain_spaces_are_transparent() {
        let mut canvas = Canvas::new(4, 1);
        let colors = HashMap::new();
        canvas.put(0, 0, 'X', WHITE);
        canvas.put(1, 0, 'Y', WHITE);
        let art = vec!["  ".to_string()];
        let mask = vec!["! ".to_string()];
        canvas.sprite(0, 0, &art, &mask, &colors, WHITE);
        assert_eq!(canvas.get(0, 0).unwrap().ch, ' ');
        assert_eq!(canvas.get(1, 0).unwrap().ch, 'Y');
    }

    #[test]
    fn a_bang_masks_a_non_space_to_an_opaque_space() {
        let mut canvas = Canvas::new(2, 1);
        canvas.put(0, 0, 'X', WHITE);
        canvas.sprite(
            0,
            0,
            &["A".to_string()],
            &["!".to_string()],
            &HashMap::new(),
            WHITE,
        );
        assert_eq!(canvas.get(0, 0).unwrap().ch, ' ');
    }
}

// Shared palette so the Rust slice and the Python game agree on the basics.
pub const WHITE: (u8, u8, u8) = (216, 210, 196);
pub const DIM: (u8, u8, u8) = (120, 120, 120);
pub const GREEN: (u8, u8, u8) = (96, 168, 96);
pub const BRIGHT_GREEN: (u8, u8, u8) = (120, 220, 120);
pub const YELLOW: (u8, u8, u8) = (232, 200, 96);
pub const RED: (u8, u8, u8) = (232, 104, 95);
pub const BLUE: (u8, u8, u8) = (108, 140, 232);
pub const BROWN: (u8, u8, u8) = (150, 112, 70);
pub const BORDER: (u8, u8, u8) = (150, 160, 210);
pub const CYAN: (u8, u8, u8) = (120, 216, 216);
