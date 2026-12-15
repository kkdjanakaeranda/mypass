//! `MyPass` Pure Rust Desktop Password Wallet (`iced` GUI).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod brands;
mod browser_bridge;
mod config;
mod icons;
mod logo;
mod theme;

use app::MyPassApp;
use iced::{window, Size};

fn main() -> iced::Result {
    let icon = window::icon::from_rgba(
        logo::WINDOW_ICON_RGBA.to_vec(),
        logo::WINDOW_ICON_SIZE,
        logo::WINDOW_ICON_SIZE,
    )
    .ok();

    iced::application(MyPassApp::title, MyPassApp::update, MyPassApp::view)
        .theme(MyPassApp::theme)
        .subscription(MyPassApp::subscription)
        .window(window::Settings {
            size: Size::new(1160.0, 740.0),
            min_size: Some(Size::new(900.0, 580.0)),
            decorations: false,
            icon,
            ..window::Settings::default()
        })
        .run_with(MyPassApp::new)
}
