//! One JSON request in, one JSON result out: the contract the WASM bridge and the desktop app share.

use crate::{
    BuffDb, Character, ClassData, ItemDb, apply_buffs, apply_gear, derive_stats,
    optimize_rotation_with_progress, simulate_with_progress, stat_weights_with_progress,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Request {
    command: String,
    data: ClassData,
    character: Character,
    /// The items, sets and enchants the character wears (a subset of `data/items.json`).
    #[serde(default)]
    items: Option<ItemDb>,
    /// The buffs the character lists (a subset of `data/buffs.json`).
    #[serde(default)]
    buffs: Option<BuffDb>,
}

/// Runs one JSON request (`{command, data, character, items?, buffs?}`) and returns the result JSON.
/// Shared by the WASM bridge and the desktop app, so both give the same output.
pub fn run_request(input: &[u8], report: &mut dyn FnMut(u64, u64)) -> Result<String, String> {
    let req: Request =
        serde_json::from_slice(input).map_err(|e| format!("invalid request: {e}"))?;
    let (character, gear) = if req.character.gear.is_empty() && req.character.enchants.is_empty() {
        (req.character, None)
    } else {
        let db = req.items.unwrap_or_default();
        let (c, g) = apply_gear(&req.data, &req.character, &db)?;
        (c, Some(g))
    };
    let (character, buffs) = if character.buffs.is_empty() {
        (character, None)
    } else {
        let db = req.buffs.unwrap_or_default();
        let (c, b) = apply_buffs(&req.data, &character, &db)?;
        (c, Some(b))
    };
    let req = Request {
        character,
        items: None,
        buffs: None,
        ..req
    };
    let value = |r: Result<serde_json::Value, serde_json::Error>| r.map_err(|e| e.to_string());
    let mut v = match req.command.as_str() {
        "stats" => {
            let mut v = value(serde_json::to_value(derive_stats(
                &req.data,
                &req.character,
            )?))?;
            if let Some(g) = gear {
                v["gear"] = value(serde_json::to_value(g))?;
            }
            v
        }
        "sim" => value(serde_json::to_value(simulate_with_progress(
            &req.data,
            &req.character,
            report,
        )?))?,
        "weights" => value(serde_json::to_value(stat_weights_with_progress(
            &req.data,
            &req.character,
            report,
        )?))?,
        "rotation" => value(serde_json::to_value(optimize_rotation_with_progress(
            &req.data,
            &req.character,
            report,
        )?))?,
        other => return Err(format!("unknown command: {other}")),
    };
    if let Some(b) = buffs {
        if let Some(gaps) = v.get_mut("gaps").and_then(|g| g.as_array_mut()) {
            for g in &b.gaps {
                gaps.push(value(serde_json::to_value(g))?);
            }
        }
        v["raid_buffs"] = value(serde_json::to_value(b))?;
    }
    serde_json::to_string(&v).map_err(|e| e.to_string())
}
