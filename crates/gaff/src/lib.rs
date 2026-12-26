pub mod code_language;
pub mod discovery;
pub(crate) mod document_link;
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
    #[test]
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn the_window_keeps_its_native_popup_menus() {
        assert!(
            rune::popup_menu_supported(),
            "rune is built without its desktop shell, so right-click row menus open nothing"
        );
    }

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
