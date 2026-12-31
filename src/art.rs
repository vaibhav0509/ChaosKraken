//! ChaosKraken's own pixel art: a small canvas, the characters and the furniture.
//! One art pixel is always one half terminal cell, so nothing is ever stretched.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::theme::Palette;

pub type Px = [u8; 3];

pub fn px(c: Color) -> Px {
    match c {
        Color::Rgb(r, g, b) => [r, g, b],
        _ => [0; 3],
    }
}

pub const fn hex(v: u32) -> Px {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub fn mix(a: Px, b: Px, t: f32) -> Px {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) as u8)
}

/// A cheap fixed hash: the same building has the same windows every frame.
pub fn noise(a: i32, b: i32) -> u32 {
    let mut n = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0xC2B2_AE3D);
    n ^ (n >> 13)
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Px>,
}

impl Canvas {
    pub fn new(w: i32, h: i32, fill: Px) -> Self {
        Self {
            w,
            h,
            px: vec![fill; (w * h) as usize],
        }
    }

    fn at(&mut self, x: i32, y: i32) -> Option<&mut Px> {
        let inside = x >= 0 && y >= 0 && x < self.w && y < self.h;
        inside.then(|| &mut self.px[(y * self.w + x) as usize])
    }

    pub fn put(&mut self, x: i32, y: i32, c: Px) {
        if let Some(p) = self.at(x, y) {
            *p = c;
        }
    }

    pub fn blend(&mut self, x: i32, y: i32, c: Px, t: f32) {
        if let Some(p) = self.at(x, y) {
            *p = mix(*p, c, t);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Px) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }

    /// An ellipse of light (or shadow) in four hard steps, so it stays pixel art.
    pub fn glow(&mut self, (cx, cy): (i32, i32), (rx, ry): (i32, i32), c: Px, strength: f32) {
        for y in cy - ry..=cy + ry {
            for x in cx - rx..=cx + rx {
                let (dx, dy) = (
                    (x - cx) as f32 / rx.max(1) as f32,
                    (y - cy) as f32 / ry.max(1) as f32,
                );
                let level = ((1.0 - (dx * dx + dy * dy).sqrt()) * 4.0).ceil().max(0.0) / 4.0;
                if level > 0.0 {
                    self.blend(x, y, c, strength * level);
                }
            }
        }
    }

    pub fn shadow(&mut self, cx: i32, cy: i32, rx: i32) {
        for y in -1..=1i32 {
            let half = if y == 0 { rx } else { rx - 2 };
            for x in -half..half {
                self.blend(cx + x, cy + y, [8, 8, 16], 0.45);
            }
        }
    }

    pub fn sprite(
        &mut self,
        rows: &[&str],
        x: i32,
        y: i32,
        flip: bool,
        ink: impl Fn(u8) -> Option<Px>,
    ) {
        for (dy, row) in rows.iter().enumerate() {
            let row = row.as_bytes();
            for (dx, key) in row.iter().enumerate() {
                let dx = if flip { row.len() - 1 - dx } else { dx };
                if let Some(c) = ink(*key) {
                    self.put(x + dx as i32, y + dy as i32, c);
                }
            }
        }
    }

    /// 3×5 digits, `scale` times as large.
    pub fn text(&mut self, text: &str, x: i32, y: i32, scale: i32, c: Px) {
        for (i, ch) in text.chars().enumerate() {
            let bits = glyph(ch);
            for bit in 0..15 {
                if bits >> (14 - bit) & 1 == 1 {
                    let (gx, gy) = (i as i32 * 4 + bit % 3, bit / 3);
                    self.rect(x + gx * scale, y + gy * scale, scale, scale, c);
                }
            }
        }
    }

    /// The kraken on the wall, 9 wide and 7 high.
    pub fn kraken(&mut self, x: i32, y: i32, body: Px, eyes: Px) {
        const ROWS: [&str; 7] = [
            "..#####..",
            ".#######.",
            ".##o#o##.",
            "..#####..",
            "##.#.#.##",
            "#..#.#..#",
            ".##...##.",
        ];
        self.stamp(x, y, &ROWS, |_, dot| if dot == b'o' { eyes } else { body });
    }

    /// The name on the wall, 46 wide. Its second half has its own colour.
    pub fn wordmark(&mut self, x: i32, y: i32, chaos: Px, kraken: Px) {
        const ROWS: [&str; 5] = [
            ".## #.# .#. ### .## #..# ##. .#. #..# ### #..#",
            "#.. #.# #.# #.# #.. #.#. #.# #.# #.#. #.. ##.#",
            "#.. ### ### #.# .#. ##.. ##. ### ##.. ##. #.##",
            "#.. #.# #.# #.# ..# #.#. #.# #.# #.#. #.. #..#",
            ".## #.# #.# ### ##. #..# #.# #.# #..# ### #..#",
        ];
        self.stamp(x, y, &ROWS, |dx, _| if dx < 20 { chaos } else { kraken });
    }

    fn stamp(&mut self, x: i32, y: i32, rows: &[&str], ink: impl Fn(i32, u8) -> Px) {
        for (dy, row) in (0..).zip(rows) {
            for (dx, dot) in (0..).zip(row.bytes()) {
                if dot != b'.' && dot != b' ' {
                    self.put(x + dx, y + dy, ink(dx, dot));
                }
            }
        }
    }

    /// Upper half block: foreground is the top pixel, background the bottom one.
    pub fn blit(&self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        for y in 0..area.height.min((self.h / 2) as u16) {
            for x in 0..area.width.min(self.w as u16) {
                let top = (i32::from(y) * 2 * self.w + i32::from(x)) as usize;
                let (a, b) = (self.px[top], self.px[top + self.w as usize]);
                buf[(area.x + x, area.y + y)]
                    .set_symbol("▀")
                    .set_fg(Color::Rgb(a[0], a[1], a[2]))
                    .set_bg(Color::Rgb(b[0], b[1], b[2]));
            }
        }
    }
}

fn glyph(c: char) -> u16 {
    match c {
        '0' => 0b111_101_101_101_111,
        '1' => 0b010_110_010_010_111,
        '2' => 0b111_001_111_100_111,
        '3' => 0b111_001_111_001_111,
        '4' => 0b101_101_111_001_001,
        '5' => 0b111_100_111_001_111,
        '6' => 0b111_100_111_101_111,
        '7' => 0b111_001_010_010_010,
        '8' => 0b111_101_111_101_111,
        '9' => 0b111_101_111_001_111,
        _ => 0,
    }
}

// Portraits are drawn from a bust 10 wide and 12 high.
// h hair, H hair shade, s skin, S skin shade, e eye, b top, B top shade, m emblem,
// p trousers, P trousers shade, o shoes.
const FRONT: [&str; 12] = [
    "..hhhhhh..",
    ".hhhhhhhh.",
    ".hhhhhhhH.",
    ".hssssssH.",
    ".sesssses.",
    ".ssssssss.",
    "..sSSSSs..",
    ".bbbbbbbB.",
    "bbbbmmbbbB",
    "bbbbmmbbbB",
    "sBbbbbbbBs",
    "..bbbbbB..",
];

// The same person on the office floor, 8 wide: a body of 10 rows, then 2 of legs.
const SMALL_FRONT: [&str; 10] = [
    "..hhhh..", ".hhhhhH.", ".hssssH.", ".sesses.", ".ssssss.", "..sSSs..", ".bbbbbB.", "bbbmmbbB",
    "sBbbbbBs", "..bbbB..",
];
const SMALL_BACK: [&str; 10] = [
    "..hhhh..", ".hhhhhH.", ".hhhhhH.", ".hhhhhH.", ".HhhhHH.", "..HHHH..", ".bbbbbB.", "bbbbbbbB",
    "sBbbbbBs", "..bbbB..",
];
const SMALL_SIDE: [&str; 10] = [
    "..hhhh..", ".hhhhhh.", ".hhhsss.", ".hhssse.", ".Hhssss.", "..HsSs..", "..bbbb..", "..bbbbb.",
    "..bssbb.", "..bbbb..",
];
const SMALL_LEGS: [[&str; 2]; 4] = [
    ["..ppPP..", "..o..o.."],
    ["..ppPP..", "..o....."],
    ["..ppPP..", ".....o.."],
    [".pp..PP.", ".o....o."],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Front,
    Back,
    Left,
    Right,
    /// At a desk, back to the viewer.
    Typing,
    /// On a sofa or stool, facing the viewer.
    Seated,
}

#[derive(Clone, Copy)]
enum Extra {
    Spark,
    Headset,
    Wings,
    Beanie,
    Bow,
    Cap,
    Bun,
    Band,
}

/// How an agent looks. Cosmetic only: the session decides everything but the emblem on
/// the shirt, which is the provider's.
#[derive(Clone, Copy)]
pub struct Look {
    hair: Px,
    skin: Px,
    top: Px,
    emblem: Px,
    extra: Extra,
}

impl Look {
    pub fn of(slot: usize, provider: &str, p: &Palette) -> Self {
        const HAIR: [u32; 8] = [
            0x6B3F2A, 0x2B2A3D, 0xE3DDF2, 0x3D2B4F, 0xC9A66B, 0x8A4B32, 0x23252F, 0xB5533C,
        ];
        const SKIN: [u32; 5] = [0xD9A06F, 0xF2C9A0, 0xF6D7B8, 0xA66E48, 0xE8B88A];
        const EXTRA: [Extra; 8] = [
            Extra::Spark,
            Extra::Headset,
            Extra::Wings,
            Extra::Beanie,
            Extra::Bow,
            Extra::Cap,
            Extra::Bun,
            Extra::Band,
        ];
        // Past the first eight, colours repeat but hair and hats pair up differently.
        let round = slot / 8;
        let top = px(p.identity(slot));
        let emblem = match provider {
            "claude-code" => hex(0xFFE0CC),
            "codex" => hex(0xE8F6FF),
            "hermes" => hex(0xFFE9A8),
            _ => mix(top, [255; 3], 0.65),
        };
        Self {
            hair: hex(HAIR[(slot + round * 3) % 8]),
            skin: hex(SKIN[(slot + round) % 5]),
            top: mix(top, [30, 30, 50], 0.12),
            emblem,
            extra: EXTRA[(slot + round * 5) % 8],
        }
    }

    fn ink(&self, key: u8) -> Option<Px> {
        const NIGHT: Px = [18, 18, 34];
        Some(match key {
            b'h' => self.hair,
            b'H' => mix(self.hair, NIGHT, 0.35),
            b's' => self.skin,
            b'S' => mix(self.skin, [150, 70, 70], 0.3),
            b'e' => NIGHT,
            b'b' => self.top,
            b'B' => mix(self.top, NIGHT, 0.35),
            b'm' => self.emblem,
            b'p' => hex(0x3B4266),
            b'P' => hex(0x2C3252),
            b'o' => hex(0x15161F),
            _ => return None,
        })
    }

    /// Draws the character on the floor, feet centred on `(cx, feet)`; returns its top
    /// row. `blink` closes the eyes.
    pub fn draw(
        &self,
        c: &mut Canvas,
        cx: i32,
        feet: i32,
        pose: Pose,
        step: usize,
        blink: bool,
    ) -> i32 {
        let x = cx - 4;
        let (body, flip) = match pose {
            Pose::Front | Pose::Seated => (&SMALL_FRONT, false),
            Pose::Back | Pose::Typing => (&SMALL_BACK, false),
            Pose::Right => (&SMALL_SIDE, false),
            Pose::Left => (&SMALL_SIDE, true),
        };
        let ink = |k| self.ink(if blink && k == b'e' { b'S' } else { k });
        let odd = i32::from(step % 2 == 1);
        let top = match pose {
            Pose::Typing => {
                let top = feet - 11;
                c.sprite(body, x, top, false, ink);
                // Hands reach the keyboard in turn.
                c.rect(x - 1, top + 6 - odd, 1, 2, self.skin);
                c.rect(x + 8, top + 5 + odd, 1, 2, self.skin);
                top
            }
            // Sitting towards the viewer, breathing: only the head and chest rise.
            Pose::Seated => {
                let top = feet - 11;
                c.sprite(&body[7..9], x, top + 7, false, ink);
                c.sprite(&body[..7], x, top - odd, false, ink);
                if odd == 1 {
                    c.sprite(&body[6..7], x, top + 6, false, ink);
                }
                c.sprite(&SMALL_LEGS[0], x, top + 9, false, ink);
                top - odd
            }
            _ => {
                // The body rises a pixel on each stride.
                let top = feet - 12 - odd;
                c.sprite(body, x, top, flip, ink);
                let side = matches!(pose, Pose::Left | Pose::Right);
                let legs = match step % 4 {
                    1 if side => 3,
                    3 if side => 0,
                    1 => 1,
                    3 => 2,
                    _ => 0,
                };
                c.sprite(&SMALL_LEGS[legs], x, feet - 2, flip, ink);
                top
            }
        };
        self.accessory(c, x, top, 8, pose);
        top
    }

    /// Hats and the like on a head `w - 2` wide whose sprite starts at `(x, y)`.
    fn accessory(&self, c: &mut Canvas, x: i32, y: i32, w: i32, pose: Pose) {
        let bright = mix(self.top, [255; 3], 0.6);
        let side = matches!(pose, Pose::Left | Pose::Right);
        let mid = x + w / 2;
        let ears = if w > 8 { 3 } else { 2 };
        match self.extra {
            Extra::Spark => {
                c.put(mid - 1, y - 1, self.top);
                c.put(mid, y - 2, self.top);
                c.put(mid + 1, y - 1, self.top);
            }
            Extra::Headset => {
                c.rect(x + 2, y, w - 4, 1, self.top);
                if side {
                    c.rect(mid - 1, y + 3, 2, ears, bright);
                } else {
                    c.rect(x, y + 3, 1, ears, bright);
                    c.rect(x + w - 1, y + 3, 1, ears, bright);
                }
            }
            Extra::Wings => {
                c.rect(x + 2, y + 2, w - 4, 1, self.top);
                for (wx, up) in [(x, 0), (x - 1, 1), (x + w - 1, 0), (x + w, 1)] {
                    c.rect(wx, y + 1 - up, 1, 2, bright);
                }
            }
            Extra::Beanie => {
                c.rect(x + 2, y - 1, w - 4, 1, self.top);
                c.rect(x + 1, y, w - 2, 1, self.top);
                c.rect(x + 1, y + 1, w - 2, 1, bright);
                c.put(mid, y - 2, bright);
            }
            Extra::Bow => {
                c.rect(x + w - 4, y, 1, 2, bright);
                c.put(x + w - 3, y, self.top);
                c.rect(x + w - 2, y - 1, 1, 2, bright);
            }
            Extra::Cap => {
                c.rect(x + 2, y - 1, w - 4, 1, self.top);
                c.rect(x + 1, y, w - 2, 2, self.top);
                match pose {
                    Pose::Left => c.rect(x - 1, y + 1, 3, 1, bright),
                    Pose::Right => c.rect(x + w - 2, y + 1, 3, 1, bright),
                    Pose::Front | Pose::Seated => c.rect(x + 1, y + 2, w - 2, 1, bright),
                    _ => c.put(mid, y + 1, bright),
                }
            }
            Extra::Bun => {
                c.rect(mid - 1, y - 2, 2, 2, self.hair);
                c.rect(mid - 1, y - 1, 2, 1, bright);
            }
            Extra::Band => c.rect(x + 1, y + 1, w - 2, 1, bright),
        }
    }

    /// Head and shoulders, `w`×`h` pixels, on a tint of the agent's colour.
    pub fn portrait(&self, w: i32, h: i32, back: Px) -> Canvas {
        let mut c = Canvas::new(w, h, mix(back, self.top, 0.18));
        c.glow((w / 2, h / 2), (w / 2 + 2, h / 2 + 2), self.top, 0.22);
        // Small ones crop to the face, large ones keep the shoulders.
        let top = if h < 10 { 1 } else { (h - 11).max(2) };
        let x = w / 2 - 5;
        c.sprite(&FRONT, x, top, false, |k| self.ink(k));
        self.accessory(&mut c, x, top, 10, Pose::Front);
        c
    }
}

const PLANT: [&str; 12] = [
    "...g..g..",
    ".g.gg.gg.",
    ".gggGgg..",
    "ggGggGggg",
    ".gGgGgGg.",
    "..gGGGg..",
    "...GGG...",
    "..ttttt..",
    "..tttTT..",
    "..tttTT..",
    "...ttT...",
    "...ttT...",
];
const LAMP: [&str; 16] = [
    "..www..", ".wwwww.", ".wwwww.", "wwwwwww", "yyyyyyy", "...k...", "...k...", "...k...",
    "...k...", "...k...", "...k...", "...k...", "...k...", "...k...", "..kkk..", ".kkkkk.",
];
const SHELF: [&str; 17] = [
    "dddddddddddd",
    "dDDDDDDDDDDd",
    "drbbyrgbbprd",
    "drbbyrgbbprd",
    "drbbyrgbbprd",
    "dDDDDDDDDDDd",
    "dbprrggybb.d",
    "dbprrggybb.d",
    "dbprrggybbtd",
    "dDDDDDDDDDDd",
    "d.gbbprryybd",
    "d.gbbprryybd",
    "dtgbbprryybd",
    "dDDDDDDDDDDd",
    "ddddddydyddd",
    "dddddddddddd",
    "dd........dd",
];

pub const WOOD: Px = hex(0x9A6242);
pub const WOOD_LIT: Px = hex(0xBC7F55);
pub const WOOD_DARK: Px = hex(0x5E3A2C);

fn furniture(key: u8) -> Option<Px> {
    Some(hex(match key {
        b'g' => 0x5FA36A,
        b'G' => 0x3C7550,
        b't' => 0xA8604A,
        b'T' => 0x7C4438,
        b'w' => 0xFFE2A8,
        b'y' => 0xE0AF68,
        b'k' => 0x3A3550,
        b'd' => 0x5E3A2C,
        b'D' => 0x7D4F38,
        b'r' => 0xC4607A,
        b'b' => 0x5F7FD0,
        b'p' => 0x9A7BD8,
        _ => return None,
    }))
}

pub fn plant(c: &mut Canvas, cx: i32, base: i32) {
    c.shadow(cx, base, 5);
    c.sprite(&PLANT, cx - 4, base - 12, false, furniture);
}

pub fn lamp(c: &mut Canvas, cx: i32, base: i32) {
    c.shadow(cx, base, 4);
    c.sprite(&LAMP, cx - 3, base - 16, false, furniture);
}

pub fn shelf(c: &mut Canvas, cx: i32, base: i32) {
    c.shadow(cx, base, 8);
    c.rect(cx - 5, base - 16, 10, 14, hex(0x2E1F24));
    c.sprite(&SHELF, cx - 6, base - 17, false, furniture);
}

/// A server cabinet. Its lights are decoration, not data.
pub fn rack(c: &mut Canvas, cx: i32, base: i32, t: u64) {
    c.shadow(cx, base, 7);
    c.rect(cx - 5, base - 18, 11, 18, hex(0x343A58));
    c.rect(cx - 4, base - 17, 9, 16, hex(0x14151F));
    for row in 0..5 {
        let y = base - 16 + row * 3;
        c.rect(cx - 3, y, 7, 2, hex(0x262A40));
        for led in 0..3 {
            let on = noise(row * 7 + led, (t / 900) as i32).is_multiple_of(3);
            let color = [0x7DCFFF, 0xBB9AF7, 0x9ECE6A][led as usize];
            c.put(
                cx - 2 + led * 2,
                y,
                mix(hex(0x262A40), hex(color), if on { 1.0 } else { 0.3 }),
            );
        }
    }
}

pub fn sofa(c: &mut Canvas, x: i32, y: i32, w: i32, color: Px) {
    let (lit, dark) = (mix(color, [255; 3], 0.16), mix(color, [10, 10, 24], 0.45));
    for xx in x..x + w {
        c.blend(xx, y + 12, [8, 8, 16], 0.45);
    }
    c.rect(x + 1, y, w - 2, 6, color);
    c.rect(x + 2, y, w - 4, 1, lit);
    c.rect(x + 2, y + 6, w - 4, 4, lit);
    c.rect(x + 2, y + 9, w - 4, 2, dark);
    c.rect(x + w / 2, y + 1, 1, 8, dark);
    for arm in [x, x + w - 3] {
        c.rect(arm, y + 3, 3, 8, color);
        c.rect(arm, y + 3, 3, 1, lit);
    }
    c.rect(x + 1, y + 11, 2, 1, WOOD_DARK);
    c.rect(x + w - 3, y + 11, 2, 1, WOOD_DARK);
}

/// A round table seen from above, `rx` wide each way.
pub fn table(c: &mut Canvas, cx: i32, cy: i32, rx: i32, ry: i32) {
    c.glow((cx, cy + 4), (rx + 2, ry + 1), [8, 8, 16], 0.5);
    c.rect(cx - 1, cy, 3, ry + 4, WOOD_DARK);
    for (dy, color) in [(2, WOOD_DARK), (1, WOOD), (0, WOOD_LIT)] {
        for y in -ry..=ry {
            for x in -rx..=rx {
                if (x * x * ry * ry + y * y * rx * rx) <= rx * rx * ry * ry {
                    let inner = dy == 0 && x.abs() < rx - 1 && y.abs() < ry;
                    c.put(cx + x, cy + y + dy, if inner { WOOD } else { color });
                }
            }
        }
    }
    // A laptop and two mugs.
    c.rect(cx - 3, cy - 2, 6, 3, hex(0x2A2F48));
    c.rect(cx - 2, cy - 1, 4, 1, hex(0x7DCFFF));
    c.rect(cx - rx + 4, cy, 2, 2, hex(0xE8E4F0));
    c.rect(cx + rx - 5, cy - 1, 2, 2, hex(0xBB9AF7));
}

pub fn stool(c: &mut Canvas, cx: i32, base: i32) {
    c.shadow(cx, base, 4);
    c.rect(cx - 3, base - 5, 6, 2, hex(0x6B5B9A));
    c.rect(cx - 3, base - 3, 6, 1, hex(0x44396A));
    c.rect(cx - 2, base - 2, 1, 2, WOOD_DARK);
    c.rect(cx + 1, base - 2, 1, 2, WOOD_DARK);
}
