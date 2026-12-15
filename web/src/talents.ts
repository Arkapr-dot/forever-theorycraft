// Talent trees: the same rules as the engine (crates/engine/src/talents.rs),
// used to offer only legal clicks. The engine checks the build again.
import type { ClassData, Tagged } from "./engine";

export interface Effect { kind: string; per_rank?: number; by_rank?: number[]; abilities?: string[]; main_hand?: string[]; magnitude?: number }
export interface Talent {
  id: string; name: string; tree: string; tier: number; col: number; requires?: string | null; max_rank: number;
  /** Game icon file name, e.g. ability_mount_whitedirewolf. */
  icon?: string | null;
  rank_texts: Record<string, string>; status: string; evidence?: string;
  effects?: Tagged<Effect[]>; sim_note?: string;
}
export interface TalentTree { source: string; build: string; note?: string; talents: Talent[] }
export type Build = Record<string, number>;

const num = (d: ClassData, name: string, fallback: number) => {
  const v = d.values[name]?.value;
  return typeof v === "number" ? v : fallback;
};

export const budget = (d: ClassData, level: number) => Math.max(0, level - num(d, "talent_points_first_level", 10) + 1);
export const spent = (b: Build) => Object.values(b).reduce((s, r) => s + r, 0);
export const treeNames = (t: TalentTree) => [...new Set(t.talents.map((x) => x.tree))];
export const inTree = (t: TalentTree, b: Build, tree: string, belowTier = Infinity) =>
  t.talents.filter((x) => x.tree === tree && x.tier < belowTier).reduce((s, x) => s + (b[x.id] ?? 0), 0);

/** The first rule a build breaks, or undefined. */
export function problem(t: TalentTree, d: ClassData, b: Build, level: number): string | undefined {
  const perTier = num(d, "talent_points_per_tier", 5);
  const fullRank = num(d, "talent_prerequisite_full_rank", 1) >= 0.5;
  if (spent(b) > budget(d, level)) return `${spent(b)} points spent, ${budget(d, level)} available at level ${level}`;
  for (const x of t.talents) {
    const r = b[x.id] ?? 0;
    if (!r) continue;
    if (r > x.max_rank) return `${x.name} has ${x.max_rank} ranks`;
    if (inTree(t, b, x.tree, x.tier) < perTier * x.tier) return `${x.name} needs ${perTier * x.tier} points in ${x.tree}`;
    const req = x.requires && t.talents.find((y) => y.id === x.requires);
    if (req && ((b[req.id] ?? 0) === 0 || (fullRank && (b[req.id] ?? 0) < req.max_rank))) return `${x.name} needs ${req.name}`;
  }
  return undefined;
}

/** What the next rank of `x` needs, each with whether the build meets it, for the tooltip. */
export function requirements(t: TalentTree, d: ClassData, b: Build, level: number, x: Talent): { text: string; met: boolean }[] {
  const out: { text: string; met: boolean }[] = [];
  const need = num(d, "talent_points_per_tier", 5) * x.tier;
  if (need > 0) out.push({ text: `Requires ${need} points in ${x.tree}`, met: inTree(t, b, x.tree, x.tier) >= need });
  const req = x.requires && t.talents.find((y) => y.id === x.requires);
  if (req) {
    const ranks = num(d, "talent_prerequisite_full_rank", 1) >= 0.5 ? req.max_rank : 1;
    out.push({ text: `Requires ${ranks} ${ranks === 1 ? "point" : "points"} in ${req.name}`, met: (b[req.id] ?? 0) >= ranks });
  }
  const first = num(d, "talent_points_first_level", 10);
  if ((b[x.id] ?? 0) < x.max_rank && spent(b) >= budget(d, level))
    out.push({ text: level < first ? `Talent points start at level ${first}` : "No talent points left", met: false });
  return out;
}

const clean = (b: Build) => Object.fromEntries(Object.entries(b).filter(([, r]) => r > 0));

export function change(t: TalentTree, d: ClassData, b: Build, level: number, id: string, by: 1 | -1): Build | undefined {
  const next = clean({ ...b, [id]: (b[id] ?? 0) + by });
  return (b[id] ?? 0) + by >= 0 && !problem(t, d, next, level) ? next : undefined;
}

/** The build without any points in `tree`. Tier and prerequisite rules count only points in the same tree, so the rest stays legal. */
export const resetTree = (t: TalentTree, b: Build, tree: string): Build =>
  Object.fromEntries(Object.entries(b).filter(([id]) => t.talents.find((x) => x.id === id)?.tree !== tree));

/** Drops points from the highest tiers until the build is legal at `level`. */
export function fit(t: TalentTree, d: ClassData, b: Build, level: number): Build {
  let cur = clean(Object.fromEntries(Object.entries(b).filter(([id]) => t.talents.some((x) => x.id === id))));
  const order = [...t.talents].sort((a, c) => c.tier - a.tier || c.col - a.col);
  for (let guard = 0; problem(t, d, cur, level) && guard < 200; guard++) {
    const x = order.find((y) => (cur[y.id] ?? 0) > 0);
    if (!x) break;
    cur = clean({ ...cur, [x.id]: Math.min(cur[x.id], x.max_rank) - 1 });
  }
  return cur;
}

/** Blizzard's public icon server; only names are stored in this repository. */
export const iconUrl = (name: string) => `https://render.worldofwarcraft.com/us/icons/56/${name}.jpg`;

/** Tooltip text for a rank (1 = first rank). */
export const rankText = (x: Talent, rank: number) => x.rank_texts[String(Math.max(1, Math.min(rank, x.max_rank)))] ?? "";
