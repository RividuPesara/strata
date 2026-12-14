use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use relm4::gtk::{self, gio, glib, prelude::*};

use crate::entities::package_change::PackageChange;
use crate::entities::package_change::ui::kind_info;
use crate::features::filter_changes::Filter;
use crate::shared::ui::{badge, column, label, replace_all, table_frame, text_column};

#[derive(Clone)]
pub struct ChangesTable {
    pub root: gtk::ScrolledWindow,
    store: gio::ListStore,
    filter: gtk::CustomFilter,
    state: Rc<RefCell<Filter>>,
}

fn by<F: Fn(&PackageChange, &PackageChange) -> Ordering + 'static>(f: F) -> gtk::CustomSorter {
    gtk::CustomSorter::new(move |a, b| {
        let (Some(a), Some(b)) = (
            a.downcast_ref::<glib::BoxedAnyObject>(),
            b.downcast_ref::<glib::BoxedAnyObject>(),
        ) else {
            return gtk::Ordering::Equal;
        };
        f(&a.borrow::<PackageChange>(), &b.borrow::<PackageChange>()).into()
    })
}

impl ChangesTable {
    pub fn new() -> Self {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let state = Rc::new(RefCell::new(Filter::default()));
        let filter = gtk::CustomFilter::new({
            let state = state.clone();
            move |obj| {
                obj.downcast_ref::<glib::BoxedAnyObject>()
                    .is_none_or(|o| state.borrow().matches(&o.borrow::<PackageChange>()))
            }
        });
        let model = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
        let sorted = gtk::SortListModel::new(Some(model.clone()), None::<gtk::Sorter>);
        let view = gtk::ColumnView::builder()
            .model(&gtk::NoSelection::new(Some(sorted.clone())))
            .show_row_separators(true)
            .css_classes(["data-table"])
            .build();
        sorted.set_sorter(view.sorter().as_ref());

        let name = column(
            "Package",
            true,
            |_| {
                let b = gtk::Box::builder().spacing(10).build();
                b.append(&gtk::Image::new());
                b.append(&label("", &["cell-strong"]));
                b
            },
            |b: &gtk::Box, c: &PackageChange| {
                let info = kind_info(c.kind);
                if let Some(img) = b.first_child().and_downcast::<gtk::Image>() {
                    img.set_icon_name(Some(info.icon));
                    img.set_css_classes(&["kind-icon", info.tone.class()]);
                }
                if let Some(l) = b.last_child().and_downcast::<gtk::Label>() {
                    l.set_label(&c.name);
                }
            },
        );
        name.set_sorter(Some(&by(|a, b| {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        })));
        let change = column(
            "Change",
            false,
            |_| gtk::Box::new(gtk::Orientation::Horizontal, 0),
            |b: &gtk::Box, c: &PackageChange| {
                while let Some(w) = b.first_child() {
                    b.remove(&w);
                }
                let info = kind_info(c.kind);
                b.append(&badge(info.label, info.tone));
            },
        );
        change.set_sorter(Some(&by(|a, b| (a.kind as u8).cmp(&(b.kind as u8)))));
        view.append_column(&name);
        view.append_column(&change);
        view.append_column(&text_column(
            "From",
            true,
            &["mono", "cell-dim"],
            |c: &PackageChange| c.old.clone().unwrap_or_else(|| "—".into()),
        ));
        view.append_column(&text_column("To", true, &["mono"], |c: &PackageChange| {
            c.new.clone().unwrap_or_else(|| "—".into())
        }));
        view.sort_by_column(Some(&name), gtk::SortType::Ascending);

        Self {
            root: table_frame(&view),
            store,
            filter,
            state,
        }
    }

    pub fn set_changes(&self, changes: &[PackageChange]) {
        replace_all(&self.store, changes.iter().cloned());
    }

    pub fn set_filter(&self, f: Filter) {
        *self.state.borrow_mut() = f;
        self.filter.changed(gtk::FilterChange::Different);
    }

    pub fn clone_filter_target(&self) -> impl Fn(Filter) + use<> {
        let t = self.clone();
        move |f| t.set_filter(f)
    }
}
