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
  /** Boss health; not used by the simulation yet. */
  health?: Tagged<number>;
  /** NPCs in the encounter: the objective and its adds, with creature type for type-specific bonuses (items, later). */
  targets?: { name: string; npc_id: number | null; creature_type: string | null; role: string; status: Status; source: string; note?: string }[];
}
export interface Raid { id: string; name: string; players: number; bosses: Boss[] }

export const raids = (raidsJson as unknown as { raids: Raid[] }).raids;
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
  ];
  return entries.filter(([, t]) => t && t.status !== "verified").map(([name, t]) => ({ name, status: t!.status, note: t!.note ?? "", source: t!.source ?? "" }));
}
