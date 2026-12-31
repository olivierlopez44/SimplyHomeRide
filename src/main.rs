#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod ble;
mod charts;
mod diag;
mod library;
#[cfg(windows)]
mod libusb0;
mod proto;
mod session;
mod store;
mod style;
mod update;
mod view;
mod wifi;
mod workout;

use app::App;
use iced::{window, Size, Theme};
use style::*;

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("SimplyHomeRide")
        .subscription(App::subscription)
        .theme(|_: &App| {
            Theme::custom(
                "SimplyHomeRide",
                iced::theme::Palette { background: theme().bg, text: theme().ink, primary: theme().power, success: theme().ok, warning: theme().power, danger: theme().heart },
            )
        })
        .font(include_bytes!("../assets/fonts/IBMPlexSansCondensed_400Regular.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/IBMPlexSansCondensed_500Medium.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/IBMPlexSansCondensed_600SemiBold.ttf").as_slice())
        .default_font(REGULAR)
        .antialiasing(true)
        .window(window::Settings {
            size: app::FULL,
            min_size: Some(Size::new(420.0, 110.0)),
            icon: icon(),
            exit_on_close_request: false,
            ..Default::default()
        })
        .run()
}

/// Icône dessinée : cinq barres, comme un profil de séance.
fn icon() -> Option<window::Icon> {
    const N: usize = 64;
    let mut px = vec![0u8; N * N * 4];
    let bars = [(14, 0x5D6B78), (30, 0x46A872), (50, 0xDE7A3C), (24, 0x3F8FC9), (42, 0xD9A93A)];
    for (i, (h, c)) in bars.iter().enumerate() {
        for y in 58 - h..58 {
            for x in 4 + i * 12..4 + i * 12 + 9 {
                let k = (y * N + x) * 4;
                px[k..k + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]);
            }
        }
    }
    window::icon::from_rgba(px, N as u32, N as u32).ok()
}
