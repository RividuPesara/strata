use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::adw::{self, prelude::*};
use relm4::gtk;

use crate::entities::deployment::Status;
use crate::entities::deployment::ui::role_info;
use crate::shared::ui::{Variant, copy_value, icon_button, label};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavItem {
    Deployments,
    Changes,
    Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Active {
    Nav(NavItem),
    Deployment(usize),
}

#[derive(Debug, Clone, Copy)]
pub enum SidebarEvent {
    Nav(NavItem),
    Open(usize),
}

const SYSTEM: [(NavItem, &str, &str); 3] = [
    (NavItem::Deployments, "Overview", "view-grid-symbolic"),
    (NavItem::Changes, "Compare", "view-list-bullet-symbolic"),
    (NavItem::Storage, "Storage", "drive-harddisk-symbolic"),
];

fn items() -> Vec<(NavItem, &'static str, &'static str)> {
    SYSTEM.to_vec()
}

const WIDE: i32 = 232;
const NARROW: i32 = 60;

pub struct SystemInfo {
    pub title: String,
    pub subtitle: String,
    pub busy: bool,
    pub details: Vec<(&'static str, String)>,
}

struct NavRow {
    button: gtk::Button,
    name: gtk::Label,
    meta: gtk::Label,
}

pub struct Sidebar {
    pub root: gtk::Box,
    rows: Vec<NavRow>,
    list_section: gtk::Box,
    list: gtk::Box,
    deployment_rows: RefCell<Vec<gtk::Button>>,
    signature: RefCell<String>,
    active: Cell<Active>,
    collapsed: Cell<bool>,
    on_event: Rc<dyn Fn(SidebarEvent)>,
    status_button: gtk::Button,
    system_title: gtk::Label,
    system_sub: gtk::Label,
    system_mark: gtk::Label,
    details: RefCell<Vec<(&'static str, String)>>,
    hide_when_collapsed: Vec<gtk::Widget>,
}

fn row_content(icon: Option<&str>, text: &impl IsA<gtk::Widget>, meta: &gtk::Label) -> gtk::Box {
    let b = gtk::Box::builder().spacing(10).build();
    if let Some(icon) = icon {
        b.append(&gtk::Image::from_icon_name(icon));
    }
    text.set_hexpand(true);
    b.append(text);
    b.append(meta);
    b
}

impl Sidebar {
    pub fn new(on_event: impl Fn(SidebarEvent) + 'static) -> Rc<Self> {
        let on_event: Rc<dyn Fn(SidebarEvent)> = Rc::new(on_event);
        // children expand, and gtk would pass that up and let the sidebar eat half the window
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .width_request(WIDE)
            .hexpand(false)
            .css_classes(["sidebar"])
            .build();

        let mark = crate::shared::ui::logo(24);
        mark.add_css_class("brand-mark");
        let brand_name = label("Strata", &["brand-name"]);
        brand_name.set_hexpand(true);
        let collapse = icon_button("sidebar-show-symbolic", "Collapse sidebar", Variant::Ghost);
        let header = gtk::Box::builder()
            .spacing(8)
            .css_classes(["sidebar-header"])
            .build();
        header.append(&mark);
        header.append(&brand_name);
        header.append(&collapse);
        // the sidebar replaces the titlebar on this side, so it must still drag the window
        root.append(&gtk::WindowHandle::builder().child(&header).build());

        let actions = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .css_classes(["sidebar-section"])
            .build();
        let mut rows = Vec::new();
        for (item, title, icon) in items() {
            let name = label(title, &["item-label"]);
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let meta = label("", &["item-meta", "numeric"]);
            let button = gtk::Button::builder()
                .child(&row_content(Some(icon), &name, &meta))
                .tooltip_text(title)
                .css_classes(["sidebar-item"])
                .build();
            let ev = on_event.clone();
            button.connect_clicked(move |_| ev(SidebarEvent::Nav(item)));
            actions.append(&button);
            rows.push(NavRow { button, name, meta });
        }

        let list = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .build();
        let section = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["sidebar-section"])
            .build();
        let heading = label("Boot order", &["sidebar-heading"]);
        heading.set_tooltip_text(Some("The first one boots by default"));
        section.append(&heading);
        section.append(&list);
        let scroll_body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        scroll_body.append(&actions);
        scroll_body.append(&section);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&scroll_body)
            .build();
        root.append(&scroller);
        let list_section = section.clone();

        let system_mark = label("S", &["system-mark"]);
        system_mark.set_xalign(0.5);
        system_mark.set_valign(gtk::Align::Center);
        let system_title = label("Reading system", &["system-title"]);
        system_title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let system_sub = label("Connecting to rpm-ostree", &["system-sub"]);
        system_sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let who = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();
        who.append(&system_title);
        who.append(&system_sub);
        let card = gtk::Box::builder().spacing(10).build();
        card.append(&system_mark);
        card.append(&who);
        let status_button = gtk::Button::builder()
            .child(&card)
            .tooltip_text("System details")
            .css_classes(["status-button"])
            .build();
        let footer = gtk::Box::builder().css_classes(["sidebar-footer"]).build();
        status_button.set_hexpand(true);
        footer.append(&status_button);
        root.append(&footer);

        let this = Rc::new(Self {
            root,
            rows,
            list_section,
            list,
            deployment_rows: RefCell::new(Vec::new()),
            signature: RefCell::new(String::new()),
            active: Cell::new(Active::Nav(NavItem::Deployments)),
            collapsed: Cell::new(false),
            on_event,
            status_button: status_button.clone(),
            system_title,
            system_sub,
            system_mark,
            details: RefCell::new(Vec::new()),
            hide_when_collapsed: vec![mark.upcast(), brand_name.upcast(), who.upcast()],
        });

        let weak = Rc::downgrade(&this);
        status_button.connect_clicked(move |b| {
            if let Some(this) = weak.upgrade() {
                this.show_details(b);
            }
        });
        let weak = Rc::downgrade(&this);
        collapse.connect_clicked(move |b| {
            let Some(this) = weak.upgrade() else { return };
            let c = !this.collapsed.get();
            this.collapsed.set(c);
            this.root.set_width_request(if c { NARROW } else { WIDE });
            if c {
                this.root.add_css_class("collapsed");
            } else {
                this.root.remove_css_class("collapsed");
            }
            for w in &this.hide_when_collapsed {
                w.set_visible(!c);
            }
            this.list_section.set_visible(!c);
            for r in &this.rows {
                r.name.set_visible(!c);
                r.meta.set_visible(!c && !r.meta.label().is_empty());
            }
            b.set_icon_name(if c {
                "sidebar-show-right-symbolic"
            } else {
                "sidebar-show-symbolic"
            });
            b.set_tooltip_text(Some(if c {
                "Expand sidebar"
            } else {
                "Collapse sidebar"
            }));
        });
        this.set_active(Active::Nav(NavItem::Deployments));
        this
    }

    fn show_details(&self, anchor: &gtk::Button) {
        let panel = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["panel"])
            .build();
        for (k, v) in self.details.borrow().iter() {
            panel.append(&copy_value(k, v, *k != "Image" && *k != "rpm-ostree"));
        }
        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .margin_top(4)
            .margin_bottom(20)
            .margin_start(20)
            .margin_end(20)
            .build();
        body.append(&panel);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&body));
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&view));
        adw::Dialog::builder()
            .title("This system")
            .content_width(520)
            .child(&toasts)
            .build()
            .present(Some(anchor));
    }

    pub fn set_active(&self, active: Active) {
        self.active.set(active);
        for (r, (item, _, _)) in self.rows.iter().zip(items()) {
            toggle_class(&r.button, "active", active == Active::Nav(item));
        }
        for (i, b) in self.deployment_rows.borrow().iter().enumerate() {
            toggle_class(b, "active", active == Active::Deployment(i));
        }
    }

    pub fn set_count(&self, item: NavItem, text: Option<String>) {
        let index = items().iter().position(|(i, _, _)| *i == item).unwrap_or(0);
        let meta = &self.rows[index].meta;
        let text = text.unwrap_or_default();
        meta.set_label(&text);
        meta.set_visible(!text.is_empty() && !self.collapsed.get());
    }

    pub fn set_deployments(&self, status: &Status) {
        let signature: String = status
            .deployments
            .iter()
            .enumerate()
            .map(|(i, d)| format!("{}{:?}{};", d.id, status.role(i), d.pinned))
            .collect();
        if *self.signature.borrow() == signature {
            return;
        }
        *self.signature.borrow_mut() = signature;
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let mut buttons = Vec::new();
        for (i, d) in status.deployments.iter().enumerate() {
            let text = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(1)
                .build();
            text.append(&label(&d.display_version(), &["item-label", "numeric"]));
            let layered = d.layered().len();
            let image = d
                .image()
                .and_then(|i| i.rsplit('/').next())
                .unwrap_or(&d.osname);
            let sub = label(
                &if layered > 0 {
                    format!("{image} · {layered} layered")
                } else {
                    image.to_string()
                },
                &["item-sub"],
            );
            sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.append(&sub);
            let meta = label(role_info(status.role(i)).0, &["item-meta"]);
            meta.set_valign(gtk::Align::Start);
            let content = row_content(None, &text, &meta);
            if d.pinned {
                let pin = gtk::Image::from_icon_name("view-pin-symbolic");
                pin.set_valign(gtk::Align::Start);
                pin.add_css_class("item-meta");
                content.append(&pin);
            }
            let tip = format!("{}{}", d.title(), if d.pinned { "\nPinned" } else { "" });
            let button = gtk::Button::builder()
                .child(&content)
                .tooltip_text(tip)
                .css_classes(["sidebar-item", "deployment-item"])
                .build();
            let ev = self.on_event.clone();
            button.connect_clicked(move |_| ev(SidebarEvent::Open(i)));
            self.list.append(&button);
            buttons.push(button);
        }
        *self.deployment_rows.borrow_mut() = buttons;
        self.set_active(self.active.get());
    }

    pub fn set_system(&self, info: SystemInfo) {
        self.system_title.set_label(&info.title);
        self.system_sub.set_label(&info.subtitle);
        self.system_mark.set_label(
            &info
                .title
                .chars()
                .next()
                .unwrap_or('S')
                .to_uppercase()
                .to_string(),
        );
        toggle_class(&self.status_button, "busy", info.busy);
        *self.details.borrow_mut() = info.details;
    }
}

fn toggle_class(w: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        w.add_css_class(class);
    } else {
        w.remove_css_class(class);
    }
}
