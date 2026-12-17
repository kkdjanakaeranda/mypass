//! `MyPass` Pure Rust Desktop Password Wallet (`iced` GUI).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod brands;
mod browser_bridge;
mod config;
mod icons;
mod logo;
mod passkey;
mod theme;

use app::MyPassApp;
use config::AppConfig;
use iced::{window, Size};

fn main() -> iced::Result {
    let startup_accent = AppConfig::load().accent;
    let icon = logo::window_icon(startup_accent);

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
