//! `MyPass` Pure Rust Desktop Password Wallet (`iced` GUI).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod theme;

use app::MyPassApp;
use iced::{window, Size};

fn main() -> iced::Result {
    iced::application(MyPassApp::title, MyPassApp::update, MyPassApp::view)
        .theme(MyPassApp::theme)
        .subscription(MyPassApp::subscription)
        .window(window::Settings {
            size: Size::new(1160.0, 740.0),
            min_size: Some(Size::new(900.0, 580.0)),
            ..window::Settings::default()
        })
        .run_with(MyPassApp::new)
}
