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

## Checks

The PR checks run these on every pull request and every push to `master`.
Run them before pushing:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```
