use relm4::gtk::{self, prelude::*};

use crate::entities::deployment::Status;
use crate::entities::disk_usage::Usage;
use crate::shared::lib::format::human;
use crate::shared::ui::{StatTile, page, page_header, skeleton_table, stat_tile};
use crate::widgets::deployments_table::{DeploymentsTable, TableEvent};

pub struct DeploymentsPage {
    pub root: gtk::Box,
    table: DeploymentsTable,
    body: gtk::Stack,
    search: gtk::SearchEntry,
    booted: StatTile,
    count: StatTile,
    repo: StatTile,
    reclaim: StatTile,
}

impl DeploymentsPage {
    pub fn new(on_event: impl Fn(TableEvent) + 'static) -> Self {
        let root = page();
        root.append(&page_header(
            "Deployments",
            "Installed system images, in boot order",
        ));

        let tiles = gtk::Box::builder().spacing(16).homogeneous(true).build();
        let make = |t: &str| {
            let tile = stat_tile(t);
            tiles.append(&tile.card);
            tile
        };
        let booted = make("Booted");
        let count = make("Deployments");
        let repo = make("Repository size");
        let reclaim = make("Removable");
        root.append(&tiles);

        let table = DeploymentsTable::new(on_event);
        let search = gtk::SearchEntry::builder()
            .placeholder_text("Search version, image, commit or kernel")
            .width_request(340)
            .css_classes(["input"])
            .build();
        root.append(&search);
        let body = gtk::Stack::new();
        body.add_named(&skeleton_table(3), Some("loading"));
        body.add_named(&table.root, Some("table"));
        root.append(&body);

        let t = table.clone();
        search.connect_search_changed(move |e| t.set_query(&e.text()));
        Self {
            root,
            table,
            body,
            search,
            booted,
            count,
            repo,
            reclaim,
        }
    }

    pub fn focus_search(&self) {
        self.search.grab_focus();
    }

    pub fn update(&self, status: &Status, usage: Option<&Usage>, enabled: bool) {
        self.table.set_data(status, usage, enabled);
        self.body.set_visible_child_name("table");

        if let Some(d) = status.booted_index().map(|i| &status.deployments[i]) {
            self.booted.set(Some((&d.display_version(), &d.title())));
        }
        let pinned = status.deployments.iter().filter(|d| d.pinned).count();
        self.count.set(Some((
            &status.deployments.len().to_string(),
            &format!("{pinned} pinned"),
        )));
        match usage {
            Some(u) => {
                self.repo.set(Some((&human(u.repo), "All OSTree objects")));
                self.reclaim.set(Some((
                    &human(u.unique_of(&status.removable())),
                    "Freed by deleting old ones",
                )));
            }
            None => {
                self.repo.set(None);
                self.reclaim.set(None);
            }
        }
    }
}
