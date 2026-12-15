// Classes and races the app knows, and the character they make.
import classList from "../../data/classes.json";
import raceList from "../../data/races.json";
import { defaultBoss, withBoss } from "./bosses";
import type { Character, ClassData, Status } from "./engine";

const dataFiles = import.meta.glob<ClassData>("../../data/*/class.json", { eager: true, import: "default" });

export type Field = { name: string; hint?: string; get: (c: Character) => number; set: (c: Character, v: number) => void; step?: number };
const f = (name: string, get: Field["get"], set: Field["set"], hint?: string, step?: number): Field => ({ name, get, set, hint, step });

export interface RaceOption {
  id: string;
  name: string;
  faction: string;
  /** sourced: Classic base stats; placeholder: estimated for a new Forever pairing; missing: no data yet. */
  status: Status | "missing";
  note?: string;
}

export interface ClassInfo {
  id: string;
  name: string;
  /** False until the engine has rules and data for the class. */
  ready: boolean;
  subtitle?: string;
  data?: ClassData;
  races: RaceOption[];
  /** Ability priority a new character starts with. */
  rotation: string[];
  defaultRace?: string;
  /** Spec family for boss uptime (shots, melee, casters, mobile_casters). */
  family: string;
}

export const fightFields: Field[] = [
  f("Target levels above you", (c) => c.target_level_diff, (c, v) => (c.target_level_diff = Math.max(0, Math.min(3, Math.round(v)))), "0 to 3, bosses are +3"),
  f("Target armor", (c) => c.fight.target_armor, (c, v) => (c.fight.target_armor = v)),
  f("Duration", (c) => c.fight.duration_seconds, (c, v) => (c.fight.duration_seconds = v), "seconds"),
  f("Fights to average", (c) => c.fight.iterations, (c, v) => (c.fight.iterations = Math.max(1, Math.round(v)))),
  f("Random seed", (c) => c.fight.seed, (c, v) => (c.fight.seed = Math.round(v))),
];

const ui: Record<string, Pick<ClassInfo, "subtitle" | "rotation" | "defaultRace" | "family">> = {
  hunter: {
    family: "shots",
    defaultRace: "night_elf",
    subtitle: "Lone Wolf hunter DPS simulator for WoW Forever",
    rotation: ["hunters_mark", "rapid_fire", "serpent_sting", "aimed_shot", "multi_shot", "arcane_shot"],
  },
};

export const classes: ClassInfo[] = classList.classes.map(({ id, name, ready }) => {
  const data = dataFiles[`../../data/${id}/class.json`];
  const races: RaceOption[] = raceList.races
    .filter((r) => r.classes.includes(id))
    .map((r) => {
      const row = data?.races?.[r.id];
      return { id: r.id, name: r.name, faction: r.faction, status: row ? row.status : "missing", note: row?.note ?? r.note };
    });
  const parts = ui[id];
  return parts && data && ready
    ? { id, name, ready: true, data, races, ...parts }
    : { id, name, ready: false, races, rotation: [], family: "" };
});

export const defaultClass = classes.find((c) => c.ready)!;
export const classById = (id: string | undefined) => classes.find((c) => c.id === id && c.ready) ?? defaultClass;

/** A character with no gear: everything follows from class, race and level. */
/** Fight settings: a raid boss, or "custom" for a hand-set target. */
export const CUSTOM = "custom";

export function newCharacter(cls: ClassInfo, race?: string, level = 60, keep?: Partial<Character>): Character {
  const usable = cls.races.filter((r) => r.status !== "missing");
  const pick = usable.find((r) => r.id === race) ?? usable.find((r) => r.id === cls.defaultRace)
    ?? usable.find((r) => r.status === "sourced") ?? usable[0];
  const c: Character = {
    class: cls.id,
    name: `${pick?.name ?? ""} ${cls.name}`.trim(),
    race: pick?.id,
    level: Math.max(1, Math.min(60, Math.round(level))),
    agility: 0, gear_attack_power: 0, gear_crit_percent: 0, gear_hit_percent: 0,
    weapon_skill: 5 * Math.max(1, Math.min(60, Math.round(level))),
    ammo_dps: 0, quiver_haste_percent: 0, mana: 0, mp5: 0,
    target_level_diff: keep?.target_level_diff ?? 3,
    rotation: keep?.rotation && (keep.class ?? "hunter") === cls.id ? [...keep.rotation] : [...cls.rotation],
    boss: keep?.boss ?? defaultBoss,
    fight: keep?.fight ?? { duration_seconds: 180, target_armor: 3731, iterations: 1000, seed: 1 },
  };
  return c.boss === CUSTOM ? c : withBoss(c, c.boss!, cls.family);
}
