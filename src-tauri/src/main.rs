//! Desktop shell: hosts the web build and runs the native engine.
//!
//! One command, `simulate`, takes the same JSON request the WASM bridge takes and
//! returns the same JSON result (`forever_engine::request::run_request`).
//! Progress goes back through a channel as `[fights done, total]`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::ipc::Channel;

/// The engine call shared by the command and its tests: the same request and result as the WASM bridge
/// (`crates/wasm`), an error being the `{"error": ...}` JSON.
fn run(request: &[u8], report: &mut dyn FnMut(u64, u64)) -> Result<String, String> {
    forever_engine::request::run_request(request, report)
        .map_err(|e| serde_json::json!({ "error": e }).to_string())
}

/// Runs one engine request off the UI thread.
#[tauri::command]
async fn simulate(request: String, progress: Channel<(u64, u64)>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        run(request.as_bytes(), &mut |done, total| {
            let _ = progress.send((done, total));
        })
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

#[cfg(test)]
mod tests {
    use super::run;

    /// A `sim` request as the web app builds it: `{command, data, character}`.
    fn example() -> Vec<u8> {
        let root = format!("{}/..", env!("CARGO_MANIFEST_DIR"));
        let read = |p: &str| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(format!("{root}/{p}")).unwrap()).unwrap()
        };
        let mut data = read("data/hunter/class.json");
        data["talents"] = read("data/hunter/talents.json");
        serde_json::json!({
            "command": "sim",
            "data": data,
            "character": read("examples/lone-wolf-hunter.json"),
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn command_matches_the_wasm_bridge_on_an_example() {
        // The WASM bridge calls `run_request` and wraps an error as `{"error"}`; the command must give the same text.
        let request = example();
        let mut last = (0, 0);
        let native = run(&request, &mut |d, t| last = (d, t)).expect("example runs");
        let direct = forever_engine::request::run_request(&request, &mut |_, _| {}).unwrap();
        assert_eq!(native, direct);
        assert!(serde_json::from_str::<serde_json::Value>(&native).is_ok());
        assert_eq!(last.0, last.1, "progress ends complete");
    }

    #[test]
    fn errors_are_error_json() {
        let err = run(b"not json", &mut |_, _| {}).unwrap_err();
        let v: serde_json::Value = serde_json::from_str(&err).unwrap();
        assert!(v["error"].is_string());
    }

    #[test]
    fn versions_agree() {
        let root = format!("{}/..", env!("CARGO_MANIFEST_DIR"));
        let json = |p: &str| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(format!("{root}/{p}")).unwrap()).unwrap()
        };
        let v = env!("CARGO_PKG_VERSION");
        assert_eq!(json("src-tauri/tauri.conf.json")["version"], v);
        assert_eq!(json("web/package.json")["version"], v);
        let engine = std::fs::read_to_string(format!("{root}/Cargo.toml")).unwrap();
        assert!(
            engine.contains(&format!("version = \"{v}\"")),
            "workspace version differs"
        );
    }
}
