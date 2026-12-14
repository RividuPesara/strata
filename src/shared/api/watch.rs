use futures_util::StreamExt;

pub async fn sysroot_changes(mut on_change: impl FnMut()) -> zbus::Result<()> {
    let conn = zbus::Connection::system().await?;
    let props = zbus::fdo::PropertiesProxy::builder(&conn)
        .destination("org.projectatomic.rpmostree1")?
        .path("/org/projectatomic/rpmostree1/Sysroot")?
        .build()
        .await?;
    let mut stream = props.receive_properties_changed().await?;
    while let Some(signal) = stream.next().await {
        let Ok(args) = signal.args() else { continue };
        let changed = args.changed_properties();
        if changed.contains_key("Deployments") || changed.contains_key("ActiveTransaction") {
            on_change();
        }
    }
    Ok(())
}
