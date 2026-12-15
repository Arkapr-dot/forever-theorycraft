// Calls the Rust engine (WebAssembly) with JSON, in a background worker.
// The worker imports the engine with ?url, which gives the file a content hash,
// so a cached page and engine never mix versions.
import type { TalentTree } from "./talents";

export type Status = "verified" | "sourced" | "conflict" | "placeholder";
export interface Tagged<T> { value: T; status: Status; source?: string; note?: string }
export interface Gap { name: string; status: Status; source: string }
export interface ClassData {
  class: string;
  game_build: string;
  auto_attack: { name: string; ranged: boolean; uses_ammo: boolean; icon?: string };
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
  iterations: number; duration_seconds: number; dps_mean: number; dps_std_dev: number; uptime_percent: number; apm: number;
  /** Mean DPS of all fights per 5 s bucket (the last bucket may be shorter). */
  dps_timeline: number[];
  stats: Stats; sources: SourceResult[]; gaps: Gap[];
  log: { time: number; source: string; event: string; damage: number }[];
  mana: { time: number; mana: number }[];
}
export interface WeightsResult {
  base_dps: number; iterations: number; gaps: Gap[];
  weights: { stat: string; step: number; dps_per_point: number; ci95: number; relative_to_agility: number }[];
}

// The engine runs in a worker (engine.worker.ts); calls are answered in order.
let worker: Worker | undefined;
let nextId = 0;
const waiting = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void; progress?: (done: number, total: number) => void }>();

function getWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (m: MessageEvent<{ id: number; ok: boolean; text: string } | { id: number; done: number; total: number }>) => {
      if ("done" in m.data) { waiting.get(m.data.id)?.progress?.(m.data.done, m.data.total); return; }
      const w = waiting.get(m.data.id);
      waiting.delete(m.data.id);
      const out = JSON.parse(m.data.text);
      if (m.data.ok) w?.resolve(out); else w?.reject(new Error(out.error));
    };
  }
  return worker;
}

export function call<T>(command: "stats" | "sim" | "weights", data: ClassData, character: Character,
  progress?: (done: number, total: number) => void): Promise<T> {
  const id = nextId++;
  return new Promise<T>((resolve, reject) => {
    waiting.set(id, { resolve: resolve as (v: unknown) => void, reject, progress });
    getWorker().postMessage({ id, request: JSON.stringify({ command, data, character }) });
  });
}

/** One simulation job: the result callbacks run only if no newer job arrived meanwhile. */
export interface Job {
  data: ClassData; character: Character;
  onSim: (s: SimResult) => void; onWeights: (w: WeightsResult) => void; onError: (e: unknown) => void;
  /** Share of the whole job done, 0 to 1: the DPS run first, then the stat weights. */
  onProgress?: (fraction: number) => void;
}
/** Stat weights run one copy of the fights per stat plus the base: their share of the job. */
let weightsShare = 5 / 6;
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
      const p = (from: number, share: number) => (done: number, total: number) => {
        if (!next) j.onProgress?.(from + share * done / total);
      };
      const s = await call<SimResult>("sim", j.data, j.character, p(0, 1 - weightsShare));
      if (next) continue;
      j.onSim(s);
      const w = await call<WeightsResult>("weights", j.data, j.character, p(1 - weightsShare, weightsShare));
      if (next) continue;
      weightsShare = (w.weights.length + 1) / (w.weights.length + 2);
      j.onWeights(w);
    } catch (e) {
      if (!next) j.onError(e);
    }
  }
  running = false;
}
