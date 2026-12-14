use relm4::gtk::{self, gio, glib, prelude::*};

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .css_classes(classes.to_vec())
        .build()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Info,
    Warning,
    Accent,
    Positive,
    Danger,
}

impl Tone {
    pub fn class(self) -> &'static str {
        match self {
            Tone::Neutral => "tone-neutral",
            Tone::Info => "tone-info",
            Tone::Warning => "tone-warning",
            Tone::Accent => "tone-accent",
            Tone::Positive => "tone-positive",
            Tone::Danger => "tone-danger",
        }
    }
}

pub fn badge(text: &str, tone: Tone) -> gtk::Box {
    let b = gtk::Box::builder()
        .spacing(6)
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Start)
        .css_classes(["badge", tone.class()])
        .build();
    b.append(&gtk::Label::new(Some(text)));
    b
}

#[derive(Debug, Clone, Copy)]
pub enum Variant {
    Primary,
    Outline,
    Ghost,
    Destructive,
}

#[derive(Debug, Clone, Copy)]
pub enum Size {
    Medium,
    Small,
}

pub fn button(text: &str, variant: Variant, size: Size) -> gtk::Button {
    let v = match variant {
        Variant::Primary => "btn-primary",
        Variant::Outline => "btn-outline",
        Variant::Ghost => "btn-ghost",
        Variant::Destructive => "btn-destructive",
    };
    let s = match size {
        Size::Medium => "btn-md",
        Size::Small => "btn-sm",
    };
    gtk::Button::builder()
        .label(text)
        .valign(gtk::Align::Center)
        .css_classes(["btn", v, s])
        .build()
}

#[derive(Clone)]
pub struct StatTile {
    pub card: gtk::Box,
    value: gtk::Label,
    sub: gtk::Label,
    loading: gtk::Box,
}

impl StatTile {
    pub fn set(&self, value: Option<(&str, &str)>) {
        self.loading.set_visible(value.is_none());
        self.value.set_visible(value.is_some());
        self.sub.set_visible(value.is_some());
        if let Some((v, s)) = value {
            self.value.set_label(v);
            self.sub.set_label(s);
            self.sub.set_tooltip_text(Some(s));
        }
    }
}

pub fn stat_tile(title: &str) -> StatTile {
    let value = label("", &["tile-value", "numeric"]);
    let sub = label("", &["tile-sub"]);
    sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let loading = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(6)
        .build();
    loading.append(&skeleton_bar(110, 18));
    loading.append(&skeleton_bar(150, 10));
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .css_classes(["stat-tile"])
        .build();
    card.append(&label(title, &["tile-label"]));
    card.append(&value);
    card.append(&sub);
    card.append(&loading);
    let tile = StatTile {
        card,
        value,
        sub,
        loading,
    };
    tile.set(None);
    tile
}

pub fn page_header(title: &str, subtitle: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
    b.append(&label(title, &["page-title"]));
    let sub = label(subtitle, &["page-subtitle"]);
    sub.set_wrap(true);
    sub.set_max_width_chars(90);
    b.append(&sub);
    b
}

pub fn page() -> gtk::Box {
    gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(24)
        .margin_top(28)
        .margin_bottom(24)
        .margin_start(32)
        .margin_end(32)
        .build()
}

pub fn icon_button(icon: &str, tooltip: &str, variant: Variant) -> gtk::Button {
    let v = match variant {
        Variant::Outline => "icon-btn-outline",
        _ => "icon-btn-ghost",
    };
    gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["icon-btn", v])
        .build()
}

pub fn table_frame(view: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .css_classes(["table-card"])
        .child(view)
        .build()
}

// every table row is a BoxedAnyObject so cells can borrow plain rust structs without gobject subclasses
pub fn column<T: 'static, W: IsA<gtk::Widget>>(
    title: &str,
    expand: bool,
    setup: impl Fn(&gtk::ListItem) -> W + 'static,
    bind: impl Fn(&W, &T) + 'static,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().expect("list item");
        let w = setup(item);
        w.set_valign(gtk::Align::Center);
        item.set_child(Some(&w));
    });
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().expect("list item");
        let (Some(child), Some(obj)) = (
            item.child(),
            item.item().and_downcast::<glib::BoxedAnyObject>(),
        ) else {
            return;
        };
        if let Ok(w) = child.downcast::<W>() {
            bind(&w, &obj.borrow::<T>());
        }
    });
    gtk::ColumnViewColumn::builder()
        .title(title)
        .factory(&factory)
        .expand(expand)
        .resizable(true)
        .build()
}

pub fn text_column<T: 'static>(
    title: &str,
    expand: bool,
    classes: &'static [&'static str],
    text: impl Fn(&T) -> String + 'static,
) -> gtk::ColumnViewColumn {
    column(
        title,
        expand,
        move |_| {
            let l = label("", classes);
            // ellipsizing lets gtk shrink a column to nothing, so only the stretchy column may do it
            if expand {
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            }
            l
        },
        move |l: &gtk::Label, t: &T| {
            let s = text(t);
            l.set_tooltip_text(Some(&s));
            l.set_label(&s);
        },
    )
}

pub fn item_data<T: 'static, R>(item: &gtk::ListItem, f: impl FnOnce(&T) -> R) -> Option<R> {
    let obj = item.item().and_downcast::<glib::BoxedAnyObject>()?;
    let data = obj.borrow::<T>();
    Some(f(&data))
}

pub fn replace_all<T: 'static>(store: &gio::ListStore, items: impl IntoIterator<Item = T>) {
    let objs: Vec<glib::BoxedAnyObject> =
        items.into_iter().map(glib::BoxedAnyObject::new).collect();
    store.splice(0, store.n_items(), &objs);
}

pub fn toast(near: &impl IsA<gtk::Widget>, text: &str) {
    if let Some(overlay) = near
        .ancestor(relm4::adw::ToastOverlay::static_type())
        .and_downcast::<relm4::adw::ToastOverlay>()
    {
        overlay.add_toast(
            relm4::adw::Toast::builder()
                .title(glib::markup_escape_text(text))
                .timeout(3)
                .build(),
        );
    }
}

pub fn copy_button(value: &str, what: &str) -> gtk::Button {
    let copy = icon_button(
        "edit-copy-symbolic",
        &format!("Copy {}", what.to_lowercase()),
        Variant::Ghost,
    );
    let (v, what) = (value.to_string(), what.to_string());
    copy.connect_clicked(move |b| {
        b.clipboard().set_text(&v);
        toast(b, &format!("{what} copied"));
        b.set_icon_name("object-select-symbolic");
        let b = b.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(1200), move || {
            b.set_icon_name("edit-copy-symbolic")
        });
    });
    copy
}

pub fn copy_value(title: &str, value: &str, mono: bool) -> gtk::Box {
    let row = gtk::Box::builder()
        .spacing(12)
        .css_classes(["kv-row"])
        .build();
    let key = label(title, &["kv-key"]);
    key.set_width_chars(14);
    let val = label(
        value,
        if mono {
            &["kv-value", "mono"]
        } else {
            &["kv-value"]
        },
    );
    val.set_wrap(true);
    val.set_wrap_mode(gtk::pango::WrapMode::Char);
    val.set_hexpand(true);
    row.append(&key);
    row.append(&val);
    row.append(&copy_button(value, title));
    row
}

pub fn logo(size: i32) -> gtk::Image {
    let bytes = glib::Bytes::from_static(include_bytes!("../../../data/icons/strata-128.png"));
    let image = gtk::Image::builder().pixel_size(size).build();
    if let Ok(texture) = relm4::gtk::gdk::Texture::from_bytes(&bytes) {
        image.set_paintable(Some(&texture));
    }
    image
}

pub fn skeleton_bar(width: i32, height: i32) -> gtk::Box {
    gtk::Box::builder()
        .width_request(width)
        .height_request(height)
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Center)
        .css_classes(["skeleton"])
        .build()
}

pub fn skeleton_table(rows: usize) -> gtk::Box {
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .vexpand(true)
        .css_classes(["table-card", "skeleton-card"])
        .build();
    let head = gtk::Box::builder()
        .spacing(24)
        .css_classes(["skeleton-head"])
        .build();
    for w in [90, 60, 70, 50] {
        head.append(&skeleton_bar(w, 8));
    }
    card.append(&head);
    for r in 0..rows {
        let row = gtk::Box::builder()
            .spacing(24)
            .css_classes(["skeleton-row"])
            .build();
        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .hexpand(true)
            .build();
        text.append(&skeleton_bar(160 + (r as i32 % 3) * 40, 12));
        text.append(&skeleton_bar(220 - (r as i32 % 2) * 60, 8));
        row.append(&text);
        for w in [72, 96, 64] {
            row.append(&skeleton_bar(w, 12));
        }
        card.append(&row);
    }
    card
}
