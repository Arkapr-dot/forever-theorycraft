"""Split the game data JSON files into the relational tables of data/db.

The tables (one JSON Lines file each, described by data/db/schema.sql) are the source of
truth; `cargo run -p forever-data -- export` writes the JSON files the engine and the web
read from them. The import scripts call the split_* functions here to write their tables.

    python3 scripts/db_tables.py            # split every data file into data/db (one-time migration)
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
DB = DATA / "db"
CLASSES = ["warrior", "paladin", "hunter", "rogue", "priest", "shaman", "mage", "warlock", "druid"]

# Registry ids for the free-text `source` of a value: the first matching prefix names the source.
SOURCE_PREFIXES = [
    ("fc-raids-adds", "fc-raids-adds"),
    ("fc-site", "fc-site"),
    ("foreverchanges.pro", "fc-site"),
    ("https://foreverchanges.pro", "fc-site"),
    ("cmangos-onyxia", "cmangos-onyxia"),
    ("cmangos", "cmangos"),
    ("forever-raids", "forever-raids"),
    ("fh-wiki", "fh-wiki"),
    ("PullPlan", "pullplan"),
    ("https://pullplan.net", "pullplan"),
    ("https://www.wowhead.com", "wowhead"),
    ("onyxia-model", "onyxia-model"),
    ("wcl-log", "wcl-log"),
    ("combat-log-hyjal", "combat-log-hyjal"),
    ("mobalytics-nythus", "mobalytics-nythus"),
    ("user", "user"),
    ("gamerguides", "gamerguides"),
    ("wowgg", "wowgg"),
    ("https://zephras.com", "zephras"),
    ("in-game", "user"),
    ("in game", "user"),
    ("data/", "project-data"),
    ("Classic", "classic"),
    ("classic", "classic"),
]


def source_id(text):
    if not isinstance(text, str):
        return None
    for prefix, sid in SOURCE_PREFIXES:
        if text.startswith(prefix):
            return sid
    return None


def tagged(row, t, prefix=""):
    """Copy the status, source and note of a tagged value into `row`."""
    for k in ("status", "source", "note"):
        if k in t:
            row[prefix + k] = t[k]
    if "source" in t and source_id(t["source"]):
        row[prefix + "source_id"] = source_id(t["source"])
    return row


PROBLEMS = []


def only(d, allowed, where):
    """Report keys the tables have no column for, so no value is lost silently."""
    extra = set(d) - set(allowed)
    if extra:
        PROBLEMS.append(f"{where}: unknown keys {sorted(extra)}")


def meta(tables, file, d, keys):
    for i, k in enumerate(keys):
        if k in d:
            tables.setdefault("file_meta", []).append({"file": file, "key": k, "position": i, "value": d[k]})


def stat_rows(tables, table, key, stats, stat_ids):
    for i, (s, v) in enumerate(stats.items()):
        stat_ids.add(s)
        tables.setdefault(table, []).append({**key, "stat": s, "value": v, "position": i})


# ---------------------------------------------------------------- items, sets, enchants, procs

def add_proc(tables, p):
    row = {k: v for k, v in p.items()}
    if source_id(p.get("source")):
        row["source_id"] = source_id(p["source"])
    old = next((r for r in tables.setdefault("proc", []) if r["name"] == p["name"]), None)
    if old and old != row:
        raise SystemExit(f"proc {p['name']} differs between its uses")
    if not old:
        tables["proc"].append(row)
    return p["name"]


ITEM_KEYS = ["id", "name", "quality", "item_level", "required_level", "slot", "type", "icon", "forever", "status",
             "stats", "set", "set_id", "weapon", "effects", "unique", "unique_count", "unique_category", "classes",
             "ammo_dps", "ammo_dps_source", "proc", "use", "sources"]


def split_items(d, tables, stat_ids):
    meta(tables, "items.json", d, ["source", "build", "note"])
    for it in d["items"]:
        only(it, ITEM_KEYS, f"item {it['id']}")
        row = {k: it[k] for k in ("id", "name", "quality", "item_level", "required_level", "slot", "type", "icon",
                                   "forever", "status", "set_id", "unique", "unique_count", "unique_category",
                                   "ammo_dps", "ammo_dps_source") if k in it}
        if "proc" in it:
            row["proc"] = add_proc(tables, it["proc"])
        tables.setdefault("item", []).append(row)
        stat_rows(tables, "item_stat", {"item_id": it["id"]}, it["stats"], stat_ids)
        if "weapon" in it:
            only(it["weapon"], ["min_damage", "max_damage", "speed", "school"], f"weapon {it['id']}")
            tables.setdefault("weapon", []).append({"item_id": it["id"], **it["weapon"]})
        for i, e in enumerate(it.get("effects", [])):
            only(e, ["text", "kind", "simulated"], f"item {it['id']} effect")
            tables.setdefault("item_effect", []).append({"item_id": it["id"], "position": i, **e})
        if "use" in it:
            only(it["use"], ["attack_power", "strength", "agility", "crit_percent", "haste_percent", "duration", "cooldown",
                             "status", "source"],
                 f"item {it['id']} use")
            row_use = {"item_id": it["id"], **it["use"]}
            if source_id(it["use"]["source"]):
                row_use["source_id"] = source_id(it["use"]["source"])
            tables.setdefault("item_use", []).append(row_use)
        for i, c in enumerate(it.get("classes", [])):
            tables.setdefault("item_class", []).append({"item_id": it["id"], "class": c, "position": i})
        for i, s in enumerate(it["sources"]):
            only(s, ["type", "boss", "dungeon", "quest", "zone", "profession", "vendor", "raid", "faction", "note"], "source")
            tables.setdefault("item_source", []).append({"item_id": it["id"], "position": i, **s})
    for s in d["sets"]:
        only(s, ["id", "name", "items", "bonuses"], f"set {s['id']}")
        tables.setdefault("item_set", []).append({"id": s["id"], "name": s["name"]})
        for i, item in enumerate(s["items"]):
            tables.setdefault("set_item", []).append({"set_id": s["id"], "item_id": item, "position": i})
        for n, b in enumerate(s["bonuses"]):
            only(b, ["pieces", "stats", "effects", "proc"], f"set {s['id']} bonus")
            row = {"set_id": s["id"], "position": n, "pieces": b["pieces"]}
            if "proc" in b:
                row["proc"] = add_proc(tables, b["proc"])
            if "effects" in b and not b["effects"]:
                raise SystemExit("empty set bonus effects")
            tables.setdefault("set_bonus", []).append(row)
            stat_rows(tables, "set_bonus_stat", {"set_id": s["id"], "bonus": n}, b["stats"], stat_ids)
            for i, e in enumerate(b.get("effects", [])):
                only(e, ["text", "kind", "simulated"], f"set {s['id']} effect")
                tables.setdefault("set_bonus_effect", []).append({"set_id": s["id"], "bonus": n, "position": i, **e})
    for n, e in enumerate(d["enchants"]):
        only(e, ["name", "item_id", "profession", "group", "slots", "skill", "forever", "status", "stats", "effect", "proc"], e["name"])
        row = {k: e[k] for k in ("name", "item_id", "profession", "group", "skill", "forever", "status", "effect") if k in e}
        row["position"] = n
        if "proc" in e:
            row["proc"] = add_proc(tables, e["proc"])
        tables.setdefault("enchant", []).append(row)
        for i, s in enumerate(e["slots"]):
            tables.setdefault("enchant_slot", []).append({"enchant": e["name"], "slot": s, "position": i})
        stat_rows(tables, "enchant_stat", {"enchant": e["name"]}, e["stats"], stat_ids)


# ---------------------------------------------------------------- buffs

def split_buffs(d, tables, stat_ids):
    meta(tables, "buffs.json", d, ["note"])
    for n, b in enumerate(d["buffs"]):
        only(b, ["id", "name", "group", "for", "stats", "preset", "status", "source", "note", "exclusive", "armor_reduction",
                 "ramp", "weapon_damage", "weapon_kinds", "stat_percent", "proc", "talent", "effect"], b["id"])
        row = {k: b[k] for k in ("id", "name", "group", "preset", "exclusive", "armor_reduction", "weapon_damage",
                                  "stat_percent", "talent", "effect") if k in b}
        tagged(row, b)
        row["position"] = n
        if "proc" in b:
            row["proc"] = add_proc(tables, b["proc"])
        tables.setdefault("buff", []).append(row)
        for i, f in enumerate(b["for"]):
            tables.setdefault("buff_for", []).append({"buff": b["id"], "family": f, "position": i})
        if "stats" in b:
            if not b["stats"]:
                raise SystemExit(f"{b['id']}: empty stats")
            stat_rows(tables, "buff_stat", {"buff": b["id"]}, b["stats"], stat_ids)
        for i, k in enumerate(b.get("weapon_kinds", [])):
            tables.setdefault("buff_weapon_kind", []).append({"buff": b["id"], "kind": k, "position": i})
        if "ramp" in b:
            r = b["ramp"]
            only(r, ["seconds", "status", "source"], "ramp")
            tables.setdefault("buff_ramp", []).append(tagged({"buff": b["id"]}, r))
            for i, s in enumerate(r["seconds"]):
                tables.setdefault("buff_ramp_step", []).append({"buff": b["id"], "position": i, "seconds": s})


# ---------------------------------------------------------------- raids and bosses

def split_raids(d, tables):
    meta(tables, "raids.json", d, ["note", "source"])
    ma = d["mechanic_access"]
    tables.setdefault("file_meta", []).append({"file": "raids.json", "key": "mechanic_access", "position": 2,
                                                "value": {k: v for k, v in ma.items() if k != "value"}})
    for i, (kind, fams) in enumerate(ma["value"].items()):
        tables.setdefault("mechanic_kind", []).append({"id": kind, "position": i})
        for j, (fam, access) in enumerate(fams.items()):
            tables.setdefault("mechanic_access", []).append({"kind": kind, "family": fam, "access": access, "position": j})
    pos = 0
    for n, r in enumerate(d["raids"]):
        only(r, ["id", "name", "players", "bosses"], r["id"])
        tables.setdefault("raid", []).append({"id": r["id"], "name": r["name"], "players": r["players"], "position": n})
        for b in r["bosses"]:
            tables.setdefault("boss", []).append({"id": b["id"], "raid_id": r["id"], "name": b["name"], "ready": b["ready"], "position": pos})
            pos += 1
            for i, t in enumerate(b["targets"]):
                only(t, ["name", "npc_id", "creature_type", "role", "level", "armor", "health", "status", "source", "note"], "target")
                tables.setdefault("boss_target", []).append(tagged({"boss_id": b["id"], "position": i, **{k: t[k] for k in ("name", "npc_id", "creature_type", "role", "level", "armor", "health") if k in t}}, t))
            vi = 0
            for k, v in b.items():
                if k in ("id", "name", "ready", "targets"):
                    continue
                row = tagged({"boss_id": b["id"], "key": k, "position": vi}, v)
                vi += 1
                only(v, ["value", "status", "source", "note"], f"{b['id']}.{k}")
                if k == "mechanics":
                    for i, w in enumerate(v["value"]):
                        only(w, ["start", "repeat_seconds", "length_seconds", "kind", "affected", "count", "cleave", "add_status", "add_source", "target", "haste_percent", "mana_regen_percent"], "window")
                        tables.setdefault("boss_window", []).append({"boss_id": b["id"], "position": i, **w})
                elif k == "adds":
                    for i, w in enumerate(v["value"]):
                        only(w, ["phase", "count", "cleave", "start", "repeat_seconds", "length_seconds"], "adds")
                        tables.setdefault("boss_add", []).append({"boss_id": b["id"], "position": i, **w})
                else:
                    row["value"] = v["value"]
                tables.setdefault("boss_value", []).append(row)


# ---------------------------------------------------------------- classes, races, base stats

def split_classes(classes, races, base, class_files, tables, stat_ids):
    meta(tables, "races.json", races, ["source", "note"])
    meta(tables, "base-stats.json", base, ["source", "status", "note", "columns", "levels"])
    cols = base["columns"]
    for n, c in enumerate(classes["classes"]):
        only(c, ["id", "name", "ready", "proficiency"], c["id"])
        p = c["proficiency"]
        only(p, ["status", "note", "armor", "weapons", "dual_wield_level", "ranged_weapons", "ranged_weapons_note"], "proficiency")
        cf = class_files[c["id"]]
        row = {"id": c["id"], "name": c["name"], "ready": c["ready"], "position": n, "game_build": cf["game_build"],
               "proficiency_status": p["status"], "proficiency_note": p["note"]}
        for k in ("dual_wield_level", "ranged_weapons_note"):
            if k in p:
                row[k] = p[k]
        tables.setdefault("class", []).append(row)
        for i, (a, lvl) in enumerate(p["armor"].items()):
            tables.setdefault("class_armor", []).append({"class": c["id"], "armor_type": a, "level": lvl, "position": i})
        for lst in ("weapons", "ranged_weapons"):
            for i, w in enumerate(p.get(lst, [])):
                tables.setdefault("class_weapon", []).append({"class": c["id"], "list": lst, "weapon_type": w, "position": i})
    for n, r in enumerate(races["races"]):
        only(r, ["id", "name", "faction", "classes", "racials", "status", "source", "note"], r["id"])
        tables.setdefault("race", []).append(tagged({"id": r["id"], "name": r["name"], "faction": r["faction"], "position": n}, r))
        stat_rows(tables, "race_racial", {"race": r["id"]}, r["racials"], stat_ids)
    in_race = {(cl, r["id"]): i for r in races["races"] for i, cl in enumerate(r["classes"])}
    in_base = {(cl, race) for race, by in base["stats"].items() for cl in by}
    for cl, cf in class_files.items():
        for i, (race, rd) in enumerate(cf["races"].items()):
            only(rd, ["racials", "status", "source", "note", "levels"], f"{cl}.{race}")
            rr = next(r for r in races["races"] if r["id"] == race)
            if rd["racials"] != rr["racials"]:
                raise SystemExit(f"{cl}.{race}: racials differ from races.json")
            if ((cl, race) in in_base) != (rd["status"] == "sourced") or ((cl, race) in in_base and base["stats"][race][cl] != rd["levels"]):
                raise SystemExit(f"{cl}.{race}: base stats differ from base-stats.json")
            tables.setdefault("class_race", []).append(tagged({"class": cl, "race": race, "position_in_class": i,
                                                               "position_in_race": in_race[(cl, race)]}, rd))
            for lvl, vals in enumerate(rd["levels"], 1):
                tables.setdefault("base_stats", []).append({"class": cl, "race": race, "level": lvl, **dict(zip(cols, vals))})
    in_class = {(cl, r) for cl, cf in class_files.items() for r in cf["races"]}
    if in_class - set(in_race):
        raise SystemExit("a class file has a race that races.json does not list for it")
    for (cl, race), i in in_race.items():
        if (cl, race) not in in_class:
            tables["class_race"].append({"class": cl, "race": race, "position_in_race": i})


ABILITY_COLUMNS = ["icon", "talent", "energy_cost", "mana_cost", "cast_time", "cooldown", "cooldown_group", "on_gcd",
                   "can_crit", "armor_applies", "combo_points", "finisher"]
RANK_COLUMNS = ["level", "rank", "mana_cost", "flat_damage", "dot_total_damage", "energy_gain", "haste_percent"]


def split_class(cl, cf, talents, tables):
    only(cf, ["class", "game_build", "auto_attack", "shoot", "values", "abilities", "races"], cl)
    for kind in ("auto_attack", "shoot"):
        if kind in cf:
            only(cf[kind], ["icon", "name", "ranged", "dual_wield", "uses_ammo"], kind)
            tables.setdefault("class_attack", []).append({"class": cl, "kind": kind, **cf[kind]})
    for i, (k, v) in enumerate(cf["values"].items()):
        only(v, ["value", "status", "source", "note"], f"{cl}.{k}")
        tables.setdefault("class_value", []).append(tagged({"class": cl, "key": k, "value": v["value"], "position": i}, v))
    for i, (aid, a) in enumerate(cf["abilities"].items()):
        only(a, ["value", "status", "source", "note"], f"{cl}.{aid}")
        v = a["value"]
        row = tagged({"class": cl, "id": aid, "position": i}, a)
        row.update({k: v[k] for k in ABILITY_COLUMNS if k in v})
        extra = {k: x for k, x in v.items() if k not in ABILITY_COLUMNS and k != "ranks"}
        if extra:
            row["extra"] = extra
        tables.setdefault("ability", []).append(row)
        for j, r in enumerate(v.get("ranks", [])):
            rr = {"class": cl, "ability": aid, "position": j, **{k: r[k] for k in RANK_COLUMNS if k in r}}
            extra = {k: x for k, x in r.items() if k not in RANK_COLUMNS}
            if extra:
                rr["extra"] = extra
            tables.setdefault("ability_rank", []).append(rr)
    meta(tables, f"{cl}/talents.json", talents, ["source", "build", "note"])
    for i, t in enumerate(talents["talents"]):
        only(t, ["id", "name", "tree", "tier", "col", "requires", "icon", "max_rank", "rank_texts", "status", "evidence", "sim_note", "effects"], t["id"])
        row = {"class": cl, "position": i, **{k: t[k] for k in ("id", "name", "tree", "tier", "col", "requires", "icon", "max_rank", "status", "evidence", "sim_note") if t.get(k) is not None}}
        if "effects" in t:
            e = t["effects"]
            only(e, ["value", "status", "source", "note"], f"{t['id']}.effects")
            tagged(row, e, "effects_")
            for j, ef in enumerate(e["value"]):
                er = {"class": cl, "talent": t["id"], "position": j, "kind": ef["kind"]}
                if "per_rank" in ef:
                    er["per_rank"] = ef["per_rank"]
                extra = {k: x for k, x in ef.items() if k not in ("kind", "per_rank")}
                if extra:
                    er["extra"] = extra
                tables.setdefault("talent_effect", []).append(er)
        tables.setdefault("talent", []).append(row)
        for r, text in t["rank_texts"].items():
            tables.setdefault("talent_rank_text", []).append({"class": cl, "talent": t["id"], "rank": int(r), "text": text})


# ---------------------------------------------------------------- sources

def split_sources(tables):
    """The source registry: one row per id named by a value's source text."""
    rows = [
        ("fh-wiki", "Forever Hunter wiki", "https://github.com/classic-hunter/forever-hunter/wiki"),
        ("gamerguides", "Gamer Guides: WoW Forever hunter talents", "https://gamer-guides.com/warcraft-forever/hunter-talents-changes/"),
        ("wowgg", "wow.gg: Forever Marksmanship overview", "https://wow.gg/guides/hunter-marksmanship-forever-overview"),
        ("fc-site", "ForeverChanges", "https://foreverchanges.pro/"),
        ("fc-raids-adds", "ForeverChanges raid pages (adds)", "https://foreverchanges.pro/raids/hyjal-summit"),
        ("cmangos", "cmangos classic-db and mangos-classic (Classic 1.12 server data and code)", "https://github.com/cmangos/classic-db"),
        ("cmangos-onyxia", "cmangos mangos-classic boss_onyxia.cpp", "https://github.com/cmangos/mangos-classic"),
        ("onyxia-model", "Onyxia relative-DPS model, supplied by the project owner", "data/raw/onyxia-model.md"),
        ("forever-raids", "Encounter research package for Hyjal Summit and the Barrow Deeps, supplied by the project owner", None),
        ("pullplan", "PullPlan encounter guides and raid progress", "https://pullplan.net/"),
        ("wowhead", "Wowhead WoW Forever database (NPC pages)", "https://www.wowhead.com/forever/"),
        ("wcl-log", "A Warcraft Logs Forever export provided by the project owner", None),
        ("combat-log-hyjal", "Hyjal Summit combat log (16 Dec 2026, build 1.60.1) provided by the project owner, kept outside git", None),
        ("user", "Tooltips and character sheets read in game by the project owner", None),
        ("zephras", "Zephras WoW Forever database (NPC pages)", "https://zephras.com/forever/"),
        ("project-data", "Derived from another value in this data, which names its own source", None),
        ("classic", "Classic 1.12 values standing in for Forever (no Forever source)", None),
        ("mobalytics-nythus", "Mobalytics Nythus encounter guide (text provided by the project owner, read 17 Dec 2026)", None),
    ]
    for i, (sid, name, url) in enumerate(rows):
        row = {"id": sid, "name": name, "position": i}
        if url:
            row["url"] = url
        tables.setdefault("source", []).append(row)


# ---------------------------------------------------------------- writing

def write(tables, stat_ids, only_tables=None):
    tables.setdefault("stat", [{"id": s} for s in sorted(stat_ids)])
    DB.mkdir(exist_ok=True)
    for name, rows in sorted(tables.items()):
        if only_tables and name not in only_tables:
            continue
        rows = sorted(rows, key=sort_key(name))
        with open(DB / f"{name}.jsonl", "w", encoding="utf-8") as f:
            for r in rows:
                f.write(json.dumps({k: v for k, v in r.items() if v is not None}, ensure_ascii=False, separators=(",", ":")) + "\n")


def sort_key(table):
    """Rows are sorted by their parent and position, else by id: a stable, diff-friendly order."""
    def key(r):
        parent = [str(r.get(k, "")) for k in ("file", "class", "list", "raid_id", "boss_id", "set_id", "item_id", "buff", "enchant", "race", "talent", "ability", "kind") if k in r]
        pos = [r.get(k) for k in ("bonus", "position", "position_in_class", "level", "rank") if k in r]
        ident = r.get("id", r.get("name", ""))
        num = ident if isinstance(ident, int) else 0
        return (parent, [p if p is not None else -1 for p in pos], num, str(ident))
    return key


def load(path):
    return json.loads((DATA / path).read_text(encoding="utf-8"))


ITEM_TABLES = {"item", "item_class", "item_effect", "item_set", "item_source", "item_stat", "item_use", "set_bonus",
               "set_bonus_effect", "set_bonus_stat", "set_item", "weapon", "enchant", "enchant_slot", "enchant_stat"}


def write_item_tables(d):
    """Write the tables of an items.json document; of the shared tables, only add the procs and stats they lack."""
    tables, stat_ids = {}, set()
    split_items(d, tables, stat_ids)
    if PROBLEMS:
        raise SystemExit("\n".join(sorted(set(PROBLEMS))))
    for name, new in (("proc", tables.pop("proc")), ("stat", [{"id": x} for x in sorted(stat_ids)])):
        key = "name" if name == "proc" else "id"
        have = {json.loads(line)[key] for line in (DB / f"{name}.jsonl").read_text(encoding="utf-8").splitlines()}
        with open(DB / f"{name}.jsonl", "a", encoding="utf-8") as f:
            for row in new:
                if row[key] not in have:
                    f.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")
    write(tables, stat_ids, ITEM_TABLES)


def main():
    tables, stat_ids = {}, set()
    split_sources(tables)
    split_items(load("items.json"), tables, stat_ids)
    split_buffs(load("buffs.json"), tables, stat_ids)
    split_raids(load("raids.json"), tables)
    class_files = {c: load(f"{c}/class.json") for c in CLASSES}
    split_classes(load("classes.json"), load("races.json"), load("base-stats.json"), class_files, tables, stat_ids)
    for c in CLASSES:
        split_class(c, class_files[c], load(f"{c}/talents.json"), tables)
    if PROBLEMS:
        raise SystemExit("\n".join(sorted(set(PROBLEMS))))
    # raids.json holds boss health and kill times already scaled by boss_health_change, so those stay.
    write(tables, stat_ids, (set(tables) | {"stat"}) - {"boss_value", "boss_target"})
    print(f"{sum(len(r) for r in tables.values())} rows in {len(tables)} tables", file=sys.stderr)


if __name__ == "__main__":
    main()
