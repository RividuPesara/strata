use relm4::adw::{self, prelude::*};
use relm4::gtk;

use crate::shared::api::{Result, host};

pub async fn rollback() -> Result<()> {
    let mut cmd = host::command("rpm-ostree");
    cmd.arg("rollback");
    host::run(cmd).await.map(drop)
}

pub fn confirm(parent: &impl IsA<gtk::Widget>, version: &str, on_confirm: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(
        Some(&format!("Roll back to {version}?")),
        Some(&format!(
            "Boots into {version} after restart. Your current system stays as the rollback.\n\nType confirm to continue."
        )),
    );
    let entry = gtk::Entry::builder()
        .placeholder_text("confirm")
        .css_classes(["input"])
        .activates_default(true)
        .build();
    dialog.set_extra_child(Some(&entry));
    dialog.add_responses(&[("cancel", "Cancel"), ("rollback", "Roll back")]);
    dialog.set_response_appearance("rollback", adw::ResponseAppearance::Destructive);
    dialog.set_response_enabled("rollback", false);
    dialog.set_default_response(Some("rollback"));
    dialog.set_close_response("cancel");
    {
        let dialog = dialog.clone();
        entry.connect_changed(move |e| {
            dialog.set_response_enabled("rollback", e.text().trim().eq_ignore_ascii_case("confirm"))
        });
    }
    dialog.connect_response(Some("rollback"), move |_, _| on_confirm());
    dialog.present(Some(parent));
    entry.grab_focus();
}

pub fn offer_restart(
    parent: &impl IsA<gtk::Widget>,
    version: &str,
    on_restart: impl Fn() + 'static,
) {
    let dialog = adw::AlertDialog::new(
        Some("Rollback ready"),
        Some(&format!("Restart to boot into {version}.")),
    );
    dialog.add_responses(&[("later", "Later"), ("restart", "Restart now")]);
    dialog.set_response_appearance("restart", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("later");
    dialog.connect_response(Some("restart"), move |_, _| on_restart());
    dialog.present(Some(parent));
}
