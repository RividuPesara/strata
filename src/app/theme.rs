use std::path::PathBuf;

use relm4::adw::prelude::*;
use relm4::gtk::{self, glib};

fn path() -> PathBuf {
    glib::user_config_dir().join("strata").join("theme")
}

pub fn saved_dark() -> bool {
    std::fs::read_to_string(path()).is_ok_and(|s| s.trim() == "dark")
}

pub fn save_dark(dark: bool) {
    let p = path();
    // losing the preference only means the next launch opens in light mode
    let _ = p.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(p, if dark { "dark" } else { "light" });
}

pub fn sync(window: &impl IsA<gtk::Widget>, button: &gtk::Button, dark: bool) {
    if dark {
        window.add_css_class("dark");
        button.set_icon_name("weather-clear-symbolic");
        button.set_tooltip_text(Some("Switch to light mode"));
    } else {
        window.remove_css_class("dark");
        button.set_icon_name("weather-clear-night-symbolic");
        button.set_tooltip_text(Some("Switch to dark mode"));
    }
}
