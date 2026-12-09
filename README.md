# Kuantum

Kuantum replaces KDE Plasma's brightness widget with one that changes the
real (hardware) brightness of external monitors over DDC/CI, in HDR and SDR,
controls all monitors together or one at a time, and puts the HDR peak and
normal brightness one click away. It is a system-tray widget for Plasma 6
(Wayland) and a small background service written in Rust.

## Building

On Fedora:

```sh
sudo dnf install gcc git pkgconf-pkg-config libddcutil-devel wayland-devel
cargo build
```

Rust comes from [rustup](https://rustup.rs); the version is pinned in
`rust-toolchain.toml`. Run `rustup toolchain install` once in the
repository to install it.

## Running from source

```sh
cargo run
```

The service takes the name `org.hexmode.Kuantum` on the session bus and
logs to stderr. Set `KUANTUM_DEBUG=1` to add debug lines:

```sh
KUANTUM_DEBUG=1 cargo run
```

When the session's D-Bus starts the service, its log goes to the user's
journal:

```sh
journalctl --user -t kuantum
```

Only one copy runs at a time: a second one logs "Kuantum is already
running" and exits.

## Checks

The PR checks run these on every pull request and every push to `master`.
Run them before pushing:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```
