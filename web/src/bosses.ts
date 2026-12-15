// Raid bosses as fight settings: level, armor, kill time and damage uptime.
import raidsJson from "../../data/raids.json";
import type { Character, Status, UptimeWindow } from "./engine";

type Tagged<T> = { value: T; status: Status; source?: string; note?: string };
type Family = { air_output: number; phase3_loss: number };

export interface Boss {
  id: string;
  name: string;
  ready: boolean;
  level_diff?: Tagged<number>;
  armor?: Tagged<number>;
  kill_seconds?: Tagged<number>;
  enrage_seconds?: Tagged<number>;
  phase_seconds?: Tagged<number[]>;
  start_delay_seconds?: Tagged<number>;
  landing_gap_seconds?: Tagged<number>;
  families?: Record<string, Tagged<Family>>;
  /** Assumed mechanics: when they start, how often and how long, what they do and the share of players they hit. */
  mechanics?: Tagged<Mechanic[]>;
  /** Boss health; not used by the simulation yet. */
  health?: Tagged<number>;
  /** NPCs in the encounter: the objective and its adds, with creature type for type-specific bonuses (items, later). */
  targets?: { name: string; npc_id: number | null; creature_type: string | null; role: string; status: Status; source: string; note?: string }[];
}
export interface Raid { id: string; name: string; players: number; bosses: Boss[] }
/** `start`: seconds, a share of the kill time ("25%") or seconds before the end ("end-10"). `repeat_seconds` 0 means once. */
export interface Mechanic { start: number | string; repeat_seconds: number; length_seconds: number; kind: string; affected: number }

const file = raidsJson as unknown as { raids: Raid[]; mechanic_rates: Tagged<Record<string, Record<string, number>>> };
export const raids = file.raids;
/** Share of damage each spec family keeps while a mechanic affects it. */
export const mechanicRates = file.mechanic_rates;
export const findBoss = (id?: string) => raids.flatMap((r) => r.bosses.map((b) => ({ raid: r, boss: b }))).find((x) => x.boss.id === id);
export const defaultBoss = "onyxia";

/** Phase boundaries scaled to the kill time: [ground end, air end, kill]. */
export function phaseTimes(b: Boss): [number, number, number] {
  const kill = b.kill_seconds!.value;
  const [p1, p2, p3] = b.phase_seconds!.value;
  const s = kill / (p1 + p2 + p3);
  return [p1 * s, (p1 + p2) * s, kill];
}

/**
 * Onyxia model g(t): nothing before the start delay, full damage in phase 1,
 * `air_output` while she flies, nothing while she lands, then 1 - `phase3_loss`.
 */
export function uptimeWindows(b: Boss, family: string): UptimeWindow[] {
  if (b.mechanics) return mechanicWindows(b, family);
  const f = b.families?.[family]?.value;
  if (!f || !b.phase_seconds || !b.kill_seconds) return [];
  const [a, l, kill] = phaseTimes(b);
  const d = b.start_delay_seconds?.value ?? 0;
  const gap = b.landing_gap_seconds?.value ?? 0;
  const raw: UptimeWindow[] = [
    { until_seconds: d, damage_factor: 0 },
    { until_seconds: a, damage_factor: 1 },
    { until_seconds: l, damage_factor: f.air_output },
    { until_seconds: l + gap, damage_factor: 0 },
    { until_seconds: kill, damage_factor: 1 - f.phase3_loss },
  ];
  // The start delay wins over the phases it overlaps.
  return raw.map((w) => ({ ...w, until_seconds: Math.max(w.until_seconds, d) })).filter((w, i, all) => i === 0 || w.until_seconds > all[i - 1].until_seconds);
}

/**
 * Research scenario model: each mechanic hits a share p of players, who keep rate r of their damage,
 * so the family keeps 1 - p (1 - r). Overlapping losses keep the lowest; bonuses (r > 1) multiply.
 */
export function mechanicWindows(b: Boss, family: string): UptimeWindow[] {
  const kill = b.kill_seconds!.value;
  const spans: { a: number; b: number; kind: string; p: number }[] = [];
  for (const m of b.mechanics!.value) {
    const s = m.start;
    const start = typeof s === "number" ? s : s.endsWith("%") ? (kill * parseFloat(s)) / 100 : kill - Number(s.slice(4));
    for (let t = start; t < kill; t += m.repeat_seconds || kill) spans.push({ a: t, b: Math.min(t + m.length_seconds, kill), kind: m.kind, p: m.affected });
  }
  const edges = [...new Set([0, kill, ...spans.flatMap((x) => [x.a, x.b])])].filter((t) => t >= 0 && t <= kill).sort((x, y) => x - y);
  const out: UptimeWindow[] = [];
  for (let i = 1; i < edges.length; i++) {
    const mid = (edges[i - 1] + edges[i]) / 2;
    let keep = 1, bonus = 1;
    for (const x of spans) {
      if (mid < x.a || mid >= x.b) continue;
      const r = mechanicRates.value[x.kind]?.[family] ?? 1;
      if (r > 1) bonus *= 1 + x.p * (r - 1);
      else keep = Math.min(keep, Math.max(0, 1 - x.p * (1 - r)));
    }
    const factor = keep * bonus;
    if (out.length && Math.abs(out[out.length - 1].damage_factor - factor) < 1e-9) out[out.length - 1].until_seconds = edges[i];
    else out.push({ until_seconds: edges[i], damage_factor: factor });
  }
  return out.length === 1 && out[0].damage_factor === 1 ? [] : out;
}

/** The character fighting `boss`, keeping its iterations and seed. */
export function withBoss(c: Character, bossId: string, family: string): Character {
  const b = findBoss(bossId)?.boss;
  if (!b?.ready) return c;
  return {
    ...c,
    boss: b.id,
    target_level_diff: b.level_diff!.value,
    fight: { ...c.fight, target_armor: b.armor!.value, duration_seconds: b.kill_seconds!.value, uptime: uptimeWindows(b, family) },
  };
}

/** Non-verified boss values, shown next to the boss. */
export function bossGaps(b: Boss, family: string) {
  const entries: [string, Tagged<unknown> | undefined][] = [
    ["Level", b.level_diff], ["Armor", b.armor], ["Kill time", b.kill_seconds], ["Phase lengths", b.phase_seconds],
    ["Start delay", b.start_delay_seconds], ["Landing gap", b.landing_gap_seconds], [`Uptime (${family})`, b.families?.[family]],
    ["Mechanics", b.mechanics], ["Mechanic losses", b.mechanics ? mechanicRates : undefined],
  ];
  return entries.filter(([, t]) => t && t.status !== "verified").map(([name, t]) => ({ name, status: t!.status, note: t!.note ?? "", source: t!.source ?? "" }));
}
