//! The JSON files the engine and the web read, rebuilt from the tables.

use super::{DataError, grouped, key, rows};
use rusqlite::Connection;
use serde_json::{Map, Value};
use std::collections::HashMap;

type Row = Map<String, Value>;
type Groups = HashMap<String, Vec<Row>>;

/// One generated file: its path under `data/`, its content, and whether it is written compact.
pub struct File {
    pub path: String,
    pub value: Value,
    pub compact: bool,
}

/// Every generated JSON file, built from the tables.
pub fn export(conn: &Connection) -> Result<Vec<File>, DataError> {
    let procs: HashMap<String, Value> = rows(
        conn,
        "SELECT name, chance_percent, procs_per_minute, normalized, min_damage, max_damage, school, dot_damage,
                dot_seconds, extra_attacks, extra_attack_power, main_hand_only, energy, swings_only, strength,
                attack_power, haste_percent, creature, creature_attack_power, duration, auto_shot, damage_school, damage_kind, status, source FROM proc",
    )?
    .into_iter()
    .map(|p| (text(&p["name"]), Value::Object(p)))
    .collect();
    let mut files = vec![
        file("items.json", items(conn, &procs)?),
        file("buffs.json", buffs(conn, &procs)?),
        file("raids.json", raids(conn)?),
        file("classes.json", classes(conn)?),
        file("races.json", races(conn)?),
        File {
            path: "base-stats.json".into(),
            value: base_stats(conn)?,
            compact: true,
        },
    ];
    let ids: Vec<String> = rows(conn, "SELECT id FROM class ORDER BY position")?
        .iter()
        .map(|r| text(&r["id"]))
        .collect();
    for class in ids {
        files.push(file(
            &format!("{class}/class.json"),
            class_file(conn, &class)?,
        ));
        files.push(file(
            &format!("{class}/talents.json"),
            talents(conn, &class)?,
        ));
    }
    Ok(files)
}

fn file(path: &str, value: Value) -> File {
    File {
        path: path.into(),
        value,
        compact: false,
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// The header fields of a file, in order.
fn meta(conn: &Connection, file: &str) -> Result<Row, DataError> {
    let mut stmt =
        conn.prepare("SELECT key, value FROM file_meta WHERE file = ?1 ORDER BY position")?;
    let pairs = stmt.query_map([file], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut m = Row::new();
    for p in pairs {
        let (k, v) = p?;
        let v = serde_json::from_str(&v)
            .map_err(|e| DataError(vec![format!("file_meta {file}.{k}: {e}")]))?;
        m.insert(k, v);
    }
    Ok(m)
}

/// `keys` of `row` that it has, in that order.
fn pick(row: &Row, keys: &[&str]) -> Row {
    keys.iter()
        .filter_map(|k| row.get(*k).map(|v| (k.to_string(), v.clone())))
        .collect()
}

/// A stat map ({stat: value}) from rows of (stat, value).
fn stats(rows: Option<&Vec<Row>>) -> Value {
    Value::Object(
        rows.into_iter()
            .flatten()
            .map(|r| (text(&r["stat"]), r["value"].clone()))
            .collect(),
    )
}

/// One field of each row, as a list.
fn list(rows: Option<&Vec<Row>>, field: &str) -> Value {
    Value::Array(
        rows.into_iter()
            .flatten()
            .map(|r| r[field].clone())
            .collect(),
    )
}

/// Effect lines as {text, kind, simulated}.
fn effect_list(rows: Option<&Vec<Row>>) -> Value {
    Value::Array(
        rows.into_iter()
            .flatten()
            .map(|r| Value::Object(pick(r, &["text", "kind", "simulated"])))
            .collect(),
    )
}

/// A value with its status: {value, status, source, note}.
fn tagged(value: Value, row: &Row, prefix: &str) -> Value {
    let mut m = Row::new();
    m.insert("value".into(), value);
    for k in ["status", "source", "note"] {
        if let Some(v) = row.get(&format!("{prefix}{k}")) {
            m.insert(k.into(), v.clone());
        }
    }
    Value::Object(m)
}

fn items(conn: &Connection, procs: &HashMap<String, Value>) -> Result<Value, DataError> {
    let item_stats = grouped(
        conn,
        "SELECT item_id, stat, value FROM item_stat ORDER BY item_id, position",
        1,
    )?;
    let weapons = grouped(
        conn,
        "SELECT item_id, min_damage, max_damage, speed, school FROM weapon",
        1,
    )?;
    let effects = grouped(
        conn,
        "SELECT item_id, text, kind, simulated FROM item_effect ORDER BY item_id, position",
        1,
    )?;
    let uses = grouped(
        conn,
        "SELECT item_id, attack_power, strength, agility, crit_percent, haste_percent, duration, cooldown, status, source
         FROM item_use",
        1,
    )?;
    let classes = grouped(
        conn,
        "SELECT item_id, class FROM item_class ORDER BY item_id, position",
        1,
    )?;
    let sources = grouped(
        conn,
        "SELECT item_id, type, boss, dungeon, raid, quest, zone, profession, vendor, faction, note
         FROM item_source ORDER BY item_id, position",
        1,
    )?;
    let mut items = Vec::new();
    for r in rows(
        conn,
        "SELECT i.id, i.name, quality, item_level, required_level, slot, type, icon, forever, status, \"unique\",
                unique_count, unique_category, ammo_dps, ammo_dps_source, proc, s.name AS \"set\", set_id
         FROM item i LEFT JOIN item_set s ON s.id = i.set_id ORDER BY i.id",
    )? {
        let id = text(&r["id"]);
        let mut o = pick(&r, &["id", "name", "quality", "item_level", "required_level", "slot", "type", "icon", "forever", "status"]);
        o.insert("stats".into(), stats(item_stats.get(&id)));
        if let Some(w) = weapons.get(&id) {
            o.insert("weapon".into(), Value::Object(w[0].clone()));
        }
        if effects.contains_key(&id) {
            o.insert("effects".into(), effect_list(effects.get(&id)));
        }
        o.extend(pick(&r, &["unique", "unique_count", "unique_category"]));
        if classes.contains_key(&id) {
            o.insert("classes".into(), list(classes.get(&id), "class"));
        }
        o.extend(pick(&r, &["ammo_dps", "ammo_dps_source"]));
        if let Some(p) = r.get("proc") {
            o.insert("proc".into(), procs[&text(p)].clone());
        }
        if let Some(u) = uses.get(&id) {
            o.insert("use".into(), Value::Object(u[0].clone()));
        }
        o.extend(pick(&r, &["set", "set_id"]));
        o.insert("sources".into(), Value::Array(sources.get(&id).into_iter().flatten().cloned().map(Value::Object).collect()));
        items.push(Value::Object(o));
    }

    let pieces = grouped(
        conn,
        "SELECT set_id, item_id FROM set_item ORDER BY set_id, position",
        1,
    )?;
    let bonus_stats = grouped(
        conn,
        "SELECT set_id, bonus, stat, value FROM set_bonus_stat ORDER BY set_id, bonus, position",
        2,
    )?;
    let bonus_effects = grouped(
        conn,
        "SELECT set_id, bonus, text, kind, simulated FROM set_bonus_effect ORDER BY set_id, bonus, position",
        2,
    )?;
    let bonuses = grouped(
        conn,
        "SELECT set_id, position, pieces, proc FROM set_bonus ORDER BY set_id, position",
        1,
    )?;
    let mut sets = Vec::new();
    for s in rows(conn, "SELECT id, name FROM item_set ORDER BY id")? {
        let id = text(&s["id"]);
        let mut o = s.clone();
        o.insert("items".into(), list(pieces.get(&id), "item_id"));
        let mut bs = Vec::new();
        for b in bonuses.get(&id).into_iter().flatten() {
            let k = key(&[&s["id"], &b["position"]]);
            let mut bo = pick(b, &["pieces"]);
            bo.insert("stats".into(), stats(bonus_stats.get(&k)));
            if bonus_effects.contains_key(&k) {
                bo.insert("effects".into(), effect_list(bonus_effects.get(&k)));
            }
            if let Some(p) = b.get("proc") {
                bo.insert("proc".into(), procs[&text(p)].clone());
            }
            bs.push(Value::Object(bo));
        }
        o.insert("bonuses".into(), Value::Array(bs));
        sets.push(Value::Object(o));
    }

    let slots = grouped(
        conn,
        "SELECT enchant, slot FROM enchant_slot ORDER BY enchant, position",
        1,
    )?;
    let enchant_stats = grouped(
        conn,
        "SELECT enchant, stat, value FROM enchant_stat ORDER BY enchant, position",
        1,
    )?;
    let mut enchants = Vec::new();
    for e in rows(
        conn,
        "SELECT name, item_id, profession, \"group\", skill, forever, status, effect, proc FROM enchant ORDER BY position",
    )? {
        let name = text(&e["name"]);
        let mut o = pick(&e, &["name", "item_id", "profession", "group"]);
        o.insert("slots".into(), list(slots.get(&name), "slot"));
        o.extend(pick(&e, &["skill", "forever", "status"]));
        o.insert("stats".into(), stats(enchant_stats.get(&name)));
        o.extend(pick(&e, &["effect"]));
        if let Some(p) = e.get("proc") {
            o.insert("proc".into(), procs[&text(p)].clone());
        }
        enchants.push(Value::Object(o));
    }

    let mut out = meta(conn, "items.json")?;
    out.insert("items".into(), Value::Array(items));
    out.insert("sets".into(), Value::Array(sets));
    out.insert("enchants".into(), Value::Array(enchants));
    Ok(Value::Object(out))
}

fn buffs(conn: &Connection, procs: &HashMap<String, Value>) -> Result<Value, DataError> {
    let fams = grouped(
        conn,
        "SELECT buff, family FROM buff_for ORDER BY buff, position",
        1,
    )?;
    let buff_stats = grouped(
        conn,
        "SELECT buff, stat, value FROM buff_stat ORDER BY buff, position",
        1,
    )?;
    let kinds = grouped(
        conn,
        "SELECT buff, kind FROM buff_weapon_kind ORDER BY buff, position",
        1,
    )?;
    let ramps = grouped(conn, "SELECT buff, status, source FROM buff_ramp", 1)?;
    let steps = grouped(
        conn,
        "SELECT buff, seconds FROM buff_ramp_step ORDER BY buff, position",
        1,
    )?;
    let mut list_ = Vec::new();
    for b in rows(
        conn,
        "SELECT id, name, \"group\", armor_reduction, weapon_damage, stat_percent, proc, proc_talent, talent, effect, exclusive,
                preset, status, source, note FROM buff ORDER BY position",
    )? {
        let id = text(&b["id"]);
        let mut o = pick(&b, &["id", "name", "group"]);
        o.insert("for".into(), list(fams.get(&id), "family"));
        if buff_stats.contains_key(&id) {
            o.insert("stats".into(), stats(buff_stats.get(&id)));
        }
        o.extend(pick(&b, &["armor_reduction"]));
        if let Some(r) = ramps.get(&id) {
            let mut ro = Row::new();
            ro.insert("seconds".into(), list(steps.get(&id), "seconds"));
            ro.extend(r[0].clone());
            o.insert("ramp".into(), Value::Object(ro));
        }
        o.extend(pick(&b, &["weapon_damage"]));
        if kinds.contains_key(&id) {
            o.insert("weapon_kinds".into(), list(kinds.get(&id), "kind"));
        }
        o.extend(pick(&b, &["stat_percent"]));
        if let Some(p) = b.get("proc") {
            o.insert("proc".into(), procs[&text(p)].clone());
        }
        o.extend(pick(&b, &["proc_talent", "talent", "effect", "exclusive", "preset", "status", "source", "note"]));
        list_.push(Value::Object(o));
    }
    let mut out = meta(conn, "buffs.json")?;
    out.insert("buffs".into(), Value::Array(list_));
    Ok(Value::Object(out))
}

/// A measured health or kill time after the boss's later health changes: both scale with the
/// health, the kill time under the assumption that the raid's damage stays the same.
fn after_health_changes(mut tagged: Value, row: &Row, changes: &[Row]) -> Value {
    let Some(measured) = row.get("measured").map(text) else {
        return tagged;
    };
    // A value measured on a change's day was measured before it.
    let later: Vec<&Row> = changes
        .iter()
        .filter(|c| text(&c["date"]) >= measured)
        .collect();
    let (Some(value), false) = (row["value"].as_f64(), later.is_empty()) else {
        return tagged;
    };
    let factor: f64 = later
        .iter()
        .map(|c| 1.0 + c["percent"].as_f64().unwrap_or(0.0) / 100.0)
        .product();
    let list: Vec<String> = later
        .iter()
        .map(|c| format!("{}% on {}", c["percent"], text(&c["date"])))
        .collect();
    let how = if text(&row["key"]) == "health" {
        if tagged["status"] == "verified" {
            tagged["status"] = "sourced".into();
        }
        ""
    } else {
        tagged["status"] = "placeholder".into();
        " at the same raid damage"
    };
    let note = row.get("note").map(text).unwrap_or_default();
    tagged["value"] = Value::from((value * factor).round() as i64);
    tagged["note"] = format!(
        "Estimate: {} measured by {measured}, then boss health {}{how}. {note}",
        row["value"],
        list.join(", ")
    )
    .into();
    tagged
}

fn raids(conn: &Connection) -> Result<Value, DataError> {
    let targets = grouped(
        conn,
        "SELECT boss_id, name, npc_id, creature_type, role, level, armor, health, status, source, note FROM boss_target ORDER BY boss_id, position",
        1,
    )?;
    let values = grouped(
        conn,
        "SELECT boss_id, key, value, status, source, note, measured FROM boss_value ORDER BY boss_id, position",
        1,
    )?;
    let changes = grouped(
        conn,
        "SELECT boss_id, date, percent FROM boss_health_change ORDER BY boss_id, date",
        1,
    )?;
    let windows = grouped(
        conn,
        "SELECT boss_id, start, repeat_seconds, length_seconds, kind, affected, count, cleave, add_status, add_source,
         target, haste_percent, mana_regen_percent FROM boss_window ORDER BY boss_id, position",
        1,
    )?;
    let adds = grouped(
        conn,
        "SELECT boss_id, phase, count, cleave, start, repeat_seconds, length_seconds FROM boss_add ORDER BY boss_id, position",
        1,
    )?;
    let bosses = grouped(
        conn,
        "SELECT raid_id, id, name, ready FROM boss ORDER BY position",
        1,
    )?;
    let mut raids = Vec::new();
    for r in rows(conn, "SELECT id, name, players FROM raid ORDER BY position")? {
        let mut o = r.clone();
        let mut bs = Vec::new();
        for b in bosses.get(&text(&r["id"])).into_iter().flatten() {
            let id = text(&b["id"]);
            let mut bo = b.clone();
            for v in values.get(&id).into_iter().flatten() {
                let k = text(&v["key"]);
                let value = match k.as_str() {
                    "mechanics" => Value::Array(
                        windows
                            .get(&id)
                            .into_iter()
                            .flatten()
                            .cloned()
                            .map(Value::Object)
                            .collect(),
                    ),
                    "adds" => Value::Array(
                        adds.get(&id)
                            .into_iter()
                            .flatten()
                            .cloned()
                            .map(Value::Object)
                            .collect(),
                    ),
                    _ => v["value"].clone(),
                };
                let after = changes.get(&id).map_or(&[][..], Vec::as_slice);
                bo.insert(k, after_health_changes(tagged(value, v, ""), v, after));
            }
            // A target with no known NPC keeps its id and creature type as null.
            let ts = targets.get(&id).into_iter().flatten().map(|t| {
                let mut o = pick(t, &["name"]);
                for k in ["npc_id", "creature_type"] {
                    o.insert(k.into(), t.get(k).cloned().unwrap_or(Value::Null));
                }
                o.extend(pick(
                    t,
                    &[
                        "role", "level", "armor", "health", "status", "source", "note",
                    ],
                ));
                Value::Object(o)
            });
            bo.insert("targets".into(), Value::Array(ts.collect()));
            bs.push(Value::Object(bo));
        }
        o.insert("bosses".into(), Value::Array(bs));
        raids.push(Value::Object(o));
    }
    let access = grouped(
        conn,
        "SELECT kind, family, access FROM mechanic_access ORDER BY kind, position",
        1,
    )?;
    let mut by_kind = Row::new();
    for k in rows(conn, "SELECT id FROM mechanic_kind ORDER BY position")? {
        let id = text(&k["id"]);
        let fams = access
            .get(&id)
            .into_iter()
            .flatten()
            .map(|a| (text(&a["family"]), a["access"].clone()))
            .collect();
        by_kind.insert(id, Value::Object(fams));
    }
    let mut out = meta(conn, "raids.json")?;
    let access_meta = out
        .shift_remove("mechanic_access")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    out.insert("raids".into(), Value::Array(raids));
    let mut ma = Row::new();
    ma.insert("value".into(), Value::Object(by_kind));
    ma.extend(access_meta);
    out.insert("mechanic_access".into(), Value::Object(ma));
    Ok(Value::Object(out))
}

fn classes(conn: &Connection) -> Result<Value, DataError> {
    let armor = grouped(
        conn,
        "SELECT class, armor_type, level FROM class_armor ORDER BY class, position",
        1,
    )?;
    let weapons = grouped(
        conn,
        "SELECT class, list, weapon_type FROM class_weapon ORDER BY class, list, position",
        1,
    )?;
    let mut list_ = Vec::new();
    for c in rows(
        conn,
        "SELECT id, name, ready, proficiency_status, proficiency_note, dual_wield_level, ranged_weapons_note
         FROM class ORDER BY position",
    )? {
        let id = text(&c["id"]);
        let mut p = Row::new();
        p.insert("status".into(), c["proficiency_status"].clone());
        p.insert("note".into(), c["proficiency_note"].clone());
        p.insert(
            "armor".into(),
            Value::Object(armor.get(&id).into_iter().flatten().map(|a| (text(&a["armor_type"]), a["level"].clone())).collect()),
        );
        for lst in ["weapons", "ranged_weapons"] {
            let w: Vec<Value> = weapons
                .get(&id)
                .into_iter()
                .flatten()
                .filter(|w| w["list"] == lst)
                .map(|w| w["weapon_type"].clone())
                .collect();
            if lst == "weapons" || !w.is_empty() {
                p.insert(lst.into(), Value::Array(w));
            }
        }
        p.extend(pick(&c, &["ranged_weapons_note", "dual_wield_level"]));
        let mut o = pick(&c, &["id", "name", "ready"]);
        o.insert("proficiency".into(), Value::Object(p));
        list_.push(Value::Object(o));
    }
    let mut out = Row::new();
    out.insert("classes".into(), Value::Array(list_));
    Ok(Value::Object(out))
}

fn racials(conn: &Connection) -> Result<Groups, DataError> {
    grouped(
        conn,
        "SELECT race, stat, value FROM race_racial ORDER BY race, position",
        1,
    )
}

fn races(conn: &Connection) -> Result<Value, DataError> {
    let racials = racials(conn)?;
    let classes = grouped(
        conn,
        "SELECT race, class FROM class_race ORDER BY race, position_in_race",
        1,
    )?;
    let mut list_ = Vec::new();
    for r in rows(
        conn,
        "SELECT id, name, faction, status, source, note FROM race ORDER BY position",
    )? {
        let id = text(&r["id"]);
        let mut o = pick(&r, &["id", "name", "faction"]);
        o.insert("classes".into(), list(classes.get(&id), "class"));
        o.insert("racials".into(), stats(racials.get(&id)));
        o.extend(pick(&r, &["status", "source", "note"]));
        list_.push(Value::Object(o));
    }
    let mut out = meta(conn, "races.json")?;
    out.insert("races".into(), Value::Array(list_));
    Ok(Value::Object(out))
}

const BASE_COLUMNS: &str = "strength, agility, stamina, intellect, spirit, base_health, base_mana";

/// Base stats per level of a race and class pair, as rows of BASE_COLUMNS.
fn levels(conn: &Connection) -> Result<Groups, DataError> {
    grouped(
        conn,
        &format!("SELECT class, race, {BASE_COLUMNS} FROM base_stats ORDER BY class, race, level"),
        2,
    )
}

fn level_rows(rows: Option<&Vec<Row>>) -> Value {
    Value::Array(
        rows.into_iter()
            .flatten()
            .map(|r| Value::Array(r.values().cloned().collect()))
            .collect(),
    )
}

fn base_stats(conn: &Connection) -> Result<Value, DataError> {
    let levels = levels(conn)?;
    // Pairs whose base stats are Classic server data; stand-ins (placeholder) stay out.
    let pairs = grouped(
        conn,
        "SELECT cr.race, cr.class FROM class_race cr JOIN race r ON r.id = cr.race JOIN class c ON c.id = cr.class
         WHERE cr.status <> 'placeholder' ORDER BY r.position, c.position",
        1,
    )?;
    let mut stats = Row::new();
    for r in rows(conn, "SELECT id FROM race ORDER BY position")? {
        let race = text(&r["id"]);
        let Some(classes) = pairs.get(&race) else {
            continue;
        };
        let by: Row = classes
            .iter()
            .map(|c| {
                (
                    text(&c["class"]),
                    level_rows(levels.get(&key(&[&c["class"], &r["id"]]))),
                )
            })
            .collect();
        stats.insert(race, Value::Object(by));
    }
    let mut out = meta(conn, "base-stats.json")?;
    out.insert("stats".into(), Value::Object(stats));
    Ok(Value::Object(out))
}

fn class_file(conn: &Connection, class: &str) -> Result<Value, DataError> {
    let q = |sql: &str| sql.replace("?class", &format!("'{}'", class.replace('\'', "''")));
    let mut out = Row::new();
    let c = &rows(
        conn,
        &q("SELECT id, game_build FROM class WHERE id = ?class"),
    )?[0];
    out.insert("class".into(), c["id"].clone());
    out.insert("game_build".into(), c["game_build"].clone());
    for a in rows(
        conn,
        &q(
            "SELECT kind, icon, name, ranged, dual_wield, uses_ammo, damage_school, damage_kind FROM class_attack WHERE class = ?class ORDER BY kind",
        ),
    )? {
        out.insert(
            text(&a["kind"]),
            Value::Object(pick(
                &a,
                &[
                    "icon",
                    "name",
                    "ranged",
                    "dual_wield",
                    "uses_ammo",
                    "damage_school",
                    "damage_kind",
                ],
            )),
        );
    }
    let mut values = Row::new();
    for v in rows(
        conn,
        &q(
            "SELECT key, value, status, source, note FROM class_value WHERE class = ?class ORDER BY position",
        ),
    )? {
        values.insert(text(&v["key"]), tagged(v["value"].clone(), &v, ""));
    }
    out.insert("values".into(), Value::Object(values));
    let ranks = grouped(
        conn,
        &q("SELECT ability, level, rank, mana_cost, flat_damage, dot_total_damage, energy_gain, haste_percent, extra
            FROM ability_rank WHERE class = ?class ORDER BY ability, position"),
        1,
    )?;
    let mut abilities = Row::new();
    for a in rows(
        conn,
        &q("SELECT id, status, source, note, icon, talent, energy_cost, mana_cost, cast_time, cooldown, cooldown_group,
                   on_gcd, can_crit, armor_applies, combo_points, finisher, damage_school, damage_kind, extra
            FROM ability WHERE class = ?class ORDER BY position"),
    )? {
        let id = text(&a["id"]);
        let mut v: Row = a.iter().filter(|(k, _)| !["id", "status", "source", "note"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        if let Some(r) = ranks.get(&id) {
            v.insert("ranks".into(), Value::Array(r.iter().cloned().map(Value::Object).collect()));
        }
        abilities.insert(id, tagged(Value::Object(v), &a, ""));
    }
    out.insert("abilities".into(), Value::Object(abilities));
    let mut labels = Row::new();
    for l in rows(
        conn,
        &q(
            "SELECT name, damage_school, damage_kind FROM damage_source WHERE class = ?class ORDER BY name",
        ),
    )? {
        labels.insert(
            text(&l["name"]),
            Value::Object(pick(&l, &["damage_school", "damage_kind"])),
        );
    }
    if !labels.is_empty() {
        out.insert("damage_sources".into(), Value::Object(labels));
    }
    let racials = racials(conn)?;
    let levels = levels(conn)?;
    let mut races = Row::new();
    for r in rows(
        conn,
        &q("SELECT race, status, source, note FROM class_race WHERE class = ?class AND position_in_class IS NOT NULL
            ORDER BY position_in_class"),
    )? {
        let race = text(&r["race"]);
        let mut o = Row::new();
        o.insert("racials".into(), stats(racials.get(&race)));
        o.extend(pick(&r, &["status", "source", "note"]));
        o.insert("levels".into(), level_rows(levels.get(&key(&[&Value::String(class.into()), &r["race"]]))));
        races.insert(race, Value::Object(o));
    }
    out.insert("races".into(), Value::Object(races));
    Ok(Value::Object(out))
}

fn talents(conn: &Connection, class: &str) -> Result<Value, DataError> {
    let q = |sql: &str| sql.replace("?class", &format!("'{}'", class.replace('\'', "''")));
    let texts = grouped(
        conn,
        &q(
            "SELECT talent, rank, text FROM talent_rank_text WHERE class = ?class ORDER BY talent, rank",
        ),
        1,
    )?;
    let effects = grouped(
        conn,
        &q(
            "SELECT talent, kind, per_rank, extra FROM talent_effect WHERE class = ?class ORDER BY talent, position",
        ),
        1,
    )?;
    let mut list_ = Vec::new();
    for t in rows(
        conn,
        &q("SELECT id, name, tree, tier, col, requires, icon, max_rank, status, evidence, sim_note,
                   effects_status, effects_source, effects_note
            FROM talent WHERE class = ?class ORDER BY position"),
    )? {
        let id = text(&t["id"]);
        let mut o = pick(&t, &["id", "name", "tree", "tier", "col"]);
        o.insert("requires".into(), t.get("requires").cloned().unwrap_or(Value::Null));
        o.extend(pick(&t, &["icon", "max_rank"]));
        o.insert(
            "rank_texts".into(),
            Value::Object(texts.get(&id).into_iter().flatten().map(|r| (text(&r["rank"]), r["text"].clone())).collect()),
        );
        o.extend(pick(&t, &["status", "evidence", "sim_note"]));
        if t.contains_key("effects_status") {
            let e = Value::Array(effects.get(&id).into_iter().flatten().cloned().map(Value::Object).collect());
            o.insert("effects".into(), tagged(e, &t, "effects_"));
        }
        list_.push(Value::Object(o));
    }
    let mut out = meta(conn, &format!("{class}/talents.json"))?;
    out.insert("talents".into(), Value::Array(list_));
    Ok(Value::Object(out))
}
