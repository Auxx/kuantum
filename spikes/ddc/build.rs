fn main() {
    // Links libddcutil (3.0.2, libddcutil.so.5); needs libddcutil-devel for ddcutil.pc.
    pkg_config::Config::new()
        .atleast_version("3.0")
        .probe("ddcutil")
        .expect("libddcutil not found: install libddcutil-devel");
}
