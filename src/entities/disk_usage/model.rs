use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeploymentUsage {
    pub total: u64,
    pub unique: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Usage {
    pub deployments: Vec<DeploymentUsage>,
    pub repo: u64,
}

impl Usage {
    pub fn unique_of(&self, indices: &[usize]) -> u64 {
        indices
            .iter()
            .filter_map(|&i| self.deployments.get(i))
            .map(|d| d.unique)
            .sum()
    }
}

pub fn deploy_dir(osname: &str, checksum: &str, serial: u32) -> PathBuf {
    PathBuf::from(format!(
        "/ostree/deploy/{osname}/deploy/{checksum}.{serial}"
    ))
}

// deployments are hardlink farms into the repo, so a file only costs space once per inode
pub fn measure(roots: &[PathBuf], repo: &Path) -> Usage {
    let mut owners: HashMap<(u64, u64), (u64, Vec<usize>)> = HashMap::new();
    for (i, root) in roots.iter().enumerate() {
        walk(root, &mut |dev, ino, bytes| {
            let entry = owners.entry((dev, ino)).or_insert((bytes, Vec::new()));
            if entry.1.last() != Some(&i) {
                entry.1.push(i);
            }
        });
    }
    let mut deployments = vec![DeploymentUsage::default(); roots.len()];
    for (bytes, users) in owners.values() {
        for &u in users {
            deployments[u].total += bytes;
        }
        if let [only] = users[..] {
            deployments[only].unique += bytes;
        }
    }
    let mut repo_total = 0;
    let mut seen = std::collections::HashSet::new();
    walk(repo, &mut |dev, ino, bytes| {
        if seen.insert((dev, ino)) {
            repo_total += bytes;
        }
    });
    Usage {
        deployments,
        repo: repo_total,
    }
}

fn walk(root: &Path, visit: &mut dyn FnMut(u64, u64, u64)) {
    let Ok(root_meta) = std::fs::symlink_metadata(root) else {
        return;
    };
    let dev = root_meta.dev();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.dev() != dev {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                visit(meta.dev(), meta.ino(), meta.blocks() * 512);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn shared_inodes_count_once() {
        let base = std::env::temp_dir().join(format!("strata-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (repo, a, b) = (base.join("repo"), base.join("a"), base.join("b"));
        for d in [&repo, &a, &b] {
            fs::create_dir_all(d).unwrap();
        }
        fs::write(repo.join("shared"), vec![1u8; 8192]).unwrap();
        fs::write(repo.join("only-a"), vec![1u8; 4096]).unwrap();
        fs::hard_link(repo.join("shared"), a.join("shared")).unwrap();
        fs::hard_link(repo.join("shared"), b.join("shared")).unwrap();
        fs::hard_link(repo.join("only-a"), a.join("only-a")).unwrap();

        let usage = measure(&[a, b], &repo);
        let (ua, ub) = (&usage.deployments[0], &usage.deployments[1]);
        assert!(ua.total > ub.total);
        assert_eq!(ua.unique, ua.total - ub.total);
        assert_eq!(ub.unique, 0);
        assert_eq!(usage.repo, ua.total);
        fs::remove_dir_all(&base).unwrap();
    }
}
