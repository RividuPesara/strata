use std::collections::HashMap;

use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, glib};
use relm4::{Component, ComponentParts, ComponentSender};

use crate::entities::deployment::{self, Role, Status};
use crate::entities::disk_usage::{self, Usage};
use crate::entities::package_change::{self, PackageChange};
use crate::features::{delete_deployment, pin_deployment, restart, rollback};
use crate::pages::changes::{ChangesPage, DiffState};
use crate::pages::deployment_detail::{self, DetailPage};
use crate::pages::deployments::DeploymentsPage;
use crate::pages::storage::StoragePage;
use crate::shared::api::{Error, watch};
use crate::shared::lib::format::human;
use crate::widgets::deployments_table::TableEvent;
use std::rc::Rc;

use crate::widgets::sidebar::{Active, NavItem, Sidebar, SidebarEvent, SystemInfo};

mod theme;

pub const STYLE: &str = include_str!("style.css");

type DiffKey = (String, String);

pub struct App {
    status: Option<Status>,
    usage: Option<Usage>,
    diffs: HashMap<DiffKey, Result<Vec<PackageChange>, String>>,
    nav: NavItem,
    detail: Option<usize>,
    diff_from: usize,
    diff_to: usize,
    loading: bool,
    reload_again: bool,
    working: bool,
    reboot_into: Option<String>,
    announce_refresh: bool,
}

#[derive(Debug)]
pub enum Action {
    Pin(String),
    Unpin(String),
    Rollback(String),
    Delete(String),
    Restart,
}

#[derive(Debug)]
pub enum Msg {
    Refresh,
    Loaded(Result<Status, String>),
    UsageLoaded(Usage),
    Nav(NavItem),
    OpenDetail(usize),
    Compare(usize, usize),
    DiffLoaded(DiffKey, Result<Vec<PackageChange>, String>),
    AskPin(usize, bool),
    Pin(usize, bool),
    AskRollback,
    Rollback,
    AskDelete(usize),
    Delete(usize),
    Done(Action, Result<(), String>),
    AskReboot,
    Reboot,
    ManualRefresh,
    FocusSearch,
    ToggleTheme,
}

pub struct Widgets {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    busy_banner: adw::Banner,
    reboot_banner: adw::Banner,
    spinner: adw::Spinner,
    refresh: gtk::Button,
    stack: gtk::Stack,
    sidebar: Rc<Sidebar>,
    deployments: DeploymentsPage,
    detail: DetailPage,
    changes: ChangesPage,
    storage: StoragePage,
}

fn err(r: Result<(), Error>) -> Result<(), String> {
    r.map_err(|e| e.to_string())
}

impl Component for App {
    type Init = ();
    type Input = Msg;
    type Output = ();
    type CommandOutput = Msg;
    type Root = adw::ApplicationWindow;
    type Widgets = Widgets;

    fn init_root() -> Self::Root {
        adw::ApplicationWindow::builder()
            .title("Strata")
            .default_width(1180)
            .default_height(760)
            .width_request(820)
            .height_request(520)
            .build()
    }

    fn init(_: (), window: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        // lets an uninstalled build find its own icon
        let icons = gtk::IconTheme::for_display(&gtk::prelude::WidgetExt::display(&window));
        icons.add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons"));
        gtk::Window::set_default_icon_name(crate::APP_ID);
        let s = sender.input_sender().clone();
        let deployments = DeploymentsPage::new(move |e| {
            s.emit(match e {
                TableEvent::Open(i) => Msg::OpenDetail(i),
                TableEvent::Pin(i, p) => Msg::AskPin(i, p),
                TableEvent::Compare(i) => Msg::Compare(usize::MAX, i),
                TableEvent::Rollback => Msg::AskRollback,
                TableEvent::Delete(i) => Msg::AskDelete(i),
            })
        });
        let s = sender.input_sender().clone();
        let detail = DetailPage::new(move |e| {
            s.emit(match e {
                deployment_detail::Event::Back => Msg::Nav(NavItem::Deployments),
                deployment_detail::Event::Pin(i, p) => Msg::AskPin(i, p),
                deployment_detail::Event::Rollback => Msg::AskRollback,
                deployment_detail::Event::Compare(i) => Msg::Compare(usize::MAX, i),
                deployment_detail::Event::Delete(i) => Msg::AskDelete(i),
            })
        });
        let s = sender.input_sender().clone();
        let changes = ChangesPage::new(move |from, to| s.emit(Msg::Compare(from, to)));
        let storage = StoragePage::new();

        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(100)
            .hexpand(true)
            .build();
        stack.add_named(&deployments.root, Some("deployments"));
        stack.add_named(&detail.root, Some("detail"));
        stack.add_named(&changes.root, Some("changes"));
        stack.add_named(&storage.root, Some("storage"));

        let s = sender.input_sender().clone();
        let sidebar = Sidebar::new(move |e| {
            s.emit(match e {
                SidebarEvent::Nav(item) => Msg::Nav(item),
                SidebarEvent::Open(i) => Msg::OpenDetail(i),
            })
        });

        let refresh = crate::shared::ui::icon_button(
            "view-refresh-symbolic",
            "Refresh (Ctrl+R)",
            crate::shared::ui::Variant::Ghost,
        );
        let theme = crate::shared::ui::icon_button(
            "weather-clear-night-symbolic",
            "Switch to dark mode",
            crate::shared::ui::Variant::Ghost,
        );
        {
            let s = sender.input_sender().clone();
            theme.connect_clicked(move |_| s.emit(Msg::ToggleTheme));
        }
        {
            let s = sender.input_sender().clone();
            refresh.connect_clicked(move |_| s.emit(Msg::ManualRefresh));
        }
        let spinner = adw::Spinner::builder().visible(false).build();
        let header = adw::HeaderBar::builder()
            .show_title(false)
            .css_classes(["toolbar"])
            .build();
        header.pack_end(&theme);
        header.pack_end(&refresh);
        header.pack_end(&spinner);

        let busy_banner = adw::Banner::new("System update running, actions paused");
        let reboot_banner = adw::Banner::builder().button_label("Restart now").build();
        {
            let s = sender.input_sender().clone();
            reboot_banner.connect_button_clicked(move |_| s.emit(Msg::AskReboot));
        }

        let main = adw::ToolbarView::builder()
            .hexpand(true)
            .css_classes(["main"])
            .build();
        main.add_top_bar(&header);
        main.add_top_bar(&busy_banner);
        main.add_top_bar(&reboot_banner);
        main.set_content(Some(&stack));

        let shell = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        shell.append(&sidebar.root);
        shell.append(&main);

        let style = adw::StyleManager::default();
        style.set_color_scheme(if theme::saved_dark() {
            adw::ColorScheme::ForceDark
        } else {
            adw::ColorScheme::ForceLight
        });
        let sync = {
            let (window, theme) = (window.clone(), theme.clone());
            move |sm: &adw::StyleManager| theme::sync(&window, &theme, sm.is_dark())
        };
        sync(&style);
        style.connect_dark_notify(sync);

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&shell));
        window.set_content(Some(&toasts));

        let shortcuts = gtk::ShortcutController::new();
        shortcuts.set_scope(gtk::ShortcutScope::Global);
        {
            let s = sender.input_sender().clone();
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string("<Control>r"),
                Some(gtk::CallbackAction::new(move |_, _| {
                    s.emit(Msg::ManualRefresh);
                    glib::Propagation::Stop
                })),
            ));
        }
        {
            let s = sender.input_sender().clone();
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string("<Control>f"),
                Some(gtk::CallbackAction::new(move |_, _| {
                    s.emit(Msg::FocusSearch);
                    glib::Propagation::Stop
                })),
            ));
        }
        window.add_controller(shortcuts);

        sender.command(|out, shutdown| {
            shutdown
                .register(async move {
                    // live refresh is a nicety, without the daemon the refresh button still works
                    let _ = watch::sysroot_changes(|| {
                        let _ = out.send(Msg::Refresh);
                    })
                    .await;
                })
                .drop_on_shutdown()
        });
        sender.input(Msg::Refresh);

        let model = App {
            status: None,
            usage: None,
            diffs: HashMap::new(),
            nav: NavItem::Deployments,
            detail: None,
            diff_from: 0,
            diff_to: 0,
            loading: false,
            reload_again: false,
            working: false,
            reboot_into: None,
            announce_refresh: false,
        };
        let widgets = Widgets {
            window,
            toasts,
            busy_banner,
            reboot_banner,
            spinner,
            refresh,
            stack,
            sidebar,
            deployments,
            detail,
            changes,
            storage,
        };
        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        w: &mut Widgets,
        msg: Msg,
        sender: ComponentSender<Self>,
        _: &Self::Root,
    ) {
        match msg {
            Msg::Refresh => {
                if self.loading {
                    self.reload_again = true;
                } else {
                    self.loading = true;
                    sender.oneshot_command(async {
                        Msg::Loaded(
                            deployment::api::fetch_status()
                                .await
                                .map_err(|e| e.to_string()),
                        )
                    });
                }
                self.render_chrome(w);
            }
            Msg::Loaded(result) => {
                self.loading = false;
                match result {
                    Ok(status) => self.apply_status(status, &sender),
                    Err(e) => toast(w, &format!("Could not read deployments: {e}")),
                }
                if std::mem::take(&mut self.announce_refresh) && self.status.is_some() {
                    toast(w, "Up to date");
                }
                if std::mem::take(&mut self.reload_again) {
                    sender.input(Msg::Refresh);
                }
                self.render_data(w);
            }
            Msg::UsageLoaded(usage) => {
                self.usage = Some(usage);
                self.render_data(w);
            }
            Msg::Nav(item) => {
                self.nav = item;
                w.sidebar.set_active(Active::Nav(item));
                w.stack.set_visible_child_name(match item {
                    NavItem::Deployments => "deployments",
                    NavItem::Changes => "changes",
                    NavItem::Storage => "storage",
                });
            }
            Msg::OpenDetail(i) => {
                self.detail = Some(i);
                self.nav = NavItem::Deployments;
                self.render_detail(w);
                w.sidebar.set_active(Active::Deployment(i));
                w.stack.set_visible_child_name("detail");
            }
            Msg::Compare(from, to) => {
                let booted = self
                    .status
                    .as_ref()
                    .and_then(Status::booted_index)
                    .unwrap_or(0);
                self.diff_from = if from == usize::MAX { booted } else { from };
                self.diff_to = to;
                self.request_diff(&sender);
                self.render_changes(w);
                if from == usize::MAX {
                    sender.input(Msg::Nav(NavItem::Changes));
                }
            }
            Msg::DiffLoaded(key, result) => {
                self.diffs.insert(key, result);
                self.render_changes(w);
                self.render_chrome(w);
            }
            Msg::ManualRefresh => {
                self.announce_refresh = true;
                sender.input(Msg::Refresh);
            }
            Msg::AskPin(i, pinned) => {
                if let Some(d) = self.status.as_ref().and_then(|s| s.deployments.get(i)) {
                    let s = sender.input_sender().clone();
                    pin_deployment::confirm(&w.window, &d.display_version(), pinned, move || {
                        s.emit(Msg::Pin(i, pinned))
                    });
                }
            }
            Msg::Pin(i, pinned) => {
                let version = self
                    .status
                    .as_ref()
                    .and_then(|s| s.deployments.get(i))
                    .map(|d| d.display_version())
                    .unwrap_or_default();
                self.start_work(w);
                toast(w, "Approve the password prompt");
                sender.oneshot_command(async move {
                    let action = if pinned {
                        Action::Pin(version)
                    } else {
                        Action::Unpin(version)
                    };
                    Msg::Done(action, err(pin_deployment::set_pinned(i, pinned).await))
                });
            }
            Msg::AskRollback => {
                if let Some(version) = self.rollback_version() {
                    let s = sender.input_sender().clone();
                    rollback::confirm(&w.window, &version, move || s.emit(Msg::Rollback));
                }
            }
            Msg::Rollback => {
                self.start_work(w);
                self.reboot_into = self.rollback_version();
                let version = self.reboot_into.clone().unwrap_or_default();
                toast(w, "Preparing rollback");
                sender.oneshot_command(async move {
                    Msg::Done(Action::Rollback(version), err(rollback::rollback().await))
                });
            }
            Msg::AskDelete(i) => {
                if let Some(st) = &self.status {
                    let d = &st.deployments[i];
                    let frees = self
                        .usage
                        .as_ref()
                        .and_then(|u| u.deployments.get(i))
                        .map(|u| human(u.unique));
                    let s = sender.input_sender().clone();
                    delete_deployment::confirm(
                        &w.window,
                        &d.display_version(),
                        st.role(i),
                        d.pinned,
                        frees,
                        move || s.emit(Msg::Delete(i)),
                    );
                }
            }
            Msg::Delete(i) => {
                let Some(st) = &self.status else { return };
                let (version, role) = (st.deployments[i].display_version(), st.role(i));
                self.start_work(w);
                toast(w, &format!("Deleting {version}"));
                if self.detail == Some(i) {
                    sender.input(Msg::Nav(NavItem::Deployments));
                }
                sender.oneshot_command(async move {
                    Msg::Done(
                        Action::Delete(version),
                        err(delete_deployment::delete(i, role).await),
                    )
                });
            }
            Msg::Done(action, result) => {
                self.working = false;
                match (&action, result) {
                    (Action::Pin(v), Ok(())) => toast(w, &format!("{v} pinned")),
                    (Action::Unpin(v), Ok(())) => toast(w, &format!("{v} unpinned")),
                    (Action::Delete(v), Ok(())) => toast(w, &format!("{v} deleted")),
                    (Action::Restart, Ok(())) => {}
                    (Action::Rollback(v), Ok(())) => {
                        let s = sender.input_sender().clone();
                        rollback::offer_restart(&w.window, v, move || s.emit(Msg::Reboot));
                    }
                    (_, Err(e)) => {
                        if matches!(action, Action::Rollback(_)) {
                            self.reboot_into = None;
                        }
                        let what = match &action {
                            Action::Pin(_) => "Pin",
                            Action::Unpin(_) => "Unpin",
                            Action::Rollback(_) => "Rollback",
                            Action::Delete(_) => "Delete",
                            Action::Restart => "Restart",
                        };
                        toast(w, &format!("{what} failed: {e}"));
                    }
                }
                sender.input(Msg::Refresh);
                self.render_data(w);
            }
            Msg::FocusSearch => match self.nav {
                NavItem::Changes => w.changes.focus_search(),
                _ => {
                    sender.input(Msg::Nav(NavItem::Deployments));
                    w.deployments.focus_search();
                }
            },
            Msg::ToggleTheme => {
                let style = adw::StyleManager::default();
                let dark = !style.is_dark();
                style.set_color_scheme(if dark {
                    adw::ColorScheme::ForceDark
                } else {
                    adw::ColorScheme::ForceLight
                });
                theme::save_dark(dark);
            }
            Msg::AskReboot => {
                let s = sender.input_sender().clone();
                restart::confirm(&w.window, move || s.emit(Msg::Reboot));
            }
            Msg::Reboot => {
                sender.oneshot_command(async {
                    Msg::Done(Action::Restart, err(restart::reboot().await))
                });
            }
        }
    }

    fn update_cmd_with_view(
        &mut self,
        w: &mut Widgets,
        msg: Msg,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        self.update_with_view(w, msg, sender, root);
    }
}

fn toast(w: &Widgets, text: &str) {
    w.toasts.add_toast(
        adw::Toast::builder()
            .title(glib::markup_escape_text(text))
            .timeout(5)
            .build(),
    );
}

impl App {
    fn apply_status(&mut self, status: Status, sender: &ComponentSender<Self>) {
        let ids = |s: &Status| {
            s.deployments
                .iter()
                .map(|d| d.id.clone())
                .collect::<Vec<_>>()
        };
        let changed = self.status.as_ref().map(ids) != Some(ids(&status));
        if changed {
            let booted = status.booted_index().unwrap_or(0);
            let count = status.deployments.len();
            let other = (0..count)
                .find(|&i| i < booted)
                .or_else(|| (booted + 1 < count).then_some(booted + 1));
            self.diff_from = booted;
            self.diff_to = other.unwrap_or(booted);
            self.detail = self.detail.filter(|&i| i < count);
            self.usage = None;
            let snapshot = status.clone();
            sender.oneshot_command(async move {
                Msg::UsageLoaded(disk_usage::api::measure_usage(&snapshot).await)
            });
        }
        if !status.deployments.iter().any(|d| d.booted) {
            self.reboot_into = None;
        }
        self.status = Some(status);
        self.request_diff(sender);
    }

    fn request_diff(&self, sender: &ComponentSender<Self>) {
        let Some(key) = self.diff_key() else { return };
        if key.0 == key.1 || self.diffs.contains_key(&key) {
            return;
        }
        sender.oneshot_command(async move {
            let r = package_change::api::fetch_diff(&key.0, &key.1)
                .await
                .map_err(|e| e.to_string());
            Msg::DiffLoaded(key, r)
        });
    }

    fn diff_key(&self) -> Option<DiffKey> {
        let s = self.status.as_ref()?;
        let a = s.deployments.get(self.diff_from)?;
        let b = s.deployments.get(self.diff_to)?;
        Some((a.checksum.clone(), b.checksum.clone()))
    }

    fn start_work(&mut self, w: &Widgets) {
        self.working = true;
        self.render_data(w);
    }

    fn actions_enabled(&self) -> bool {
        !self.working && !self.status.as_ref().is_some_and(Status::busy)
    }

    fn rollback_version(&self) -> Option<String> {
        let s = self.status.as_ref()?;
        (0..s.deployments.len())
            .find(|&i| s.role(i) == Role::Rollback)
            .map(|i| s.deployments[i].display_version())
    }

    fn render_chrome(&self, w: &Widgets) {
        let external = self.status.as_ref().is_some_and(Status::busy);
        w.spinner
            .set_visible(self.loading || self.working || external);
        w.refresh.set_sensitive(!self.loading);
        w.busy_banner.set_revealed(external && !self.working);
        match &self.reboot_into {
            Some(v) => {
                w.reboot_banner
                    .set_title(&format!("Restart to boot into {v}"));
                w.reboot_banner.set_revealed(true);
            }
            None => w.reboot_banner.set_revealed(false),
        }
        let Some(s) = &self.status else { return };
        let booted = s.booted_index().map(|i| &s.deployments[i]);
        let busy_text = s
            .transaction
            .as_ref()
            .and_then(|t| t.get(0))
            .and_then(|v| v.as_str())
            .unwrap_or("transaction running")
            .to_string();
        let image = booted.and_then(|d| d.image()).unwrap_or("Unknown image");
        let mut details = vec![("Image", image.to_string())];
        if let Some(d) = booted {
            details.push(("Version", d.display_version()));
            details.push(("Kernel", d.kernel().unwrap_or_else(|| "Unknown".into())));
        }
        if let Some(u) = &self.usage {
            details.push(("Repository", human(u.repo)));
        }
        details.push((
            "rpm-ostree",
            if external {
                busy_text.clone()
            } else {
                "Idle".into()
            },
        ));
        w.sidebar.set_deployments(s);
        w.sidebar.set_system(SystemInfo {
            title: image
                .rsplit('/')
                .next()
                .and_then(|i| i.split(':').next())
                .unwrap_or(image)
                .to_string(),
            subtitle: if external {
                format!("Updating, {busy_text}")
            } else {
                booted
                    .map(|d| format!("{} · Idle", d.display_version()))
                    .unwrap_or_default()
            },
            busy: external,
            details,
        });
        w.sidebar
            .set_count(NavItem::Deployments, Some(s.deployments.len().to_string()));
        let changes = self
            .diff_key()
            .and_then(|k| self.diffs.get(&k))
            .and_then(|r| r.as_ref().ok());
        w.sidebar
            .set_count(NavItem::Changes, changes.map(|c| c.len().to_string()));
        w.sidebar.set_count(
            NavItem::Storage,
            self.usage
                .as_ref()
                .map(|u| human(u.unique_of(&s.removable())))
                .filter(|_| !s.removable().is_empty()),
        );
    }

    fn render_data(&self, w: &Widgets) {
        self.render_chrome(w);
        let Some(s) = &self.status else { return };
        let enabled = self.actions_enabled();
        w.deployments.update(s, self.usage.as_ref(), enabled);
        w.storage.update(s, self.usage.as_ref());
        self.render_detail(w);
        self.render_changes(w);
    }

    fn render_detail(&self, w: &Widgets) {
        if let (Some(s), Some(i)) = (&self.status, self.detail) {
            w.detail
                .show(s, i, self.usage.as_ref(), self.actions_enabled());
        }
    }

    fn render_changes(&self, w: &Widgets) {
        let Some(s) = &self.status else { return };
        let state = match self.diff_key() {
            None => DiffState::Same,
            Some((a, b)) if a == b => DiffState::Same,
            Some(k) => match self.diffs.get(&k) {
                None => DiffState::Loading,
                Some(Err(e)) => DiffState::Failed(e),
                Some(Ok(c)) => DiffState::Ready(c),
            },
        };
        w.changes.render(s, self.diff_from, self.diff_to, state);
    }
}
