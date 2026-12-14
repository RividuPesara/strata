use crate::shared::api::{Result, host};

pub async fn reboot() -> Result<()> {
    let mut cmd = host::command("systemctl");
    cmd.arg("reboot");
    host::run(cmd).await.map(drop)
}

pub fn confirm(
    parent: &impl relm4::gtk::prelude::IsA<relm4::gtk::Widget>,
    on_confirm: impl Fn() + 'static,
) {
    use relm4::adw::{self, prelude::*};
    let dialog = adw::AlertDialog::new(Some("Restart now?"), Some("Save your work first."));
    dialog.add_responses(&[("cancel", "Cancel"), ("restart", "Restart")]);
    dialog.set_response_appearance("restart", adw::ResponseAppearance::Destructive);
    dialog.set_close_response("cancel");
    dialog.connect_response(Some("restart"), move |_, _| on_confirm());
    dialog.present(Some(parent));
}
