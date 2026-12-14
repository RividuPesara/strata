use relm4::gtk::{self, gio, glib, prelude::*};

use crate::entities::deployment::ui::set_badges;
use crate::entities::deployment::{Role, Status};
use crate::entities::disk_usage::Usage;
use crate::shared::lib::format::human;
use crate::shared::ui::{
    StatTile, column, page, page_header, replace_all, skeleton_table, stat_tile, table_frame,
    text_column,
};

struct Row {
    version: String,
    role: Role,
    pinned: bool,
    unique: u64,
    total: u64,
    share: f64,
}

pub struct StoragePage {
    pub root: gtk::Box,
    store: gio::ListStore,
    body: gtk::Stack,
    repo: StatTile,
    unique: StatTile,
    reclaim: StatTile,
}

impl StoragePage {
    pub fn new() -> Self {
        let root = page();
        root.append(&page_header(
            "Storage",
            "Shared files are counted once. Unique is what removing a deployment frees.",
        ));
        let tiles = gtk::Box::builder().spacing(16).homogeneous(true).build();
        let make = |t: &str| {
            let tile = stat_tile(t);
            tiles.append(&tile.card);
            tile
        };
        let repo = make("Repository size");
        let unique = make("Unique to deployments");
        let reclaim = make("Removable");
        root.append(&tiles);

        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let view = gtk::ColumnView::builder()
            .model(&gtk::NoSelection::new(Some(store.clone())))
            .show_row_separators(true)
            .css_classes(["data-table"])
            .build();
        view.append_column(&text_column("Version", true, &["cell-title"], |r: &Row| {
            r.version.clone()
        }));
        view.append_column(&column(
            "Status",
            false,
            |_| gtk::Box::new(gtk::Orientation::Horizontal, 6),
            |b: &gtk::Box, r: &Row| set_badges(b, r.role, r.pinned),
        ));
        view.append_column(&text_column(
            "Unique",
            false,
            &["numeric", "cell-strong"],
            |r: &Row| human(r.unique),
        ));
        view.append_column(&text_column(
            "Total",
            false,
            &["numeric", "cell-dim"],
            |r: &Row| human(r.total),
        ));
        view.append_column(&column(
            "Share of unique space",
            false,
            |_| {
                gtk::ProgressBar::builder()
                    .width_request(200)
                    .valign(gtk::Align::Center)
                    .css_classes(["meter"])
                    .build()
            },
            |p: &gtk::ProgressBar, r: &Row| p.set_fraction(r.share),
        ));
        let body = gtk::Stack::new();
        body.add_named(&skeleton_table(3), Some("loading"));
        body.add_named(&table_frame(&view), Some("table"));
        root.append(&body);
        Self {
            root,
            store,
            body,
            repo,
            unique,
            reclaim,
        }
    }

    pub fn update(&self, status: &Status, usage: Option<&Usage>) {
        let Some(u) = usage else {
            for t in [&self.repo, &self.unique, &self.reclaim] {
                t.set(None);
            }
            self.body.set_visible_child_name("loading");
            return;
        };
        let unique_sum: u64 = u.deployments.iter().map(|d| d.unique).sum();
        self.repo.set(Some((&human(u.repo), "All OSTree objects")));
        self.unique.set(Some((
            &human(unique_sum),
            &format!("{} shared", human(u.repo.saturating_sub(unique_sum))),
        )));
        self.reclaim.set(Some((
            &human(u.unique_of(&status.removable())),
            "Freed by deleting old ones",
        )));
        self.body.set_visible_child_name("table");
        let max = u
            .deployments
            .iter()
            .map(|d| d.unique)
            .max()
            .unwrap_or(1)
            .max(1) as f64;
        let rows: Vec<Row> = status
            .deployments
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let du = u.deployments.get(i)?;
                Some(Row {
                    version: d.display_version(),
                    role: status.role(i),
                    pinned: d.pinned,
                    unique: du.unique,
                    total: du.total,
                    share: du.unique as f64 / max,
                })
            })
            .collect();
        replace_all(&self.store, rows);
    }
}
