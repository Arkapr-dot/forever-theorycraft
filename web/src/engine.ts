// Calls the Rust engine with JSON through backend.ts (native in the desktop app, else WebAssembly in a worker).
import { runEngine } from "./backend";
import { buffSubset, type BuffSummary } from "./buffs";
import type { Idea, IdeaResult } from "./ideas";
import type { ItemDb, Proficiency } from "./items";
import type { TalentTree } from "./talents";

export type Status = "verified" | "sourced" | "conflict" | "placeholder";
export interface Tagged<T> { value: T; status: Status; source?: string; note?: string }
export interface Gap { name: string; status: Status; source: string }
export interface ClassData {
  class: string;
  game_build: string;
  auto_attack: { name: string; ranged: boolean; uses_ammo?: boolean; dual_wield?: boolean; icon?: string };
  /** A melee class's Shoot with its ranged weapon, while only ranged attacks reach the boss. */
  shoot?: { name: string; icon?: string };
  values: Record<string, Tagged<unknown>>;
  abilities: Record<string, Tagged<Record<string, unknown>>>;
  races?: Record<string, { status: Status; source?: string; note?: string; racials: Record<string, number>; levels: number[][] }>;
  /** Talent trees from data/<class>/talents.json, attached by classes.ts. */
  talents?: TalentTree;
}
/** The damage EP and the rotation search maximise: boss and adds (default), or the boss alone. */
export type Goal = "all_targets" | "boss";
/** What the character attacks while adds are up: the boss, or the add of the window. */
export type AddPlan = "boss" | "focus";
export interface Character {
  /** The saved build format (`BUILD_VERSION`); none in older saves. */
  version?: number;
  class: string; name: string; /** Free-text talent specialization note; the simulation does not use it. */ spec_note?: string; /** A druid's form for the whole fight: "bear", else Cat Form. */ form?: string; race?: string; level: number; agility: number; strength?: number; intellect?: number; spirit?: number;
  gear_attack_power: number; gear_crit_percent: number; gear_hit_percent: number;
  weapon?: Weapon;
  off_hand?: Weapon;
  /** A hunter weaves melee swings between Auto Shots; off when not set. */
  weave?: { weapon: Weapon; movement_speed_percent?: number };
  /** A hunter's pet (its white attack only); none when not set. Lone Wolf needs none. */
  pet?: { family: string; swing_seconds?: number; happiness?: "happy" | "content" | "unhappy"; abilities?: string[] };
  /** Combo points a finisher waits for (5 when not listed). */
  min_combo_points?: Record<string, number>;
  rotation_conditions?: Record<string, RotationCondition>;
  /** The chosen rank of an ability, as the level it is learned at; missing means the highest. */
  ability_ranks?: Record<string, number>;
  weapon_skill: number; off_hand_weapon_skill?: number; ammo_dps: number; quiver_haste_percent: number; target_level_diff: number;
  mana: number; mp5: number; rotation: string[];
  /** A warlock's summoned demon and the demon it sacrificed. */
  demon?: string; demon_sacrificed?: string;
  /** A warrior's stance (Berserker when not set) and whether a shield is worn (gear sets it when an Off Hand item is worn). */
  stance?: "battle" | "berserker" | "defensive"; shield?: boolean;
  /** Poisons put on [main hand, off hand] before the fight; older saves list them in the rotation. */
  weapon_poisons?: [string | null, string | null];
  /** Talent id to rank. */
  talents?: Record<string, number>;
  /** Raid boss id from data/raids.json, or "custom"; a label, the fight fields carry its numbers. */
  boss?: string;
  /** Equipped item ids by slot, and enchant names by slot; the engine applies them with the item database. */
  gear?: Record<string, number>; enchants?: Record<string, string>;
  /** Raid buffs, boss debuffs and consumables by id from data/buffs.json; a build saved before them has none. */
  buffs?: string[];
  fight: { duration_seconds: number; target_armor: number; iterations: number; seed: number; uptime?: UptimeWindow[]; precast_percent?: number; /** Seconds between an ability becoming usable and its press. */ reaction_seconds?: number; targets?: TargetWindow[]; goal?: Goal; adds?: AddPlan; /** The boss's creature type: attack power against it counts. */ creature_type?: string; /** The boss attacking the character (Enrage, Revenge); none when not set. */ boss_attacks?: { interval_seconds: number; avoided_percent?: number } };
}
/** What the character can do: everything, only ranged attacks (a melee class shoots), or nothing. */
export type Access = "all" | "ranged" | "none";
/** From the previous window's end until `until_seconds`: the access, and a damage multiplier (2 = double damage). */
export interface UptimeWindow { until_seconds: number; damage_factor?: number; access?: Access; add?: AddTarget; haste_percent?: number; mana_regen_percent?: number }
/** The add attacked in a window with `adds: "focus"`: levels above the character, armor, adds next to it, and whether the boss stands next to it. */
export interface AddTarget { level_diff: number; armor: number; others?: number; boss_in_reach?: boolean; health?: number }
/** Extra targets (adds in reach) from the previous window's end until `until_seconds`. */
export interface TargetWindow { until_seconds: number; extra_targets: number }
/** When a rotation entry may be used, by targets in reach (the boss counts as one). */
export interface RotationCondition {
  min_targets?: number; max_targets?: number;
  /** Energy at most / at least this. */
  max_energy?: number; min_energy?: number;
  /** Rage at least this (a rage dump keeps a reserve). */
  min_rage?: number;
  /** Combo points on the target: at least / at most. */
  min_combo_points?: number; max_combo_points?: number;
  /** Mana at least this share of the maximum, in percent. */
  min_mana_percent?: number; max_mana_percent?: number;
  /** Its own buff or damage over time may be recast with at most this many seconds left. */
  refresh_below?: number;
  /** A rotation ability whose buff or damage over time is up / down. */
  buff_up?: string; buff_down?: string;
  /** A rotation ability whose cooldown is ready / not ready. */
  ready?: string; not_ready?: string;
  /** At least this many Eclipse charges are stored. */
  min_charges?: number;
  /** A spell state that must hold / must not hold, `name` or `name:count`: clearcast, missile_barrage, presence_of_mind, frozen, winters_chill, heating_up, arcane_blast. */
  status?: string; status_down?: string;
}
export interface Weapon { min_damage: number; max_damage: number; speed: number; dagger?: boolean; /** Lower case kind: sword, dagger, fist_weapon, ... */ kind?: string }
/** Melee attack table and off hand (melee classes); percentages 0 to 100, glance shares 0 to 1. */
export interface MeleeStats {
  off_hand: Weapon | null; off_hand_interval: number; off_hand_damage_multiplier: number;
  dodge_percent: number; glance_percent: number; glance_low: number; glance_high: number; auto_miss_percent: number;
  /** The off hand's own table when its weapon skill differs from the main hand's. */
  off_hand_table?: HandTable;
}
export interface HandTable {
  miss_percent: number; auto_miss_percent: number; dodge_percent: number;
  glance_percent: number; glance_low: number; glance_high: number;
}
export interface EnergyStats { max: number; per_tick: number; tick_seconds: number }
export interface Stats {
  strength: number; agility: number; stamina: number; intellect: number; spirit: number; health: number; mana: number;
  weapon: Weapon; ammo_dps: number;
  attack_power: number; spell_power: number; crit_percent: number; miss_percent: number; hit_cap_percent: number; attack_interval: number;
  /** Character sheet values: hit from gear, race and talents, and crit before level suppression. */
  hit_percent: number; sheet_crit_percent: number;
  /** Spell crit chance against the target of a class that fights in melee and casts (a paladin); 0 for others. */
  spell_crit_percent: number;
  melee: MeleeStats | null; energy: EnergyStats | null;
  /** What the gear adds beyond the numbers above (only with gear). */
  gear?: GearSummary;
}
export interface GearSummary { active_sets: { name: string; pieces: number; bonuses: number }[]; not_simulated: string[]; other: Record<string, number> }
export interface SourceResult {
  name: string; damage: number; dps: number; share_percent: number;
  casts: number; hits: number; crits: number; misses: number; ticks: number; dodges: number; glances: number;
  /** Damage to adds per fight; `damage` and `dps` are the boss. */
  add_damage: number;
  /** What the damage is (physical, holy, fire, frost, shadow, nature, arcane) and what kind of source it is (direct, dot, bleed, ...); absent in old saved results. */
  school?: string; kind?: string;
}
/** Damage of the sources that share a school or a kind; `damage` and `dps` are the boss. */
export interface DamageGroup { name: string; damage: number; dps: number; add_damage: number; share_percent: number }
export interface SimResult {
  /** Talents taken that change nothing in the simulation, as "Name: why". */
  talents_not_simulated: string[];
  iterations: number; duration_seconds: number; dps_mean: number; dps_std_dev: number; /** Boss and adds per second; equals dps_mean without adds. */ total_dps_mean: number; /** Seconds in which damage the goal counts can be done. */ active_seconds: number; uptime_percent: number; /** Share of the fight with only ranged attacks, in percent. */ ranged_only_percent: number; apm: number;
  /** Mean DPS of all fights per 5 s bucket (the last bucket may be shorter). */
  dps_timeline: number[];
  stats: Stats; sources: SourceResult[]; gaps: Gap[];
  /** Sources added up by school and by kind; absent in old saved results. */
  by_school?: DamageGroup[]; by_kind?: DamageGroup[];
  /** The character's raid buffs, debuffs and consumables as the engine applied them. */
  raid_buffs?: BuffSummary;
  /** The first fight's events; a buff carries the time it stays up `until`. */
  log: { time: number; source: string; event: string; damage: number; until?: number }[];
  mana: { time: number; mana: number }[];
  /** Share of the fight each buff was up, rotation buffs then talent procs. */
  buffs: { name: string; uptime_percent: number }[];
}
/** DPS lost without each buff ability: the same fights (same seed) with it taken out of the rotation. */
export type BuffValues = Record<string, number>;
export interface WeightsResult {
  base_dps: number; iterations: number; gaps: Gap[];
  weights: { stat: string; step: number; dps_per_point: number; ci95: number; relative_to_agility: number }[];
}
/** The rotation search: what it changed and the DPS before and after on the character's own fights. */
export interface RotationResult {
  rotation: string[]; rotation_conditions: Record<string, RotationCondition>;
  /** Missing in searches saved before ranks were searched. */
  ability_ranks?: Record<string, number>;
  dps_before: number; dps_after: number; search_start_dps: number;
  steps: { change: string; dps: number }[];
  /** Net difference per ability against the starting rotation (missing in searches saved before it existed). */
  changes?: { change: string; gain: number }[];
  evaluations: number; search_fights: number; iterations: number; gaps: Gap[];
}

/** What the `idea` command needs besides the character: the rules, and the proficiency when it chooses gear. */
export interface IdeaJob { idea: Idea; gear_search?: Proficiency; rule_costs: boolean }

export function call<T>(command: "stats" | "sim" | "weights" | "rotation" | "idea", data: ClassData, character: Character,
  progress?: (done: number, total: number) => void, items?: ItemDb, idea?: IdeaJob): Promise<T> {
  const request = JSON.stringify({ command, data, character, items, buffs: character.buffs?.length ? buffSubset(character.buffs) : undefined, ...idea });
  return runEngine(request, progress).then((r) => {
    const out = JSON.parse(r.text);
    if (!r.ok) throw new Error(out.error);
    return out as T;
  });
}

/** One job for the worker: the result callbacks run only if no newer job arrived meanwhile.
 * "sim" runs the fights and then one run without each buff; "ep" runs the stat weights (EP);
 * "rotation" searches for the best rotation; "idea" for the best build inside an idea. */
export interface Job {
  kind: "sim" | "ep" | "rotation" | "idea";
  idea?: IdeaJob;
  data: ClassData; character: Character;
  /** The worn part of the item database, when the character has gear; all of it when an idea chooses gear. */
  items?: ItemDb;
  onSim?: (s: SimResult) => void; onBuffs?: (b: BuffValues) => void; onWeights?: (w: WeightsResult) => void;
  onRotation?: (r: RotationResult) => void;
  onIdea?: (r: IdeaResult) => void;
  /** The whole job finished. */
  onDone: () => void;
  onError: (e: unknown) => void;
  /** Share of the whole job done, 0 to 1. */
  onProgress?: (fraction: number) => void;
}
/** Rotation abilities that deal no damage of their own, such as Hunter's Mark and Rapid Fire. */
export const buffsOf = (s: SimResult, rotation: string[]) =>
  s.sources.filter((x) => isBuff(s, x.name) && x.casts > 0 && rotation.includes(x.name)).map((x) => x.name);
/** An ability whose effect is a buff on the player (Slice and Dice, Rapid Fire), as the engine reports it. */
export const isBuff = (s: SimResult, name: string) => s.buffs.some((b) => b.name === name);
/** Runs without a buff in the last "sim" job, to size the progress bar of the next one. */
let buffRuns = 2;
let next: Job | undefined;
let running = false;

/** Runs the newest job only: older jobs still waiting are dropped, and a stale step is skipped. */
export function runLatest(job: Job) {
  next = job;
  if (!running) void pump();
}

async function pump() {
  running = true;
  while (next) {
    const j = next;
    next = undefined;
    try {
      if (j.kind === "rotation") {
        const r = await call<RotationResult>("rotation", j.data, j.character, (done, total) => {
          if (!next) j.onProgress?.(done / total);
        }, j.items);
        if (next) continue;
        j.onRotation?.(r);
        j.onDone();
        continue;
      }
      if (j.kind === "idea") {
        const r = await call<IdeaResult>("idea", j.data, j.character, (done, total) => {
          if (!next) j.onProgress?.(done / total);
        }, j.items, j.idea);
        if (next) continue;
        j.onIdea?.(r);
        j.onDone();
        continue;
      }
      if (j.kind === "ep") {
        // Progress counts copies of the fights: one per weighted stat and the base.
        const w = await call<WeightsResult>("weights", j.data, j.character, (done, total) => {
          if (!next) j.onProgress?.(done / total);
        }, j.items);
        if (next) continue;
        j.onWeights?.(w);
        j.onDone();
        continue;
      }
      // Progress counts copies of the fights: 1 for the DPS run and 1 per buff.
      let runs = 1 + buffRuns;
      const p = (from: number) => (done: number, total: number) => {
        if (!next) j.onProgress?.((from + done / total) / runs);
      };
      const s = await call<SimResult>("sim", j.data, j.character, p(0), j.items);
      if (next) continue;
      j.onSim?.(s);
      const buffs = buffsOf(s, j.character.rotation);
      buffRuns = buffs.length;
      runs = 1 + buffRuns;
      const values: BuffValues = {};
      for (const [i, name] of buffs.entries()) {
        const without = { ...j.character, rotation: j.character.rotation.filter((r) => r !== name) };
        const w = await call<SimResult>("sim", j.data, without, p(1 + i), j.items);
        if (next) break;
        values[name] = s.total_dps_mean - w.total_dps_mean;
      }
      if (next) continue;
      j.onBuffs?.(values);
      j.onDone();
    } catch (e) {
      if (!next) j.onError(e);
    }
  }
  running = false;
}
