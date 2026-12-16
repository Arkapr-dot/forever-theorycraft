"""Extract the proc rates of our items from the cmangos Classic database into data/raw.

Run: python3 -I scripts/cmangos_procs.py <classic-db dump .sql>
The dump is the `Full_DB` file of https://github.com/cmangos/classic-db (z2815); it stays out of git.
Only items in data/items.json with an effect sorted as a proc (item_effects.PROC_KINDS) are written.
"""
import json
import os
import re
import sqlite3
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from item_effects import PROC_KINDS, classify  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "data", "raw", "cmangos-item-procs.json")
TABLES = {"item_template", "spell_template", "spell_proc_event"}


def mysql_values(s):
    """A MySQL VALUES list -> the same list in SQLite syntax (string escapes differ)."""
    out, i, n = [], 0, len(s)
    while i < n:
        if s[i] != "'":
            out.append(s[i])
            i += 1
            continue
        j, buf = i + 1, []
        while True:
            if s[j] == "\\":
                buf.append({"n": "\n", "r": "\r", "t": "\t", "0": ""}.get(s[j + 1], s[j + 1]))
                j += 2
            elif s[j] == "'" and j + 1 < n and s[j + 1] == "'":
                buf.append("'")
                j += 2
            elif s[j] == "'":
                break
            else:
                buf.append(s[j])
                j += 1
        out.append("'" + "".join(buf).replace("'", "''") + "'")
        i = j + 1
    return "".join(out)


def load(dump):
    db = sqlite3.connect(":memory:")
    cur, cols = None, {}
    with open(dump, encoding="utf-8", errors="replace") as f:
        for line in f:
            if m := re.match(r"CREATE TABLE `(\w+)`", line):
                cur = m.group(1) if m.group(1) in TABLES else None
                if cur:
                    cols[cur] = []
            elif cur and line.startswith("  `"):
                cols[cur].append(re.match(r"  `(\w+)`", line).group(1))
            elif cur and line.startswith(") ENGINE"):
                db.execute(f"CREATE TABLE {cur} ({', '.join(cols[cur])})")
                cur = None
            elif (m := re.match(r"INSERT INTO `(\w+)` VALUES (.*);\s*$", line)) and m.group(1) in TABLES:
                db.execute(f"INSERT INTO {m.group(1)} VALUES {mysql_values(m.group(2))}")
    return db


def extract(db, items):
    spells = ", ".join(f"spellid_{i}, spelltrigger_{i}, spellppmRate_{i}" for i in range(1, 6))
    rows, missing = [], []
    for it in sorted(items, key=lambda i: i["id"]):
        if not any(classify(e)["kind"] in PROC_KINDS for e in it.get("effects", [])):
            continue
        r = db.execute(f"SELECT {spells} FROM item_template WHERE entry = ?", (it["id"],)).fetchone()
        found = False
        for i in range(5 if r else 0):
            sid, trigger, ppm = int(r[3 * i] or 0), int(r[3 * i + 1] or 0), float(r[3 * i + 2] or 0)
            if not sid or trigger not in (1, 2):
                continue
            spell = db.execute("SELECT SpellName, ProcChance FROM spell_template WHERE Id = ?", (sid,)).fetchone()
            event = db.execute("SELECT ppmRate FROM spell_proc_event WHERE entry = ?", (sid,)).fetchone()
            if trigger == 1 and not event:
                continue  # an equip aura that only gives stats
            row = {"item_id": it["id"], "spell_id": sid, "spell": spell[0], "trigger": trigger, "proc_chance": int(spell[1])}
            rate = ppm if trigger == 2 else float(event[0] or 0)
            if rate:
                row["procs_per_minute"] = rate
            rows.append(row)
            found = True
        if not found:
            missing.append(it["id"])
    return rows, missing


def main(argv):
    with open(os.path.join(ROOT, "data", "items.json"), encoding="utf-8") as f:
        items = json.load(f)["items"]
    rows, missing = extract(load(argv[1]), items)
    out = {
        "source": "cmangos classic-db z2815: item_template, spell_template, spell_proc_event",
        "note": "trigger 2 = chance on hit, 1 = an equip aura with a proc. mangos-classic e3e1c68 "
                "(Player::CastItemCombatSpell, Unit::GetWeaponProcChance): procs_per_minute when set; "
                "else a proc_chance above 100 means 1.8 x the weapon speed in seconds, in percent, in the main "
                "hand and 1.6 x in the off hand; else proc_chance in percent.",
        "items": rows,
        "not_in_cmangos": missing,
    }
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    print(f"{len(rows)} procs, {len(missing)} items without one in cmangos")


if __name__ == "__main__":
    main(sys.argv)
