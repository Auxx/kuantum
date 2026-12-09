//! Links libddcutil (3.0 or later) through pkg-config; needs
//! `libddcutil-devel` on Fedora.

fn main() {
    if let Err(err) = pkg_config::Config::new().atleast_version("3.0").probe("ddcutil") {
        panic!("libddcutil 3.0 or later not found (on Fedora: sudo dnf install libddcutil-devel): {err}");
    }
}
