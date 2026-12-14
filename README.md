<p align="center"><img src="data/icons/hicolor/scalable/apps/io.github.strata.Strata.svg" width="128" alt="Strata logo"></p>

# Strata

A native GTK4 + libadwaita app for Bluefin and other Fedora Atomic systems. It shows your
rpm-ostree deployments, compares packages between any two of them, measures disk usage,
and lets you pin, roll back and delete deployments without the terminal.

Built with Rust, [Relm4](https://relm4.org), zbus and tokio.

## Features

- **Deployments**: booted, staged, pending and rollback deployments with image, digest,
  commit, kernel, build date, layered packages and pin state
- **Compare**: package diff between any two deployments (`rpm-ostree db diff`), grouped into
  upgraded, downgraded, added and removed, with search and filters
- **Storage**: unique and total size per deployment, counted by inode so hardlinked files
  are not double counted, plus repository size and removable space
- **Pin / unpin**: keeps a deployment through updates (`ostree admin pin`)
- **Roll back**: `rpm-ostree rollback` after a typed confirmation, then an offer to restart
- **Delete**: removes one deployment at a time; the running and pinned ones are protected
- **Live refresh**: follows the rpm-ostree daemon on D-Bus and shows a banner while a
  background update is running
- **Light and dark** themes, remembered between launches

The app never runs as root. Reads are unprivileged, changes go through Polkit.

## Install

```sh
cargo build --release
./scripts/install.sh
```

This puts Strata in `~/.local/bin` and adds it to the app grid with its icon.
`./scripts/uninstall.sh` removes it.

## Development

Bluefin's host has no compilers, so development happens in a distrobox:

```sh
distrobox create --name strata-dev --image registry.fedoraproject.org/fedora-toolbox:45
distrobox enter strata-dev -- sudo dnf install -y gtk4-devel libadwaita-devel gcc rust cargo rustfmt clippy

distrobox enter strata-dev -- cargo run
distrobox enter strata-dev -- cargo test
```

Inside a container, Strata reaches the host's rpm-ostree through `distrobox-host-exec`
and reads `/ostree` through `/run/host`, so it shows your real system.

## Architecture

The code follows [Feature-Sliced Design](https://feature-sliced.design). Each layer may only
use the layers below it, and each slice's `mod.rs` is its public API.

```
src/
  app/        window shell, theme, stylesheet, the App component that wires everything
  pages/      deployments, deployment_detail, changes, storage
  widgets/    sidebar, deployments_table, changes_table
  features/   pin_deployment, rollback, delete_deployment, restart, filter_changes
  entities/   deployment, package_change, disk_usage (model, api and ui per entity)
  shared/     api (host commands, D-Bus watch), lib (rpm version compare, formatting), ui (shared widgets)
```

Pages and widgets never import the app layer. They report user intent through small event
enums or callbacks, and `app` turns those into actions.
