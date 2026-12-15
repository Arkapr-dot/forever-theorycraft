// Raid buffs, boss debuffs and consumables from data/buffs.json; the engine applies the ones a character lists.
import buffsJson from "../../data/buffs.json";
import type { Status } from "./engine";
import { procText, type OnHitProc } from "./items";

export interface BuffDef {
  id: string; name: string; group: "raid" | "debuff" | "consumable";
  /** Who it helps: melee, ranged, caster. */
  for: string[];
  stats?: Record<string, number>; stat_percent?: number; armor_reduction?: number;
  weapon_damage?: number; weapon_kinds?: string[];
  /** What it does that the engine does not simulate yet. */
  effect?: string;
  /** A chance on hit the engine simulates (Windfury Totem). */
  proc?: OnHitProc;
  /** Buffs sharing a group do not stack. */
  exclusive?: string;
  preset?: "raid" | "consumables";
  status: Status; source: string; note?: string;
}
export interface BuffDb { buffs: BuffDef[] }
/** What the engine did with the buffs: names on, effects not simulated, stats this class does not use. */
export interface BuffSummary { applied: string[]; not_simulated: string[]; other: Record<string, number> }

export const buffDb = buffsJson as unknown as BuffDb;

const roleOf: Record<string, string> = { shots: "ranged", melee: "melee", casters: "caster", mobile_casters: "caster" };

/** The buffs that help a spec family, in file order. */
export function buffsFor(family: string): BuffDef[] {
  const role = roleOf[family];
  return buffDb.buffs.filter((b) => !role || b.for.includes(role));
}

/** Only the listed buffs, for the engine request. */
export const buffSubset = (ids: string[]): BuffDb => ({ buffs: buffDb.buffs.filter((b) => ids.includes(b.id)) });

export type Preset = "alone" | "raid" | "consumables";
export const presets: [Preset, string][] = [["alone", "Alone"], ["raid", "Raid"], ["consumables", "Raid + consumables"]];

/** A preset's buffs for a family; the first buff of an exclusive group wins. */
export function presetBuffs(family: string, preset: Preset): string[] {
  if (preset === "alone") return [];
  const want = preset === "raid" ? ["raid"] : ["raid", "consumables"];
  const taken = new Set<string>();
  return buffsFor(family)
    .filter((b) => b.preset && want.includes(b.preset))
    .filter((b) => !b.exclusive || (!taken.has(b.exclusive) && taken.add(b.exclusive)))
    .map((b) => b.id);
}

/** The preset the list equals, if any. */
export function presetOf(family: string, ids: string[]): Preset | undefined {
  const same = (a: string[]) => a.length === ids.length && a.every((x) => ids.includes(x));
  return presets.map(([p]) => p).find((p) => same(presetBuffs(family, p)));
}

/** Turns a buff on or off; turning one on drops the others of its exclusive group. */
export function toggleBuff(ids: string[], id: string): string[] {
  if (ids.includes(id)) return ids.filter((x) => x !== id);
  const group = buffDb.buffs.find((b) => b.id === id)?.exclusive;
  const rest = group ? ids.filter((x) => buffDb.buffs.find((b) => b.id === x)?.exclusive !== group) : ids;
  return [...rest, id];
}

const statName: Record<string, string> = {
  melee_attack_power: "attack power", ranged_attack_power: "ranged attack power", crit_percent: "% crit", hit_percent: "% hit",
  spell_damage: "spell damage", spell_crit_percent: "% spell crit",
};

/** What a buff does, in a few words. */
export function describeBuff(b: BuffDef): string {
  const attrs = ["strength", "agility", "stamina", "intellect", "spirit"];
  const st = { ...(b.stats ?? {}) };
  const all = attrs.every((a) => st[a] !== undefined && st[a] === st.strength) ? st.strength : undefined;
  if (all !== undefined) for (const a of attrs) delete st[a];
  const parts = Object.entries(st).map(([k, v]) => (k.endsWith("_percent") ? `+${v}${statName[k]}` : `+${v} ${statName[k] ?? k}`));
  if (all !== undefined) parts.unshift(`+${all} all attributes`);
  if (b.stat_percent) parts.push(`+${b.stat_percent}% attributes`);
  if (b.armor_reduction) parts.push(`−${b.armor_reduction} target armor`);
  if (b.weapon_damage) parts.push(`+${b.weapon_damage} weapon damage (${(b.weapon_kinds ?? []).map((k) => k.replace("_", " ")).join(", ")})`);
  if (b.proc) parts.push(procText(b.proc));
  if (b.effect) parts.push("not simulated yet");
  return parts.join(", ");
}
