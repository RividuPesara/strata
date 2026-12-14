use std::path::{Path, PathBuf};
use tokio::process::Command;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("another system transaction is in progress")]
    Busy,
    #[error("authentication was cancelled")]
    Cancelled,
    #[error("{0}")]
    Failed(String),
    #[error("could not read command output: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("could not run command: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

fn in_container() -> bool {
    Path::new("/run/.containerenv").exists() || Path::new("/.dockerenv").exists()
}

fn in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

// a distrobox or flatpak build can only see the host's ostree through these escapes
pub fn command(program: &str) -> Command {
    let mut cmd = if in_flatpak() {
        let mut c = Command::new("flatpak-spawn");
        c.args(["--host", program]);
        c
    } else if in_container() {
        let mut c = Command::new("distrobox-host-exec");
        c.arg(program);
        c
    } else {
        Command::new(program)
    };
    cmd.kill_on_drop(true);
    cmd
}

pub fn path(host_path: &str) -> PathBuf {
    if in_container() && !in_flatpak() {
        PathBuf::from("/run/host").join(host_path.trim_start_matches('/'))
    } else {
        PathBuf::from(host_path)
    }
}

pub async fn run(mut cmd: Command) -> Result<String> {
    let out = cmd.output().await?;
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    // pkexec exits 126 when the polkit dialog is dismissed
    if out.status.code() == Some(126) {
        return Err(Error::Cancelled);
    }
    let lower = stderr.to_lowercase();
    if lower.contains("transaction in progress") || lower.contains("locked") {
        return Err(Error::Busy);
    }
    Err(Error::Failed(if stderr.is_empty() {
        format!("exited with {}", out.status)
    } else {
        stderr
    }))
}
