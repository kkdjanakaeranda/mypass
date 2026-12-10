//! `MyPass` Pure Rust Desktop Password Wallet (`iced` GUI).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod theme;

use app::MyPassApp;
use iced::Size;

fn main() -> iced::Result {
    iced::application(MyPassApp::title, MyPassApp::update, MyPassApp::view)
        .theme(MyPassApp::theme)
        .subscription(MyPassApp::subscription)
        .window_size(Size::new(1040.0, 680.0))
        .run_with(MyPassApp::new)
}
