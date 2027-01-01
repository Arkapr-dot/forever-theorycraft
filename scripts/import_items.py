"""Item database importer for foreverchanges.pro (milestone M8, step 1).

Usage (run with `python3 -I`):
  scripts/import_items.py fetch <cache_dir> [--only dungeons,raids,quests,lists,items,sets,enchants] [--limit N]
      (--limit caps the new item pages fetched in this run)
  scripts/import_items.py build <cache_dir> data/items.json
      (then splits it into the item tables of data/db; run `cargo run -p forever-data -- export` after)
  scripts/cmangos_procs.py <classic-db dump>
      (writes data/raw/cmangos-item-procs.json, the Classic proc rates `build` reads)

`fetch` downloads pages into <cache_dir> (one file per URL, resumable, 1.1 s between requests) and
never requests /api/, /search, /spell/ or /admin (robots.txt). `build` parses whatever is cached and
writes the item file; a partial cache works. Only facts are kept, not prose.
"""
import html as htmllib
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from item_effects import CREATURES, PROC_KINDS, classify  # noqa: E402

BASE = "https://foreverchanges.pro"
UA = "forever-theorycraft item importer"
DELAY = 1.1
DISALLOWED = ("/api/", "/search", "/spell/", "/admin")
GROUPS = ("dungeons", "raids", "quests", "lists", "items", "sets", "enchants")
ENCHANT_PAGES = ("/professions/enchanting", "/professions/engineering")
BUILD = "1.60.1.71619"
# Gear optimisation matters from about level 50. Below it only items with a special effect
# (on-use trinkets, procs) are kept; their pages are fetched only for trinkets.
LEVEL_FLOOR = 50
TEST_ITEM = re.compile(r"^\d+ (Epic|Rare|Green|Blue) ")
# Developer items players never obtained in Classic: Ashbringer, Shard of the
# Defiler, The Twin Blades of Azzinoth. Their tooltips carry bogus stats.
UNOBTAINABLE = {13262, 17142, 18582}
ITEM_LEVEL_FLOOR = 50  # the list index gives item level, not required level
ALWAYS_KEPT_SLOTS = ("Ammo", "Projectile", "Quiver")
# Quest categories of Classic raids that Forever does not have (its raids are the site's
# /raids list: Hyjal Summit, the Barrow Deeps, Onyxia's Lair). Their rewards, such as the
# Naxxramas tier 3 quests, cannot be obtained.
CLOSED_QUEST_PAGES = {"/quests/naxxramas", "/quests/ahnqiraj", "/quests/ahnqiraj-war", "/quests/ruins-of-ahnqiraj",
                      "/quests/molten-core", "/quests/molten-core-dungeon", "/quests/blackwing-lair",
                      "/quests/zulgurub"}
# Ahn'Qiraj rewards listed elsewhere: the Silithus quest chains and the Brood of Nozdormu.
CLOSED_QUESTS = {"The Path of the Conqueror", "The Path of the Invoker", "The Path of the Protector",
                 "The Qiraji Conqueror", "The Grand Invoker", "The Protector of Kalimdor",
                 "The Changing of Paths - Conqueror No More", "The Changing of Paths - Invoker No More",
                 "The Changing of Paths - Protector No More", "Treasure of the Timeless One"}
# Drops the site does not list, from the same in-game AtlasLoot page.
EXTRA_SOURCES = {
    272403: [{"type": "raid", "raid": "Hyjal Summit", "boss": "Ancient of Decay"}],  # Valiant's Waistguard
    # Forever's own Darkmantle pieces: the site confirms them in game but names no source.
    # A level 60 Rogue wore them in a Forever combat log (Elder Tangleclaw, 2026-12-11).
    **{iid: [{"type": "observed", "note": "Worn in a Forever combat log; source not yet known"}]
       for iid in (226825, 226826, 226829, 226831)},  # Tunic, Spaulders, Cap, Footpads
}
# Chance-on-hit effects the engine simulates, by item id. The tooltips give damage but no chance;
# the chances are estimates from one Forever combat log (Elder Tangleclaw, 2026-12-11): procs per
# landed weapon hit (308 hits, both hands and Windfury), so they stay placeholders.
LOG_SOURCE = "wcl-log (Elder Tangleclaw, 11 Dec 2026): {n} procs in 308 landed weapon hits"
ITEM_PROCS = {
    19289: {"name": "maelstrom", "chance_percent": 1.6, "min_damage": 200, "max_damage": 300,
            "status": "placeholder", "source": LOG_SOURCE.format(n=5)},  # Darkmoon Card: Maelstrom
    22321: {"name": "heart_of_wyrmthalak", "chance_percent": 1.9, "min_damage": 112, "max_damage": 168,
            "status": "placeholder", "source": LOG_SOURCE.format(n=6)},  # Heart of Wyrmthalak
}
# Procs of set bonuses and weapon enchants, from the Classic server data (cmangos classic-db
# z2815): set bonuses by (set id, pieces), enchants by name. The site gives the Forever effect.
CMANGOS = "cmangos classic-db z2815"
DARKMANTLE_ENERGY = {
    "name": "darkmantle_energy", "procs_per_minute": 3, "energy": 20, "swings_only": True,
    "status": "sourced",
    "source": f"{CMANGOS}: spell_proc_event 27787 Rogue Armor Energize (3 per minute, melee swings); "
              "fc-site set page: 20 Energy (Classic 35)"}
# Shadowcraft's bonus is the same aura in Classic (the only Rogue Armor Energize) and gives 20 Energy in Forever.
SET_PROCS = {(512, 4): DARKMANTLE_ENERGY, (1676, 4): DARKMANTLE_ENERGY, (184, 5): DARKMANTLE_ENERGY}
ENCHANT_PROCS = {
    "Enchant Weapon - Crusader": {
        "name": "crusader", "procs_per_minute": 1, "strength": 100, "duration": 15,
        "status": "sourced",
        "source": f"{CMANGOS}: spell_proc_item_enchant 20007 (1 per minute), spell 20007 Holy Strength "
                  "(+100 Strength for 15 s); fc-site enchanting: same in Forever"},
    "Enchant Weapon - Fiery Weapon": {
        "name": "fiery_weapon", "procs_per_minute": 6, "min_damage": 40, "max_damage": 40, "school": "fire",
        "status": "sourced",
        "source": f"{CMANGOS}: spell_proc_item_enchant 13897 (6 per minute), spell 13897 Fiery Weapon "
                  "(40 Fire damage); fc-site enchanting: 40 Fire damage in Forever"},
    "Enchant Weapon - Lifestealing": {
        "name": "lifestealing", "procs_per_minute": 6, "min_damage": 30, "max_damage": 30, "school": "shadow",
        "status": "sourced",
        "source": f"{CMANGOS}: spell_proc_item_enchant 20004 (6 per minute), spell 20004 Life Steal "
                  "(30 Shadow damage, the heal is not simulated); fc-site enchanting: same text in Forever, "
                  "the rate not checked"},
    "Enchant Weapon - Demonslaying": {
        "name": "demonslaying", "procs_per_minute": 6, "min_damage": 75, "max_damage": 125, "school": "holy",
        "creature": "demon", "status": "sourced",
        "source": f"{CMANGOS}: spell_proc_item_enchant 13907 (6 per minute), spell 13907 Smite Demon "
                  "(75-125 Holy damage against demons, the stun is not simulated); fc-site enchanting: "
                  "same text in Forever, the rate not checked"},
}
# Classic proc rates of the items, written by scripts/cmangos_procs.py.
RAW_PROCS = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data", "raw",
                         "cmangos-item-procs.json")
PROC_FIELDS = ("min_damage", "max_damage", "school", "dot_damage", "dot_seconds", "extra_attacks", "attack_power",
               "strength", "haste_percent", "energy", "creature", "creature_attack_power", "duration")
NOT_CHECKED = "Forever's rate not checked"
# Vendors the site does not list for these items. Pix Xizzix in Booty Bay sells them for
# Tarnished Undermine Reals (in-game AtlasLoot Classic Forever v1.7.0, "Tarnished Undermine Real",
# page 1 of 2, checked by the user on 2026-12-15).
VENDOR_ITEMS = {
    ("Pix Xizzix", "Booty Bay"): {
        272437, 272440, 272439, 272438,  # trinkets: Adaptive Combat Assistant, Defender's Grip Stabilizer, Serenity Field, Weakness Analyzer
        272411, 272413, 272414, 272415,  # backs: Arcanoweave Cloak, Drape of Recovery, Howler's Furs, Stalwart Cloak
        272407, 272406, 272408, 272409,  # rings: Blessed Band of Light, Channeler's Ring, Cutthroat's Signet, Ring of Awareness
        272393, 272394, 272395, 272398, 272401, 272396, 272402, 272397, 272399, 272410, 272405, 272403, 272404,  # waists
        272428, 272427, 272429, 272430, 272436,  # idols and Libram of Economy
    },
}
CLOSED_FACTIONS = {"Brood of Nozdormu"}
# Tier 1 is traded for raid tokens ("Corrupted Boots of the Warden", by class group), so its pages name
# no source: a piece gets the source of the token of its slot and class.
TOKEN = re.compile(r"Corrupted (Helm|Pauldrons|Chestguard|Gloves|Boots) of the (?:Sentinel|Harbinger|Warden)")
TOKEN_SLOT = {"Helm": "Head", "Pauldrons": "Shoulder", "Chestguard": "Chest", "Gloves": "Hands", "Boots": "Feet"}
TIER_1_SETS = range(2098, 2116)
TIER_1_ITEM_LEVEL = 70  # the sets' level 60 to 66 pieces are not tokens' rewards
NO_TOKEN = {"type": "observed", "note": "Tier 1, traded for a raid token; its boss is not known yet"}


def load_rates(path=RAW_PROCS):
    """Item id -> its cmangos proc row."""
    with open(path, encoding="utf-8") as f:
        return {r["item_id"]: r for r in json.load(f)["items"]}


def make_proc(name, effect, rate, where, ranged=False):
    """A sorted proc effect and its Classic rate (or None) -> a proc record.

    The chance written in the tooltip is Forever's own and comes first; then the cmangos rate;
    an item cmangos lacks gets the Classic default for a chance on hit, or on a ranged weapon
    3 per minute, the rate of the Classic ranged-weapon procs (placeholder)."""
    p = {"name": name}
    if "chance_percent" in effect:
        p["chance_percent"] = effect["chance_percent"]
        status, source = "sourced", f"{where}: {effect['chance_percent']}% chance"
    elif rate and rate.get("procs_per_minute"):
        p["procs_per_minute"] = rate["procs_per_minute"]
        status, source = "sourced", (f"{CMANGOS}: spell {rate['spell_id']} {rate['spell']} "
                                     f"({rate['procs_per_minute']:g} per minute); {where}: the effect; {NOT_CHECKED}")
    elif rate and rate["proc_chance"] <= 100:
        p["chance_percent"] = rate["proc_chance"]
        status, source = "sourced", (f"{CMANGOS}: spell {rate['spell_id']} {rate['spell']} "
                                     f"({rate['proc_chance']}% chance); {where}: the effect; {NOT_CHECKED}")
    elif rate:
        p["normalized"] = True
        status, source = "sourced", (f"{CMANGOS}: spell {rate['spell_id']} {rate['spell']} (chance 101: "
                                     f"1.8 x weapon speed % in the main hand, 1.6 x in the off hand); {where}: the effect; "
                                     f"{NOT_CHECKED}")
    elif ranged:
        p["procs_per_minute"] = 3
        status, source = "placeholder", (f"{where}: the effect; no rate known: 3 per minute on ranged hits, the rate "
                                         "cmangos gives the Classic ranged-weapon procs (Shadow Shot, Fire Blast, ...)")
    else:
        p["normalized"] = True
        status, source = "placeholder", (f"{where}: the effect; no rate known: the Classic default for a chance on hit "
                                         "(1.8 x weapon speed % in the main hand, 1.6 x in the off hand)")
    p.update({k: effect[k] for k in PROC_FIELDS if k in effect})
    p["damage_school"], p["damage_kind"] = effect.get("school", "physical"), "item_proc"
    p["status"], p["source"] = status, source
    return p


def sort_effects(texts, owner, rate, proc=None, ranged=False, where="fc-site tooltip"):
    """Effect lines -> ([{text, kind, simulated}], proc, use). The first proc the engine can run
    becomes `proc` (unless one is given), an on-use stat buff becomes `use`. A ranged weapon's
    proc triggers on ranged attacks only (the engine's `ranged_only`)."""
    out, use, claimed = [], None, False
    for text in texts:
        c = classify(text)
        e = {"text": text, "kind": c["kind"]}
        if c["kind"] in PROC_KINDS and not claimed:
            proc = proc or make_proc(owner, c, rate, where, ranged)
            claimed = e["simulated"] = True
        elif c["kind"] == "on_use" and use is None:
            use = {k: c[k] for k in ("attack_power", "strength", "agility", "crit_percent", "haste_percent", "duration",
                                     "cooldown") if k in c}
            use.update(status="sourced", source=f"{where}: the effect and its cooldown")
            e["simulated"] = True
        elif c["kind"] == "creature_attack_power":
            e["simulated"] = True  # read into an attack_power_vs_<creature> stat
        out.append(e)
    return out, (proc if claimed else None), use


# ---------------------------------------------------------------- cache and fetch

def cache_name(path):
    return re.sub(r"[^A-Za-z0-9._-]", "_", path.strip("/").replace("/", "__") or "index") + ".html"


def cache_path(cache_dir, path):
    return os.path.join(cache_dir, cache_name(path))


def read_cached(cache_dir, path):
    p = cache_path(cache_dir, path)
    if os.path.exists(p):
        with open(p, encoding="utf-8") as f:
            return f.read()
    return None


class Fetcher:
    def __init__(self, cache_dir):
        self.dir = cache_dir
        self.last = 0.0
        self.requests = 0
        self.errors = 0
        os.makedirs(cache_dir, exist_ok=True)

    def log(self, msg):
        with open(os.path.join(self.dir, "errors.log"), "a", encoding="utf-8") as f:
            f.write(msg + "\n")

    def get(self, path):
        """Return the page text, from the cache when present. None on failure."""
        if path.startswith(DISALLOWED) or path.split("?")[0].rstrip("/") in [d.rstrip("/") for d in DISALLOWED]:
            raise ValueError("robots.txt disallows " + path)
        cached = read_cached(self.dir, path)
        if cached is not None:
            return cached
        for attempt, backoff in enumerate((0, 3, 10, 30)):
            time.sleep(backoff)
            wait = DELAY - (time.monotonic() - self.last)
            if wait > 0:
                time.sleep(wait)
            self.last = time.monotonic()
            self.requests += 1
            try:
                req = urllib.request.Request(BASE + path, headers={"User-Agent": UA})
                with urllib.request.urlopen(req, timeout=60) as r:
                    text = r.read().decode("utf-8")
                tmp = cache_path(self.dir, path) + ".part"
                with open(tmp, "w", encoding="utf-8") as f:
                    f.write(text)
                os.replace(tmp, cache_path(self.dir, path))
                return text
            except urllib.error.HTTPError as e:
                if e.code == 404:
                    self.log(f"404 {path}")
                    self.errors += 1
                    return None
                err = f"HTTP {e.code}"
            except Exception as e:  # network error, timeout
                err = repr(e)
        self.log(f"FAILED {path}: {err}")
        self.errors += 1
        return None


# ---------------------------------------------------------------- page parsing

def next_payload(page):
    """Join the Next.js flight chunks of a page into one string."""
    parts = re.findall(r'self\.__next_f\.push\(\[1,"(.*?)"\]\)</script>', page, re.S)
    return "".join(json.loads('"' + p + '"') for p in parts)


def page_title(page):
    m = re.search(r"<h1[^>]*>(.*?)(?:<!-- -->)?\s*<small", page, re.S)
    if not m:
        m = re.search(r"<h1[^>]*>(.*?)</h1>", page, re.S)
    return htmllib.unescape(re.sub(r"<[^>]+>", "", m.group(1))).strip() if m else None


def parse_loot_page(page):
    """A dungeon or raid page -> (display name, [boss dicts])."""
    payload = next_payload(page)
    i = payload.find('"bosses":[')
    if i < 0:
        return page_title(page), []
    bosses, _ = json.JSONDecoder().raw_decode(payload, i + len('"bosses":'))
    return page_title(page), bosses


def parse_set_page(page):
    """A /sets/<id>/<slug> page -> {id, name, items, bonuses}, or None."""
    payload = next_payload(page)
    i = payload.find('"sets":[')
    if i < 0:
        return None
    sets, _ = json.JSONDecoder().raw_decode(payload, i + len('"sets":'))
    if not sets:
        return None
    s = sets[0]
    bonuses = []
    for text in s.get("bonus", []):
        m = re.fullmatch(r"\((\d+)\) Set: (.+)", text.strip())
        if not m:
            continue
        t = parse_tooltip(["Equip: " + m.group(2)])
        b = {"pieces": int(m.group(1)), "stats": t["stats"]}
        if t.get("effects"):
            b["effects"] = [e.removeprefix("Equip: ") for e in t["effects"]]
        bonuses.append(b)
    return {"id": s["id"], "name": s["name"], "items": [p[0] for p in s.get("pieces", [])], "bonuses": bonuses}


def links(page, prefix):
    return sorted(set(re.findall(r'href="(' + re.escape(prefix) + r'[^"#?]+)"', page)))


def parse_quest_rows(page):
    """A /quests/<category> page -> [(quest name, [(item id, slug)])]."""
    rows = []
    for seg in page.split('class="il-row qs-row"')[1:]:
        m = re.search(r'href="/quest/\d+/[^"]*">(.*?)</a>', seg, re.S)
        if not m:
            continue
        name = htmllib.unescape(re.sub(r"<[^>]+>", "", m.group(1))).strip()
        gets = seg.split('class="qs-gets"', 1)[-1]
        items = [(int(a), b) for a, b in re.findall(r'href="/item/(\d+)/([^"]*)"', gets)]
        rows.append((name, items))
    return rows


def parse_list_page(page):
    """An /items/list/N page -> [{id, slug, name, quality, slot, item_level}]."""
    out = []
    for q, iid, slug, name, small in re.findall(
            r'<li><a class="q(\d)" href="/item/(\d+)/([^"]*)">(.*?)</a><small>(.*?)</small></li>', page, re.S):
        small = re.sub(r"<em>.*?</em>", "", small)
        bits = [htmllib.unescape(re.sub(r"<[^>]+>", "", b)).strip() for b in small.split(", ")]
        ilvl = None
        if bits and (m := re.fullmatch(r"item level (\d+)", bits[-1])):
            ilvl = int(m.group(1))
            bits = bits[:-1]
        out.append({"id": int(iid), "slug": slug, "name": htmllib.unescape(name), "quality": int(q),
                    "slot": ", ".join(bits[1:]) or None, "item_level": ilvl})
    return out


def line_text(inner):
    spans = re.findall(r"<span>(.*?)</span>", inner, re.S)
    if spans and re.fullmatch(r"(?:<span>.*?</span>)+", inner.strip(), re.S):
        return "\t".join(htmllib.unescape(re.sub(r"<[^>]+>", "", s)) for s in spans)
    return htmllib.unescape(re.sub(r"<[^>]+>", "", inner))


def parse_from_block(page):
    """The "Where it comes from" block of an item page -> sources the dungeon, raid and quest pages
    do not give: creature drops seen in game, vendors and quartermasters (a reputation). Groups
    marked "in Classic" are Classic data, not Forever, and are left out."""
    m = re.search(r'<section class="it-from" aria-labelledby="h-from">(.*?)</section>', page, re.S)
    if not m:
        return []
    body = m.group(1).replace("<!-- -->", "")
    out = []

    def add(src):
        if src not in out:
            out.append(src)

    def text(x):
        return htmllib.unescape(re.sub(r"<[^>]+>", "", x)).strip()

    for head, rows in re.findall(r'<div class="it-from-group"><h3>(.*?)</h3><ul>(.*?)</ul>', body, re.S):
        head = text(head)
        if head.endswith("in Classic"):
            continue
        for li in re.findall(r"<li>(.*?)</li>", rows, re.S):
            who = re.search(r"<(?:b|a)[^>]*>(.*?)</(?:b|a)>", li, re.S)
            where = re.search(r"<span>(.*?)</span>", li, re.S)
            who, where = text(who.group(1)) if who else "", text(where.group(1)) if where else ""
            if head == "Sold by a vendor":
                add({"type": "vendor", "vendor": who, "zone": re.sub(r"\s*\(.*$", "", where)})
            elif head == "Sold by a quartermaster":
                rep = re.search(r"At (\w+) with (.+)$", where)
                add({"type": "reputation", "faction": rep.group(2)} if rep else {"type": "vendor", "vendor": who, "zone": re.sub(r"\s*\(.*$", "", where)})
            elif head == "Creature drop":
                add({"type": "world", "zone": where})
            elif head == "From a rare":
                add({"type": "world", "zone": where, "creature": who})
    return out


def parse_item_page(page):
    """An /item/<id>/<slug> page -> {forever: [...]|None, classic: [...]|None, hidden, verdict, icon}."""
    res = {"forever": None, "classic": None, "hidden": False, "verdict": None, "icon": None,
           "name": None, "quality": None, "item_level": None, "crafted": None,
           "from": parse_from_block(page)}
    # A crafted item links its recipe ("formula") and the profession page.
    m = re.search(r'"formula":\{"id":\d+.{0,600}?"favorHref":"/professions/([a-z-]+)', next_payload(page), re.S)
    if m:
        res["crafted"] = m.group(1)
    m = re.search(r'class="it-verdict it-status-(\w+)', page)
    if m:
        res["verdict"] = m.group(1)
    for seg in re.split(r'<div class="it-tip', page)[1:]:
        label = re.search(r'class="it-label">(.*?)</div>', seg, re.S)
        label = htmllib.unescape(re.sub(r"<[^>]+>", "", label.group(1))) if label else ""
        body = seg.split('class="it-body"', 1)
        lines = []
        if len(body) == 2:
            for inner in re.findall(r'<div class="it-line [^"]*">(.*?)</div>', body[1].split("</div></div>")[0] + "</div>", re.S):
                lines.append(line_text(inner))
            if not lines:
                lines = [line_text(x) for x in re.findall(r'<div class="it-line [^"]*">(.*?)</div>', body[1], re.S)]
        if label.startswith("Classic") and res["classic"] is None:
            res["classic"] = lines
            m = re.search(r'class="it-icon" src="/icon/([^"./]+)', seg)
            if m and not res["icon"]:
                res["icon"] = m.group(1)
            m = re.search(r'class="it-name q(\d)">(.*?)</div>', seg, re.S)
            if m:
                res["quality"], res["name"] = int(m.group(1)), htmllib.unescape(re.sub(r"<[^>]+>", "", m.group(2)))
            m = re.search(r'class="it-ilvl">Item level (\d+)', seg)
            if m:
                res["item_level"] = int(m.group(1))
        elif label.startswith("Forever") and res["forever"] is None:
            res["forever"] = lines
    if ("Blizzard has not revealed this item in Forever yet" in page or res["verdict"] == "held"
            or re.search(r'class="it-tip it-labelled rv-hidden', page)):
        res["hidden"] = True
        res["forever"] = None
    return res


# ---------------------------------------------------------------- tooltip parsing

STATS = {"strength": "strength", "agility": "agility", "stamina": "stamina", "intellect": "intellect",
         "spirit": "spirit", "armor": "armor"}
SCHOOLS = ("Arcane", "Fire", "Frost", "Holy", "Nature", "Shadow")
EQUIP_SLOTS = {"Head", "Neck", "Shoulder", "Back", "Chest", "Shirt", "Tabard", "Wrist", "Hands", "Waist", "Legs",
               "Feet", "Finger", "Trinket", "One-Hand", "Two-Hand", "Main Hand", "Off Hand", "Held In Off-hand",
               "Ranged", "Thrown", "Ammo", "Projectile", "Quiver", "Bag", "Relic", "Shield"}
REP_RE = re.compile(r"^Requires (.+?) - (Hated|Hostile|Unfriendly|Neutral|Friendly|Honored|Revered|Exalted)$")


def snake(s):
    return re.sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")


def singular(word):
    w = word.lower()
    if w.endswith("ves"):
        return w[:-3] + "f"
    if w.endswith("xes"):
        return w[:-2]
    return w[:-1] if w.endswith("s") else w


def skill_key(name):
    parts = snake(name).split("_")
    parts[-1] = singular(parts[-1])
    return "skill_" + "_".join(parts)


def num(s):
    f = float(s.replace(",", ""))
    return int(f) if f == int(f) and "." not in s else f


# (regex, stat keys) for "Equip:" lines. The number is group 1 unless a pattern has two groups.
EQUIP_PATTERNS = [
    (r"Equip: \+(\d+) ranged Attack Power\.?", ("ranged_attack_power",)),
    (r"Equip: \+(\d+) Attack Power\.?", ("attack_power",)),
    # The zone bonus never applies in a raid: the base value counts.
    (r"Equip: \+(\d+) Attack Power\. This effect is (?:doubled|tripled) in [\w ]+ areas\.", ("attack_power",)),
    (r"Equip: \+(\d+) Weapon Damage\.?", ("weapon_damage",)),
    (r"Equip: Improves your chance to get a critical strike by (\d+(?:\.\d+)?)%\.?", ("crit_percent",)),
    (r"Equip: Improves your chance to get a critical strike with melee and ranged attacks by (\d+(?:\.\d+)?)%\.?", ("crit_percent",)),
    (r"Equip: Improves your chance to get a critical strike with melee attacks by (\d+(?:\.\d+)?)%\.?", ("melee_crit_percent",)),
    (r"Equip: Increases your attack speed and casting speed by (\d+(?:\.\d+)?)%\.?", ("haste_percent",)),
    (r"Equip: Improves your chance to hit by (\d+(?:\.\d+)?)%\.?", ("hit_percent",)),
    (r"Equip: Improves your chance to get a critical strike with spells by (\d+(?:\.\d+)?)%\.?", ("spell_crit_percent",)),
    (r"Equip: Improves your chance to hit with spells by (\d+(?:\.\d+)?)%\.?", ("spell_hit_percent",)),
    (r"Equip: Increases damage done by magical spells and effects by up to (\d+)\.?", ("spell_damage",)),
    *((rf"Equip: Increases damage done by {s} spells and effects by up to (\d+)\.?", (s.lower() + "_spell_damage",))
      for s in SCHOOLS),
    *((rf"Equip: Increases damage done to {kinds} by magical spells and effects by up to (\d+)\.?", ("spell_damage_vs_" + c,))
      for kinds, c in CREATURES.items()),
    *((rf"Equip: Increases damage done by your spells and effects by up to (\d+) when fighting {kinds}\.?", ("spell_damage_vs_" + c,))
      for kinds, c in CREATURES.items()),
    (r"Equip: Increases healing done by magical spells and effects by up to (\d+)\.?", ("healing",)),
    (r"Equip: Increases damage and healing done by magical spells and effects by up to (\d+)\.?",
     ("spell_damage", "healing")),
    (r"Equip: Increases spell damage and healing by up to (\d+)\. Grants an additional (\d+) spell damage against Demons\.?",
     ("spell_damage", "spell_damage_vs_demon")),
    (r"Equip: Increases healing done by spells and effects by up to (\d+)\.?", ("healing",)),
    (r"Equip: Increases healing done by up to (\d+) and damage done by up to (\d+) for all magical spells and effects\.?",
     ("healing", "spell_damage")),
    (r"Equip: Increases damage done by up to (\d+) and healing done by up to (\d+) for all magical spells and effects\.?",
     ("spell_damage", "healing")),
    (r"Equip: Restores (\d+) mana per 5 sec\.?", ("mp5",)),
    (r"Equip: Increased Defense \+(\d+)\.?", ("defense",)),
    (r"Equip: Increases your chance to dodge an attack by (\d+(?:\.\d+)?)%\.?", ("dodge_percent",)),
    (r"Equip: Increases your chance to parry an attack by (\d+(?:\.\d+)?)%\.?", ("parry_percent",)),
    (r"Equip: Increases your chance to block attacks with a shield by (\d+(?:\.\d+)?)%\.?", ("block_percent",)),
    (r"Equip: Increases the block value of your shield by (\d+)\.?", ("block_value",)),
    # Forever's expertise: the target dodges and parries less.
    (r"Equip: Reduces (?:the )?chance (?:for your (?:melee )?attacks )?to be Dodged or Parried by (\d+(?:\.\d+)?)%\.?",
     ("dodge_reduction_percent",)),
]
EQUIP_PATTERNS = [(re.compile(p + "$", re.I), k) for p, k in EQUIP_PATTERNS]
WEAPON_SKILLS = {"dagger", "sword", "two_handed_sword", "mace", "two_handed_mace", "axe", "two_handed_axe", "bow",
                 "crossbow", "gun", "staff", "polearm", "fist_weapon", "thrown", "wand"}
CONDITIONAL_RE = (r"(Equip: .+?\.) (?:This effect is (?:doubled|tripled) |When you have not moved |In \w+ areas, gain |"
                  r"Allows the acquisition of Scourgestones)")
SKILL_RE = re.compile(r"^Equip: Increased ([A-Za-z' -]+?) \+(\d+)\.?$")
PLAIN_RE = re.compile(r"^\+(\d+) (.+?)\.?$")
PLAIN_NAMES = {"ranged attack power": "ranged_attack_power", "attack power": "attack_power",
               "defense": "defense", "healing": "healing", "healing spells": "healing",
               "spell damage": "spell_damage", "damage and healing spells": None,
               "mana per 5 sec": "mp5", "mana every 5 sec": "mp5"}
# Stats read from "Equip:" lines that once stayed effects; such an item still counts as special.
EQUIP_ONLY_STATS = ("weapon_damage", "dodge_reduction_percent", "melee_crit_percent", "haste_percent")
EFFECT_PREFIXES = ("Equip:", "Use:", "Chance on hit:", "Chance on")
USE_OR_PROC = ("Use:", "Chance on")


def parse_tooltip(lines):
    """Forever or Classic tooltip lines -> partial item record (no id, name or sources)."""
    r = {"stats": {}}
    stats = r["stats"]
    effects, extra = [], []

    def add(key, n):
        n = round(stats.get(key, 0) + n, 4)
        stats[key] = int(n) if n == int(n) else n

    for raw in lines:
        line = raw.strip()
        if not line:
            continue
        if m := re.fullmatch(r"Unique(?:-Equipped)?(?:: (.+?))?(?: \((\d+)\))?", line):
            r["unique"] = True
            if m.group(1):
                r["unique_category"] = m.group(1)
            if m.group(2):
                r["unique_count"] = int(m.group(2))
            continue
        if "\t" in line and not line.startswith("Sell") and "slot" not in r:
            slot, typ = line.split("\t", 1)
            if slot in EQUIP_SLOTS:
                r["slot"], r["type"] = slot, typ.strip()
                continue
        if line in EQUIP_SLOTS and "slot" not in r:
            r["slot"] = line
            continue
        if m := re.fullmatch(r"(\d+) Slot .*", line):
            r["bag_slots"] = int(m.group(1))
            continue
        if m := re.fullmatch(r"(\d[\d,]*) Armor", line):
            add("armor", num(m.group(1)))
        elif m := re.fullmatch(r"(\d[\d,]*) Block", line):
            add("block_value", num(m.group(1)))
        elif m := re.fullmatch(r"(\d+) - (\d+) (?:(" + "|".join(SCHOOLS) + r") )?Damage(?:\tSpeed (\d+\.\d+))?", line):
            w = r.setdefault("weapon", {})
            w["min_damage"], w["max_damage"] = int(m.group(1)), int(m.group(2))
            if m.group(4):
                w["speed"] = float(m.group(4))
            if m.group(3):
                w["school"] = m.group(3)
        elif m := re.fullmatch(r"\+ ?(\d+) - (\d+) (" + "|".join(SCHOOLS) + r") Damage", line):
            extra.append({"school": m.group(3), "min": int(m.group(1)), "max": int(m.group(2))})
        elif m := re.fullmatch(r"(?:Damage set by hand)?\s*Speed (\d+\.\d+)", line.replace("\t", " ")):
            r.setdefault("weapon", {})["speed"] = float(m.group(1))
        elif m := re.fullmatch(r"\((\d+(?:\.\d+)?) damage per second\)", line):
            r["dps"] = float(m.group(1))
        elif m := re.fullmatch(r"Adds (\d+(?:\.\d+)?) damage per second", line):
            r["dps"] = float(m.group(1))
        elif m := re.fullmatch(r"([+-]\d+) (Strength|Agility|Stamina|Intellect|Spirit|Armor)", line):
            add(STATS[m.group(2).lower()], int(m.group(1)))
        elif m := re.fullmatch(r"\+(\d+) (" + "|".join(SCHOOLS) + ") Resistance", line):
            add(m.group(2).lower() + "_resistance", int(m.group(1)))
        elif m := re.fullmatch(r"\+(\d+) All Resistances?", line):
            for s in SCHOOLS:
                add(s.lower() + "_resistance", int(m.group(1)))
        elif m := re.fullmatch(r"Requires Level (\d+)", line):
            r["required_level"] = int(m.group(1))
        elif m := REP_RE.match(line):
            r.setdefault("reputation", []).append(m.group(1))
        elif m := re.fullmatch(r"Classes: (.+)", line):
            r["classes"] = [c.strip() for c in m.group(1).split(",")]
        elif m := re.fullmatch(r"(.+) \(\d+/\d+\)", line):
            r["set"] = m.group(1)
        elif m := re.match(r"Item Level (\d+)$", line):
            r["item_level"] = int(m.group(1))
        elif line.startswith(("Sell Price", "Durability", "Binds ", "Races:", "Requires ", "Set:", "(", "\"", "Quest",
                              "Held In", "Soulbound", "Conjured", "Quest")) or line.endswith("\tQuest"):
            continue
        elif line.startswith("Equip:"):
            # "+1% crit. This effect is doubled in Water.": the first sentence always counts.
            always = re.match(CONDITIONAL_RE, line)
            for pat, keys in EQUIP_PATTERNS:
                if m := pat.match(always.group(1) if always else line):
                    for k, g in zip(keys, m.groups() if len(m.groups()) > 1 else [m.group(1)] * len(keys)):
                        add(k, float(g))
                    if re.search(r"\.\s+\S", line) and "Grants an additional" not in line:
                        effects.append(line)  # a further sentence (a zone bonus) stays as text
                    break
            else:
                if (m := SKILL_RE.match(line)) and skill_key(m.group(1))[6:] in WEAPON_SKILLS:
                    add(skill_key(m.group(1)), int(m.group(2)))
                elif m := re.fullmatch(r"Equip: ([+-]\d+) (Strength|Agility|Stamina|Intellect|Spirit)\.?", line):
                    add(STATS[m.group(2).lower()], int(m.group(1)))
                elif (c := classify(line))["kind"] == "creature_attack_power":
                    # Attack power against one creature type, as a stat; a further sentence
                    # (Scourgestones) keeps the line.
                    add("attack_power_vs_" + c["creature"], c["attack_power"])
                    if re.search(r"\.\s+\S", line):
                        effects.append(line)
                else:
                    effects.append(line)
        elif line.startswith(EFFECT_PREFIXES):
            effects.append(line)
        elif (m := PLAIN_RE.match(line)) and m.group(2).lower() in PLAIN_NAMES and PLAIN_NAMES[m.group(2).lower()]:
            add(PLAIN_NAMES[m.group(2).lower()], int(m.group(1)))
        else:
            effects.append(line)  # unrecognised line: keep the text rather than lose it
    if extra:
        r.setdefault("weapon", {})["extra_damage"] = extra
    if effects:
        r["effects"] = effects
    return r


# ---------------------------------------------------------------- enchants

# Enchanting recipe group -> the item slots it can go on.
ENCHANT_SLOTS = {"Bracer": ["Wrist"], "Chest": ["Chest"], "Cloak": ["Back"], "Boots": ["Feet"], "Gloves": ["Hands"],
                 "Necklace": ["Neck"], "Shield": ["Shield"], "Off-Hand": ["Held In Off-hand"],
                 "Weapon": ["One-Hand", "Main Hand", "Off Hand", "Two-Hand"], "2H Weapon": ["Two-Hand"]}
ENCHANT_STATS = {"strength": "strength", "agility": "agility", "stamina": "stamina", "intellect": "intellect",
                 "spirit": "spirit", "armor": "armor", "defense": "defense", "weapon damage": "weapon_damage",
                 "attack power": "attack_power", "ranged attack power": "ranged_attack_power",
                 "healing spells": "healing", "healing": "healing", "spell damage": "spell_damage",
                 "damage spells": "spell_damage",
                 "blocking": "block_percent", "dodge": "dodge_percent", "attack speed": "haste_percent",
                 "haste": "haste_percent", "hit": "hit_percent", "critical strike": "crit_percent",
                 # Flat damage on every hit against that creature type (cmangos aura 59).
                 "beastslaying": "weapon_damage_vs_beast", "elemental slayer": "weapon_damage_vs_elemental"}


def enchant_stats(text):
    """'+6 Intellect and +5 Spirit', 'Stamina +2', 'Mana Regen 4 per 5 sec.' -> (stats, leftover text or None)."""
    stats = {}
    for part in re.split(r",? and |, |/", text.strip().rstrip(".")):
        part = part.strip()
        if m := re.fullmatch(r"Mana Regen (\d+) per 5 sec", part):
            stats["mp5"] = stats.get("mp5", 0) + int(m.group(1))
            continue
        m = re.fullmatch(r"\+(\d+)(%)? (.+)", part) or re.fullmatch(r"(.+?) \+(\d+)(%)?", part)
        if not m:
            return {}, text
        if part.startswith("+"):
            n, name = int(m.group(1)), m.group(3)
        else:
            name, n = m.group(1), int(m.group(2))
        key = name.lower()
        if key == "all stats":
            for st in ("strength", "agility", "stamina", "intellect", "spirit"):
                stats[st] = stats.get(st, 0) + n
        elif key == "spell power":
            for st in ("spell_damage", "healing"):
                stats[st] = stats.get(st, 0) + n
        elif key in ("all resistances", "all resistance"):
            for sc in SCHOOLS:
                stats[sc.lower() + "_resistance"] = n
        elif key.removesuffix(" resistance").title() in SCHOOLS and key.endswith(" resistance"):
            stats[key.replace(" ", "_")] = n
        elif key.removesuffix(" spell damage").removesuffix(" damage").title() in SCHOOLS and key.endswith(" damage"):
            stats[key.split()[0] + "_spell_damage"] = n
        elif key in ENCHANT_STATS:
            stats[ENCHANT_STATS[key]] = stats.get(ENCHANT_STATS[key], 0) + n
        else:
            return {}, text
    return stats, None


def parse_enchanting_page(page):
    """The enchanting profession page -> enchant records."""
    payload = next_payload(page)
    i = payload.find('"enchants":[')
    if i < 0:
        return []
    out = []
    for e in json.JSONDecoder().raw_decode(payload, i + len('"enchants":'))[0]:
        stats, effect = enchant_stats(e["text"])
        r = {"name": e["name"], "profession": "enchanting", "group": e["group"],
             "slots": ENCHANT_SLOTS.get(e["group"], []), "skill": e.get("learn"),
             "forever": "new" if e.get("isNew") else "same", "status": "sourced", "stats": stats}
        if effect:
            r["effect"] = effect
        out.append(r)
    return out


SCOPE_RE = (
    (re.compile(r"increases its damage by (\d+)\."), "weapon_damage"),
    (re.compile(r"increases its critical strike chance by (\d+)%\."), "crit_percent"),
    (re.compile(r"increases its chance to hit by (\d+)%\."), "hit_percent"),
)


def parse_engineering_page(page):
    """The engineering profession page -> scope records (permanent ranged weapon enchants)."""
    payload = next_payload(page)
    names = {int(k): json.loads('"' + v + '"') for k, v in re.findall(r'"(\d+)":\{"n":"((?:[^"\\]|\\.)*)"', payload)}
    dec, out, seen = json.JSONDecoder(), [], set()
    for m in re.finditer(r'\{"spell":', payload):
        try:
            rec, _ = dec.raw_decode(payload, m.start())
        except ValueError:
            continue
        effect = rec.get("effect") or ""
        if "permanent scope" not in effect or rec["id"] in seen:
            continue
        seen.add(rec["id"])
        stats = {key: int(x.group(1)) for pat, key in SCOPE_RE if (x := pat.search(effect))}
        r = {"name": names.get(rec["id"], f"Scope {rec['id']}"), "item_id": rec["id"], "profession": "engineering",
             "group": "Scope", "slots": ["Ranged"], "skill": rec.get("learn"),
             "forever": "new" if rec.get("isNew") else "same", "status": "sourced", "stats": stats}
        if not stats:
            r["effect"] = effect
        out.append(r)
    return out


# ---------------------------------------------------------------- build

def build(cache_dir, out_path):
    drops = {}      # item id -> list of source dicts
    payload_items = {}  # item id -> payload record
    tokens = {}     # (slot, class) -> the sources of its Tier 1 token
    for group, kind, key in (("dungeons", "dungeon", "dungeon"), ("raids", "raid", "raid")):
        index = read_cached(cache_dir, "/" + group)
        if index is None:
            continue
        for path in links(index, "/" + group + "/"):
            page = read_cached(cache_dir, path)
            if page is None:
                continue
            name, bosses = parse_loot_page(page)
            for b in bosses:
                for it in b.get("items", []):
                    payload_items.setdefault(it["i"], it)
                    # A raid page also lists its trash loot and the drops whose boss is not known yet.
                    if b.get("kind") != "boss" and kind != "raid":
                        continue
                    s = {"type": kind, key: name, "boss": b["name"]}
                    if m := TOKEN.fullmatch(it["n"]):
                        classes = next(x for x in it["x"] if x.startswith("Classes: "))[9:].split(", ")
                        for c in classes:
                            tokens.setdefault((TOKEN_SLOT[m.group(1)], c), []).append({**s, "note": it["n"]})
                    if s not in drops.setdefault(it["i"], []):
                        drops[it["i"]].append(s)
    quest_src = {}
    qindex = read_cached(cache_dir, "/quests")
    if qindex is not None:
        for path in links(qindex, "/quests/"):
            if path in CLOSED_QUEST_PAGES:
                continue
            page = read_cached(cache_dir, path)
            if page is None:
                continue
            for qname, items in parse_quest_rows(page):
                if qname in CLOSED_QUESTS:
                    continue
                for iid, _ in items:
                    s = {"type": "quest", "quest": qname}
                    if s not in quest_src.setdefault(iid, []):
                        quest_src[iid].append(s)
    listed = {}
    for n in range(1, 26):
        page = read_cached(cache_dir, f"/items/list/{n}")
        if page:
            for e in parse_list_page(page):
                listed[e["id"]] = e
    pages = {}
    for fn in os.listdir(cache_dir):
        if m := re.match(r"item__(\d+)__", fn):
            with open(os.path.join(cache_dir, fn), encoding="utf-8") as f:
                pages[int(m.group(1))] = parse_item_page(f.read())

    tier_1 = set()
    for path in links(read_cached(cache_dir, "/sets") or "", "/sets/"):
        if int(path.split("/")[2]) in TIER_1_SETS and (page := read_cached(cache_dir, path)):
            tier_1 |= set((parse_set_page(page) or {}).get("items", []))

    rates, proc_names = load_rates(), {}
    items, skipped = [], {"no_tooltip": 0, "not_equippable": 0, "junk": 0, "plain_white_or_green": 0,
                         "below_level_50": 0, "no_source": 0}
    for iid in sorted(set(payload_items) | set(pages) | set(quest_src) | set(listed)):
        p, pg, li = payload_items.get(iid), pages.get(iid), listed.get(iid, {})
        # hidden: the page says so, or the loot table marks the item as missing in Forever
        hidden = bool(pg and (pg["hidden"] or pg["verdict"] == "held")) or bool(p and p.get("t") == "missing")
        fx = None if hidden else ((pg or {}).get("forever") or (p or {}).get("x"))
        cx = (pg or {}).get("classic") or (p or {}).get("y") or ((p or {}).get("x") if hidden else None)
        tip = fx or cx
        if not tip:
            skipped["no_tooltip"] += 1
            continue
        t = parse_tooltip(tip)
        quality = p["q"] if p else li.get("quality", (pg or {}).get("quality"))
        if quality is None:
            quality = 1
        # Poor items, and the game's internal test gear ("90 Epic Rogue Neck").
        if quality == 0 or int(iid) in UNOBTAINABLE or TEST_ITEM.match((p or {}).get("n") or li.get("name") or (pg or {}).get("name") or ""):
            skipped["junk"] += 1
            continue
        slot = t.get("slot") or (p or {}).get("s") or li.get("slot")
        if p and p.get("c") in (12,) or not (t.get("slot") or slot in EQUIP_SLOTS):
            skipped["not_equippable"] += 1
            continue
        if slot == "Bag":
            skipped["not_equippable"] += 1
            continue
        # From level 50: blue and better gear, and white or green gear with a special effect
        # (use, proc, non-stat equip line) or in a set. Below 50: only gear with a use or
        # proc effect, such as an on-use trinket. Random-suffix greens ("of the Falcon") show
        # no bonus on the site, so they fall out too. Ammo and quivers are always kept.
        effects = t.get("effects", [])
        # An effect read into a stat (Forever's expertise, creature attack power) still makes the item special.
        special = any(e.startswith(EFFECT_PREFIXES) for e in effects) or any(
            k in EQUIP_ONLY_STATS or k.startswith("attack_power_vs_") for k in t["stats"])
        use_or_proc = any(e.startswith(USE_OR_PROC) for e in effects)
        req = t.get("required_level", (p or {}).get("r") or 0)
        # Forever tooltips leave out the level line for much of the gear (Darkmantle, Mark of
        # Fordring). A quest reward has none because the quest holds the requirement, so it
        # never fails the level floor; other gear without the line is judged by its item level.
        level_exempt = not req and bool(quest_src.get(iid))
        if not req:
            req = (p or {}).get("l") or li.get("item_level") or (pg or {}).get("item_level") or t.get("item_level") or 0
        if slot not in ALWAYS_KEPT_SLOTS:
            if req < LEVEL_FLOOR and not use_or_proc and not level_exempt:
                skipped["below_level_50"] += 1
                continue
            if quality <= 2 and "set" not in t and not special:
                skipped["plain_white_or_green"] += 1
                continue
        if fx:
            forever = (p or {}).get("t") or (pg or {}).get("verdict")
            if forever not in ("same", "changed", "new"):
                forever = "same"
        else:
            forever = "hidden"
        rec = {"id": iid, "name": (p or {}).get("n") or li.get("name") or (pg or {}).get("name"), "quality": quality,
               "item_level": (p or {}).get("l") or li.get("item_level") or (pg or {}).get("item_level") or t.get("item_level"),
               "required_level": t.get("required_level", (p or {}).get("r") or 0),
               "slot": slot, "type": t.get("type"),
               "icon": (p or {}).get("k") or (pg or {}).get("icon"),
               "forever": forever, "status": "sourced" if fx else "placeholder"}
        if rec["type"] is None:
            del rec["type"]
        if rec["icon"] is None:
            del rec["icon"]
        rec["stats"] = dict(sorted(t["stats"].items()))
        if slot == "Ammo":
            rec.pop("weapon", None)
            t.pop("weapon", None)
            dps = t.get("dps")
            if dps is None and cx:  # Forever ammo says "Damage set by hand"; Classic gives the figure
                dps = parse_tooltip(cx).get("dps")
                if dps is not None:
                    rec["ammo_dps_source"] = "classic"
            if dps is not None:
                rec["ammo_dps"] = dps
        for k in ("weapon", "bag_slots", "classes", "set"):
            if k in t:
                rec[k] = t[k]
        for k in ("unique", "unique_count", "unique_category"):
            if k in t:
                rec[k] = t[k]
        if t.get("effects"):
            name = snake(rec["name"])
            if proc_names.setdefault(name, iid) != iid:
                name = f"{name}_{iid}"
            rec["effects"], proc, use = sort_effects(t["effects"], name, rates.get(iid), ITEM_PROCS.get(iid),
                                                    ranged=slot == "Ranged")
            if proc:
                rec["proc"] = proc
            if use:
                rec["use"] = use
        src = list(drops.get(iid, [])) + [s for s in quest_src.get(iid, []) if s not in drops.get(iid, [])]
        for f in t.get("reputation", []):
            if f in CLOSED_FACTIONS:
                continue
            src.append({"type": "reputation", "faction": f})
        if pg and pg.get("crafted"):
            src.append({"type": "crafted", "profession": pg["crafted"]})
        for extra in EXTRA_SOURCES.get(iid, []):
            src.append(extra)
        for (vendor, zone), ids in VENDOR_ITEMS.items():
            if iid in ids:
                src.append({"type": "vendor", "vendor": vendor, "zone": zone})
        for f in (pg or {}).get("from", []):
            # A creature drop without a zone says nothing; a faction that is closed is skipped as above.
            if f not in src and not (f["type"] == "world" and not f["zone"]) and f.get("faction") not in CLOSED_FACTIONS:
                src.append(f)
        if not src and iid in tier_1 and (rec["item_level"] or 0) >= TIER_1_ITEM_LEVEL:
            src = tokens.get((slot, (rec.get("classes") or [None])[0])) or [NO_TOKEN]
        # Only gear obtainable in Forever now: a drop in a Forever dungeon or raid, a quest
        # reward, a reputation reward or a recipe. Classic raid, world and PvP loot have none.
        if not src and slot not in ALWAYS_KEPT_SLOTS:
            skipped["no_source"] += 1
            continue
        rec["sources"] = src
        items.append(rec)
    sets = []
    index = read_cached(cache_dir, "/sets")
    for path in links(index or "", "/sets/"):
        page = read_cached(cache_dir, path)
        if page and (st := parse_set_page(page)):
            sets.append(st)
    kept = {rec["id"] for rec in items}
    sets = [st for st in sets if any(i in kept for i in st["items"])]
    sets.sort(key=lambda st: st["id"])
    for st in sets:
        for b in st["bonuses"]:
            if b.get("effects"):
                name = f"{snake(st['name'])}_{b['pieces']}"
                b["effects"], proc, _ = sort_effects(b["effects"], name, None, SET_PROCS.get((st["id"], b["pieces"])),
                                                     where="fc-site set page")
                if proc:
                    b["proc"] = proc
    set_of = {iid: st["id"] for st in sets for iid in st["items"]}
    for rec in items:
        if rec["id"] in set_of:
            rec["set_id"] = set_of[rec["id"]]
    enchants = []
    for path, parse in zip(ENCHANT_PAGES, (parse_enchanting_page, parse_engineering_page)):
        page = read_cached(cache_dir, path)
        if page:
            enchants += parse(page)
    for e in enchants:
        if e["name"] in ENCHANT_PROCS:
            e["proc"] = ENCHANT_PROCS[e["name"]]
    out = {"source": "foreverchanges.pro", "build": BUILD,
           "note": "sourced = the Forever tooltip as listed by the site; placeholder = hidden item, Classic stats stand in. "
                   "Built by scripts/import_items.py; sources come from the site's dungeon, raid and quest pages, "
                   "reputation lines and recipes. Items with none of these are left out as not obtainable in Forever.",
           "items": items, "sets": sets, "enchants": enchants}
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
        f.write("\n")
    if os.path.abspath(out_path) == os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data", "items.json"):
        update_tables()
    return items, skipped, len(listed)


def update_tables():
    """Split the item file into data/db, so the tables hold this import; then run
    `cargo run -p forever-data -- export` to rewrite the files from the tables."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import db_tables
    db_tables.write_item_tables(db_tables.load("items.json"))


# ---------------------------------------------------------------- fetch driver

def item_plan(cache_dir):
    """Item pages to fetch, in priority order: loot without a Forever tooltip, quest rewards, then
    equippable items of the list index."""
    plan, seen = [], set()
    listed = {}
    for n in range(1, 26):
        page = read_cached(cache_dir, f"/items/list/{n}")
        for e in (parse_list_page(page) if page else []):
            listed[e["id"]] = e

    def wanted(iid, ilvl=None, slot=None):
        e = listed.get(iid, {})
        ilvl = ilvl if ilvl is not None else e.get("item_level")
        slot = (slot or e.get("slot") or "").split(", ")[0]
        return ilvl is None or ilvl >= ITEM_LEVEL_FLOOR or slot in ("Trinket",) + ALWAYS_KEPT_SLOTS

    def push(iid, slug, ilvl=None, slot=None):
        if iid not in seen and wanted(iid, ilvl, slot):
            seen.add(iid)
            plan.append(f"/item/{iid}/{slug}")

    for group in ("dungeons", "raids"):
        index = read_cached(cache_dir, "/" + group)
        for path in links(index or "", "/" + group + "/"):
            page = read_cached(cache_dir, path)
            for b in (parse_loot_page(page)[1] if page else []):
                for it in b.get("items", []):
                    if not it.get("x") and it.get("c") != 12:
                        push(it["i"], it["u"], it.get("l"), it.get("s"))
    qindex = read_cached(cache_dir, "/quests")
    for path in links(qindex or "", "/quests/"):
        page = read_cached(cache_dir, path)
        for _, items in (parse_quest_rows(page) if page else []):
            for iid, slug in items:
                push(iid, slug)
    for n in range(1, 26):
        page = read_cached(cache_dir, f"/items/list/{n}")
        for e in (parse_list_page(page) if page else []):
            if e["quality"] >= 2 and e["slot"] and e["slot"].split(", ")[0] in EQUIP_SLOTS | {"Back"}:
                push(e["id"], e["slug"])
    return plan


def fetch(cache_dir, only, limit):
    f = Fetcher(cache_dir)
    for group in ("dungeons", "raids", "quests"):
        if group in only:
            index = f.get("/" + group)
            for path in links(index or "", "/" + group + "/"):
                f.get(path)
    if "sets" in only:
        index = f.get("/sets")
        for path in links(index or "", "/sets/"):
            f.get(path)
    if "enchants" in only:
        for path in ENCHANT_PAGES:
            f.get(path)
    if "lists" in only:
        for n in range(1, 26):
            f.get(f"/items/list/{n}")
    if "items" in only:
        todo = [p for p in item_plan(cache_dir) if read_cached(cache_dir, p) is None]
        if limit is not None:
            todo = todo[:limit]
        print(f"{len(todo)} item pages to fetch")
        for i, path in enumerate(todo, 1):
            f.get(path)
            if i % 50 == 0:
                print(f"  {i}/{len(todo)}", flush=True)
    print(f"requests: {f.requests}, errors: {f.errors} (see errors.log in the cache dir)")


def main(argv):
    if len(argv) >= 3 and argv[1] == "fetch":
        only, limit, rest = set(GROUPS), None, argv[3:]
        while rest:
            if rest[0] == "--only":
                only = set(rest[1].split(","))
                if not only <= set(GROUPS):
                    sys.exit("--only takes: " + ",".join(GROUPS))
                rest = rest[2:]
            elif rest[0] == "--limit":
                limit = int(rest[1])
                rest = rest[2:]
            else:
                sys.exit(__doc__)
        fetch(argv[2], only, limit)
    elif len(argv) == 4 and argv[1] == "build":
        items, skipped, listed = build(argv[2], argv[3])
        print(f"{len(items)} items written; skipped {skipped}; {listed} listed in the index")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv)
