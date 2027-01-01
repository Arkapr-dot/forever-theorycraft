// The item database (data/items.json, about 1.7 MB): loaded on first use, not with the page.
// The engine applies the gear; this file only looks items up and filters them for the picker.
import itemsUrl from "../../data/items.json?url";
import type { Character } from "./engine";

export interface ItemSource { type: "raid" | "dungeon" | "quest" | "reputation" | "crafted" | "vendor" | "world" | "observed"; note?: string; raid?: string; dungeon?: string; boss?: string; quest?: string; faction?: string; profession?: string; vendor?: string; zone?: string; creature?: string }
export interface Item {
  id: number; name: string; quality: number; item_level: number; required_level: number; slot: string; type?: string; icon?: string;
  stats: Record<string, number>; weapon?: { min_damage?: number; max_damage?: number; speed: number; school?: string };
  ammo_dps?: number; classes?: string[]; unique?: boolean; unique_category?: string; unique_count?: number;
  set?: string; set_id?: number; effects?: ItemEffect[]; sources: ItemSource[]; forever: string; status: string;
  /** A chance on hit the engine simulates in place of the effect text. */
  proc?: OnHitProc;
  /** An on-use buff the engine uses on cooldown. */
  use?: OnUse;
}
/** An effect text sorted by the import: `simulated` when a proc, use or stat covers it. */
export interface ItemEffect { text: string; kind: string; simulated?: boolean }
export interface OnUse { attack_power?: number; strength?: number; haste_percent?: number; duration: number; cooldown: number; status: string; source: string }
/** A chance on a landed weapon hit: damage, damage over time, extra main-hand attacks or a buff. */
export interface OnHitProc {
  name: string; chance_percent?: number; procs_per_minute?: number; normalized?: boolean;
  min_damage?: number; max_damage?: number; school?: string; dot_damage?: number; dot_seconds?: number; crit_multiplier?: number;
  extra_attacks?: number; extra_attack_power?: number; main_hand_only?: boolean;
  strength?: number; attack_power?: number; haste_percent?: number; energy?: number; duration?: number; status: string; source: string;
}
export interface ItemSet { id: number; name: string; items: number[]; bonuses: { pieces: number; stats: Record<string, number>; effects?: ItemEffect[] }[] }
export interface Enchant { name: string; profession: string; group: string; slots: string[]; stats: Record<string, number>; effect?: string; status: string }
export interface ItemDb { items: Item[]; sets: ItemSet[]; enchants: Enchant[] }
/** Armor and weapon types a class may use, from data/classes.json. */
export interface Proficiency {
  armor: Record<string, number>;
  weapons: string[];
  /** The ranged weapon kinds the class's ranged abilities need (a hunter's shots), when the class has them. */
  ranged_weapons?: string[];
  dual_wield_level?: number;
}

export const LEFT_SLOTS = ["Head", "Neck", "Shoulder", "Back", "Chest", "Wrist", "Main Hand", "Off Hand", "Ranged"];
export const RIGHT_SLOTS = ["Hands", "Waist", "Legs", "Feet", "Finger 1", "Finger 2", "Trinket 1", "Trinket 2", "Ammo"];

let loading: Promise<ItemDb> | undefined;
export const loadItems = () => (loading ??= fetch(itemsUrl).then((r) => {
  if (!r.ok) throw new Error(`items.json: HTTP ${r.status}`);
  return r.json() as Promise<ItemDb>;
}));

export const hasGear = (c: Character) => Object.keys(c.gear ?? {}).length > 0 || Object.keys(c.enchants ?? {}).length > 0;

/** Whether an item of `itemSlot` goes in the character slot `slot` (the engine's `items::fits`). */
export function fits(slot: string, itemSlot: string): boolean {
  switch (itemSlot) {
    case "Finger": return slot === "Finger 1" || slot === "Finger 2";
    case "Trinket": return slot === "Trinket 1" || slot === "Trinket 2";
    case "Two-Hand": case "Main Hand": return slot === "Main Hand";
    case "One-Hand": return slot === "Main Hand" || slot === "Off Hand";
    case "Off Hand": case "Held In Off-hand": return slot === "Off Hand";
    case "Ranged": case "Thrown": case "Relic": return slot === "Ranged";
    default: return slot === itemSlot;
  }
}

/** The proficiency an item needs: an armor type, a weapon type ("Two-Hand Sword", "Thrown"), or none. */
function needs(item: Item): { armor?: string; weapon?: string } {
  if (item.slot === "Thrown") return { weapon: "Thrown" };
  const t = item.type;
  if (!t || t === "Quest" || t === "Cosmetic" || t === "Arrow" || t === "Bullet") return {};
  if (["Cloth", "Leather", "Mail", "Plate", "Shield"].includes(t)) return { armor: t };
  if (item.slot === "Two-Hand" && ["Sword", "Axe", "Mace"].includes(t)) return { weapon: `Two-Hand ${t}` };
  return { weapon: t };
}

/** Why the character cannot use the item, or undefined when it can. */
export function cannotUse(item: Item, slot: string, c: Character, p: Proficiency | undefined, classes: { id: string; name: string }[]): string | undefined {
  if (item.required_level > c.level) return `needs level ${item.required_level}`;
  const className = classes.find((k) => k.id === c.class)?.name ?? c.class;
  if (item.classes && !item.classes.some((k) => k.toLowerCase() === className.toLowerCase())) return `${item.classes.join(", ")} only`;
  if (item.weapon && !(item.weapon.max_damage! > 0)) return "no weapon damage in the item database";
  if (!p) return undefined;
  const n = needs(item);
  if (n.armor) {
    const from = p.armor[n.armor];
    if (from === undefined) return `cannot wear ${n.armor}`;
    if (from > c.level) return `${n.armor} from level ${from}`;
  }
  if (n.weapon && !p.weapons.includes(n.weapon)) return `cannot use ${n.weapon === "Thrown" ? "thrown weapons" : n.weapon}`;
  if (slot === "Ranged" && n.weapon && p.ranged_weapons && !p.ranged_weapons.includes(n.weapon))
    return `${className} shots need a ${p.ranged_weapons.join(", ").toLowerCase().replace(/, ([^,]*)$/, " or $1")}`;
  if (slot === "Off Hand" && item.weapon) {
    if (p.dual_wield_level === undefined) return "cannot dual wield";
    if (p.dual_wield_level > c.level) return `dual wield from level ${p.dual_wield_level}`;
  }
  return undefined;
}

/** The part of the database the character wears, for the engine request. */
export function subset(db: ItemDb, c: Character): ItemDb {
  const ids = new Set(Object.values(c.gear ?? {}));
  const names = new Set(Object.values(c.enchants ?? {}));
  return {
    items: db.items.filter((i) => ids.has(i.id)),
    sets: db.sets.filter((s) => s.items.some((id) => ids.has(id))),
    enchants: db.enchants.filter((e) => names.has(e.name)),
  };
}

/** Enchants for the item in a slot: they name its slot or its type (Shield). */
export const enchantsFor = (db: ItemDb, item: Item) =>
  db.enchants.filter((e) => e.slots.includes(item.slot) || (item.type !== undefined && e.slots.includes(item.type)));

const cap = (x: string) => x.charAt(0).toUpperCase() + x.slice(1);
const inZone = (s: ItemSource) => (s.zone ? ` (${s.zone})` : "");
export const sourceText = (s: ItemSource) =>
  s.type === "raid" ? `${s.raid}: ${s.boss}` : s.type === "dungeon" ? `${s.dungeon}${s.boss ? `: ${s.boss}` : ""}`
    : s.type === "quest" ? `Quest: ${s.quest}` : s.type === "crafted" ? `Crafted: ${cap(s.profession ?? "")}`
    : s.type === "vendor" ? `Vendor: ${s.vendor}${inZone(s)}` : s.type === "world" ? `World drop${s.creature ? `: ${s.creature}` : ""}${inZone(s)}`
    : s.type === "observed" ? `Source unknown (${s.note ?? "seen in game"})` : `Reputation: ${s.faction}`;

const STAT_NAMES: Record<string, string> = {
  attack_power: "Attack Power", ranged_attack_power: "Ranged Attack Power", crit_percent: "Crit %", hit_percent: "Hit %",
  spell_damage: "Spell Damage", mp5: "MP5", spell_crit_percent: "Spell Crit %",
  dodge_reduction_percent: "% Less Dodged or Parried", melee_crit_percent: "Melee Crit %", haste_percent: "Haste %",
  weapon_damage_vs_beast: "Beastslaying", weapon_damage_vs_elemental: "Elemental Slayer",
};
export const statText = (stats: Record<string, number>) =>
  Object.entries(stats).filter(([k]) => k !== "armor").map(([k, v]) =>
    `+${v} ${STAT_NAMES[k] ?? k.replace(/^skill_/, "skill ").replace(/_/g, " ").replace(/\b\w/g, (x) => x.toUpperCase())}`).join(", ");

/** A proc in a few words. */
export function procText(p: OnHitProc): string {
  const hand = p.main_hand_only ? "main-hand " : "";
  const chance = p.procs_per_minute !== undefined ? `${p.procs_per_minute} per minute`
    : p.normalized ? "1.8% per second of weapon speed" : `${p.chance_percent}% chance`;
  const what = [
    p.extra_attacks ? `${p.extra_attacks} extra attack${p.extra_attacks > 1 ? "s" : ""}` : "",
    p.extra_attack_power !== undefined ? `an extra attack with +${p.extra_attack_power} attack power` : "",
    p.max_damage ? `${p.min_damage ?? 0}–${p.max_damage} ${p.school ?? ""} damage`.replace("  ", " ") : "",
    p.dot_damage ? `${p.dot_damage} damage over ${p.dot_seconds} s` : "",
    p.strength ? `+${p.strength} Strength` : "", p.attack_power ? `+${p.attack_power} attack power` : "",
    p.haste_percent ? `+${p.haste_percent}% attack speed` : "", p.energy ? `${p.energy} Energy` : "",
  ].filter(Boolean).join(", ");
  return `${chance} on a ${hand}hit: ${what}${p.duration ? ` for ${p.duration} s` : ""}`;
}

/** An on-use buff in a few words. */
export const useText = (u: OnUse) =>
  `${[u.attack_power ? `+${u.attack_power} attack power` : "", u.strength ? `+${u.strength} Strength` : "", u.haste_percent ? `+${u.haste_percent}% attack speed` : ""].filter(Boolean).join(", ")} for ${u.duration} s every ${u.cooldown} s`;

/** Whether the simulator counts an effect, and how. */
export function effectNote(i: Item, e: ItemEffect): string {
  if (e.simulated) {
    if (e.kind === "on_use" && i.use) return `simulated: used on cooldown, ${useText(i.use)}, ${i.use.status}`;
    if (i.proc && e.kind !== "creature_attack_power") return `simulated as ${procText(i.proc)}, ${i.proc.status}`;
    return "simulated";
  }
  return e.kind === "spell" || e.kind === "utility" ? "no melee damage effect" : "not simulated";
}

const CASTER_STATS = ["spell_damage", "spell_crit_percent", "hit_percent", "crit_percent", "haste_percent", "mp5", "intellect"];
const MELEE_STATS = ["attack_power", "ranged_attack_power", "crit_percent", "hit_percent", "haste_percent", "strength", "agility", "dodge_reduction_percent", "weapon_damage"];

/** Whether the item has a stat or weapon damage that raises this class's damage (not healing, resistance or tanking). */
export function relevant(item: Item, family: string): boolean {
  const caster = family === "casters" || family === "mobile_casters";
  const keys = Object.keys(item.stats);
  if (keys.some((k) => (caster ? CASTER_STATS : MELEE_STATS).includes(k) || (caster && (k.endsWith("_spell_damage") || k.startsWith("spell_damage_vs_"))) || (!caster && (k.startsWith("skill_") || k.startsWith("attack_power_vs_"))))) return true;
  return !caster && (!!item.weapon || !!item.ammo_dps);
}

/** A starting set: per slot the highest item level the character can use and that raises its damage. */
export function sampleGear(db: ItemDb, c: Character, cls: { proficiency?: Proficiency; family: string }, classes: { id: string; name: string }[], slots: string[]): Record<string, number> {
  const gear: Record<string, number> = {};
  const worn: Item[] = [];
  const byId = new Map(db.items.map((i) => [i.id, i]));
  for (const slot of slots) {
    if (slot === "Off Hand" && byId.get(gear["Main Hand"])?.slot === "Two-Hand") continue;
    const pick = db.items
      .filter((i) => fits(slot, i.slot) && relevant(i, cls.family) && !cannotUse(i, slot, c, cls.proficiency, classes)
        && !worn.some((w) => w.id === i.id || (i.unique_category && w.unique_category === i.unique_category && (i.unique_count ?? 1) <= 1)))
      .sort((a, b) => b.item_level - a.item_level || b.quality - a.quality || a.id - b.id)[0];
    if (pick) { gear[slot] = pick.id; worn.push(pick); }
  }
  return gear;
}
