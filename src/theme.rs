//! Tema u obliku spremnom za crtanje: 256 boja + boje interfejsa (traka, dijalozi).

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

use crate::themes::Scheme;

pub struct Theme {
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    /// Svih 256 indeksiranih boja (16 iz teme + 6x6x6 kocka + 24 sive)
    pub palette: [Rgb; 256],
}

/// Boje interfejsa izvedene iz teme, da traka i dijalozi prate terminal.
pub struct UiColors {
    pub bar_bg: Rgb,
    pub active_bg: Rgb,
    pub hover_bg: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    pub accent: Rgb,
    pub activity: Rgb,
    pub bell: Rgb,
    pub scrollbar: Rgb,
}

pub fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Rgb { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 })
}

/// Meša dve boje: t=0 -> a, t=1 -> b
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

fn luminance(c: Rgb) -> f32 {
    (0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32) / 255.0
}

impl Theme {
    /// Pravi temu iz šeme. Neispravne boje u fajlu teme zamenjuje sivom
    /// i javlja grešku, da jedna loša vrednost ne obori celu temu.
    pub fn from_scheme(s: &Scheme) -> Self {
        let parse = |v: &str, what: &str| {
            parse_hex(v).unwrap_or_else(|| {
                eprintln!("rterm: tema „{}“: neispravna boja {what} = {v:?}", s.name);
                Rgb { r: 128, g: 128, b: 128 }
            })
        };
        let foreground = parse(&s.foreground, "foreground");
        let background = parse(&s.background, "background");

        let mut palette = [Rgb { r: 0, g: 0, b: 0 }; 256];
        for i in 0..8 {
            palette[i] = parse(&s.normal[i], "normal");
            palette[i + 8] = parse(&s.bright[i], "bright");
        }
        // 6x6x6 kocka boja (indeksi 16..231)
        let steps = [0u8, 95, 135, 175, 215, 255];
        for i in 0..216 {
            palette[16 + i] = Rgb { r: steps[i / 36], g: steps[(i / 6) % 6], b: steps[i % 6] };
        }
        // Skala sivih (232..255)
        for i in 0..24 {
            let v = 8 + i as u8 * 10;
            palette[232 + i] = Rgb { r: v, g: v, b: v };
        }

        Self {
            foreground,
            background,
            cursor: s.cursor.as_deref().map(|c| parse(c, "cursor")).unwrap_or(foreground),
            selection: s
                .selection
                .as_deref()
                .map(|c| parse(c, "selection"))
                .unwrap_or_else(|| mix(background, foreground, 0.25)),
            palette,
        }
    }

    pub fn is_dark(&self) -> bool {
        luminance(self.background) < 0.5
    }

    pub fn ui(&self) -> UiColors {
        let (bg, fg) = (self.background, self.foreground);
        let black = Rgb { r: 0, g: 0, b: 0 };
        UiColors {
            bar_bg: mix(bg, black, if self.is_dark() { 0.22 } else { 0.06 }),
            active_bg: bg,
            hover_bg: mix(bg, fg, 0.12),
            text: fg,
            text_dim: mix(fg, bg, 0.45),
            accent: self.palette[4],
            activity: self.palette[3],
            bell: self.palette[1],
            scrollbar: mix(fg, bg, 0.5),
        }
    }
}

impl Theme {
    /// Pretvara boju ćelije u RGB. `overrides` su boje koje je program
    /// promenio preko OSC sekvenci (npr. neke teme u vimu).
    pub fn resolve(&self, color: Color, overrides: &Colors) -> Rgb {
        match color {
            Color::Spec(rgb) => rgb,
            Color::Indexed(i) => overrides[i as usize].unwrap_or(self.palette[i as usize]),
            Color::Named(named) => {
                if let Some(rgb) = overrides[named] {
                    return rgb;
                }
                let idx = named as usize;
                if idx < 16 {
                    return self.palette[idx];
                }
                match named {
                    NamedColor::Background => self.background,
                    NamedColor::Cursor => self.cursor,
                    NamedColor::DimForeground => dim(self.foreground),
                    n if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize)
                        .contains(&(n as usize)) =>
                    {
                        dim(self.palette[n as usize - NamedColor::DimBlack as usize])
                    }
                    _ => self.foreground,
                }
            }
        }
    }
}

pub fn dim(c: Rgb) -> Rgb {
    Rgb { r: (c.r as u16 * 2 / 3) as u8, g: (c.g as u16 * 2 / 3) as u8, b: (c.b as u16 * 2 / 3) as u8 }
}

pub fn to_slint(c: Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(c.r, c.g, c.b)
}
