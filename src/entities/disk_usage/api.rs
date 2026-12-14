use super::model::{Usage, deploy_dir, measure};
use crate::entities::deployment::Status;
use crate::shared::api::host;

pub async fn measure_usage(status: &Status) -> Usage {
    let roots: Vec<_> = status
        .deployments
        .iter()
        .map(|d| host::path(&deploy_dir(&d.osname, &d.checksum, d.serial).to_string_lossy()))
        .collect();
    let repo = host::path("/ostree/repo");
    tokio::task::spawn_blocking(move || measure(&roots, &repo))
        .await
        .unwrap_or_default()
}
