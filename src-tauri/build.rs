fn main() {
    // Only the `simulate` command exists; the capability grants exactly `allow-simulate`.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["simulate"])),
    )
    .expect("failed to run tauri-build");
}
