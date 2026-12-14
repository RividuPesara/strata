use relm4::adw::{self, prelude::*};
use relm4::gtk;

use crate::shared::api::{Result, host};

pub async fn set_pinned(index: usize, pinned: bool) -> Result<()> {
    let mut cmd = host::command("pkexec");
    cmd.args(["ostree", "admin", "pin"]);
    if !pinned {
        cmd.arg("--unpin");
    }
    cmd.arg(index.to_string());
    host::run(cmd).await.map(drop)
}

pub fn sync_button(button: &gtk::Button, pinned: bool, enabled: bool) {
    button.set_label(if pinned { "Unpin" } else { "Pin" });
    button.set_tooltip_text(Some(if pinned {
        "Pinned, never removed"
    } else {
        "Keep this deployment"
    }));
    button.set_sensitive(enabled);
}

pub const EXPLAIN: &str = "Updates and clean up will never remove it.";

pub fn confirm(
    parent: &impl IsA<gtk::Widget>,
    version: &str,
    pin: bool,
    on_confirm: impl Fn() + 'static,
) {
    let (heading, body, action) = if pin {
        (format!("Pin {version}?"), EXPLAIN.to_string(), "Pin")
    } else {
        (
            format!("Unpin {version}?"),
            "The next update or clean up may remove it.".to_string(),
            "Unpin",
        )
    };
    let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
    dialog.add_responses(&[("cancel", "Cancel"), ("ok", action)]);
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("cancel");
    dialog.connect_response(Some("ok"), move |_, _| on_confirm());
    dialog.present(Some(parent));
}
