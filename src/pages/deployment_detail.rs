use relm4::gtk::{self, prelude::*};

use crate::entities::deployment::ui::badges;
use crate::entities::deployment::{Role, Status};
use crate::entities::disk_usage::Usage;
use crate::features::pin_deployment;
use crate::shared::lib::format::human;
use crate::shared::ui::{Size, Variant, button, copy_value, label, page};

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Back,
    Pin(usize, bool),
    Rollback,
    Compare(usize),
    Delete(usize),
}

pub struct DetailPage {
    pub root: gtk::ScrolledWindow,
    crumb: gtk::Label,
    title: gtk::Label,
    chips_slot: gtk::Box,
    subtitle: gtk::Label,
    pin_note: gtk::Label,
    pin: gtk::Button,
    rollback: gtk::Button,
    compare: gtk::Button,
    inspect: gtk::Box,
    first_tab: gtk::ToggleButton,
    shown: std::cell::Cell<Option<String>>,
    packages: gtk::Box,
    current: std::rc::Rc<std::cell::Cell<(usize, bool)>>,
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

fn section() -> gtk::Box {
    gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["panel"])
        .build()
}

impl DetailPage {
    pub fn new(on_event: impl Fn(Event) + Clone + 'static) -> Self {
        let root_box = page();
        let current = std::rc::Rc::new(std::cell::Cell::new((0usize, false)));

        let crumbs = gtk::Box::builder().spacing(6).build();
        let back = gtk::Button::builder()
            .label("Overview")
            .css_classes(["crumb-link"])
            .build();
        {
            let ev = on_event.clone();
            back.connect_clicked(move |_| ev(Event::Back));
        }
        let crumb = label("", &["crumb-current"]);
        crumbs.append(&back);
        crumbs.append(&label("/", &["crumb-sep"]));
        crumbs.append(&crumb);
        root_box.append(&crumbs);

        let head = gtk::Box::builder().spacing(14).build();
        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .hexpand(true)
            .build();
        let title_row = gtk::Box::builder().spacing(10).build();
        let title = label("", &["detail-title"]);
        title.set_selectable(true);
        let chips_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        title_row.append(&title);
        title_row.append(&chips_slot);
        let subtitle = label("", &["page-subtitle"]);
        subtitle.set_selectable(true);
        text.append(&title_row);
        text.append(&subtitle);
        let pin_note = label("", &["notice"]);
        pin_note.set_wrap(true);
        text.append(&pin_note);

        let pin = button("Pin", Variant::Outline, Size::Medium);
        let compare = button("Compare with booted", Variant::Outline, Size::Medium);
        let rollback = button("Roll back", Variant::Primary, Size::Medium);
        let delete = button("Delete", Variant::Destructive, Size::Medium);
        {
            let (ev, cur) = (on_event.clone(), current.clone());
            delete.connect_clicked(move |_| ev(Event::Delete(cur.get().0)));
        }
        {
            let (ev, cur) = (on_event.clone(), current.clone());
            pin.connect_clicked(move |_| {
                let (i, pinned) = cur.get();
                ev(Event::Pin(i, !pinned));
            });
            let (ev, cur) = (on_event.clone(), current.clone());
            compare.connect_clicked(move |_| ev(Event::Compare(cur.get().0)));
            let ev = on_event.clone();
            rollback.connect_clicked(move |_| ev(Event::Rollback));
        }
        let actions = gtk::Box::builder()
            .spacing(8)
            .valign(gtk::Align::Center)
            .build();
        actions.append(&pin);
        actions.append(&compare);
        actions.append(&rollback);
        actions.append(&delete);
        head.append(&text);
        head.append(&actions);
        root_box.append(&head);

        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(120)
            .build();
        let inspect = section();
        let packages = section();
        stack.add_named(&inspect, Some("inspect"));
        stack.add_named(&packages, Some("packages"));

        let tabs = gtk::Box::builder().css_classes(["tab-bar"]).build();
        let first = gtk::ToggleButton::builder()
            .label("Inspect")
            .active(true)
            .css_classes(["tab"])
            .build();
        let second = gtk::ToggleButton::builder()
            .label("Layered packages")
            .group(&first)
            .css_classes(["tab"])
            .build();
        for (b, name) in [(&first, "inspect"), (&second, "packages")] {
            let stack = stack.clone();
            b.connect_toggled(move |b| {
                if b.is_active() {
                    stack.set_visible_child_name(name);
                }
            });
            tabs.append(b);
        }
        root_box.append(&tabs);
        root_box.append(&stack);

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&root_box)
            .build();
        Self {
            root,
            crumb,
            title,
            chips_slot,
            subtitle,
            pin_note,
            pin,
            rollback,
            compare,
            inspect,
            first_tab: first.clone(),
            shown: std::cell::Cell::new(None),
            packages,
            current,
        }
    }

    pub fn show(&self, status: &Status, i: usize, usage: Option<&Usage>, enabled: bool) {
        let Some(d) = status.deployments.get(i) else {
            return;
        };
        let role = status.role(i);
        self.current.set((i, d.pinned));
        let previous = self.shown.replace(Some(d.id.clone()));
        if previous.as_deref() != Some(d.id.as_str()) {
            self.first_tab.set_active(true);
        }

        self.crumb.set_label(&d.display_version());
        self.title.set_label(&d.display_version());
        clear(&self.chips_slot);
        self.chips_slot.append(&badges(role, d.pinned));
        self.subtitle.set_label(&format!(
            "{} · built {}",
            d.image().unwrap_or(&d.osname),
            d.date()
        ));

        pin_deployment::sync_button(&self.pin, d.pinned, enabled);
        self.pin_note.set_label(if d.pinned {
            "Pinned, never removed"
        } else {
            "Not pinned, may be removed by updates"
        });
        self.pin_note.set_visible(d.pinned || role != Role::Booted);
        self.rollback.set_visible(role == Role::Rollback);
        self.rollback.set_sensitive(enabled);
        self.compare.set_visible(role != Role::Booted);

        clear(&self.inspect);
        let mut rows: Vec<(&str, String, bool)> = vec![("Version", d.display_version(), false)];
        if let Some(img) = d.image() {
            rows.push(("Image", img.to_string(), false));
        }
        if let Some(digest) = &d.container_image_reference_digest {
            rows.push(("Digest", digest.clone(), true));
        }
        rows.push(("Commit", d.checksum.clone(), true));
        if let Some(k) = d.kernel() {
            rows.push(("Kernel", k, false));
        }
        rows.push(("Built", d.date(), false));
        rows.push(("Deployment", d.id.clone(), true));
        rows.push(("Boot index", i.to_string(), false));
        if let Some(u) = usage.and_then(|u| u.deployments.get(i)) {
            rows.push(("Unique size", human(u.unique), false));
            rows.push(("Total size", human(u.total), false));
        }
        for (k, v, mono) in rows {
            self.inspect.append(&copy_value(k, &v, mono));
        }

        clear(&self.packages);
        let layered = d.layered();
        if layered.is_empty() && d.requested_base_removals.is_empty() {
            let note = label(
                &format!(
                    "No layered packages. Everything comes from the {} image.",
                    d.image()
                        .and_then(|i| i.rsplit('/').next())
                        .unwrap_or("base")
                ),
                &["empty-note"],
            );
            note.set_wrap(true);
            self.packages.append(&note);
        }
        for p in &layered {
            self.packages.append(&copy_value("Layered", p, true));
        }
        for p in &d.requested_base_removals {
            self.packages.append(&copy_value("Removed", p, true));
        }
    }
}
