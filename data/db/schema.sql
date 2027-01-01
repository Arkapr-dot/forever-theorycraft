-- Game data of Forever Theorycraft as relational tables.
--
-- Each table is a JSON Lines file next to this one (data/db/<table>.jsonl, one row per line,
-- keys = column names, NULL columns left out). `cargo run -p forever-data -- build` loads them
-- into SQLite with foreign keys on and runs checks.sql; `export` writes the JSON files the
-- engine and the web read (data/items.json, data/<class>/class.json, ...).
--
-- Column types: INTEGER, REAL and TEXT as usual; BOOLEAN is 0 or 1; JSON holds a JSON value
-- (rare nested rules); NUMBER keeps a value as written (an integer, a real or a text such as
-- "70%"). A `position` column keeps the order of a list or map in the exported JSON.
-- A value's `status` is verified (checked in game or a log), sourced (a public source),
-- conflict (sources disagree) or placeholder (a guess); `source` is the free text that names
-- the source, `source_id` the registry id it starts with (see data/SOURCES.md).

-- Registries -----------------------------------------------------------------------------

CREATE TABLE source (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  url TEXT,
  position INTEGER NOT NULL
);

CREATE TABLE stat (
  id TEXT PRIMARY KEY
);

-- Header fields of an exported JSON file (note, source, build, ...).
CREATE TABLE file_meta (
  file TEXT NOT NULL,
  key TEXT NOT NULL,
  position INTEGER NOT NULL,
  value JSON NOT NULL,
  PRIMARY KEY (file, key)
);

-- Classes and races ----------------------------------------------------------------------

CREATE TABLE class (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  ready BOOLEAN NOT NULL CHECK (ready IN (0, 1)),
  position INTEGER NOT NULL,
  game_build TEXT NOT NULL,
  proficiency_status TEXT NOT NULL CHECK (proficiency_status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  proficiency_note TEXT NOT NULL,
  dual_wield_level INTEGER,
  ranged_weapons_note TEXT
);

CREATE TABLE class_armor (
  class TEXT NOT NULL REFERENCES class (id),
  armor_type TEXT NOT NULL,
  level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 60),
  position INTEGER NOT NULL,
  PRIMARY KEY (class, armor_type)
);

-- `list` is weapons (all usable) or ranged_weapons (those a class's shots need).
CREATE TABLE class_weapon (
  class TEXT NOT NULL REFERENCES class (id),
  list TEXT NOT NULL CHECK (list IN ('weapons', 'ranged_weapons')),
  weapon_type TEXT NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (class, list, weapon_type)
);

CREATE TABLE class_attack (
  class TEXT NOT NULL REFERENCES class (id),
  kind TEXT NOT NULL CHECK (kind IN ('auto_attack', 'shoot')),
  icon TEXT NOT NULL,
  name TEXT NOT NULL,
  ranged BOOLEAN CHECK (ranged IN (0, 1)),
  dual_wield BOOLEAN CHECK (dual_wield IN (0, 1)),
  uses_ammo BOOLEAN CHECK (uses_ammo IN (0, 1)),
  damage_school TEXT NOT NULL CHECK (damage_school IN ('physical', 'holy', 'fire', 'frost', 'shadow', 'nature', 'arcane')),
  damage_kind TEXT NOT NULL CHECK (damage_kind IN ('direct', 'dot', 'bleed', 'channel', 'auto_attack', 'weapon_proc', 'item_proc', 'pet', 'totem', 'trap', 'other')),
  PRIMARY KEY (class, kind)
);

-- A class's numbers: attack power per stat, crit, miss, armor constants, ...
CREATE TABLE class_value (
  class TEXT NOT NULL REFERENCES class (id),
  key TEXT NOT NULL,
  value REAL NOT NULL,
  position INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT,
  source_id TEXT REFERENCES source (id),
  note TEXT,
  PRIMARY KEY (class, key)
);

CREATE TABLE race (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  faction TEXT NOT NULL,
  position INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT,
  source_id TEXT REFERENCES source (id),
  note TEXT
);

CREATE TABLE race_racial (
  race TEXT NOT NULL REFERENCES race (id),
  stat TEXT NOT NULL REFERENCES stat (id),
  value REAL NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (race, stat)
);

-- Which race may play which class. A pair with base stats (position_in_class set) is
-- simulated; its status says whether the base stats are Classic data or a stand-in.
CREATE TABLE class_race (
  class TEXT NOT NULL REFERENCES class (id),
  race TEXT NOT NULL REFERENCES race (id),
  position_in_race INTEGER NOT NULL,
  position_in_class INTEGER,
  status TEXT CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT,
  source_id TEXT REFERENCES source (id),
  note TEXT,
  PRIMARY KEY (class, race),
  CHECK ((position_in_class IS NULL) = (status IS NULL))
);

CREATE TABLE base_stats (
  class TEXT NOT NULL,
  race TEXT NOT NULL,
  level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 60),
  strength INTEGER NOT NULL,
  agility INTEGER NOT NULL,
  stamina INTEGER NOT NULL,
  intellect INTEGER NOT NULL,
  spirit INTEGER NOT NULL,
  base_health INTEGER NOT NULL,
  base_mana INTEGER NOT NULL,
  PRIMARY KEY (class, race, level),
  FOREIGN KEY (class, race) REFERENCES class_race (class, race)
);

-- Talents and abilities ------------------------------------------------------------------

CREATE TABLE talent (
  class TEXT NOT NULL REFERENCES class (id),
  id TEXT NOT NULL,
  position INTEGER NOT NULL,
  name TEXT NOT NULL,
  tree TEXT NOT NULL,
  tier INTEGER NOT NULL CHECK (tier BETWEEN 0 AND 6),
  col INTEGER NOT NULL CHECK (col BETWEEN 0 AND 3),
  requires TEXT,
  icon TEXT NOT NULL,
  max_rank INTEGER NOT NULL CHECK (max_rank BETWEEN 1 AND 5),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  evidence TEXT NOT NULL,
  sim_note TEXT,
  -- The simulated effects (talent_effect rows) carry their own status and source.
  effects_status TEXT CHECK (effects_status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  effects_source TEXT,
  effects_source_id TEXT REFERENCES source (id),
  effects_note TEXT,
  PRIMARY KEY (class, id),
  FOREIGN KEY (class, requires) REFERENCES talent (class, id)
);

CREATE TABLE talent_rank_text (
  class TEXT NOT NULL,
  talent TEXT NOT NULL,
  rank INTEGER NOT NULL CHECK (rank >= 1),
  text TEXT NOT NULL,
  PRIMARY KEY (class, talent, rank),
  FOREIGN KEY (class, talent) REFERENCES talent (class, id)
);

-- What a talent does in the simulation: `kind` and `per_rank`, the rest of the rule in `extra`.
CREATE TABLE talent_effect (
  class TEXT NOT NULL,
  talent TEXT NOT NULL,
  position INTEGER NOT NULL,
  kind TEXT NOT NULL,
  per_rank NUMBER,
  extra JSON CHECK (extra IS NULL OR json_type(extra) = 'object'),
  PRIMARY KEY (class, talent, position),
  FOREIGN KEY (class, talent) REFERENCES talent (class, id)
);

-- An ability's common numbers are columns; rules few abilities have (combo damage, DoTs,
-- buffs, weapon procs) stay together in `extra`, read by the engine's serde types.
CREATE TABLE ability (
  class TEXT NOT NULL REFERENCES class (id),
  id TEXT NOT NULL,
  position INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT,
  source_id TEXT REFERENCES source (id),
  note TEXT,
  icon TEXT NOT NULL,
  talent TEXT,
  energy_cost REAL CHECK (energy_cost >= 0),
  mana_cost REAL CHECK (mana_cost >= 0),
  cast_time REAL CHECK (cast_time >= 0),
  cooldown REAL CHECK (cooldown >= 0),
  cooldown_group TEXT,
  on_gcd BOOLEAN CHECK (on_gcd IN (0, 1)),
  can_crit BOOLEAN CHECK (can_crit IN (0, 1)),
  armor_applies BOOLEAN CHECK (armor_applies IN (0, 1)),
  combo_points INTEGER CHECK (combo_points BETWEEN 0 AND 5),
  finisher BOOLEAN CHECK (finisher IN (0, 1)),
  -- What the damage is, for results by school and by kind (never read by the rules; `school` in
  -- `extra` and the proc's `school` are the rules' own). A row that deals no damage: physical, other.
  damage_school TEXT NOT NULL CHECK (damage_school IN ('physical', 'holy', 'fire', 'frost', 'shadow', 'nature', 'arcane')),
  damage_kind TEXT NOT NULL CHECK (damage_kind IN ('direct', 'dot', 'bleed', 'channel', 'auto_attack', 'weapon_proc', 'item_proc', 'pet', 'totem', 'trap', 'other')),
  extra JSON CHECK (extra IS NULL OR json_type(extra) = 'object'),
  PRIMARY KEY (class, id),
  FOREIGN KEY (class, talent) REFERENCES talent (class, id)
);

CREATE TABLE ability_rank (
  class TEXT NOT NULL,
  ability TEXT NOT NULL,
  position INTEGER NOT NULL,
  level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 60),
  rank INTEGER,
  mana_cost REAL,
  flat_damage REAL,
  dot_total_damage REAL,
  energy_gain REAL,
  haste_percent REAL,
  extra JSON CHECK (extra IS NULL OR json_type(extra) = 'object'),
  PRIMARY KEY (class, ability, position),
  FOREIGN KEY (class, ability) REFERENCES ability (class, id)
);

-- Result rows the engine makes itself (the pet, the melee weave, the bleed a crit starts), named
-- as the result names them; they get a school and a kind here like the rows of the tables above.
CREATE TABLE damage_source (
  class TEXT NOT NULL REFERENCES class (id),
  name TEXT NOT NULL,
  damage_school TEXT NOT NULL CHECK (damage_school IN ('physical', 'holy', 'fire', 'frost', 'shadow', 'nature', 'arcane')),
  damage_kind TEXT NOT NULL CHECK (damage_kind IN ('direct', 'dot', 'bleed', 'channel', 'auto_attack', 'weapon_proc', 'item_proc', 'pet', 'totem', 'trap', 'other')),
  PRIMARY KEY (class, name)
);

-- Procs (shared by items, set bonuses, enchants and buffs) ---------------------------------

CREATE TABLE proc (
  name TEXT PRIMARY KEY,
  chance_percent NUMBER,
  procs_per_minute NUMBER,
  min_damage INTEGER,
  max_damage INTEGER,
  -- The Classic default for a chance on hit: 1.8 x weapon speed % in the main hand, 1.6 x in the off hand.
  normalized BOOLEAN CHECK (normalized IN (0, 1)),
  school TEXT CHECK (school IN ('physical', 'holy', 'fire', 'nature', 'frost', 'shadow', 'arcane', 'lightning',
                                'holyfire', 'holystorm')),
  -- Damage over time: the total and how long it lasts.
  dot_damage INTEGER,
  dot_seconds INTEGER,
  extra_attacks INTEGER,
  energy INTEGER,
  -- A buff for `duration` seconds; creature_attack_power counts only against `creature`.
  strength INTEGER,
  attack_power INTEGER,
  haste_percent NUMBER,
  creature TEXT,
  creature_attack_power INTEGER,
  duration INTEGER,
  extra_attack_power REAL,
  swings_only BOOLEAN CHECK (swings_only IN (0, 1)),
  main_hand_only BOOLEAN CHECK (main_hand_only IN (0, 1)),
  -- Only a hunter's Auto Shot triggers it.
  auto_shot BOOLEAN CHECK (auto_shot IN (0, 1)),
  -- What the damage is, for results by school and by kind (never read by the rules; `school` in
  -- `extra` and the proc's `school` are the rules' own). A row that deals no damage: physical, other.
  damage_school TEXT NOT NULL CHECK (damage_school IN ('physical', 'holy', 'fire', 'frost', 'shadow', 'nature', 'arcane')),
  damage_kind TEXT NOT NULL CHECK (damage_kind IN ('direct', 'dot', 'bleed', 'channel', 'auto_attack', 'weapon_proc', 'item_proc', 'pet', 'totem', 'trap', 'other')),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT NOT NULL,
  source_id TEXT REFERENCES source (id),
  CHECK ((chance_percent IS NOT NULL) + (procs_per_minute IS NOT NULL) + coalesce(normalized, 0) = 1),
  CHECK (min_damage <= max_damage),
  CHECK ((dot_damage IS NULL) = (dot_seconds IS NULL)),
  CHECK (creature_attack_power IS NULL OR creature IS NOT NULL)
);

-- Items, sets and enchants ------------------------------------------------------------------

CREATE TABLE item_set (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL
);

CREATE TABLE item (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  quality INTEGER NOT NULL CHECK (quality BETWEEN 0 AND 5),
  item_level INTEGER NOT NULL,
  required_level INTEGER NOT NULL CHECK (required_level BETWEEN 0 AND 60),
  slot TEXT NOT NULL,
  type TEXT,
  icon TEXT,
  forever TEXT NOT NULL CHECK (forever IN ('same', 'changed', 'new', 'hidden')),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  set_id INTEGER REFERENCES item_set (id),
  "unique" BOOLEAN CHECK ("unique" IN (0, 1)),
  unique_count INTEGER,
  unique_category TEXT,
  ammo_dps REAL,
  ammo_dps_source TEXT,
  proc TEXT REFERENCES proc (name)
);
CREATE INDEX item_by_slot ON item (slot, type);

CREATE TABLE weapon (
  item_id INTEGER PRIMARY KEY REFERENCES item (id),
  -- A weapon with no damage line (only a speed) has no damage.
  min_damage INTEGER,
  max_damage INTEGER,
  speed REAL NOT NULL CHECK (speed > 0),
  school TEXT,
  CHECK (min_damage <= max_damage)
);

CREATE TABLE item_stat (
  item_id INTEGER NOT NULL REFERENCES item (id),
  stat TEXT NOT NULL REFERENCES stat (id),
  value NUMBER NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (item_id, stat)
);
CREATE INDEX item_stat_by_stat ON item_stat (stat);

-- Effect text the importer could not turn into plain stats ("Chance on hit: ...", "Use: ..."),
-- sorted by scripts/item_effects.py. `simulated`: the item's proc, use or a stat covers it.
CREATE TABLE item_effect (
  item_id INTEGER NOT NULL REFERENCES item (id),
  position INTEGER NOT NULL,
  text TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('damage_proc', 'dot_proc', 'extra_attack', 'stat_proc', 'on_use', 'creature_attack_power', 'spell', 'utility', 'unknown')),
  simulated BOOLEAN CHECK (simulated IN (0, 1)),
  PRIMARY KEY (item_id, position)
);

-- An on-use stat buff, used on cooldown.
CREATE TABLE item_use (
  item_id INTEGER PRIMARY KEY REFERENCES item (id),
  attack_power INTEGER,
  strength INTEGER,
  agility INTEGER,
  crit_percent NUMBER,
  haste_percent NUMBER,
  duration INTEGER NOT NULL CHECK (duration > 0),
  cooldown INTEGER NOT NULL CHECK (cooldown >= duration),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT NOT NULL,
  source_id TEXT REFERENCES source (id)
);

-- Classes an item is limited to, by name as the tooltip lists them.
CREATE TABLE item_class (
  item_id INTEGER NOT NULL REFERENCES item (id),
  class TEXT NOT NULL REFERENCES class (name),
  position INTEGER NOT NULL,
  PRIMARY KEY (item_id, class)
);

-- Where an item comes from: a boss, a quest, a vendor, a profession, a reputation, ...
CREATE TABLE item_source (
  item_id INTEGER NOT NULL REFERENCES item (id),
  position INTEGER NOT NULL,
  type TEXT NOT NULL,
  boss TEXT,
  dungeon TEXT,
  raid TEXT,
  quest TEXT,
  zone TEXT,
  profession TEXT,
  vendor TEXT,
  faction TEXT,
  note TEXT,
  PRIMARY KEY (item_id, position)
);

-- A set lists all its pieces; pieces left out of `item` (not obtainable in Forever) stay listed.
CREATE TABLE set_item (
  set_id INTEGER NOT NULL REFERENCES item_set (id),
  item_id INTEGER NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (set_id, item_id)
);

-- A set's bonuses in tooltip order; one piece count can have several.
CREATE TABLE set_bonus (
  set_id INTEGER NOT NULL REFERENCES item_set (id),
  position INTEGER NOT NULL,
  pieces INTEGER NOT NULL CHECK (pieces >= 2),
  proc TEXT REFERENCES proc (name),
  PRIMARY KEY (set_id, position)
);

CREATE TABLE set_bonus_stat (
  set_id INTEGER NOT NULL,
  bonus INTEGER NOT NULL,
  stat TEXT NOT NULL REFERENCES stat (id),
  value NUMBER NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (set_id, bonus, stat),
  FOREIGN KEY (set_id, bonus) REFERENCES set_bonus (set_id, position)
);

CREATE TABLE set_bonus_effect (
  set_id INTEGER NOT NULL,
  bonus INTEGER NOT NULL,
  position INTEGER NOT NULL,
  text TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('damage_proc', 'dot_proc', 'extra_attack', 'stat_proc', 'on_use', 'creature_attack_power', 'spell', 'utility', 'unknown')),
  simulated BOOLEAN CHECK (simulated IN (0, 1)),
  PRIMARY KEY (set_id, bonus, position),
  FOREIGN KEY (set_id, bonus) REFERENCES set_bonus (set_id, position)
);

-- `item_id` is the scope or recipe item, which `item` may not hold.
CREATE TABLE enchant (
  name TEXT PRIMARY KEY,
  position INTEGER NOT NULL,
  item_id INTEGER,
  profession TEXT NOT NULL,
  "group" TEXT NOT NULL,
  skill INTEGER NOT NULL,
  forever TEXT NOT NULL CHECK (forever IN ('same', 'changed', 'new', 'hidden')),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  effect TEXT,
  proc TEXT REFERENCES proc (name)
);

CREATE TABLE enchant_slot (
  enchant TEXT NOT NULL REFERENCES enchant (name),
  slot TEXT NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (enchant, slot)
);

CREATE TABLE enchant_stat (
  enchant TEXT NOT NULL REFERENCES enchant (name),
  stat TEXT NOT NULL REFERENCES stat (id),
  value NUMBER NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (enchant, stat)
);

-- Raid buffs, boss debuffs and consumables ---------------------------------------------------

CREATE TABLE buff (
  id TEXT PRIMARY KEY,
  position INTEGER NOT NULL,
  name TEXT NOT NULL,
  "group" TEXT NOT NULL,
  preset TEXT,
  -- Buffs with the same `exclusive` do not stack.
  exclusive TEXT,
  armor_reduction INTEGER,
  weapon_damage INTEGER,
  stat_percent NUMBER,
  -- A talent id that gives the same effect (the raid buff is then skipped).
  talent TEXT,
  effect TEXT,
  proc TEXT REFERENCES proc (name),
  -- A talent id: the proc's chance is per rank of it, and the buff has no proc without it.
  proc_talent TEXT,
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT NOT NULL,
  source_id TEXT REFERENCES source (id),
  note TEXT
);

CREATE TABLE buff_for (
  buff TEXT NOT NULL REFERENCES buff (id),
  family TEXT NOT NULL CHECK (family IN ('melee', 'ranged', 'caster')),
  position INTEGER NOT NULL,
  PRIMARY KEY (buff, family)
);

CREATE TABLE buff_stat (
  buff TEXT NOT NULL REFERENCES buff (id),
  stat TEXT NOT NULL REFERENCES stat (id),
  value NUMBER NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (buff, stat)
);

CREATE TABLE buff_weapon_kind (
  buff TEXT NOT NULL REFERENCES buff (id),
  kind TEXT NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (buff, kind)
);

-- A debuff that builds up after the pull: the step times, with their own status.
CREATE TABLE buff_ramp (
  buff TEXT PRIMARY KEY REFERENCES buff (id),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT NOT NULL,
  source_id TEXT REFERENCES source (id)
);

CREATE TABLE buff_ramp_step (
  buff TEXT NOT NULL REFERENCES buff_ramp (buff),
  position INTEGER NOT NULL,
  seconds NUMBER NOT NULL CHECK (seconds >= 0),
  PRIMARY KEY (buff, position)
);

-- Raids and bosses ------------------------------------------------------------------------

CREATE TABLE raid (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  players INTEGER NOT NULL,
  position INTEGER NOT NULL
);

CREATE TABLE boss (
  id TEXT PRIMARY KEY,
  raid_id TEXT NOT NULL REFERENCES raid (id),
  name TEXT NOT NULL,
  ready BOOLEAN NOT NULL CHECK (ready IN (0, 1)),
  position INTEGER NOT NULL
);

CREATE TABLE boss_target (
  boss_id TEXT NOT NULL REFERENCES boss (id),
  position INTEGER NOT NULL,
  name TEXT NOT NULL,
  npc_id INTEGER,
  creature_type TEXT,
  role TEXT NOT NULL,
  -- An add's own level and armor, for a character who attacks it (adds windows' `target`).
  level INTEGER CHECK (level BETWEEN 1 AND 63),
  armor NUMBER CHECK (armor >= 0),
  -- An add's maximum health: the character's damage kills it (Remorseless Attacks).
  health NUMBER CHECK (health > 0),
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT,
  source_id TEXT REFERENCES source (id),
  note TEXT,
  PRIMARY KEY (boss_id, position)
);

-- A boss's numbers (health, armor, level, kill time, phases, ...). For `mechanics` and `adds`
-- the value is the boss_window or boss_add rows and `value` is NULL.
CREATE TABLE boss_value (
  boss_id TEXT NOT NULL REFERENCES boss (id),
  key TEXT NOT NULL,
  position INTEGER NOT NULL,
  value JSON,
  status TEXT NOT NULL CHECK (status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  source TEXT,
  source_id TEXT REFERENCES source (id),
  note TEXT,
  -- The day a health or kill time was measured: the export applies the health changes from that day on.
  measured TEXT CHECK (measured GLOB '20[0-9][0-9]-[01][0-9]-[0-3][0-9]'),
  PRIMARY KEY (boss_id, key),
  CHECK ((value IS NULL) = (key IN ('mechanics', 'adds'))),
  CHECK (measured IS NULL OR key IN ('health', 'kill_seconds')),
  CHECK (measured IS NOT NULL OR key NOT IN ('health', 'kill_seconds'))
);

-- A hotfix to a boss's health, in percent (-20: a fifth less). The export scales the boss's health and,
-- at the same raid damage, its kill time when they were measured before it or on its day. The next
-- hotfix is one more row; a kill time measured after it needs only its new value and day.
CREATE TABLE boss_health_change (
  boss_id TEXT NOT NULL REFERENCES boss (id),
  date TEXT NOT NULL CHECK (date GLOB '20[0-9][0-9]-[01][0-9]-[0-3][0-9]'),
  percent NUMBER NOT NULL CHECK (percent > -100 AND percent <> 0),
  source TEXT NOT NULL,
  source_id TEXT NOT NULL REFERENCES source (id),
  PRIMARY KEY (boss_id, date)
);

CREATE TABLE mechanic_kind (
  id TEXT PRIMARY KEY,
  position INTEGER NOT NULL
);

-- What a player of each family can do while a mechanic affects them.
CREATE TABLE mechanic_access (
  kind TEXT NOT NULL REFERENCES mechanic_kind (id),
  family TEXT NOT NULL,
  access TEXT NOT NULL CHECK (access IN ('all', 'ranged', 'none', 'double')),
  position INTEGER NOT NULL,
  PRIMARY KEY (kind, family)
);

-- A boss mechanic window: `start` is seconds, a share of the kill time ("70%") or "end-<seconds>".
-- An adds window with a `target` (a boss_target position) lets a character attack that add
-- for the whole window; `affected` is then the share of the window in which a character
-- who stays on the boss cannot hit it. A `buff` window gives the raid haste and mana regeneration.
CREATE TABLE boss_window (
  boss_id TEXT NOT NULL REFERENCES boss (id),
  position INTEGER NOT NULL,
  start NUMBER NOT NULL,
  repeat_seconds INTEGER NOT NULL CHECK (repeat_seconds >= 0),
  length_seconds NUMBER NOT NULL CHECK (length_seconds >= 0),
  kind TEXT NOT NULL REFERENCES mechanic_kind (id),
  affected NUMBER NOT NULL CHECK (affected BETWEEN 0 AND 1),
  count INTEGER,
  cleave BOOLEAN CHECK (cleave IN (0, 1)),
  add_status TEXT CHECK (add_status IN ('verified', 'sourced', 'conflict', 'placeholder')),
  add_source TEXT,
  target INTEGER,
  haste_percent NUMBER CHECK (haste_percent >= 0),
  mana_regen_percent NUMBER CHECK (mana_regen_percent >= 0),
  PRIMARY KEY (boss_id, position)
);

-- Add waves of a phase: `start` is seconds after the phase begins.
CREATE TABLE boss_add (
  boss_id TEXT NOT NULL REFERENCES boss (id),
  position INTEGER NOT NULL,
  phase INTEGER NOT NULL,
  count INTEGER NOT NULL CHECK (count > 0),
  cleave BOOLEAN NOT NULL CHECK (cleave IN (0, 1)),
  start INTEGER NOT NULL,
  repeat_seconds INTEGER NOT NULL,
  length_seconds INTEGER NOT NULL,
  PRIMARY KEY (boss_id, position)
);
