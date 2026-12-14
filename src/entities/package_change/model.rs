use serde::Deserialize;
use std::cmp::Ordering;

use crate::shared::lib::rpmver::evr_cmp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Added,
    Removed,
    Upgraded,
    Downgraded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageChange {
    pub name: String,
    pub kind: ChangeKind,
    pub old: Option<String>,
    pub new: Option<String>,
}

#[derive(Deserialize)]
struct RawDiff {
    pkgdiff: Vec<(String, u8, RawEntry)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawEntry {
    previous_package: Option<(String, String, String)>,
    new_package: Option<(String, String, String)>,
}

pub fn parse(json: &str) -> serde_json::Result<Vec<PackageChange>> {
    let raw: RawDiff = serde_json::from_str(json)?;
    let mut out: Vec<PackageChange> = raw
        .pkgdiff
        .into_iter()
        .map(|(name, _, e)| {
            let old = e.previous_package.map(|p| p.1);
            let new = e.new_package.map(|p| p.1);
            // the json only says "changed", direction has to come from comparing versions
            let kind = match (&old, &new) {
                (None, _) => ChangeKind::Added,
                (_, None) => ChangeKind::Removed,
                (Some(a), Some(b)) if evr_cmp(b, a) == Ordering::Less => ChangeKind::Downgraded,
                _ => ChangeKind::Upgraded,
            };
            PackageChange {
                name,
                kind,
                old,
                new,
            }
        })
        .collect();
    out.sort_by_key(|c| c.name.to_lowercase());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_diff() {
        let changes = parse(include_str!("../../../tests/fixtures/diff.json")).unwrap();
        let find = |n: &str| changes.iter().find(|c| c.name == n).unwrap();
        assert_eq!(find("containerd").kind, ChangeKind::Added);
        assert_eq!(find("7zip-standalone").kind, ChangeKind::Removed);
        let pk = find("PackageKit-glib");
        assert_eq!(pk.kind, ChangeKind::Downgraded);
        assert_eq!(pk.old.as_deref(), Some("1.4.1-2.fc45"));
        assert_eq!(pk.new.as_deref(), Some("1.4.0-3.fc45"));
        assert_eq!(changes.len(), 614);
        let count = |k| changes.iter().filter(|c| c.kind == k).count();
        // counts taken from rpm-ostree's own text output for the same two commits
        assert_eq!(count(ChangeKind::Downgraded), 221);
        assert_eq!(count(ChangeKind::Removed), 390);
        assert_eq!(count(ChangeKind::Added), 3);
    }
}
