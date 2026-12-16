"""Describe each boss pull in a raw WoW combat log, without the simulator's boss model.

Usage: python3 -I scripts/log_timeline.py <WoWCombatLog.txt> <out.json>

Reads the log once and writes, per encounter pull (kill or wipe):
- the duration and result
- each hostile NPC: npc id, how many units, when each first and last took player
  damage, when it died, its max health, armor and level (from advanced logging)
- the main target's health over time, and the gaps when no player hit it
- the casts of hostile NPCs, and the debuffs they put on players
- the melee players' swing gaps and which target they swung at over time
- pairs of hits (same player, two targets, same moment) such as Blade Flurry
- per-spell damage summaries for the abilities the simulator checks (Mutilate)

Player names are never kept: players are numbered in the order they appear.
Only lines between ENCOUNTER_START and ENCOUNTER_END are used, so anything
logged after the last kill is ignored.
"""

import csv
import json
import statistics
import sys
from datetime import datetime

# Advanced logging puts 19 unit fields after the base (or spell) fields.
ADV = 19
HOSTILE = 0x40
PLAYER_SIDE = 0x10  # friendly reaction: players, their pets and guardians
SPELLS_OF_INTEREST = ("Mutilate", "Blade Flurry")
# A target counts as unhit after this many seconds without player damage.
GAP = 3.0
# Hits of one player on two targets within this many seconds count as a pair.
PAIR = 0.05


def parse_time(stamp):
    return datetime.strptime(stamp, "%m/%d/%Y %H:%M:%S.%f").timestamp()


def flags(text):
    try:
        return int(text, 16)
    except ValueError:
        return 0


def npc_id(guid):
    parts = guid.split("-")
    return int(parts[5]) if guid.startswith(("Creature", "Vehicle")) and len(parts) > 5 else None


def num(text):
    try:
        return float(text)
    except ValueError:
        return 0.0


class Pull:
    def __init__(self, t, name):
        self.start = t
        self.name = name
        self.units = {}  # guid -> dict
        self.casts = {}  # (caster, spell) -> [t]
        self.debuffs = {}  # spell -> {"applied": [t], "durations": [], "open": {}}
        self.swings = {}  # player -> [(t, target npc name)]
        self.hits = {}  # player -> last (t, target guid, amount, spell)
        self.pairs = []  # (first spell, second spell, first amount, second amount)
        self.spells = {}  # spell name + id -> {"hits": [], "crits": []}

    def unit(self, guid, name):
        u = self.units.get(guid)
        if u is None:
            u = self.units[guid] = {
                "name": name, "npc": npc_id(guid), "hit": [], "died": None,
                "max_hp": 0, "armor": None, "level": None, "hp": [], "damage": 0.0,
            }
        return u


def describe(path):
    players = {}
    pulls = []
    pull = None

    def who(guid):
        return players.setdefault(guid, f"P{len(players) + 1}")

    with open(path, encoding="utf-8", errors="replace", newline="") as f:
        for line in f:
            stamp, sep, rest = line.partition("  ")
            if not sep:
                continue
            ev = rest.split(",", 1)[0]
            if ev == "ENCOUNTER_START":
                row = next(csv.reader([rest]))
                pull = Pull(parse_time(stamp), row[2])
                continue
            if pull is None:
                continue
            if ev == "ENCOUNTER_END":
                row = next(csv.reader([rest.strip()]))
                pull.kill = row[5] == "1"
                pull.duration = int(row[6]) / 1000
                pulls.append(pull)
                pull = None
                continue
            if ev == "COMBATANT_INFO":
                continue
            t = parse_time(stamp) - pull.start
            row = next(csv.reader([rest.strip()]))
            if len(row) < 9:
                continue
            src, sname, sfl = row[1], row[2], flags(row[3])
            dst, dname, dfl = row[5], row[6], flags(row[7])
            from_player = bool(sfl & PLAYER_SIDE) and not sfl & HOSTILE
            on_hostile = bool(dfl & HOSTILE) and npc_id(dst) is not None

            if ev == "UNIT_DIED" and on_hostile:
                pull.unit(dst, dname)["died"] = round(t, 2)
                continue

            if ev in ("SPELL_CAST_SUCCESS", "SPELL_CAST_START") and sfl & HOSTILE and npc_id(src):
                key = f"{sname}: {row[10]}{' (cast start)' if ev == 'SPELL_CAST_START' else ''}"
                pull.casts.setdefault(key, []).append(round(t, 2))
                continue

            if ev in ("SPELL_AURA_APPLIED", "SPELL_AURA_REMOVED") and len(row) > 12 and row[12] == "DEBUFF":
                if sfl & HOSTILE and dst.startswith("Player"):
                    d = pull.debuffs.setdefault(row[10], {"applied": [], "durations": [], "open": {}})
                    if ev == "SPELL_AURA_APPLIED":
                        d["applied"].append(round(t, 2))
                        d["open"][dst] = t
                    elif dst in d["open"]:
                        d["durations"].append(t - d["open"].pop(dst))
                continue

            swing = ev == "SWING_DAMAGE_LANDED"
            spell = ev in ("SPELL_DAMAGE", "RANGE_DAMAGE")
            if not (swing or spell) or not from_player or not on_hostile:
                if ev == "SWING_MISSED" and from_player and on_hostile and src.startswith("Player"):
                    pull.swings.setdefault(who(src), []).append((t, dname))
                continue
            base = 9 if swing else 12
            if len(row) < base + ADV + 2:
                continue
            u = pull.unit(dst, dname)
            if row[base] == dst:
                hp, max_hp = num(row[base + 2]), num(row[base + 3])
                if max_hp > 0:
                    u["max_hp"] = max(u["max_hp"], int(max_hp))
                    armor = int(num(row[base + 6]))
                    u["armor"] = armor if u["armor"] is None else u["armor"]
                    u["armor_min"] = min(u.get("armor_min", armor), armor)
                    if armor != u.get("armor_last"):
                        u.setdefault("armor_steps", []).append((round(t, 1), armor))
                        u["armor_last"] = armor
                    u["level"] = int(num(row[base + 18]))
                    if not u["hp"] or t - u["hp"][-1][0] >= 5:
                        u["hp"].append((round(t, 1), round(100 * hp / max_hp, 1)))
            amount = num(row[base + ADV])
            u["damage"] += amount
            if not u["hit"] or t - u["hit"][-1][1] > GAP:
                u["hit"].append([round(t, 2), round(t, 2)])
            else:
                u["hit"][-1][1] = round(t, 2)
            if not src.startswith("Player"):
                continue
            p = who(src)
            name = "melee" if swing else row[10]
            if swing:
                pull.swings.setdefault(p, []).append((t, dname))
            else:
                crit = row[base + ADV + 7] == "1"
                if row[10] in SPELLS_OF_INTEREST:
                    s = pull.spells.setdefault(f"{row[10]} ({row[9]})", {"hits": [], "crits": []})
                    s["crits" if crit else "hits"].append(amount)
            last = pull.hits.get(p)
            if last and last[1] != dst and t - last[0] <= PAIR:
                pull.pairs.append((last[3], name, last[2], amount))
            pull.hits[p] = (t, dst, amount, name)
    return pulls


def stats(values):
    if not values:
        return None
    v = sorted(values)
    return {"n": len(v), "median": round(statistics.median(v), 2), "min": round(v[0], 2), "max": round(v[-1], 2)}


def clusters(times, within=1.5):
    """Separate events (a cast hitting 20 players is one event)."""
    out = []
    for t in times:
        if not out or t - out[-1] > within:
            out.append(t)
    return out


def waves(spawns, within=5.0):
    """Group first hits into waves: [start, units]."""
    out = []
    for t in sorted(spawns):
        if out and t - out[-1][0] <= within:
            out[-1][1] += 1
        else:
            out.append([t, 1])
    return out


def summarize(p):
    units = {}
    for guid, u in p.units.items():
        g = units.setdefault((u["name"], u["npc"]), {
            "name": u["name"], "npc": u["npc"], "units": 0, "damage": 0.0,
            "max_hp": 0, "armor": set(), "level": set(), "spawns": [], "lives": [],
        })
        g["units"] += 1
        g["damage"] += u["damage"]
        g["max_hp"] = max(g["max_hp"], u["max_hp"])
        if u["armor"] is not None:
            g["armor"].add(u["armor"])
            g["level"].add(u["level"])
        if u["hit"]:
            first = u["hit"][0][0]
            end = u["died"] if u["died"] is not None else u["hit"][-1][1]
            g["spawns"].append(first)
            g["lives"].append(round(end - first, 1))
    ordered = sorted(units.values(), key=lambda g: -g["damage"])
    main = max(p.units.values(), key=lambda u: u["damage"], default=None)
    out_units = []
    for g in ordered:
        out_units.append({
            "name": g["name"], "npc": g["npc"], "units": g["units"],
            "damage_share": round(g["damage"] / max(1.0, sum(x["damage"] for x in ordered)), 3),
            "max_hp": g["max_hp"], "armor": sorted(g["armor"]), "level": sorted(g["level"]),
            "first_hit": sorted(g["spawns"])[:40], "waves": waves(g["spawns"]), "life": stats(g["lives"]),
        })
    gaps = []
    if main:
        hits = main["hit"]
        for (a, b), (c, _) in zip(hits, hits[1:]):
            gaps.append([b, c])
    melee = {}
    for player, s in p.swings.items():
        if len(s) < 30:
            continue
        times = [t for t, _ in s]
        lost = sum(b - a for a, b in zip(times, times[1:]) if b - a > GAP)
        melee[player] = {
            "swings": len(s),
            "idle_share": round(lost / p.duration, 3),
            "on_main": round(sum(1 for _, n in s if main and n == main["name"]) / len(s), 3),
        }
    idle = {}
    for player in melee:
        times = [t for t, _ in p.swings[player]]
        for x, y in zip(times, times[1:]):
            if y - x > GAP:
                for sec in range(int(x) + 1, int(y)):
                    idle[sec] = idle.get(sec, 0) + 1
    idle_windows = []
    for sec in range(int(p.duration) + 1):
        if melee and idle.get(sec, 0) * 2 >= len(melee):
            if idle_windows and idle_windows[-1][1] == sec:
                idle_windows[-1][1] = sec + 1
            else:
                idle_windows.append([sec, sec + 1])
    targets = []
    if main and melee:
        names = {}
        for player in melee:
            for t, n in p.swings[player]:
                b = int(t // 10)
                names.setdefault(b, {}).setdefault(n, 0)
                names[b][n] += 1
        for b in sorted(names):
            total = sum(names[b].values())
            targets.append([b * 10, {n: round(c / total, 2) for n, c in sorted(names[b].items(), key=lambda x: -x[1])[:3]}])
    pairs = {}
    for a, b, x, y in p.pairs:
        k = f"{a} + {b}"
        e = pairs.setdefault(k, {"n": 0, "ratios": []})
        e["n"] += 1
        if x > 0:
            e["ratios"].append(y / x)
    return {
        "encounter": p.name, "kill": p.kill, "duration": p.duration,
        "units": out_units,
        "main": main and {
            "name": main["name"], "hp": main["hp"], "died": main["died"],
            "armor_steps": main.get("armor_steps", [])[:20],
        },
        "main_unhit": gaps,
        "casts": {k: {"n": len(v), "events": clusters(v)[:30]} for k, v in sorted(p.casts.items())},
        "debuffs": {
            k: {"applications": len(d["applied"]), "events": clusters(d["applied"])[:30], "duration": stats(d["durations"])}
            for k, d in sorted(p.debuffs.items())
        },
        "melee": {
            "players": len(melee),
            "idle_share": stats([m["idle_share"] for m in melee.values()]),
            "on_main": stats([m["on_main"] for m in melee.values()]),
            "targets_by_10s": targets,
            "half_idle": idle_windows,
        },
        "pairs": {k: {"n": e["n"], "ratio": stats(e["ratios"])} for k, e in sorted(pairs.items(), key=lambda x: -x[1]["n"])[:15]},
        "spells": {k: {"hits": stats(s["hits"]), "crits": stats(s["crits"])} for k, s in sorted(p.spells.items())},
    }


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    pulls = describe(sys.argv[1])
    with open(sys.argv[2], "w", encoding="utf-8") as f:
        json.dump([summarize(p) for p in pulls], f, indent=1)
    for p in pulls:
        print(f"{p.name}: {'kill' if p.kill else 'wipe'} {p.duration:.0f} s")


if __name__ == "__main__":
    main()
