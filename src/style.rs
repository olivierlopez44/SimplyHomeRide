//! Couleurs, polices et petits éléments communs à tous les écrans.
use crate::app::Msg;
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Theme};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};

const FAMILY: iced::font::Family = iced::font::Family::Name("IBM Plex Sans Condensed");
pub const REGULAR: Font = Font { family: FAMILY, ..Font::DEFAULT };
pub const MEDIUM: Font = Font { weight: iced::font::Weight::Medium, ..REGULAR };
pub const BOLD: Font = Font { weight: iced::font::Weight::Semibold, ..REGULAR };

pub const fn rgb(h: u32) -> Color {
    Color::from_rgb(((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0)
}
/// Thème choisi dans les réglages.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Look {
    #[default]
    Sombre,
    Clair,
    Noir,
}

impl Look {
    pub const LIST: [Look; 3] = [Look::Sombre, Look::Clair, Look::Noir];
    /// Appliqué dès le prochain affichage, dessins compris.
    pub fn apply(self) {
        LOOK.store(self as usize, Ordering::Relaxed);
    }
}

impl std::fmt::Display for Look {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

pub struct Colors {
    pub ink: Color,
    pub dim: Color,
    /// Filets et blocs libres, jamais du texte.
    pub faint: Color,
    pub bg: Color,
    pub panel: Color,
    pub power: Color,
    /// Capteur de puissance, à côté du home trainer
    pub meter: Color,
    pub heart: Color,
    pub cadence: Color,
    pub ok: Color,
    button: Color,
    hovered: Color,
    /// Séance choisie dans la liste
    pub picked: Color,
    /// Zone 1 des séances : discrète, une récupération ne doit pas attirer l'œil.
    rest: Color,
    /// Zones cardiaques 2, 3 et 4 ; la première est `dim`, la dernière `heart`.
    hearts: [Color; 3],
}

static LOOK: AtomicUsize = AtomicUsize::new(0);

/// Dans l'ordre de `Look`.
static COLORS: [Colors; 3] = [
    Colors {
        ink: rgb(0xE8ECEF),
        dim: rgb(0x8C98A3),
        faint: rgb(0x2A323A),
        bg: rgb(0x11161B),
        panel: rgb(0x181F26),
        power: rgb(0xF2C14E),
        meter: rgb(0xC3A6FF),
        heart: rgb(0xF0626B),
        cadence: rgb(0x6CC7E8),
        ok: rgb(0x6FCF97),
        button: rgb(0x252F38),
        hovered: rgb(0x33404B),
        picked: rgb(0x232D36),
        rest: rgb(0x5D6B78),
        hearts: [rgb(0x3F8FC9), rgb(0x46A872), rgb(0xD9A93A)],
    },
    Colors {
        ink: rgb(0x1B232A),
        dim: rgb(0x55616C),
        faint: rgb(0xC9D1D8),
        bg: rgb(0xF3F5F7),
        panel: rgb(0xFFFFFF),
        power: rgb(0x855B00),
        meter: rgb(0x6B3FC4),
        heart: rgb(0xC4283A),
        cadence: rgb(0x0B6A8F),
        ok: rgb(0x1A7540),
        button: rgb(0xE1E6EB),
        hovered: rgb(0xCFD7DE),
        picked: rgb(0xDFE6EC),
        rest: rgb(0xA3AFBA),
        hearts: [rgb(0x1F6BA3), rgb(0x1A7540), rgb(0x855B00)],
    },
    Colors {
        ink: rgb(0xFFFFFF),
        dim: rgb(0xB4BEC7),
        faint: rgb(0x3A434B),
        bg: rgb(0x000000),
        panel: rgb(0x0E1114),
        power: rgb(0xFFD05C),
        meter: rgb(0xD0B8FF),
        heart: rgb(0xFF7A82),
        cadence: rgb(0x7FD6F5),
        ok: rgb(0x7FE0A7),
        button: rgb(0x252C32),
        hovered: rgb(0x3A434B),
        picked: rgb(0x20272D),
        rest: rgb(0x5D6B78),
        hearts: [rgb(0x5FB0EA), rgb(0x5FCB8E), rgb(0xF0BF4A)],
    },
];

/// Couleurs du thème en cours.
pub fn theme() -> &'static Colors {
    &COLORS[LOOK.load(Ordering::Relaxed)]
}

/// Couleur de zone (Coggan) pour une fraction de FTP.
pub fn zone(f: f32) -> Color {
    if f < 0.56 {
        return theme().rest;
    }
    rgb(match f {
        f if f < 0.76 => 0x3F8FC9,
        f if f < 0.91 => 0x46A872,
        f if f < 1.06 => 0xD9A93A,
        f if f < 1.21 => 0xDE7A3C,
        _ => 0xCF4B57,
    })
}

/// Couleur de zone cardiaque pour une fraction de la FC max.
pub fn heart_zone(f: f32) -> Color {
    match f {
        f if f < 0.6 => theme().dim,
        f if f < 0.7 => theme().hearts[0],
        f if f < 0.8 => theme().hearts[1],
        f if f < 0.9 => theme().hearts[2],
        _ => theme().heart,
    }
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn fact<'a>(t: &'a str, v: String) -> Element<'a, Msg> {
    column![text(t).size(15).color(theme().dim), text(v).font(MEDIUM).size(23)].spacing(2).into()
}

pub fn small<'a>(t: impl text::IntoFragment<'a>, m: Msg) -> button::Button<'a, Msg> {
    button(text(t).size(15).wrapping(text::Wrapping::None)).padding([7, 13]).on_press(m).style(|_, s| button::Style {
        background: Some(Background::Color(if s == button::Status::Hovered { theme().hovered } else { theme().button })),
        text_color: theme().ink,
        border: Border { radius: 5.0.into(), ..Default::default() },
        ..Default::default()
    })
}

/// Icônes fournies avec Windows 10 et 11.
pub const SYMBOLS: Font = Font::with_name("Segoe MDL2 Assets");
pub const GEAR: char = '\u{E713}';
pub const PULSE: char = '\u{E9D9}';
pub const HELP: char = '\u{E897}';
pub const UP: char = '\u{E70E}';
pub const DOWN: char = '\u{E70D}';
pub const COPY: char = '\u{E8C8}';
pub const DELETE: char = '\u{E74D}';
pub const REPEAT: char = '\u{E8EE}';

/// Action secondaire précédée d'une icône.
pub fn with_icon<'a>(icon: char, t: &'a str, m: Msg) -> button::Button<'a, Msg> {
    button(row![text(icon).font(SYMBOLS).size(15), text(t).size(15).wrapping(text::Wrapping::None)].spacing(7).align_y(Alignment::Center))
        .padding([7, 13])
        .on_press(m)
        .style(ghost)
}

/// Action secondaire : sans fond, pour ne pas concurrencer les autres boutons.
pub fn ghost(_: &Theme, s: button::Status) -> button::Style {
    button::Style {
        background: (s == button::Status::Hovered).then_some(Background::Color(theme().button)),
        text_color: theme().dim,
        border: Border { radius: 5.0.into(), ..Default::default() },
        ..Default::default()
    }
}

/// Bouton principal : jaune à texte sombre, quel que soit le thème.
pub fn primary(_: &Theme, s: button::Status) -> button::Style {
    const YELLOW: Color = rgb(0xF2C14E);
    const DARK: Color = rgb(0x11161B);
    let (bg, fg) = match s {
        button::Status::Disabled => (theme().button, theme().dim),
        button::Status::Hovered => (rgb(0xFFD36B), DARK),
        _ => (YELLOW, DARK),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border { radius: 6.0.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(theme().panel)),
        border: Border { radius: 8.0.into(), ..Default::default() },
        ..Default::default()
    }
}

/// Bulle d'aide d'une icône.
pub fn bubble(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(theme().hovered)),
        text_color: Some(theme().ink),
        border: Border { radius: 5.0.into(), ..Default::default() },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contraste entre deux couleurs, selon les règles d'accessibilité WCAG.
    fn contrast(a: Color, b: Color) -> f32 {
        let light = |c: Color| {
            let l = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * l(c.r) + 0.7152 * l(c.g) + 0.0722 * l(c.b) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn textes_lisibles_dans_chaque_theme() {
        for (look, c) in Look::LIST.iter().zip(&COLORS) {
            let [h2, h3, h4] = c.hearts;
            for (n, t) in [c.ink, c.dim, c.power, c.meter, c.heart, c.cadence, c.ok, h2, h3, h4].into_iter().enumerate() {
                for back in [c.bg, c.panel] {
                    assert!(contrast(t, back) >= 4.5, "{look} : couleur {n}, {:.1}", contrast(t, back));
                }
            }
            for back in [c.button, c.hovered, c.picked] {
                assert!(contrast(c.ink, back) >= 4.5, "{look} : bouton");
            }
            assert!(contrast(c.dim, c.button) >= 4.5, "{look} : bouton discret survolé, {:.1}", contrast(c.dim, c.button));
            assert!(contrast(c.dim, c.picked) >= 4.5, "{look} : séance choisie, {:.1}", contrast(c.dim, c.picked));
        }
    }
}
