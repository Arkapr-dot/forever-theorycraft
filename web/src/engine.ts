// Loads the Rust engine (WebAssembly) and calls it with JSON.
// The ?url import gives the file a content hash, so a cached page and engine never mix versions.
import engineUrl from "./generated/engine.wasm?url";
import type { TalentTree } from "./talents";

export type Status = "verified" | "sourced" | "conflict" | "placeholder";
export interface Tagged<T> { value: T; status: Status; source?: string; note?: string }
export interface Gap { name: string; status: Status; source: string }
export interface ClassData {
  class: string;
  game_build: string;
  auto_attack: { name: string; ranged: boolean; uses_ammo: boolean };
  values: Record<string, Tagged<unknown>>;
  abilities: Record<string, Tagged<Record<string, unknown>>>;
  races?: Record<string, { status: Status; source?: string; note?: string; racials: Record<string, number>; levels: number[][] }>;
  /** Talent trees from data/<class>/talents.json, attached by classes.ts. */
  talents?: TalentTree;
}
export interface Character {
  class: string; name: string; race?: string; level: number; agility: number; strength?: number; intellect?: number; spirit?: number;
  gear_attack_power: number; gear_crit_percent: number; gear_hit_percent: number;
  weapon?: Weapon;
  weapon_skill: number; ammo_dps: number; quiver_haste_percent: number; target_level_diff: number;
  mana: number; mp5: number; rotation: string[];
  /** Talent id to rank. */
  talents?: Record<string, number>;
  /** Raid boss id from data/raids.json, or "custom"; a label, the fight fields carry its numbers. */
  boss?: string;
  fight: { duration_seconds: number; target_armor: number; iterations: number; seed: number; uptime?: UptimeWindow[] };
}
export interface UptimeWindow { until_seconds: number; damage_factor: number }
export interface Weapon { min_damage: number; max_damage: number; speed: number }
export interface Stats {
  strength: number; agility: number; stamina: number; intellect: number; spirit: number; health: number; mana: number;
  weapon: Weapon; ammo_dps: number;
  attack_power: number; crit_percent: number; miss_percent: number; hit_cap_percent: number; attack_interval: number;
}
export interface SourceResult {
  name: string; damage: number; dps: number; share_percent: number;
  casts: number; hits: number; crits: number; misses: number; ticks: number;
}
export interface SimResult {
  iterations: number; duration_seconds: number; dps_mean: number; dps_std_dev: number; uptime_percent: number;
  stats: Stats; sources: SourceResult[]; gaps: Gap[];
  log: { time: number; source: string; event: string; damage: number }[];
  mana: { time: number; mana: number }[];
}
export interface WeightsResult {
  base_dps: number; iterations: number; gaps: Gap[];
  weights: { stat: string; step: number; dps_per_point: number; ci95: number; relative_to_agility: number }[];
}

interface Exports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  run(ptr: number, len: number): number;
  output_ptr(): number;
  output_len(): number;
}

let engine: Promise<Exports> | undefined;

function load(): Promise<Exports> {
  engine ??= WebAssembly.instantiateStreaming(fetch(engineUrl), {})
    .then((r) => r.instance.exports as unknown as Exports);
  return engine;
}

export async function call<T>(command: "stats" | "sim" | "weights", data: ClassData, character: Character): Promise<T> {
  const e = await load();
  const input = new TextEncoder().encode(JSON.stringify({ command, data, character }));
  const ptr = e.alloc(input.length);
  new Uint8Array(e.memory.buffer, ptr, input.length).set(input);
  const code = e.run(ptr, input.length);
  const text = new TextDecoder().decode(new Uint8Array(e.memory.buffer, e.output_ptr(), e.output_len()));
  const out = JSON.parse(text);
  if (code !== 0) throw new Error(out.error);
  return out as T;
}
