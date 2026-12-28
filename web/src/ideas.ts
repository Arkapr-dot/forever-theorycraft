// Ideas: what a player wants the build to be. The presets and their rules are data/ideas.json;
// the engine searches the best build inside the rules and the best one without them.
import presets from "../../data/ideas.json";
import type { Character, ClassData, Gap } from "./engine";

/** The rules of an idea, as `crates/engine/src/idea.rs` reads them. */
export interface Idea { name: string; constraints: Record<string, unknown>; focus?: Record<string, unknown> }
export interface DamageShare { name: string; share_percent: number }
export interface IdeaBuild {
  dps_before: number; dps_after: number; evaluations: number; iterations: number;
  build: { talents: Record<string, number>; rotation: string[] };
  by_school: DamageShare[];
  constraints_ok: { constraint: string; ok: boolean; detail: string }[];
  gear_removed: string[]; gear?: { slot: string; item: number; name: string; enchant?: string }[]; gear_not_simulated?: string[];
  not_verified: Gap[];
  /** The build as a character, its gear and buffs listed and not applied. */
  character: Character;
}
export interface IdeaResult {
  idea: Idea; with_idea: IdeaBuild; unconstrained: IdeaBuild;
  cost_dps: number; cost_percent: number;
  rule_costs: { constraint: string; cost_dps: number; cost_percent: number }[];
  rule_costs_skipped?: string;
}

export const ideasFor = (cls: string): [string, Idea][] =>
  Object.entries(presets as unknown as Record<string, Idea>).filter(([, i]) => i.constraints.class === cls);

/** The player's own idea; every part is optional. */
export interface OwnIdea {
  tree: string; school: string; share: number;
  /** Abilities and weapon poisons, damage kinds and item slots or types the build never has. */
  abilities: string[]; kinds: string[]; items: string[];
  /** No item above this quality (0: any). */
  quality: number;
}
export const NO_IDEA: OwnIdea = { tree: "", school: "", share: 50, abilities: [], kinds: [], items: [], quality: 0 };

const QUALITY: Record<number, string> = { 2: "green", 3: "blue" };

export function ownIdea(cls: string, o: OwnIdea): Idea {
  const constraints: Record<string, unknown> = { class: cls };
  if (o.tree) constraints.main_tree = { tree: o.tree, min_points: 1 };
  if (o.school) constraints.dominant_school = { school: o.school, min_share_percent: o.share };
  if (o.abilities.length || o.kinds.length || o.items.length)
    constraints.forbid = { abilities: o.abilities, kinds: o.kinds, item_types: o.items };
  if (o.quality) constraints.max_item_quality = o.quality;
  const never = [...o.abilities, ...o.kinds.map((k) => KIND_TEXT[k] ?? k), ...o.items].map((x) => x.replace(/_/g, " ").toLowerCase());
  const parts = [o.tree, o.school && `${o.school} damage`, never.length ? `no ${never.join(", no ")}` : "", o.quality ? `${QUALITY[o.quality]} items at most` : ""];
  return { name: parts.filter(Boolean).join(" · "), constraints };
}
/** Whether the idea has any rule at all. */
export const hasRule = (o: OwnIdea) => Boolean(o.tree || o.school || o.abilities.length || o.kinds.length || o.items.length || o.quality);

/** The damage kinds a player may rule out, in words. */
export const KIND_TEXT: Record<string, string> = { pet: "pet", dot: "damage over time", bleed: "bleeds", trap: "traps", totem: "totems", channel: "channels" };
/** The kinds this class has. A hunter's pet attacks on its own, not through an ability. */
export const kindsOf = (d: ClassData) => {
  const has = new Set(Object.values(d.abilities).map((a) => a.value.damage_kind));
  return Object.keys(KIND_TEXT).filter((k) => has.has(k));
};

/** Puts a found build on the character: talents, rotation, gear, poisons and pet. The fight, buffs and name stay. */
export function applyIdea(c: Character, found: Character) {
  c.talents = found.talents ?? {};
  c.rotation = found.rotation;
  c.rotation_conditions = found.rotation_conditions ?? {};
  c.ability_ranks = found.ability_ranks ?? {};
  c.gear = found.gear ?? {};
  c.enchants = found.enchants ?? {};
  if (found.weapon_poisons) c.weapon_poisons = found.weapon_poisons; else delete c.weapon_poisons;
  if (!found.pet) delete c.pet;
}
