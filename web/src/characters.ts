// Saved characters: a list kept in this browser, and which one is open. Each build is
// stored in the versioned format (`migrateBuild`), the same file the CLI reads.
import { classes, classById, migrateBuild, newCharacter } from "./classes";
import type { Character } from "./engine";

const STORE_KEY = "forever-theorycraft:characters";
/** The single save from before the Characters page; read once to seed the list, never changed. */
const LEGACY_KEY = "forever-theorycraft:character";
const LEGACY_FOUND_KEY = "forever-theorycraft:rotation-search";
/** The rotation search result of one character. */
export const foundKey = (id: string) => `${LEGACY_FOUND_KEY}:${id}`;

/** The last two simulations of one character: nothing older is kept. */
export interface Run {
  /** What a fair comparison needs to match: character, boss, role and fight length. */
  key: string;
  /** Headline DPS over the whole fight, and over the active time. */
  fight: number; active: number;
  /** The character as it was simulated. */
  build: Character;
}
export interface Runs { prev?: Run; last?: Run }
const runsKey = (id: string) => `forever-theorycraft:runs:${id}`;
export function loadRuns(id: string): Runs {
  try { return (JSON.parse(localStorage.getItem(runsKey(id)) ?? "null") as Runs | null) ?? {}; } catch { return {}; }
}
/** Adds a run; a rerun of the same build only replaces the last one. */
export function pushRun(id: string, run: Run): Runs {
  const old = loadRuns(id);
  const runs: Runs = old.last && JSON.stringify(old.last.build) === JSON.stringify(run.build) ? { prev: old.prev, last: run } : { prev: old.last, last: run };
  localStorage.setItem(runsKey(id), JSON.stringify(runs));
  return runs;
}
export const runKey = (id: string, c: Character) => JSON.stringify([id, c.boss, c.fight.adds ?? "", c.fight.goal ?? "", c.fight.duration_seconds]);

export interface Entry {
  id: string;
  build: Character;
  /** The headline DPS (boss and adds) of its last simulation. */
  dps?: number;
  /** Time of the last change, in ms since 1970. */
  updated: number;
}
export interface Store { version: 1; open: string; list: Entry[] }

export const newId = () => `c${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;

const entry = (build: Character, id = newId()): Entry => ({ id, build, updated: Date.now() });

/** Reads the list, upgrading every build; seeds it from the old single save, else a new character. */
export function loadStore(): Store {
  try {
    const s = JSON.parse(localStorage.getItem(STORE_KEY) ?? "null") as Store | null;
    if (s?.list?.length) {
      const list = s.list.map((e) => ({ ...e, build: migrateBuild(e.build) }));
      return { version: 1, list, open: list.some((e) => e.id === s.open) ? s.open : list[0].id };
    }
  } catch { /* a corrupt list starts over from the old save */ }
  let first: Entry;
  try {
    const old = localStorage.getItem(LEGACY_KEY);
    first = entry(old ? migrateBuild(JSON.parse(old) as Partial<Character>) : newCharacter(classById(undefined)));
  } catch {
    first = entry(newCharacter(classById(undefined)));
  }
  const found = localStorage.getItem(LEGACY_FOUND_KEY);
  if (found) localStorage.setItem(foundKey(first.id), found);
  const store: Store = { version: 1, open: first.id, list: [first] };
  saveStore(store);
  return store;
}

export function saveStore(s: Store) {
  localStorage.setItem(STORE_KEY, JSON.stringify(s));
}

export const openEntry = (s: Store) => s.list.find((e) => e.id === s.open) ?? s.list[0];

/** Replaces one entry. */
export const withEntry = (s: Store, id: string, f: (e: Entry) => Entry): Store =>
  ({ ...s, list: s.list.map((e) => (e.id === id ? f(e) : e)) });

/** A copy right after the original, with "(copy)" added to its name. */
export function duplicate(s: Store, id: string): Store {
  const at = s.list.findIndex((e) => e.id === id);
  if (at < 0) return s;
  const copy = entry({ ...structuredClone(s.list[at].build), name: `${s.list[at].build.name} (copy)` });
  copy.dps = s.list[at].dps;
  const list = [...s.list];
  list.splice(at + 1, 0, copy);
  return { ...s, list };
}

/** Removes a character and its search result; the last one cannot be removed. */
export function remove(s: Store, id: string): Store {
  if (s.list.length < 2) return s;
  localStorage.removeItem(foundKey(id));
  localStorage.removeItem(runsKey(id));
  const list = s.list.filter((e) => e.id !== id);
  return { ...s, list, open: s.open === id ? list[0].id : s.open };
}

/** Adds a character and opens it. */
export function add(s: Store, build: Character, id = newId()): Store {
  const e = entry(build, id);
  return { ...s, list: [...s.list, e], open: e.id };
}

/**
 * Reads an exported build file (`Export build`, or a file for the CLI). The class must be one
 * the simulator has; every saved setting is kept.
 */
export function readBuild(text: string): Character {
  let raw: unknown;
  try { raw = JSON.parse(text); } catch { throw new Error("The file is not JSON."); }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) throw new Error("The file holds no character.");
  const b = raw as Partial<Character>;
  const cls = classes.find((k) => k.id === b.class);
  if (!cls) throw new Error(`Unknown class "${String(b.class)}".`);
  if (!cls.ready) throw new Error(`${cls.name} cannot be simulated yet.`);
  return migrateBuild(b);
}

/** Downloads a build as JSON; the CLI reads the same file (`forever-sim sim <file>`). */
export function exportBuild(c: Character) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([JSON.stringify(c, null, 2) + "\n"], { type: "application/json" }));
  a.download = `${(c.name || "character").replace(/[^\w-]+/g, "-").toLowerCase()}.json`;
  a.click();
  URL.revokeObjectURL(a.href);
}
