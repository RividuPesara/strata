use super::model::Status;
use crate::shared::api::{Result, host};

pub async fn fetch_status() -> Result<Status> {
    let mut cmd = host::command("rpm-ostree");
    cmd.args(["status", "--json"]);
    Ok(Status::parse(&host::run(cmd).await?)?)
}
