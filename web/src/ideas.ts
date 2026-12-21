// Ideas: what a player wants the build to be. The presets and their rules are data/ideas.json;
// the engine searches the best build inside the rules and the best one without them.
import presets from "../../data/ideas.json";
import type { Character, Gap } from "./engine";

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

/** The player's own idea: a main talent tree and a main damage school, either of them optional. */
export function ownIdea(cls: string, tree: string, school: string, share: number): Idea {
  const constraints: Record<string, unknown> = { class: cls };
  if (tree) constraints.main_tree = { tree, min_points: 1 };
  if (school) constraints.dominant_school = { school, min_share_percent: share };
  return { name: [tree, school && `${school} damage`].filter(Boolean).join(", "), constraints };
}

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
