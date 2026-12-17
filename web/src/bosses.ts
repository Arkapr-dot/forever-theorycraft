// Raid bosses as fight settings: level, armor, kill time and what can be used when.
import raidsJson from "../../data/raids.json";
import { presetBuffs } from "./buffs";
import type { Access, AddTarget, Character, Status, TargetWindow, UptimeWindow } from "./engine";

type Tagged<T> = { value: T; status: Status; source?: string; note?: string };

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
  /** Onyxia: what reaches her while she flies, Bellowing Roar's rhythm and its fear. */
  air_access?: Tagged<Access>;
  roar_every_seconds?: Tagged<number>;
  fear_seconds?: Tagged<number>;
  /** Assumed mechanics: when they start, how often and how long, what they do and the share of players they hit. */
  mechanics?: Tagged<Mechanic[]>;
  /** Onyxia's whelp waves: start in seconds after phase 2 begins, on the `phase_seconds` basis. */
  adds?: Tagged<{ phase: number; count: number; cleave: boolean; start: number; repeat_seconds: number; length_seconds: number }[]>;
  /** Boss health; not used by the simulation yet. */
  health?: Tagged<number>;
  /** NPCs in the encounter: the objective and its adds, with creature type for attack power against it (items). */
  targets?: { name: string; npc_id: number | null; creature_type: string | null; role: string; level?: number; armor?: number; health?: number; status: Status; source: string; note?: string }[];
}
export interface Raid { id: string; name: string; players: number; bosses: Boss[] }
/** `start`: seconds, a share of the kill time ("25%") or seconds before the end ("end-10"). `repeat_seconds` 0 means once. */
export interface Mechanic {
  start: number | string; repeat_seconds: number; length_seconds: number; kind: string; affected: number;
  /** For adds: how many are alive at once, and whether they stand in cleave reach of the boss. */
  count?: number; cleave?: boolean; add_status?: Status; add_source?: string;
  /** For adds: the `targets` entry a character can attack for the whole window; `affected` is then the share of the window the boss cannot be hit. */
  target?: number;
  /** For a buff on the raid. */
  haste_percent?: number; mana_regen_percent?: number;
}

/** Adds you can hit while staying on the boss: they add targets instead of costing boss damage. */
const inReach = (m: Mechanic) => m.kind === "adds" && (m.count ?? 0) > 0 && m.cleave === true;

/** Start and end of every occurrence of a mechanic within the kill. */
function spansOf(m: Mechanic, kill: number): [number, number][] {
  const s = m.start;
  const start = typeof s === "number" ? s : s.endsWith("%") ? (kill * parseFloat(s)) / 100 : kill - Number(s.slice(4));
  const out: [number, number][] = [];
  for (let t = start; t < kill; t += m.repeat_seconds || kill) out.push([t, Math.min(t + m.length_seconds, kill)]);
  return out;
}

/** Extra targets over the fight: adds in reach summed where waves overlap. */
export function targetWindows(b: Boss): TargetWindow[] {
  if (!b.kill_seconds) return [];
  const kill = b.kill_seconds.value;
  const spans: { a: number; b: number; n: number }[] = [];
  for (const m of b.mechanics?.value ?? []) if (inReach(m)) for (const [x, y] of spansOf(m, kill)) spans.push({ a: x, b: y, n: m.count! });
  if (b.adds && b.phase_seconds) {
    const [air, land] = phaseTimes(b);
    const [p1, p2, p3] = b.phase_seconds.value;
    const scale = kill / (p1 + p2 + p3);
    for (const w of b.adds.value) {
      if (!w.cleave || w.phase !== 2) continue;
      // Waves spawn while she flies; whelps already up stay in reach for their lifetime.
      for (let t = air + w.start * scale; t < land; t += (w.repeat_seconds || Infinity) * scale) spans.push({ a: t, b: Math.min(t + w.length_seconds, kill), n: w.count });
    }
  }
  if (!spans.length) return [];
  const edges = [...new Set([0, kill, ...spans.flatMap((x) => [x.a, x.b])])].filter((t) => t >= 0 && t <= kill).sort((x, y) => x - y);
  const out: TargetWindow[] = [];
  for (let i = 1; i < edges.length; i++) {
    const mid = (edges[i - 1] + edges[i]) / 2;
    const n = spans.filter((x) => mid >= x.a && mid < x.b).reduce((sum, x) => sum + x.n, 0);
    if (out.length && out[out.length - 1].extra_targets === n) out[out.length - 1].until_seconds = edges[i];
    else out.push({ until_seconds: edges[i], extra_targets: n });
  }
  return out;
}

const file = raidsJson as unknown as { raids: Raid[]; mechanic_access: Tagged<Record<string, Record<string, Access | "double">>> };
export const raids = file.raids;
/** What each spec family can do while a mechanic affects it. */
export const mechanicAccess = file.mechanic_access;
export const findBoss = (id?: string) => raids.flatMap((r) => r.bosses.map((b) => ({ raid: r, boss: b }))).find((x) => x.boss.id === id);
export const defaultBoss = "onyxia";

/** Phase boundaries scaled to the kill time: [ground end, air end, kill]. */
export function phaseTimes(b: Boss): [number, number, number] {
  const kill = b.kill_seconds!.value;
  const [p1, p2, p3] = b.phase_seconds!.value;
  const s = kill / (p1 + p2 + p3);
  return [p1 * s, (p1 + p2) * s, kill];
}

/** How limiting an access is: overlapping windows keep the most limiting one. */
const rank: Record<Access, number> = { all: 0, ranged: 1, none: 2 };

/**
 * A span of a boss mechanic: access and damage factor, and optionally the add a character can attack and a raid buff.
 * `away` marks no access because the boss itself is gone while its adds are up.
 */
type Span = { a: number; b: number; access: Access; factor: number; add?: AddTarget; haste?: number; regen?: number; away?: boolean };

/**
 * Windows from spans on [0, kill]; time outside every span has full access. Haste and regeneration multiply.
 * No access from anything but the boss being away (moving, a fear) also stops attacks on the add.
 */
function windowsOf(kill: number, spans: Span[]): UptimeWindow[] {
  const edges = [...new Set([0, kill, ...spans.flatMap((x) => [x.a, x.b])])].filter((t) => t >= 0 && t <= kill).sort((x, y) => x - y);
  const out: UptimeWindow[] = [];
  const pct = (m: number) => Math.round((m - 1) * 1e6) / 1e4;
  for (let i = 1; i < edges.length; i++) {
    const mid = (edges[i - 1] + edges[i]) / 2;
    let access: Access = "all", factor = 1, haste = 1, regen = 1;
    let add: AddTarget | undefined;
    let blocked = false;
    for (const x of spans) {
      if (mid < x.a || mid >= x.b) continue;
      if (rank[x.access] > rank[access]) access = x.access;
      factor *= x.factor;
      haste *= 1 + (x.haste ?? 0) / 100;
      regen *= 1 + (x.regen ?? 0) / 100;
      add = add ?? x.add;
      if (x.access === "none" && !x.away) blocked = true;
    }
    if (blocked) add = undefined;
    const w: UptimeWindow = { until_seconds: edges[i], damage_factor: factor, access };
    if (add) w.add = add;
    if (haste !== 1) w.haste_percent = pct(haste);
    if (regen !== 1) w.mana_regen_percent = pct(regen);
    const last = out[out.length - 1];
    const same = (p: UptimeWindow) => p.access === w.access && Math.abs((p.damage_factor ?? 1) - factor) < 1e-9 && p.add === w.add
      && p.haste_percent === w.haste_percent && p.mana_regen_percent === w.mana_regen_percent;
    if (last && same(last)) last.until_seconds = edges[i];
    else out.push(w);
  }
  return out.length === 1 && same1(out[0]) ? [] : out;
}

/** A single window that changes nothing. */
const same1 = (w: UptimeWindow) => w.access === "all" && w.damage_factor === 1 && !w.add && !w.haste_percent && !w.mana_regen_percent;

/** The add a character can attack in adds window `m`, from the boss's targets (level relative to 60). */
function addOf(b: Boss, m: Mechanic): AddTarget | undefined {
  const t = m.target === undefined ? undefined : b.targets?.[m.target];
  if (!t || t.level === undefined || t.armor === undefined) return undefined;
  return { level_diff: Math.max(0, t.level - 60), armor: t.armor, others: Math.max(0, (m.count ?? 1) - 1), boss_in_reach: m.cleave === true, ...(t.health ? { health: t.health } : {}) };
}

/**
 * Onyxia: nobody attacks before the start delay; everything in phase 1; only ranged
 * attacks while she flies; nothing while she lands; in phase 3 everything except
 * while Bellowing Roar fears (right after landing, then every `roar_every_seconds`).
 */
export function uptimeWindows(b: Boss, family: string): UptimeWindow[] {
  if (b.mechanics) return mechanicWindows(b, family);
  if (!b.phase_seconds || !b.kill_seconds) return [];
  const [air, land, kill] = phaseTimes(b);
  const d = b.start_delay_seconds?.value ?? 0;
  const gap = b.landing_gap_seconds?.value ?? 0;
  const spans = [
    { a: 0, b: d, access: "none" as Access, factor: 1 },
    { a: air, b: land, access: b.air_access?.value ?? "ranged", factor: 1 },
    { a: land, b: land + gap, access: "none" as Access, factor: 1 },
  ];
  const every = b.roar_every_seconds?.value ?? 0;
  const fear = b.fear_seconds?.value ?? 0;
  if (every > 0 && fear > 0) for (let t = land + gap; t < kill; t += every) spans.push({ a: t, b: Math.min(t + fear, kill), access: "none", factor: 1 });
  return windowsOf(kill, spans.filter((x) => x.b > x.a));
}

/**
 * Research scenario model: while a mechanic runs, the family's access follows
 * `mechanic_access`. Each window lasts length x affected (the share of players it
 * hits), the time one player loses on average. "double" doubles damage instead.
 */
export function mechanicWindows(b: Boss, family: string): UptimeWindow[] {
  const kill = b.kill_seconds!.value;
  const spans: Span[] = [];
  for (const m of b.mechanics!.value) {
    // Adds in reach are cleaved from the boss (`targetWindows`), not a loss.
    if (inReach(m) && m.target === undefined) continue;
    const what = mechanicAccess.value[m.kind]?.[family] ?? "all";
    const add = m.kind === "adds" ? addOf(b, m) : undefined;
    for (const [x, y] of spansOf(m, kill)) {
      // The add can be attacked for the whole window: with "adds first", and with every role
      // while the boss cannot be hit. Two add windows never overlap in the data yet; if they
      // do, the add closest to the boss (higher level, then more health) should win.
      if (add) spans.push({ a: x, b: y, access: "all", factor: 1, add });
      if (add && inReach(m)) continue;
      if (m.kind === "buff") spans.push({ a: x, b: y, access: "all", factor: 1, haste: m.haste_percent, regen: m.mana_regen_percent });
      else if (what === "double") spans.push({ a: x, b: y, access: "all", factor: 1 + m.affected });
      else if (what !== "all") spans.push({ a: x, b: Math.min(x + (y - x) * m.affected, kill), access: what, factor: 1, away: add !== undefined });
    }
  }
  return windowsOf(kill, spans.filter((x) => x.b > x.a));
}

/** The character fighting `boss`, keeping its iterations and seed. */
export function withBoss(c: Character, bossId: string, family: string): Character {
  const b = findBoss(bossId)?.boss;
  if (!b?.ready) return c;
  return {
    ...c,
    boss: b.id,
    // A build without a buff list gets the raid's buffs and debuffs; one the player set stays.
    buffs: c.buffs ?? presetBuffs(family, "raid"),
    target_level_diff: b.level_diff!.value,
    fight: { ...c.fight, target_armor: b.armor!.value, duration_seconds: b.kill_seconds!.value, uptime: uptimeWindows(b, family), targets: targetWindows(b),
      creature_type: b.targets?.find((t) => t.role === "objective" && t.creature_type)?.creature_type ?? undefined },
  };
}

/** Non-verified boss values, shown next to the boss. */
export function bossGaps(b: Boss, family: string) {
  const entries: [string, Tagged<unknown> | undefined][] = [
    ["Level", b.level_diff], ["Armor", b.armor], ["Kill time", b.kill_seconds], ["Phase lengths", b.phase_seconds],
    ["Start delay", b.start_delay_seconds], ["Landing gap", b.landing_gap_seconds], ["In the air", b.air_access],
    ["Bellowing Roar", b.roar_every_seconds], ["Fear length", b.fear_seconds],
    ["Mechanics", b.mechanics], [`Mechanic access (${family})`, b.mechanics ? mechanicAccess : undefined], ["Whelp waves", b.adds],
  ];
  const guessed = b.mechanics?.value.filter((m) => m.kind === "adds" && m.add_status && m.add_status !== "verified") ?? [];
  if (guessed.length) entries.push(["Add counts", { value: null, status: guessed[0].add_status!, source: guessed[0].add_source, note: `${guessed.length} adds event(s): ${guessed.map((m) => `${m.count} adds${m.cleave ? " in cleave reach" : " elsewhere"}`).join(", ")}; assumed until checked in game.` }]);
  for (const m of b.mechanics?.value ?? []) {
    const t = m.target === undefined ? undefined : b.targets?.[m.target];
    if (t && !entries.some(([n]) => n === `Add: ${t.name}`)) entries.push([`Add: ${t.name}`, { value: null, status: t.status, source: t.source, note: `Level ${t.level}, armor ${t.armor}, attacked with the "adds first" role.${t.note ? ` ${t.note}` : ""}` }]);
    if (m.kind === "buff" && m.add_status) entries.push(["Raid buff", { value: null, status: m.add_status, source: m.add_source, note: `${m.length_seconds} s of +${m.haste_percent ?? 0}% haste and +${m.mana_regen_percent ?? 0}% mana regeneration.` }]);
  }
  return entries.filter(([, t]) => t && t.status !== "verified").map(([name, t]) => ({ name, status: t!.status, note: t!.note ?? "", source: t!.source ?? "" }));
}
