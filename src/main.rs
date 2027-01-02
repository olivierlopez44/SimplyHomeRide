#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod ble;
mod charts;
mod diag;
mod editor;
mod journal;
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
    journal::open();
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

/// Pixels de `assets/icon-small.svg` en 32 × 32.
fn icon() -> Option<window::Icon> {
    window::icon::from_rgba(include_bytes!("../assets/icon-32.rgba").to_vec(), 32, 32).ok()
}
