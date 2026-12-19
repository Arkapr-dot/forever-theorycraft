//! Desktop shell: hosts the web build and runs the native engine.
//!
//! One command, `simulate`, takes the same JSON request the WASM bridge takes and
//! returns the same JSON result (`forever_engine::request::run_request`).
//! Progress goes back through a channel as `[fights done, total]`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::ipc::Channel;

/// Runs one engine request off the UI thread. An error is the `{"error": ...}` JSON, as in WASM.
#[tauri::command]
async fn simulate(request: String, progress: Channel<(u64, u64)>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        forever_engine::request::run_request(request.as_bytes(), &mut |done, total| {
            let _ = progress.send((done, total));
        })
        .map_err(|e| serde_json::json!({ "error": e }).to_string())
    })
    .await
    .map_err(|e| serde_json::json!({ "error": e.to_string() }).to_string())?
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![simulate])
        .run(tauri::generate_context!())
        .expect("error while running the desktop app");
}
