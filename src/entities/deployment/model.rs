use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Status {
    pub deployments: Vec<Deployment>,
    pub transaction: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Deployment {
    pub id: String,
    pub osname: String,
    pub checksum: String,
    pub serial: u32,
    #[serde(default)]
    pub version: Option<String>,
    pub timestamp: i64,
    #[serde(default)]
    pub booted: bool,
    #[serde(default)]
    pub staged: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub container_image_reference: Option<String>,
    #[serde(default)]
    pub container_image_reference_digest: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub requested_packages: Vec<String>,
    #[serde(default)]
    pub requested_local_packages: Vec<String>,
    #[serde(default)]
    pub requested_base_removals: Vec<String>,
    #[serde(default)]
    pub base_commit_meta: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Booted,
    Staged,
    Pending,
    Rollback,
    Older,
}

impl Status {
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }

    pub fn busy(&self) -> bool {
        self.transaction.as_ref().is_some_and(|t| !t.is_null())
    }

    pub fn removable(&self) -> Vec<usize> {
        (0..self.deployments.len())
            .filter(|&i| {
                matches!(self.role(i), Role::Rollback | Role::Older) && !self.deployments[i].pinned
            })
            .collect()
    }

    pub fn booted_index(&self) -> Option<usize> {
        self.deployments.iter().position(|d| d.booted)
    }

    // ostree orders deployments by boot priority, so anything above booted boots next and the first one below is the rollback target
    pub fn role(&self, index: usize) -> Role {
        let d = &self.deployments[index];
        if d.booted {
            return Role::Booted;
        }
        if d.staged {
            return Role::Staged;
        }
        match self.booted_index() {
            Some(b) if index < b => Role::Pending,
            Some(b) if index == b + 1 => Role::Rollback,
            _ => Role::Older,
        }
    }
}

impl Deployment {
    pub fn image(&self) -> Option<&str> {
        let r = self.container_image_reference.as_deref()?;
        Some(r.rsplit("://").next().unwrap_or(r))
    }

    pub fn title(&self) -> String {
        let name = self
            .image()
            .and_then(|i| i.rsplit('/').next())
            .or(self.origin.as_deref())
            .unwrap_or(&self.osname);
        name.to_string()
    }

    pub fn short_commit(&self) -> &str {
        &self.checksum[..self.checksum.len().min(10)]
    }

    pub fn date(&self) -> String {
        crate::shared::lib::format::date(self.timestamp)
    }

    pub fn display_version(&self) -> String {
        self.version
            .clone()
            .unwrap_or_else(|| self.short_commit().to_string())
    }

    pub fn kernel(&self) -> Option<String> {
        let config = self
            .base_commit_meta
            .get("ostree.container.image-config")?
            .as_str()?;
        let config: serde_json::Value = serde_json::from_str(config).ok()?;
        config
            .pointer("/config/Labels/ostree.linux")?
            .as_str()
            .map(str::to_string)
    }

    pub fn layered(&self) -> Vec<String> {
        self.requested_packages
            .iter()
            .chain(&self.requested_local_packages)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Status {
        Status::parse(include_str!("../../../tests/fixtures/status.json")).unwrap()
    }

    #[test]
    fn parses_real_status() {
        let s = fixture();
        assert_eq!(s.deployments.len(), 2);
        assert!(!s.busy());
        let d = &s.deployments[0];
        assert!(d.booted);
        assert_eq!(d.version.as_deref(), Some("45.20261208.1"));
        assert_eq!(
            d.image(),
            Some("ghcr.io/ublue-os/bluefin-dx-nvidia-open:stable")
        );
        assert_eq!(d.title(), "bluefin-dx-nvidia-open:stable");
        assert_eq!(d.short_commit(), "271716dd94");
        assert_eq!(d.kernel().as_deref(), Some("7.3.4-300.fc45.x86_64"));
    }

    #[test]
    fn roles_follow_boot_order() {
        let s = fixture();
        assert_eq!(s.role(0), Role::Booted);
        assert_eq!(s.role(1), Role::Rollback);
        assert_eq!(s.removable(), vec![1]);
    }

    #[test]
    fn transaction_marks_busy() {
        let s =
            Status::parse(r#"{"deployments":[],"transaction":["upgrade","uupd","/x"]}"#).unwrap();
        assert!(s.busy());
    }
}
