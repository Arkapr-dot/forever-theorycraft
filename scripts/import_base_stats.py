"""Turn the cmangos Classic database dump into base stats per race, class and level.

Usage: python3 -I scripts/import_base_stats.py <ClassicDB_*.sql.gz> <data dir>
Reads `player_levelstats` (race, class, level -> attributes) and
`player_classlevelstats` (class, level -> base health and mana). Writes
`base-stats.json` (all classes) and a `races` section into every existing
`<class>/class.json`, for the races `races.json` lists as playable.
Race/class pairs new in Forever are derived as race offset + class curve
(placeholder); races without Classic data (Skyborne) are left out.
"""
import gzip, json, os, re, sys

RACES = {1: "human", 2: "orc", 3: "dwarf", 4: "night_elf", 5: "undead", 6: "tauren", 7: "gnome", 8: "troll"}
CLASSES = {1: "warrior", 2: "paladin", 3: "hunter", 4: "rogue", 5: "priest", 7: "shaman", 8: "mage", 9: "warlock", 11: "druid"}

sql = gzip.open(sys.argv[1], "rt", encoding="utf-8").read()

def rows(table):
    out = []
    for line in re.findall(rf"INSERT INTO `{table}` VALUES (.*?);\n", sql):
        out += [tuple(int(x) for x in r.split(",")) for r in re.findall(r"\(([-0-9,]+)\)", line)]
    return out

base = {(c, l): (hp, mana) for c, l, hp, mana in rows("player_classlevelstats")}
stats = {}
for r, c, l, st, ag, sta, inte, spi in sorted(rows("player_levelstats")):
    if r not in RACES or c not in CLASSES or l > 60:
        continue
    hp, mana = base[(c, l)]
    stats.setdefault(RACES[r], {}).setdefault(CLASSES[c], []).append([st, ag, sta, inte, spi, hp, mana])

for race, by_class in stats.items():
    for cls, levels in by_class.items():
        assert len(levels) == 60, (race, cls, len(levels))

json.dump({
    "source": "cmangos classic-db (Classic 1.12 server data), player_levelstats and player_classlevelstats",
    "status": "sourced",
    "note": "Classic base values without gear, talents or racials. WoW Forever may differ; Skyborne and new Forever race/class combinations are missing.",
    "columns": ["strength", "agility", "stamina", "intellect", "spirit", "base_health", "base_mana"],
    "levels": "index 0 is level 1, index 59 is level 60",
    "stats": stats,
}, open(os.path.join(sys.argv[2], "base-stats.json"), "w"), separators=(",", ":"))

SOURCE = "cmangos classic-db (Classic 1.12): player_levelstats, player_classlevelstats"

def derived(race, cls):
    """Race offset (measured on warriors) added to the class curve, averaged over reference races."""
    refs = [r for r in stats if cls in stats[r] and "warrior" in stats[r]]
    out = []
    for lv in range(60):
        row = [round(sum(stats[ref][cls][lv][k] + stats[race]["warrior"][lv][k] - stats[ref]["warrior"][lv][k]
                         for ref in refs) / len(refs)) for k in range(5)]
        out.append(row + stats[refs[0]][cls][lv][5:])
    return out

def dump_class(data):
    """Same layout as the hand-written files: one line per value, ability and level."""
    one = lambda v: json.dumps(v, ensure_ascii=False)
    parts = []
    for key, val in data.items():
        if key in ("values", "abilities"):
            body = ",\n".join(f"    {one(k)}: {one(v)}" for k, v in val.items())
            parts.append(f"  {one(key)}: {{\n{body}\n  }}")
        elif key == "races":
            items = []
            for rid, r in val.items():
                head = ",\n".join(f"      {one(k)}: {one(v)}" for k, v in r.items() if k != "levels")
                levels = ",\n".join(f"        {one(l)}" for l in r["levels"])
                items.append(f"    {one(rid)}: {{\n{head},\n      \"levels\": [\n{levels}\n      ]\n    }}")
            parts.append(f"  \"races\": {{\n" + ",\n".join(items) + "\n  }")
        else:
            parts.append(f"  {one(key)}: {one(val)}")
    return "{\n" + ",\n".join(parts) + "\n}\n"

races = json.load(open(os.path.join(sys.argv[2], "races.json")))["races"]
for cls in CLASSES.values():
    path = os.path.join(sys.argv[2], cls, "class.json")
    if not os.path.exists(path):
        continue
    data = json.load(open(path))
    section = {}
    for r in races:
        if cls not in r["classes"]:
            continue
        entry = {"racials": r["racials"]}
        if cls in stats.get(r["id"], {}):
            entry.update(status="sourced", source=SOURCE, note="Classic base values.", levels=stats[r["id"]][cls])
        elif "warrior" in stats.get(r["id"], {}):
            entry.update(status="placeholder", source=SOURCE,
                         note="New in Forever: estimated from the race's offset on other classes (within about 4 points at 60).",
                         levels=derived(r["id"], cls))
        else:
            continue  # no base stats at all (Skyborne)
        section[r["id"]] = entry
    data["races"] = section
    open(path, "w").write(dump_class(data))
    print(cls, {k: v["status"] for k, v in section.items()})


def update_tables():
    """Split the data files into data/db, so the tables hold this import; then run
    `cargo run -p forever-data -- export` to rewrite the files from the tables."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import db_tables
    db_tables.main()


update_tables()
