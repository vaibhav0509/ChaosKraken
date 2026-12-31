//! Semantic colour tokens. Tokyo Night is the design's own palette; other themes are
//! read off Pixtuoid's, so `t` recolours the chrome with the office.

use pixtuoid_scene::sprite::Rgb;
use pixtuoid_scene::theme::Theme;
use ratatui::style::Color;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub background: Color,
    pub deep: Color,
    pub surface: Color,
    pub elevated: Color,
    pub border: Color,
    pub text: Color,
    pub secondary: Color,
    pub muted: Color,
    pub accent: Color,
    pub working: Color,
    pub waiting: Color,
    pub error: Color,
    pub info: Color,
}

fn hex(v: u32) -> Color {
    let [_, r, g, b] = v.to_be_bytes();
    Color::Rgb(r, g, b)
}

fn rgb(c: Rgb) -> Color {
    Color::Rgb(c.r, c.g, c.b)
}

/// `percent` of the way from `a` to `b`.
fn toward(a: Rgb, b: Rgb, percent: u16) -> Color {
    let part =
        |a: u8, b: u8| ((u16::from(a) * (100 - percent) + u16::from(b) * percent) / 100) as u8;
    Color::Rgb(part(a.r, b.r), part(a.g, b.g), part(a.b, b.b))
}

/// One colour per session, in every theme: who someone is does not change with `t`.
const SESSIONS: [u32; 8] = [
    0xFF9E64, 0x7DCFFF, 0xBB9AF7, 0x73DACA, 0xFF8AC4, 0xB9E07A, 0x7AA2F7, 0xE6D3A3,
];
pub const SLOTS: usize = SESSIONS.len();

impl Palette {
    pub fn of(theme: &Theme) -> Self {
        let tokyo = Self {
            background: hex(0x1A1B26),
            deep: hex(0x16161E),
            surface: hex(0x24283B),
            elevated: hex(0x292E42),
            border: hex(0x414868),
            text: hex(0xC0CAF5),
            secondary: hex(0xA9B1D6),
            muted: hex(0x737AA2),
            accent: hex(0xBB9AF7),
            working: hex(0x9ECE6A),
            waiting: hex(0xE0AF68),
            error: hex(0xF7768E),
            info: hex(0x7DCFFF),
        };
        if theme.name == "tokyo-night" {
            return tokyo;
        }
        let ui = &theme.ui;
        // Tooltip colours are each theme's own text-on-panel pair, so contrast holds.
        Self {
            background: rgb(ui.tooltip_bg),
            deep: toward(ui.tooltip_bg, Rgb { r: 0, g: 0, b: 0 }, 25),
            surface: toward(ui.tooltip_bg, ui.tooltip_dim, 14),
            elevated: toward(ui.tooltip_bg, ui.tooltip_dim, 24),
            border: rgb(ui.tooltip_dim),
            text: rgb(ui.tooltip_text),
            secondary: rgb(ui.tooltip_text),
            muted: rgb(ui.tooltip_dim),
            accent: rgb(ui.neon_brand),
            working: rgb(ui.label_running),
            waiting: rgb(ui.label_requires_action),
            error: hex(0xF7768E),
            info: rgb(ui.tooltip_title),
        }
    }

    /// The colour of a session's slot (`Model::slot`).
    pub fn identity(&self, slot: usize) -> Color {
        hex(SESSIONS[slot % SLOTS])
    }
}
