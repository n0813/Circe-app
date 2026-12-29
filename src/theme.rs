//! Paleta cyberpunk de Circe: negros violáceos con neones cian, magenta y
//! amarillo ácido. Todos los colores son `0xRRGGBB`.

use gpui::{BoxShadow, Rgba, px, rgb, rgba};

// ── Superficies ────────────────────────────────────────────────────────
pub const BG: u32 = 0x06050d;
pub const BG_TOP: u32 = 0x0b0819;
pub const PANEL: u32 = 0x0b0919;
pub const CARD: u32 = 0x100d23;
pub const CARD_HOVER: u32 = 0x191437;
pub const CARD_SELECTED: u32 = 0x241033;
pub const CARD_SELECTED_HOVER: u32 = 0x301546;
pub const TRACK: u32 = 0x1b1638;

// ── Bordes ─────────────────────────────────────────────────────────────
pub const BORDER: u32 = 0x2a2254;
pub const BORDER_HOVER: u32 = 0x5a4aa8;

// ── Neones ─────────────────────────────────────────────────────────────
pub const CYAN: u32 = 0x22f4ff;
pub const CYAN_DIM: u32 = 0x2fb9cf;
pub const MAGENTA: u32 = 0xff2e88;
pub const MAGENTA_LIGHT: u32 = 0xff7ab8;
pub const YELLOW: u32 = 0xf5e642;
pub const GREEN: u32 = 0x39ff88;
pub const RED: u32 = 0xff4d5e;

// ── Texto ──────────────────────────────────────────────────────────────
pub const TEXT: u32 = 0xf2eeff;
pub const TEXT_DIM: u32 = 0xb3a9e0;
pub const TEXT_MUTED: u32 = 0x7a70ad;
/// Texto oscuro para ir encima de fondos neón.
pub const INK: u32 = 0x07060f;

/// Color opaco a partir de `0xRRGGBB`.
pub fn c(hex: u32) -> Rgba {
    rgb(hex)
}

/// Mismo color con transparencia (`alpha` de 0 a 255).
pub fn tint(hex: u32, alpha: u8) -> Rgba {
    rgba(((hex & 0x00ff_ffff) << 8) | alpha as u32)
}

/// Resplandor neón: una `box-shadow` difuminada del color indicado.
pub fn glow(hex: u32, alpha: u8, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(0.), tint(hex, alpha).into()).blur_radius(px(blur))]
}
