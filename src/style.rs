//! Couleurs, polices et petits éléments communs à tous les écrans.
use crate::app::Msg;
use iced::widget::{button, column, container, text};
use iced::{Background, Border, Color, Element, Font, Theme};

const FAMILY: iced::font::Family = iced::font::Family::Name("IBM Plex Sans Condensed");
pub const REGULAR: Font = Font { family: FAMILY, ..Font::DEFAULT };
pub const MEDIUM: Font = Font { weight: iced::font::Weight::Medium, ..REGULAR };
pub const BOLD: Font = Font { weight: iced::font::Weight::Semibold, ..REGULAR };

pub const fn rgb(h: u32) -> Color {
    Color::from_rgb(((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0)
}
pub const INK: Color = rgb(0xE8ECEF);
pub const DIM: Color = rgb(0x8C98A3);
pub const FAINT: Color = rgb(0x2A323A);
pub const BG: Color = rgb(0x11161B);
pub const PANEL: Color = rgb(0x181F26);
pub const POWER: Color = rgb(0xF2C14E);
/// Capteur de puissance, à côté du home trainer
pub const METER: Color = rgb(0xC3A6FF);
pub const HEART: Color = rgb(0xF0626B);
pub const CADENCE: Color = rgb(0x6CC7E8);
pub const OK: Color = rgb(0x6FCF97);

/// Couleur de zone (Coggan) pour une fraction de FTP.
pub fn zone(f: f32) -> Color {
    rgb(match f {
        f if f < 0.56 => 0x5D6B78,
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
        f if f < 0.6 => DIM,
        f if f < 0.7 => rgb(0x3F8FC9),
        f if f < 0.8 => rgb(0x46A872),
        f if f < 0.9 => rgb(0xD9A93A),
        _ => HEART,
    }
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn fact<'a>(t: &'a str, v: String) -> Element<'a, Msg> {
    column![text(t).size(15).color(DIM), text(v).font(MEDIUM).size(23)].spacing(2).into()
}

pub fn small<'a>(t: impl text::IntoFragment<'a>, m: Msg) -> button::Button<'a, Msg> {
    button(text(t).size(15).wrapping(text::Wrapping::None)).padding([7, 13]).on_press(m).style(|_, s| button::Style {
        background: Some(Background::Color(if s == button::Status::Hovered { rgb(0x33404B) } else { rgb(0x252F38) })),
        text_color: INK,
        border: Border { radius: 5.0.into(), ..Default::default() },
        ..Default::default()
    })
}

pub fn primary(_: &Theme, s: button::Status) -> button::Style {
    let (bg, fg) = match s {
        button::Status::Disabled => (rgb(0x252F38), DIM),
        button::Status::Hovered => (rgb(0xFFD36B), BG),
        _ => (POWER, BG),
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
        background: Some(Background::Color(PANEL)),
        border: Border { radius: 8.0.into(), ..Default::default() },
        ..Default::default()
    }
}
