mod app;
mod entities;
mod features;
mod pages;
mod shared;
mod widgets;

use relm4::RelmApp;

pub const APP_ID: &str = "io.github.strata.Strata";

fn main() {
    let app = RelmApp::new(APP_ID);
    relm4::set_global_css(app::STYLE);
    app.run::<app::App>(());
}
