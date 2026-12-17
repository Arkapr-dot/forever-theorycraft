"""Sorts an item, set bonus or enchant effect text into a kind the engine can simulate.

`classify(text)` returns a dict with `kind` and the numbers read from the text:

- `damage_proc`: a chance to deal damage (`min_damage`, `max_damage`, `school`; a damage
  over time part adds `dot_damage` and `dot_seconds`).
- `dot_proc`: a chance to deal damage over time only (`dot_damage`, `dot_seconds`, `school`).
- `extra_attack`: a chance to gain `extra_attacks` attacks.
- `stat_proc`: a chance to gain `attack_power`, `strength`, `haste_percent` or `energy` for
  `duration` seconds (attack power against a creature type: `creature`, `creature_attack_power`).
- `on_use`: a use effect that gives `attack_power`, `strength`, `agility`, `crit_percent` or
  `haste_percent` for `duration` seconds, with a `cooldown` in seconds.
- `creature_attack_power`: `attack_power` against one `creature` type, always on.
- `spell`: changes only spells, healing or mana.
- `utility`: has no effect on damage: resistances, health, movement, professions, effects
  that need the wearer to be struck, and the like.
- `unknown`: may change damage, but the engine has no model for it yet.

A text that names something damage-related and matches no simulated form is `unknown`, so
it stays listed as not simulated. A chance written in the text (`chance_percent`) is Forever's
own number and takes precedence over a Classic rate.
"""
import re

SCHOOLS = ("Physical", "Holyfire", "Holystorm", "Holy", "Fire", "Nature", "Frost", "Shadow", "Arcane", "Lightning")
CREATURES = {
    "beast": "beast", "beasts": "beast", "demon": "demon", "demons": "demon",
    "dragonkin": "dragonkin", "elemental": "elemental", "elementals": "elemental",
    "giant": "giant", "giants": "giant", "humanoid": "humanoid", "humanoids": "humanoid",
    "mechanical": "mechanical", "undead": "undead",
}

# Mentions of something that changes damage; a text with one is never `utility` or `spell`.
DAMAGE_WORDS = re.compile(
    r"damage|attack power|critical|crit\b|chance to hit|hit chance|attack speed|haste|"
    r"extra attack|armor of|enemy's armor|target's armor|armor by \d+\.? stacks|strength|"
    r"agility|all attributes|bleed|weapon skill|dodged|parried|energy|combo point|"
    r"armor of target|armor of the target|decrease the armor",
    re.I,
)
# Effects that need the wearer to be struck, blocked or killed first: the simulated player
# is not attacked, so they never happen.
REACTIVE = re.compile(
    r"when struck|struck in|strikes you|victim of|when the shield blocks|when you block|"
    r"damage taken|absorb|reflects|killing a|melee attack becomes rooted|"
    r"to anyone who strikes|against you|received|falling|from falls|whenever you block|every time you block|"
    r"when you are parried",
    re.I,
)
SPELL_WORDS = re.compile(
    r"spell|healing|heal\b|heals|mana|casting|cast time|holy shock|lightning bolt|"
    r"healing wave|your pet|rage\b",
    re.I,
)
TRIGGER = re.compile(
    r"^(chance on hit:|equip: chance on hit|equip: chance to|equip: (melee and ranged |your )?attacks have a chance|"
    r"equip: your attacks have a chance|chance on hit to|\d+% chance|grants your melee attacks a chance|"
    r"equip: (\d+% )?chance on melee hit|equip: \d+% chance|often |chance on melee attack)",
    re.I,
)
NUM = r"(\d+(?:\.\d+)?)"
# Kinds the engine simulates as a chance on hit.
PROC_KINDS = ("damage_proc", "dot_proc", "extra_attack", "stat_proc")


def _n(s):
    v = float(s)
    return int(v) if v.is_integer() else v


def _school(t):
    for s in SCHOOLS:
        if re.search(rf"\b{s}\b", t):
            return s.lower()
    return None


def _seconds(amount, unit):
    v = float(amount)
    return _n(v * 60 if unit.lower().startswith("min") else v)


def _duration(t, after=0):
    """The first "for N sec" (or "lasts for N sec") at or after position `after`."""
    m = re.search(r"(?:lasts )?for " + NUM + r" (sec|min)", t[after:], re.I)
    return _seconds(*m.groups()) if m else None


def _cooldown(t):
    m = re.search(NUM + r" (Sec|Min) Cooldown", t, re.I)
    return _seconds(*m.groups()) if m else None


def _buff(t):
    """Attack power, Strength and attack speed a buff gives, or None when it gives other things too."""
    out = {}
    m = re.search(r"(?:melee and ranged )?attack power by " + NUM, t, re.I) or re.search(
        NUM + r" attack power(?:,| and| for)", t, re.I
    )
    if m:
        out["attack_power"] = _n(m.group(1))
    m = re.search(r"strength by " + NUM, t, re.I) or re.search(r"gain " + NUM + r" strength", t, re.I)
    if m:
        out["strength"] = _n(m.group(1))
    m = re.search(r"attack speed by " + NUM + "%", t, re.I) or re.search(r"gain " + NUM + r"% attack speed", t, re.I)
    if m:
        out["haste_percent"] = _n(m.group(1))
    m = re.search(r"attack power against (\w+) by an additional " + NUM, t, re.I) or re.search(
        NUM + r" additional attack power against (\w+)", t, re.I
    )
    if m:
        a, b = m.groups()
        creature, ap = (a, b) if not a[0].isdigit() else (b, a)
        if creature.lower() in CREATURES:
            out["creature"] = CREATURES[creature.lower()]
            out["creature_attack_power"] = _n(ap)
    m = re.search(r"restor(?:ing|e) " + NUM + r" energy", t, re.I)
    if m:
        out["energy"] = _n(m.group(1))
    # Anything else damage-related in it (crit, agility, all attributes) is not modelled, and a
    # debuff on the enemy is not a buff.
    if re.search(r"critical|agility|all attributes|guaranteed|enemy's attack power|their attack power", t, re.I):
        return None
    return out or None


def _buff_start(t):
    """Where the buff's own words start, so a stun's "for 2 sec" before it is skipped."""
    m = re.search(r"(attack power|strength|attack speed)", t, re.I)
    return m.start() if m else 0


def classify(text):
    t = text.strip()
    low = t.lower()
    chance = re.search(NUM + r"% chance", t)
    res = {}
    if chance:
        res["chance_percent"] = _n(chance.group(1))

    m = re.match(r"^(?:Equip: )?\+" + NUM + r" Attack Power (?:against|when fighting) (\w+)(?: units| targets)?\.", t) or re.match(
        r"^(?:Equip: )?Increases Attack Power against (\w+) by " + NUM + r"\.$", t
    )
    if m:
        a, b = m.groups()
        ap, creature = (a, b) if a[0].isdigit() else (b, a)
        rest = t[m.end():]
        if creature.lower() in CREATURES and not DAMAGE_WORDS.search(rest):
            return {"kind": "creature_attack_power", "attack_power": _n(ap), "creature": CREATURES[creature.lower()]}

    # Elemental damage on every melee hit: a proc that always happens.
    m = re.match(
        r"^Equip: (?:Melee attacks with this weapon deal|Adds) " + NUM + r"(?: to " + NUM + r")? (\w+) damage to your (?:melee attacks|weapon attack)\.$|"
        r"^Equip: Melee attacks with this weapon deal " + NUM + r"(?: to " + NUM + r")? (\w+) damage\.$",
        t,
    )
    if m:
        g = [x for x in m.groups() if x is not None]
        lo, school = _n(g[0]), g[-1].lower()
        hi = _n(g[1]) if len(g) == 3 else lo
        return {"kind": "damage_proc", "chance_percent": 100, "min_damage": lo, "max_damage": hi, "school": school}

    # Spell-only effects: they change no melee or ranged attack.
    if re.search(r"spells? and effects|spell damage|spell critical|spell hit|spellcast|spell cast|harmful spell|"
                 r"healing|your [\w ]+ spells?\b|by your pet|pet's", t, re.I) and (
        "magical spells" in t
        or not re.search(r"melee|attack power|weapon|ranged|autoattack|strength|agility", t, re.I)
    ):
        return {"kind": "spell"}

    if "damage absorption" in t or (REACTIVE.search(t) and not TRIGGER.search(t)):
        return {"kind": "utility"}
    # The base value is a stat; the zone bonus never applies in a raid.
    if re.match(r"^Equip: \+\d+ Attack Power\. This effect is (?:doubled|tripled) in [\w ]+ areas\.$", t):
        return {"kind": "utility"}
    # Effects on the wearer or on the boss's own attacks: no change to our damage.
    if re.search(
        r"heals? (?:the )?(?:wielder|bearer)|shields the wielder|run speed|removes \d+ bleed|"
        r"increases your armor by|reduces? (?:the )?(?:target enemy's|target's) attack power",
        low,
    ) and not re.search(r"steals|drains (?:the )?target|transfers|to the target|enemies", low):
        return {"kind": "utility"}

    if TRIGGER.search(t) or re.search(r"chance on (melee )?hit|on a successful melee attack|chance on melee attack", low):
        if "extra attack" in low:
            m = re.search(r"(\d+) extra attacks", low)
            res.update(kind="extra_attack", extra_attacks=int(m.group(1)) if m else 1)
            return res
        if not re.search(r"\d", t) and re.search(r"reducing their", low):
            return {"kind": "utility"}  # a debuff on the target that does not change our damage
        buff = _buff(t)
        if re.search(r"damage", low) and re.search(r"granting|strength", low):
            return {"kind": "unknown", **res}  # either damage or a buff (Wax or Wane)
        if buff and _duration(t, _buff_start(t)) and not re.search(r"damage", low):
            res.update(kind="stat_proc", **buff, duration=_duration(t, _buff_start(t)))
            return res
        if buff and "energy" in buff and len(buff) == 1:
            res.update(kind="stat_proc", **buff)
            return res
        # Direct damage: "for 74 to 122 Nature damage", "causing 28 Shadow damage", "dealing 300 Nature damage".
        direct = re.search(NUM + r"(?: to " + NUM + r")? (?:additional )?(?:(" + "|".join(SCHOOLS) + r") )?damage(?! over| every)", t, re.I)
        dot = re.search(r"(?:bleed for |causing |for |additional )?" + NUM + r" (?:(?:" + "|".join(SCHOOLS) + r") )?damage over " + NUM + r" sec", t)
        every = re.search(NUM + r" (?:(" + "|".join(SCHOOLS) + r") )?damage every " + NUM + r" sec for " + NUM + r" sec", t)
        if every:
            per, school, step, length = every.groups()
            dot_damage, dot_seconds = _n(float(per) * float(length) / float(step)), _n(length)
        elif dot:
            dot_damage, dot_seconds = _n(dot.group(1)), _n(dot.group(2))
        else:
            dot_damage = None
        if re.search(r"heals? (the )?wielder|heal yourself|absorb|shields the wielder", low) or re.search(
            r"\d+ \w+ and \d+ \w+ damage", t
        ):
            return {"kind": "unknown", **res}
        if dot_damage is not None and (not direct or (dot and direct.start() == dot.start())):
            res.update(kind="dot_proc", dot_damage=dot_damage, dot_seconds=dot_seconds)
            # A bleed is physical; otherwise the school named, if any.
            school = "physical" if re.search(r"bleed|wound", low) else _school(t)
            if school:
                res["school"] = school
            return res
        if direct and not re.search(r"steals|drains|life from|heals? (yourself|wielder)|to the attacker", low):
            lo = _n(direct.group(1))
            hi = _n(direct.group(2)) if direct.group(2) else lo
            res.update(kind="damage_proc", min_damage=lo, max_damage=hi, school=(direct.group(3) or "Physical").lower())
            if dot_damage is not None and (not dot or dot.start() > direct.start()):
                res.update(dot_damage=dot_damage, dot_seconds=dot_seconds)
            return res

    if low.startswith("use:"):
        # Agility or crit chance for a while; the bonus near an elemental or against Orcs is left out.
        m = re.match(r"^Use: Increase your agility by " + NUM + r" for " + NUM + r" (sec|min)\.", t) or re.match(
            r"^Use: Marks your target, increasing your Critical Strike chance against them by " + NUM
            + r"% for " + NUM + r" (sec|min)\.", t)
        if m and _cooldown(t):
            key = "agility" if "agility" in low else "crit_percent"
            return {"kind": "on_use", key: _n(m.group(1)), "duration": _seconds(m.group(2), m.group(3)),
                    "cooldown": _cooldown(t)}
        buff = _buff(t)
        if buff and _duration(t) and _cooldown(t) and not re.search(r"damage|creature|elemental nearby", low):
            res.update(kind="on_use", **buff, duration=_duration(t), cooldown=_cooldown(t))
            return res
        if buff and "strength" in buff and "if finished" in low and _cooldown(t):
            # Diamond Flask: the Strength comes after the heal, for its own duration.
            m = re.search(r"gain " + NUM + r" strength for " + NUM + r" (sec|min)", t, re.I)
            if m:
                return {"kind": "on_use", "strength": _n(m.group(1)), "duration": _seconds(m.group(2), m.group(3)), "cooldown": _cooldown(t)}

    if DAMAGE_WORDS.search(t):
        return {"kind": "unknown", **res}
    if SPELL_WORDS.search(t):
        return {"kind": "spell"}
    return {"kind": "utility"}
