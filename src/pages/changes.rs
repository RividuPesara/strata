use std::cell::RefCell;
use std::rc::Rc;

use relm4::adw;
use relm4::gtk::{self, prelude::*};

use crate::entities::deployment::Status;
use crate::entities::deployment::ui::label_for;
use crate::entities::package_change::PackageChange;
use crate::features::filter_changes::FilterBar;
use crate::shared::ui::{page, page_header};
use crate::widgets::changes_table::ChangesTable;

pub enum DiffState<'a> {
    Same,
    Loading,
    Failed(&'a str),
    Ready(&'a [PackageChange]),
}

pub struct ChangesPage {
    pub root: gtk::Box,
    labels: gtk::StringList,
    from: gtk::DropDown,
    to: gtk::DropDown,
    syncing: Rc<RefCell<bool>>,
    filters: FilterBar,
    table: ChangesTable,
    body: gtk::Stack,
    message: adw::StatusPage,
    shown: RefCell<Option<(String, String)>>,
}

impl ChangesPage {
    pub fn new(on_pick: impl Fn(usize, usize) + Clone + 'static) -> Self {
        let root = page();
        root.append(&page_header(
            "Compare",
            "Package differences between two deployments",
        ));

        let labels = gtk::StringList::new(&[]);
        let from = gtk::DropDown::builder()
            .model(&labels)
            .width_request(280)
            .css_classes(["select"])
            .build();
        let to = gtk::DropDown::builder()
            .model(&labels)
            .width_request(280)
            .css_classes(["select"])
            .build();
        let syncing = Rc::new(RefCell::new(false));
        for dd in [&from, &to] {
            let (f, t, sync, pick) = (from.clone(), to.clone(), syncing.clone(), on_pick.clone());
            dd.connect_selected_notify(move |_| {
                if !*sync.borrow() {
                    pick(f.selected() as usize, t.selected() as usize);
                }
            });
        }
        let swap = gtk::Button::builder()
            .icon_name("object-flip-horizontal-symbolic")
            .tooltip_text("Swap from and to")
            .css_classes(["icon-btn", "icon-btn-outline"])
            .build();
        {
            let (f, t, pick) = (from.clone(), to.clone(), on_pick.clone());
            swap.connect_clicked(move |_| pick(t.selected() as usize, f.selected() as usize));
        }
        let field = |title: &str, input: &gtk::DropDown| {
            let f = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(6)
                .build();
            f.append(&crate::shared::ui::label(title, &["field-label"]));
            f.append(input);
            f
        };
        swap.set_valign(gtk::Align::End);
        let pickers = gtk::Box::builder()
            .spacing(12)
            .css_classes(["form-card"])
            .build();
        pickers.append(&field("From deployment", &from));
        pickers.append(&swap);
        pickers.append(&field("To deployment", &to));
        root.append(&pickers);

        let table = ChangesTable::new();
        let filters = {
            let table_filter = table.clone_filter_target();
            FilterBar::new(table_filter)
        };
        root.append(&filters.root);

        let message = adw::StatusPage::new();
        let body = gtk::Stack::builder().vexpand(true).build();
        body.add_named(&table.root, Some("table"));
        body.add_named(&crate::shared::ui::skeleton_table(8), Some("loading"));
        body.add_named(&message, Some("message"));
        root.append(&body);

        Self {
            root,
            labels,
            from,
            to,
            syncing,
            filters,
            table,
            body,
            message,
            shown: RefCell::new(None),
        }
    }

    pub fn render(&self, status: &Status, from: usize, to: usize, state: DiffState) {
        *self.syncing.borrow_mut() = true;
        let names: Vec<String> = (0..status.deployments.len())
            .map(|i| label_for(status, i))
            .collect();
        let current: Vec<String> = (0..self.labels.n_items())
            .filter_map(|i| self.labels.string(i).map(|g| g.to_string()))
            .collect();
        if current != names {
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            self.labels.splice(0, self.labels.n_items(), &refs);
        }
        self.from.set_selected(from as u32);
        self.to.set_selected(to as u32);
        *self.syncing.borrow_mut() = false;

        let key = status
            .deployments
            .get(from)
            .zip(status.deployments.get(to))
            .map(|(a, b)| (a.checksum.clone(), b.checksum.clone()));

        match state {
            DiffState::Same => self.message(
                "Same deployment",
                "Pick two different deployments to compare",
                "equal-symbolic",
            ),
            DiffState::Loading => self.body.set_visible_child_name("loading"),
            DiffState::Failed(e) => self.message("Comparison failed", e, "dialog-warning-symbolic"),
            DiffState::Ready(changes) => {
                // only reload the table when the pair changes so refreshes keep scroll position and filters
                if *self.shown.borrow() != key {
                    self.table.set_changes(changes);
                    self.filters.set_counts(changes);
                    *self.shown.borrow_mut() = key;
                }
                if changes.is_empty() {
                    self.message(
                        "No changes",
                        "These deployments have the same packages",
                        "emblem-ok-symbolic",
                    );
                } else {
                    self.body.set_visible_child_name("table");
                }
            }
        }
    }

    fn message(&self, title: &str, description: &str, icon: &str) {
        self.message.set_title(title);
        self.message
            .set_description(Some(&relm4::gtk::glib::markup_escape_text(description)));
        self.message.set_icon_name(Some(icon));
        self.body.set_visible_child_name("message");
    }

    pub fn focus_search(&self) {
        self.filters.focus();
    }
}
