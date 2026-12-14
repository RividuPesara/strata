use super::model::{PackageChange, parse};
use crate::shared::api::{Result, host};

pub async fn fetch_diff(from: &str, to: &str) -> Result<Vec<PackageChange>> {
    let mut cmd = host::command("rpm-ostree");
    cmd.args(["db", "diff", "--format=json", from, to]);
    Ok(parse(&host::run(cmd).await?)?)
}
