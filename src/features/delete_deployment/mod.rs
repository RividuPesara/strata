use relm4::adw::{self, prelude::*};
use relm4::gtk;

use crate::entities::deployment::Role;
use crate::shared::api::{Result, host};

pub async fn delete(index: usize, role: Role) -> Result<()> {
    let cmd = match role {
        Role::Staged | Role::Pending => {
            let mut c = host::command("rpm-ostree");
            c.args(["cleanup", "--pending"]);
            c
        }
        Role::Rollback => {
            let mut c = host::command("rpm-ostree");
            c.args(["cleanup", "--rollback"]);
            c
        }
        _ => {
            let mut c = host::command("pkexec");
            c.args(["ostree", "admin", "undeploy", &index.to_string()]);
            c
        }
    };
    host::run(cmd).await.map(drop)
}

fn notice(parent: &impl IsA<gtk::Widget>, heading: &str, body: &str) {
    let d = adw::AlertDialog::new(Some(heading), Some(body));
    d.add_response("ok", "OK");
    d.present(Some(parent));
}

pub fn confirm(
    parent: &impl IsA<gtk::Widget>,
    version: &str,
    role: Role,
    pinned: bool,
    frees: Option<String>,
    on_confirm: impl Fn() + 'static,
) {
    if role == Role::Booted {
        notice(
            parent,
            "Can't delete the running system",
            "Boot into another deployment first.",
        );
        return;
    }
    if pinned {
        notice(
            parent,
            &format!("{version} is pinned"),
            "Unpin it before deleting.",
        );
        return;
    }
    let mut body = "It can't be booted again.".to_string();
    if let Some(f) = frees {
        body.push_str(&format!(" Frees about {f}."));
    }
    body.push_str("\n\nType delete to continue.");
    let dialog = adw::AlertDialog::new(Some(&format!("Delete {version}?")), Some(&body));
    let entry = gtk::Entry::builder()
        .placeholder_text("delete")
        .css_classes(["input"])
        .activates_default(true)
        .build();
    dialog.set_extra_child(Some(&entry));
    dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_response_enabled("delete", false);
    dialog.set_default_response(Some("delete"));
    dialog.set_close_response("cancel");
    {
        let dialog = dialog.clone();
        entry.connect_changed(move |e| {
            dialog.set_response_enabled("delete", e.text().trim().eq_ignore_ascii_case("delete"))
        });
    }
    dialog.connect_response(Some("delete"), move |_, _| on_confirm());
    dialog.present(Some(parent));
    entry.grab_focus();
}
