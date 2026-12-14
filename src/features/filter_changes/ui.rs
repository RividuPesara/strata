use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, prelude::*};

use super::model::Filter;
use crate::entities::package_change::ui::{KINDS, kind_info};
use crate::entities::package_change::{ChangeKind, PackageChange};

pub struct FilterBar {
    pub root: gtk::Box,
    buttons: Vec<(Option<ChangeKind>, gtk::ToggleButton)>,
    search: gtk::SearchEntry,
}

impl FilterBar {
    pub fn new(on_change: impl Fn(Filter) + 'static) -> Self {
        let state = Rc::new(RefCell::new(Filter::default()));
        let on_change = Rc::new(on_change);

        let search = gtk::SearchEntry::builder()
            .placeholder_text("Search packages")
            .width_request(280)
            .css_classes(["input"])
            .build();
        {
            let (state, on_change) = (state.clone(), on_change.clone());
            search.connect_search_changed(move |e| {
                state.borrow_mut().query = e.text().to_string();
                on_change(state.borrow().clone());
            });
        }

        let pills = gtk::Box::builder()
            .spacing(8)
            .valign(gtk::Align::Center)
            .build();
        let all = gtk::ToggleButton::builder()
            .label("All")
            .active(true)
            .css_classes(["pill-toggle"])
            .build();
        let mut buttons = vec![(None, all.clone())];
        pills.append(&all);
        for k in KINDS {
            let b = gtk::ToggleButton::builder()
                .label(kind_info(k).label)
                .group(&all)
                .css_classes(["pill-toggle"])
                .build();
            pills.append(&b);
            buttons.push((Some(k), b));
        }
        for (kind, b) in &buttons {
            let (state, on_change, kind) = (state.clone(), on_change.clone(), *kind);
            b.connect_toggled(move |b| {
                if b.is_active() {
                    state.borrow_mut().kind = kind;
                    on_change(state.borrow().clone());
                }
            });
        }
        let pills_scroll = gtk::ScrolledWindow::builder()
            .vscrollbar_policy(gtk::PolicyType::Never)
            .hscrollbar_policy(gtk::PolicyType::External)
            .hexpand(true)
            .child(&pills)
            .build();

        let root = gtk::Box::builder().spacing(16).build();
        root.append(&search);
        root.append(&pills_scroll);
        Self {
            root,
            buttons,
            search,
        }
    }

    pub fn set_counts(&self, changes: &[PackageChange]) {
        for (k, b) in &self.buttons {
            let count = changes
                .iter()
                .filter(|c| k.is_none_or(|k| k == c.kind))
                .count();
            let name = k.map_or("All", |k| kind_info(k).label);
            b.set_label(&format!("{name} · {count}"));
            b.set_sensitive(count > 0 || k.is_none());
        }
    }

    pub fn focus(&self) {
        self.search.grab_focus();
    }
}
