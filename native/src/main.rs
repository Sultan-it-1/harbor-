//! Harbor for Windows, written natively in Rust: an iced window for browsing and libmpv for playback.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod i18n;
mod player;
mod sources;
mod store;
mod stremio;
mod ui;

use app::App;

fn window_icon() -> Option<iced::window::Icon> {
    iced::window::icon::from_file_data(include_bytes!("../../src-tauri/icons/128x128.png"), None).ok()
}

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .theme(|_: &App| ui::theme())
        .window(iced::window::Settings {
            size: iced::Size::new(1280.0, 800.0),
            min_size: Some(iced::Size::new(900.0, 600.0)),
            icon: window_icon(),
            exit_on_close_request: true,
            ..Default::default()
        })
        .antialiasing(true)
        .run()
}
