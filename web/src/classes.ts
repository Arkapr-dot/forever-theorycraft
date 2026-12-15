// Classes the app knows: their data file, input fields and presets.
import classList from "../../data/classes.json";
import exampleHunter from "../../examples/lone-wolf-hunter.json";
import type { Character, ClassData } from "./engine";

const dataFiles = import.meta.glob<ClassData>("../../data/*/class.json", { eager: true, import: "default" });

export type Field = { name: string; hint?: string; get: (c: Character) => number; set: (c: Character, v: number) => void; step?: number };
const f = (name: string, get: Field["get"], set: Field["set"], hint?: string, step?: number): Field => ({ name, get, set, hint, step });
export type Section = { title: string; open?: boolean; fields: Field[] };
export type Preset = { label: string; character: Character };

export interface ClassInfo {
  id: string;
  name: string;
  /** False until the engine has rules and data for the class. */
  ready: boolean;
  subtitle?: string;
  data?: ClassData;
  sections: Section[];
  presets: Preset[];
}

const fightSection: Section = { title: "Fight", fields: [
  f("Target levels above you", (c) => c.target_level_diff, (c, v) => (c.target_level_diff = Math.max(0, Math.min(3, Math.round(v)))), "0 to 3"),
  f("Target armor", (c) => c.fight.target_armor, (c, v) => (c.fight.target_armor = v)),
  f("Duration", (c) => c.fight.duration_seconds, (c, v) => (c.fight.duration_seconds = v), "seconds"),
  f("Fights to average", (c) => c.fight.iterations, (c, v) => (c.fight.iterations = Math.max(1, Math.round(v)))),
  f("Random seed", (c) => c.fight.seed, (c, v) => (c.fight.seed = Math.round(v))),
] };

const hunterBase = exampleHunter as Character;
const hunterPreset = (label: string, name: string, change: (c: Character) => void): Preset => {
  const c = structuredClone(hunterBase);
  c.name = name;
  change(c);
  return { label, character: c };
};

// Illustrative characters, not real gear sets.
const hunter: Omit<ClassInfo, "id" | "name" | "ready"> = {
  subtitle: "Lone Wolf hunter DPS simulator for WoW Forever",
  sections: [
    { title: "Stats", open: true, fields: [
      f("Level", (c) => c.level, (c, v) => (c.level = v)),
      f("Agility", (c) => c.agility, (c, v) => (c.agility = v), "sheet total"),
      f("Attack power", (c) => c.gear_attack_power, (c, v) => (c.gear_attack_power = v), "from gear"),
      f("Crit", (c) => c.gear_crit_percent, (c, v) => (c.gear_crit_percent = v), "% from gear", 0.1),
      f("Hit", (c) => c.gear_hit_percent, (c, v) => (c.gear_hit_percent = v), "% from gear", 0.1),
      f("Weapon skill", (c) => c.weapon_skill, (c, v) => (c.weapon_skill = v), "300 at level 60"),
      f("Mana", (c) => c.mana, (c, v) => (c.mana = v)),
      f("Mana per 5 s", (c) => c.mp5, (c, v) => (c.mp5 = v)),
    ] },
    { title: "Weapon & ammo", fields: [
      f("Min damage", (c) => c.weapon.min_damage, (c, v) => (c.weapon.min_damage = v)),
      f("Max damage", (c) => c.weapon.max_damage, (c, v) => (c.weapon.max_damage = v)),
      f("Speed", (c) => c.weapon.speed, (c, v) => (c.weapon.speed = v), "seconds", 0.1),
      f("Ammo DPS", (c) => c.ammo_dps, (c, v) => (c.ammo_dps = v), undefined, 0.1),
      f("Quiver haste", (c) => c.quiver_haste_percent, (c, v) => (c.quiver_haste_percent = v), "%"),
    ] },
    fightSection,
  ],
  presets: [
    hunterPreset("Example hunter", "Example Lone Wolf hunter", () => {}),
    hunterPreset("Fresh 60", "Fresh 60", (c) => {
      c.agility = 200; c.gear_attack_power = 0; c.gear_crit_percent = 0; c.gear_hit_percent = 0;
      c.weapon = { min_damage: 60, max_damage: 110, speed: 2.8 }; c.ammo_dps = 10; c.quiver_haste_percent = 0;
      c.mana = 3000; c.mp5 = 0;
    }),
    hunterPreset("Raid geared", "Raid geared", (c) => {
      c.agility = 450; c.gear_attack_power = 500; c.gear_crit_percent = 5; c.gear_hit_percent = 8;
      c.weapon = { min_damage: 150, max_damage: 250, speed: 3.0 }; c.ammo_dps = 20; c.quiver_haste_percent = 15;
      c.mana = 6000; c.mp5 = 40;
    }),
  ],
};

// UI parts per class id; a class is selectable only with both these and its data file.
const ui: Record<string, Omit<ClassInfo, "id" | "name" | "ready">> = { hunter };

export const classes: ClassInfo[] = classList.classes.map(({ id, name, ready }) => {
  const data = dataFiles[`../../data/${id}/class.json`];
  const parts = ui[id];
  return parts && data && ready
    ? { id, name, ready: true, data, ...parts }
    : { id, name, ready: false, sections: [], presets: [] };
});

export const defaultClass = classes.find((c) => c.ready)!;
export const classById = (id: string | undefined) => classes.find((c) => c.id === id && c.ready) ?? defaultClass;
