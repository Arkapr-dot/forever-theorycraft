// The simulator page: character card on the left, the encounter and its tabs on the right.
import { useEffect, useMemo, useState } from "react";
import { CharacterCard } from "./CharacterCard";
import { addTalentAbilities, classById, newCharacter, type ClassInfo } from "./classes";
import { Assumptions, CharacterSheet } from "./Dialogs";
import { Encounter } from "./Encounter";
import { call, runLatest, type Character, type ClassData, type BuffValues, type SimResult, type Stats, type WeightsResult, type RotationResult } from "./engine";
import { Header } from "./Header";
import { Equipment } from "./tabs/Equipment";
import { hasGear, loadItems, subset, type ItemDb } from "./items";
import { Fight } from "./tabs/Fight";
import { Overview } from "./tabs/Overview";
import { Casts } from "./tabs/Casts";
import { Rotation } from "./tabs/Rotation";
import { Weights } from "./tabs/Weights";
import { TalentPanel } from "./TalentPanel";
import { Modal } from "./ui";

const STORAGE_KEY = "forever-theorycraft:character";
const TONE_KEY = "forever-theorycraft:tone";

export type Tone = "night" | "day";
/** The worker: running, and which job; `ms` is the time of the last simulation, `epMs` of the last EP run. */
export type Status = { running: boolean; ms?: number; epMs?: number; kind?: "sim" | "ep" | "rotation" };
const FOUND_KEY = "forever-theorycraft:rotation-search";
/** A rotation search result, the setup it was found for, and whether it was applied. */
export type Found = { result: RotationResult; setup: string; applied: boolean };
/** Everything the best rotation depends on: the character without its rotation. */
export const setupOf = (c: Character) => {
  const { rotation: _r, rotation_conditions: _k, min_combo_points: _m, name: _n, ...rest } = c;
  return JSON.stringify(rest);
};
function loadFound(): Found | undefined {
  try {
    const f = JSON.parse(localStorage.getItem(FOUND_KEY) ?? "null") as Found | null;
    return f?.result?.rotation ? f : undefined;
  } catch { return undefined; }
}
export type Progress = { fraction: number; started: number };

const TABS = [
  ["overview", "Overview"], ["casts", "Casts"], ["equipment", "Equipment"], ["talents", "Talents"],
  ["fight", "Fight"], ["rotation", "Rotation"], ["weights", "EP"],
] as const;
export type Tab = (typeof TABS)[number][0];

function loadCharacter(): Character {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    // Older saves had sheet stats; keep only class, race, level, name, rotation, talents, gear, buffs and fight.
    if (saved) {
      const old = JSON.parse(saved) as Partial<Character>;
      const cls = classById(old.class);
      // Saves from before a talent ability existed (Sniper Shot) lack it in the rotation.
      // Saves from before raid buffs keep fighting alone, so their DPS does not jump.
      return addTalentAbilities(newCharacter(cls, old.race, old.level ?? 60, { ...old, buffs: old.buffs ?? [] }), cls.data as ClassData);
    }
  } catch { /* ignore a corrupt save */ }
  return newCharacter(classById(undefined));
}

function loadTone(): Tone {
  const saved = localStorage.getItem(TONE_KEY);
  if (saved === "day" || saved === "night") return saved;
  return window.matchMedia?.("(prefers-color-scheme: light)").matches ? "day" : "night";
}

export function App() {
  const [c, setC] = useState<Character>(loadCharacter);
  const [sim, setSim] = useState<SimResult>();
  const [weights, setWeights] = useState<WeightsResult>();
  const [buffs, setBuffs] = useState<BuffValues>();
  const [error, setError] = useState<string>();
  const [runs, setRuns] = useState(0);
  const [epRuns, setEpRuns] = useState(0);
  const [findRuns, setFindRuns] = useState(0);
  const [found, setFound] = useState<Found | undefined>(loadFound);
  /** The character the shown EP belongs to. */
  const [weighed, setWeighed] = useState<string>();
  const [status, setStatus] = useState<Status>({ running: false });
  /** Stats of the current character, recalculated on every change (cheap, no simulation). */
  const [stats, setStats] = useState<Stats>();
  /** The character the shown results belong to, to mark them outdated after a change. */
  const [simulated, setSimulated] = useState<string>();
  const [progress, setProgress] = useState<Progress>();
  const [tab, setTab] = useState<Tab>("overview");
  const [tone, setTone] = useState<Tone>(loadTone);
  const [dialog, setDialog] = useState<"sheet" | "assumptions">();
  /** The item database, loaded when the character wears gear or the Equipment tab opens. */
  const [db, setDb] = useState<ItemDb>();
  const [gearError, setGearError] = useState<string>();
  const wearing = hasGear(c);
  const cls: ClassInfo = classById(c.class);
  const data = cls.data as ClassData;

  const update = (fn: (c: Character) => void) => setC((old) => { const n = structuredClone(old); fn(n); return n; });

  useEffect(() => {
    document.documentElement.dataset.tone = tone;
    localStorage.setItem(TONE_KEY, tone);
  }, [tone]);

  useEffect(() => {
    if (!db && (wearing || tab === "equipment")) loadItems().then(setDb, (e) => setGearError(`Items could not be loaded: ${String(e)}`));
  }, [wearing, tab, db]);

  // Save every change, and keep the card's stats current without simulating.
  useEffect(() => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(c));
    if (wearing && !db) return;
    let live = true;
    call<Stats>("stats", data, c, undefined, wearing && db ? subset(db, c) : undefined).then(
      (s) => { if (live) { setStats(s); setGearError(undefined); } },
      (e) => { if (live && wearing) setGearError(String(e).replace(/^Error: /, "")); });
    return () => { live = false; };
  }, [c, db]);

  // Simulations run only when asked: the Simulate button. The engine runs in a background worker.
  /** Runs a job in the background worker: the fights and buff values, or EP. */
  const start = (kind: "sim" | "ep" | "rotation") => {
    const started = performance.now();
    const key = JSON.stringify(c);
    setStatus((s) => ({ ...s, running: true, kind }));
    setProgress(undefined);
    const done = () => setStatus((s) => kind === "sim"
      ? { ...s, running: false, ms: performance.now() - started, kind }
      : kind === "ep" ? { ...s, running: false, epMs: performance.now() - started, kind } : { ...s, running: false, kind });
    const items = wearing ? loadItems().then((d) => subset(d, c)) : Promise.resolve(undefined);
    void items.then((items) => runLatest({
      kind, data, character: c, items,
      onProgress: (fraction) => setProgress({ fraction, started }),
      onSim: (s) => { setSim(s); setError(undefined); setSimulated(key); setBuffs(undefined); },
      onBuffs: setBuffs,
      onWeights: (w) => { setWeights(w); setError(undefined); setWeighed(key); },
      onRotation: (r) => { setFound({ result: r, setup: setupOf(c), applied: false }); setError(undefined); },
      onDone: done,
      onError: (e) => { setError(String(e).replace(/^Error: /, "")); setStatus((s) => ({ ...s, running: false })); },
    }), (e) => { setError(String(e)); setStatus((s) => ({ ...s, running: false })); });
  };
  // Simulations run only when asked: the Simulate button, or Calculate EP on the EP tab.
  // `c` is read when the button is pressed.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { if (runs > 0) start("sim"); }, [runs]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { if (epRuns > 0) start("ep"); }, [epRuns]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { if (findRuns > 0) start("rotation"); }, [findRuns]);
  useEffect(() => {
    if (found) localStorage.setItem(FOUND_KEY, JSON.stringify(found)); else localStorage.removeItem(FOUND_KEY);
  }, [found]);
  const stale = sim !== undefined && simulated !== JSON.stringify(c);

  /** Time the first fight first runs dry: mana below the cheapest shot. */
  const manaOut = useMemo(() => (sim && sim.stats.mana > 0 ? sim.mana.find((p) => p.mana < 250)?.time : undefined), [sim]);

  return (
    <>
      <Header tone={tone} setTone={setTone} character={c} />
      <main className="wrap">
        <div className="studio">
          <CharacterCard c={c} cls={cls} stats={stats} manaOut={stale ? undefined : manaOut} simulated={sim !== undefined && !stale} setC={setC}
            openTalents={() => setTab("talents")} openSheet={() => setDialog("sheet")} />
          <div className="desk">
            {error && <p className="alert" role="alert">{error}</p>}
            <Encounter c={c} cls={cls} sim={sim} stale={stale} status={status} progress={progress} setC={setC}
              rerun={() => setRuns((x) => x + 1)} openAssumptions={() => setDialog("assumptions")} />
            <div className="tabs" role="tablist" aria-label="Simulation views">
              {TABS.map(([id, name]) => (
                <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? "active" : ""} onClick={() => setTab(id)}>{name}</button>
              ))}
            </div>
            <div className="tabpage" role="tabpanel">
              {tab === "overview" && <Overview data={data} sim={sim} buffs={buffs} manaOut={manaOut} openRotation={() => setTab("rotation")} />}
              {tab === "casts" && <Casts data={data} sim={sim} c={c} />}
              {tab === "equipment" && <Equipment c={c} cls={cls} stats={stats} db={db} weights={weights} error={gearError} update={update} />}
              {tab === "talents" && data.talents && <TalentPanel tree={data.talents} data={data} level={c.level} build={c.talents ?? {}} defaultBuild={cls.talents}
                onChange={(b) => setC((old) => addTalentAbilities({ ...old, talents: b }, data, old.talents))} />}
              {tab === "fight" && <Fight c={c} cls={cls} sim={sim} update={update} />}
              {tab === "rotation" && <Rotation c={c} data={data} update={update} status={status} progress={progress}
                found={found} setFound={setFound} find={() => setFindRuns((n) => n + 1)} />}
              {tab === "weights" && <Weights weights={weights} status={status} progress={progress} stale={weights !== undefined && weighed !== JSON.stringify(c)}
                calculate={() => setEpRuns((x) => x + 1)} />}
            </div>
          </div>
        </div>
        <footer>
          <span>Saved in this browser</span>
          <button type="button" className="linkish" onClick={() => setDialog("assumptions")}>
            Model assumptions{sim ? ` · ${sim.gaps.filter((g) => g.status !== "verified").length} values not verified` : ""}
          </button>
        </footer>
      </main>
      <Modal open={dialog === "sheet"} title="Character details" onClose={() => setDialog(undefined)}>
        {stats && <CharacterSheet s={stats} race={cls.races.find((r) => r.id === c.race)?.status} />}
      </Modal>
      <Modal open={dialog === "assumptions"} title="Model assumptions" onClose={() => setDialog(undefined)}>
        <Assumptions c={c} cls={cls} gaps={sim?.gaps ?? []} data={data} />
      </Modal>
    </>
  );
}
