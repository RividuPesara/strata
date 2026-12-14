use relm4::gtk::{self, prelude::*};

use super::model::{Role, Status};
use crate::shared::ui::{Tone, badge};

pub fn role_info(role: Role) -> (&'static str, Tone) {
    match role {
        Role::Booted => ("Booted", Tone::Positive),
        Role::Staged => ("Staged", Tone::Info),
        Role::Pending => ("Next boot", Tone::Info),
        Role::Rollback => ("Rollback", Tone::Warning),
        Role::Older => ("Older", Tone::Neutral),
    }
}

pub fn set_badges(container: &gtk::Box, role: Role, pinned: bool) {
    while let Some(c) = container.first_child() {
        container.remove(&c);
    }
    let (text, tone) = role_info(role);
    container.append(&badge(text, tone));
    if pinned {
        container.append(&badge("Pinned", Tone::Accent));
    }
}

pub fn badges(role: Role, pinned: bool) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    set_badges(&b, role, pinned);
    b
}

pub fn label_for(status: &Status, index: usize) -> String {
    let d = &status.deployments[index];
    format!(
        "{} · {}",
        d.display_version(),
        role_info(status.role(index)).0
    )
}
