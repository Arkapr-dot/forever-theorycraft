//! WebAssembly bridge: JSON in, JSON out, no extra tooling.
//!
//! JS calls `alloc`, writes a UTF-8 request into that memory, calls `run`,
//! then reads `output_len` bytes from `output_ptr`.

use forever_engine::{
    Character, ClassData, ItemDb, apply_gear, derive_stats, optimize_rotation_with_progress,
    simulate_with_progress, stat_weights_with_progress,
};
use serde::Deserialize;
use std::cell::RefCell;

thread_local! {
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

// Supplied by the page's worker: fights done so far and the total of this request.
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn progress(done: f64, total: f64);
}

fn report(done: u64, total: u64) {
    // SAFETY: the worker always provides `env.progress`; it only reads two numbers.
    unsafe { progress(done as f64, total as f64) }
}

#[derive(Deserialize)]
struct Request {
    command: String,
    data: ClassData,
    character: Character,
    /// The items, sets and enchants the character wears (a subset of `data/items.json`).
    #[serde(default)]
    items: Option<ItemDb>,
}

fn handle(input: &[u8]) -> Result<String, String> {
    let req: Request =
        serde_json::from_slice(input).map_err(|e| format!("invalid request: {e}"))?;
    let (character, gear) = if req.character.gear.is_empty() && req.character.enchants.is_empty() {
        (req.character, None)
    } else {
        let db = req.items.unwrap_or_default();
        let (c, g) = apply_gear(&req.data, &req.character, &db)?;
        (c, Some(g))
    };
    let req = Request {
        character,
        items: None,
        ..req
    };
    let json = match req.command.as_str() {
        "stats" => {
            let mut v = serde_json::to_value(derive_stats(&req.data, &req.character)?)
                .map_err(|e| e.to_string())?;
            if let Some(g) = gear {
                v["gear"] = serde_json::to_value(g).map_err(|e| e.to_string())?;
            }
            serde_json::to_string(&v)
        }
        "sim" => serde_json::to_string(&simulate_with_progress(
            &req.data,
            &req.character,
            &mut report,
        )?),
        "weights" => serde_json::to_string(&stat_weights_with_progress(
            &req.data,
            &req.character,
            &mut report,
        )?),
        "rotation" => serde_json::to_string(&optimize_rotation_with_progress(
            &req.data,
            &req.character,
            &mut report,
        )?),
        other => return Err(format!("unknown command: {other}")),
    };
    json.map_err(|e| e.to_string())
}

/// Reserves `len` bytes for the request.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Runs the request; returns 0 on success, 1 on error. The output holds the
/// result JSON or `{"error": "..."}`.
///
/// # Safety
/// `ptr` must come from `alloc(len)` and hold `len` initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(ptr: *mut u8, len: usize) -> u32 {
    let input = unsafe { Vec::from_raw_parts(ptr, len, len) };
    let (code, text) = match handle(&input) {
        Ok(s) => (0, s),
        Err(e) => (1, serde_json::json!({ "error": e }).to_string()),
    };
    OUTPUT.with(|o| *o.borrow_mut() = text.into_bytes());
    code
}

#[unsafe(no_mangle)]
pub extern "C" fn output_ptr() -> *const u8 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn output_len() -> usize {
    OUTPUT.with(|o| o.borrow().len())
}
