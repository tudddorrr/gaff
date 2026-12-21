pub mod discovery;
pub mod drag;
pub mod headless;
pub mod http;
pub mod icons;
pub mod ids;
pub mod keys;
pub mod scenes;
pub mod screen;
pub mod startup;
pub mod state;
pub mod sync;
pub mod text;
pub mod theme;
pub mod tree;
pub mod ui;

#[cfg(test)]
mod tests {
    // CI runs `cargo test` on a runner with two cores, and debug info there took the client job
    // from 3 minutes to 28.
    #[test]
    fn the_test_profile_carries_no_debug_info() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("the manifest");
        let table = manifest
            .split("[profile.test]")
            .nth(1)
            .expect("[profile.test] in the manifest")
            .split("\n[")
            .next()
            .unwrap_or_default();

        assert!(
            table.contains("debug = 0"),
            "the test profile sets no debug = 0, so every crate compiles with debug info and CI takes 25 minutes"
        );
    }
}
