use crate::entities::package_change::{ChangeKind, PackageChange};

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub query: String,
    pub kind: Option<ChangeKind>,
}

impl Filter {
    pub fn matches(&self, c: &PackageChange) -> bool {
        self.kind.is_none_or(|k| k == c.kind)
            && (self.query.is_empty() || c.name.to_lowercase().contains(&self.query.to_lowercase()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(name: &str, kind: ChangeKind) -> PackageChange {
        PackageChange {
            name: name.into(),
            kind,
            old: None,
            new: None,
        }
    }

    #[test]
    fn query_and_kind_combine() {
        let f = Filter {
            query: "KERN".into(),
            kind: Some(ChangeKind::Upgraded),
        };
        assert!(f.matches(&change("kernel-core", ChangeKind::Upgraded)));
        assert!(!f.matches(&change("kernel-core", ChangeKind::Removed)));
        assert!(!f.matches(&change("glibc", ChangeKind::Upgraded)));
        assert!(Filter::default().matches(&change("glibc", ChangeKind::Added)));
    }
}
