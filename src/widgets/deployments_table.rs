use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, gio, glib, prelude::*};

use crate::entities::deployment::ui::set_badges;
use crate::entities::deployment::{Role, Status};
use crate::entities::disk_usage::Usage;
use crate::features::pin_deployment;
use crate::shared::lib::format::human;
use crate::shared::ui::{
    Size, Variant, button, column, item_data, label, replace_all, table_frame, text_column, toast,
};

#[derive(Debug, Clone, Copy)]
pub enum TableEvent {
    Open(usize),
    Pin(usize, bool),
    Rollback,
    Compare(usize),
    Delete(usize),
}

struct Row {
    index: usize,
    version: String,
    image: String,
    commit: String,
    kernel: String,
    full_commit: String,
    date: String,
    day: String,
    role: Role,
    pinned: bool,
    unique: Option<u64>,
    enabled: bool,
}

#[derive(Clone)]
pub struct DeploymentsTable {
    pub root: gtk::ScrolledWindow,
    store: gio::ListStore,
    filter: gtk::CustomFilter,
    query: Rc<RefCell<String>>,
}

fn fixed(c: gtk::ColumnViewColumn, width: i32) -> gtk::ColumnViewColumn {
    c.set_fixed_width(width);
    c
}

fn menu_item(text: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .label(text)
        .css_classes(["menu-item"])
        .build();
    set_menu_label(&b, text);
    b
}

fn set_menu_label(b: &gtk::Button, text: &str) {
    b.set_label(text);
    if let Some(l) = b.child().and_downcast::<gtk::Label>() {
        l.set_xalign(0.0);
    }
}

fn children(b: &gtk::Box) -> Vec<gtk::Widget> {
    let mut out = Vec::new();
    let mut c = b.first_child();
    while let Some(w) = c {
        c = w.next_sibling();
        out.push(w);
    }
    out
}

impl DeploymentsTable {
    pub fn new(on_event: impl Fn(TableEvent) + 'static) -> Self {
        let on_event = Rc::new(on_event);
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let query = Rc::new(RefCell::new(String::new()));
        let filter = gtk::CustomFilter::new({
            let query = query.clone();
            move |obj| {
                let q = query.borrow().to_lowercase();
                let Some(obj) = obj.downcast_ref::<glib::BoxedAnyObject>() else {
                    return true;
                };
                let r = obj.borrow::<Row>();
                q.is_empty()
                    || [&r.version, &r.image, &r.commit, &r.kernel]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
            }
        });
        let model = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
        let view = gtk::ColumnView::builder()
            .model(&gtk::NoSelection::new(Some(model)))
            .single_click_activate(true)
            .show_row_separators(true)
            .reorderable(false)
            .css_classes(["data-table"])
            .build();
        {
            let on_event = on_event.clone();
            view.connect_activate(move |view, pos| {
                let index = view
                    .model()
                    .and_then(|m| m.item(pos))
                    .and_downcast::<glib::BoxedAnyObject>()
                    .map(|o| o.borrow::<Row>().index);
                if let Some(i) = index {
                    on_event(TableEvent::Open(i));
                }
            });
        }

        view.append_column(&column(
            "Version",
            true,
            |_| {
                let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
                text.append(&label("", &["cell-title"]));
                let sub = label("", &["cell-sub"]);
                sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
                text.append(&sub);
                text
            },
            |text: &gtk::Box, r: &Row| {
                let t = children(text);
                if let Some(l) = t[0].downcast_ref::<gtk::Label>() {
                    l.set_label(&r.version);
                }
                if let Some(l) = t[1].downcast_ref::<gtk::Label>() {
                    l.set_label(&r.image);
                    l.set_tooltip_text(Some(&r.image));
                }
            },
        ));
        view.append_column(&fixed(
            column(
                "Status",
                false,
                |_| gtk::Box::new(gtk::Orientation::Horizontal, 6),
                |b: &gtk::Box, r: &Row| set_badges(b, r.role, r.pinned),
            ),
            170,
        ));
        view.append_column(&fixed(
            text_column("Commit", false, &["mono", "cell-dim"], |r: &Row| {
                r.commit.clone()
            }),
            130,
        ));
        view.append_column(&fixed(
            column(
                "Built",
                false,
                |_| label("", &["cell-dim", "numeric"]),
                |l: &gtk::Label, r: &Row| {
                    l.set_label(&r.day);
                    l.set_tooltip_text(Some(&r.date));
                },
            ),
            130,
        ));
        view.append_column(&fixed(
            text_column("Unique size", false, &["numeric"], |r: &Row| {
                r.unique.map(human).unwrap_or_else(|| "…".into())
            }),
            120,
        ));

        let ev = on_event.clone();
        view.append_column(&fixed(
            column(
                "",
                false,
                move |item| {
                    let b = gtk::Box::builder()
                        .spacing(6)
                        .halign(gtk::Align::End)
                        .build();
                    let rollback = button("Roll back", Variant::Primary, Size::Small);
                    rollback.set_tooltip_text(Some("Make this the system you boot into next"));
                    let e = ev.clone();
                    rollback.connect_clicked(move |_| e(TableEvent::Rollback));

                    let menu = gtk::Box::builder()
                        .orientation(gtk::Orientation::Vertical)
                        .css_classes(["menu-list"])
                        .build();
                    let popover = gtk::Popover::builder()
                        .child(&menu)
                        .has_arrow(false)
                        .build();
                    let more = gtk::MenuButton::builder()
                        .icon_name("view-more-horizontal-symbolic")
                        .tooltip_text("More actions")
                        .popover(&popover)
                        .css_classes(["row-menu"])
                        .build();
                    let entry = |text: &str, make: fn(&Row) -> Option<TableEvent>| {
                        let b = menu_item(text);
                        let (weak, e, popover) = (item.downgrade(), ev.clone(), popover.clone());
                        b.connect_clicked(move |_| {
                            popover.popdown();
                            if let Some(event) =
                                weak.upgrade().and_then(|i| item_data(&i, make)).flatten()
                            {
                                e(event);
                            }
                        });
                        menu.append(&b);
                    };
                    entry("View details", |r| Some(TableEvent::Open(r.index)));
                    entry("Compare with booted", |r| {
                        Some(TableEvent::Compare(r.index))
                    });
                    entry("Pin", |r| {
                        r.enabled.then_some(TableEvent::Pin(r.index, !r.pinned))
                    });
                    let copy = menu_item("Copy commit");
                    {
                        let (weak, popover, anchor) =
                            (item.downgrade(), popover.clone(), b.clone());
                        copy.connect_clicked(move |btn| {
                            popover.popdown();
                            if let Some(c) = weak
                                .upgrade()
                                .and_then(|i| item_data(&i, |r: &Row| r.full_commit.clone()))
                            {
                                btn.clipboard().set_text(&c);
                                toast(&anchor, "Commit copied");
                            }
                        });
                    }
                    menu.append(&copy);
                    let delete = menu_item("Delete…");
                    delete.add_css_class("danger");
                    {
                        let (weak, e, popover) = (item.downgrade(), ev.clone(), popover.clone());
                        delete.connect_clicked(move |_| {
                            popover.popdown();
                            if let Some(i) = weak
                                .upgrade()
                                .and_then(|i| item_data(&i, |r: &Row| r.index))
                            {
                                e(TableEvent::Delete(i));
                            }
                        });
                    }
                    menu.append(&delete);
                    b.append(&rollback);
                    b.append(&more);
                    b
                },
                |b: &gtk::Box, r: &Row| {
                    let parts = children(b);
                    parts[0].set_visible(r.role == Role::Rollback);
                    parts[0].set_sensitive(r.enabled);
                    let Some(menu) = parts[1]
                        .downcast_ref::<gtk::MenuButton>()
                        .and_then(|m| m.popover())
                        .and_then(|p| p.child())
                        .and_downcast::<gtk::Box>()
                    else {
                        return;
                    };
                    let items = children(&menu);
                    items[1].set_visible(r.role != Role::Booted);
                    items[4].set_sensitive(r.enabled);
                    items[4].set_tooltip_text(Some(if r.role == Role::Booted {
                        "The running system can't be deleted"
                    } else if r.pinned {
                        "Unpin before deleting"
                    } else {
                        "Delete this deployment"
                    }));
                    if let Some(pin) = items[2].downcast_ref::<gtk::Button>() {
                        pin_deployment::sync_button(pin, r.pinned, r.enabled);
                        set_menu_label(
                            pin,
                            if r.pinned {
                                "Unpin"
                            } else {
                                "Pin to keep forever"
                            },
                        );
                    }
                },
            ),
            150,
        ));

        Self {
            root: table_frame(&view),
            store,
            filter,
            query,
        }
    }

    pub fn set_data(&self, status: &Status, usage: Option<&Usage>, enabled: bool) {
        let rows = status.deployments.iter().enumerate().map(|(i, d)| Row {
            index: i,
            version: d.display_version(),
            image: d.title(),
            commit: d.short_commit().to_string(),
            full_commit: d.checksum.clone(),
            kernel: d.kernel().unwrap_or_default(),
            date: d.date(),
            day: d.date().split(' ').next().unwrap_or_default().to_string(),
            role: status.role(i),
            pinned: d.pinned,
            unique: usage.and_then(|u| u.deployments.get(i)).map(|u| u.unique),
            enabled,
        });
        replace_all(&self.store, rows);
    }

    pub fn set_query(&self, q: &str) {
        *self.query.borrow_mut() = q.to_string();
        self.filter.changed(gtk::FilterChange::Different);
    }
}
