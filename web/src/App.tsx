// The app: the simulator page (character card on the left, the encounter and its tabs on
// the right) and the Characters page. The open character saves itself on every change.
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { cancelEngine, isNative } from "./backend";
import { CharacterCard } from "./CharacterCard";
import { Characters } from "./Characters";
import { add, foundKey, newId, loadRuns, loadStore, pushRun, runKey, type Runs, openEntry, saveStore, withEntry, type Store } from "./characters";
import { addTalentAbilities, classById, classes, type ClassInfo } from "./classes";
import { Assumptions, CharacterSheet, NewCharacter } from "./Dialogs";
import { Encounter, hasDowntime, roleDps, seconds, type Basis } from "./Encounter";
import { call, runLatest, type Character, type ClassData, type BuffValues, type SimResult, type Stats, type WeightsResult, type RotationResult } from "./engine";
import { Header } from "./Header";
import type { IdeaResult } from "./ideas";
import { Equipment } from "./tabs/Equipment";
import { Ideas, type IdeaRequest } from "./tabs/Ideas";
import { hasGear, LEFT_SLOTS, loadItems, RIGHT_SLOTS, sampleGear, subset, type ItemDb } from "./items";
import { Fight } from "./tabs/Fight";
import { Overview } from "./tabs/Overview";
import { Casts } from "./tabs/Casts";
import { Rotation } from "./tabs/Rotation";
import { Weights } from "./tabs/Weights";
import { TalentPanel } from "./TalentPanel";
import { Modal } from "./ui";

const TONE_KEY = "forever-theorycraft:tone";
const BASIS_KEY = "forever-theorycraft:dps-basis";

export type Tone = "night" | "day";
/** The worker: running, and which job; `ms` is the time of the last simulation, `epMs` of the last EP run. */
export type Status = { running: boolean; ms?: number; epMs?: number; kind?: "sim" | "ep" | "rotation" | "idea" };
/** A rotation search result, the setup it was found for, and whether it was applied. */
export type Found = { result: RotationResult; setup: string; applied: boolean };
/** The same for an idea search; kept until another character opens. */
export type FoundIdea = { result: IdeaResult; setup: string; applied: boolean };
/** Everything the best rotation depends on: the character without its rotation. */
export const setupOf = (c: Character) => {
  const { rotation: _r, rotation_conditions: _k, min_combo_points: _m, name: _n, ...rest } = c;
  return JSON.stringify(rest);
};
function loadFound(id: string): Found | undefined {
  try {
    const f = JSON.parse(localStorage.getItem(foundKey(id)) ?? "null") as Found | null;
    return f?.result?.rotation ? f : undefined;
  } catch { return undefined; }
}
export type Progress = { fraction: number; started: number };

const TABS = [
  ["overview", "Overview"], ["casts", "Casts"], ["equipment", "Equipment"], ["talents", "Talents"],
  ["fight", "Fight"], ["rotation", "Rotation"], ["ideas", "Ideas"], ["weights", "EP"],
] as const;
export type Tab = (typeof TABS)[number][0];
export type Page = "simulator" | "characters";

function loadTone(): Tone {
  const saved = localStorage.getItem(TONE_KEY);
  if (saved === "day" || saved === "night") return saved;
  return window.matchMedia?.("(prefers-color-scheme: light)").matches ? "day" : "night";
}

export function App() {
  const [store, setStore] = useState<Store>(loadStore);
  const c = openEntry(store).build;
  /** Changes the open character. */
  const setC = (f: (old: Character) => Character) =>
    setStore((s) => withEntry(s, s.open, (e) => ({ ...e, build: f(e.build), updated: Date.now() })));
  /** The open character's id, for results that arrive after a switch. */
  const openId = useRef(store.open);
  const [page, setPage] = useState<Page>("simulator");
  const [sim, setSim] = useState<SimResult>();
  /** The last two runs of the open character, for the DPS change. */
  const [runs2, setRuns2] = useState<Runs>(() => loadRuns(store.open));
  const [weights, setWeights] = useState<WeightsResult>();
  const [buffs, setBuffs] = useState<BuffValues>();
  const [error, setError] = useState<string>();
  const [runs, setRuns] = useState(0);
  const [epRuns, setEpRuns] = useState(0);
  const [findRuns, setFindRuns] = useState(0);
  const [found, setFound] = useState<Found | undefined>(() => loadFound(store.open));
  const [foundIdea, setFoundIdea] = useState<FoundIdea>();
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
  // Which time the big DPS divides by; a view choice, kept out of the build.
  const [basis, setBasis] = useState<Basis>(() => (localStorage.getItem(BASIS_KEY) === "active" ? "active" : "fight"));
  useEffect(() => localStorage.setItem(BASIS_KEY, basis), [basis]);
  const [dialog, setDialog] = useState<"sheet" | "assumptions" | "new">();
  /** The item database, loaded when the character wears gear or the Equipment tab opens. */
  const [db, setDb] = useState<ItemDb>();
  const [gearError, setGearError] = useState<string>();
  const wearing = hasGear(c);
  const cls: ClassInfo = classById(c.class);
  const data = cls.data as ClassData;

  const update = (fn: (c: Character) => void) => setC((old) => { const n = structuredClone(old); fn(n); return n; });

  /** Opens a character on the simulator. */
  const open = (id: string) => { setStore((s) => ({ ...s, open: id })); setPage("simulator"); };
  // Another character: its own search result, and no results from the previous one.
  useEffect(() => {
    if (openId.current === store.open) return;
    openId.current = store.open;
    setFound(loadFound(store.open)); setFoundIdea(undefined);
    setRuns2(loadRuns(store.open));
    setSim(undefined); setWeights(undefined); setBuffs(undefined); setSimulated(undefined); setWeighed(undefined);
    setError(undefined); setProgress(undefined); setStats(undefined);
  }, [store.open]);
  useEffect(() => saveStore(store), [store]);

  useEffect(() => {
    document.documentElement.dataset.tone = tone;
    localStorage.setItem(TONE_KEY, tone);
  }, [tone]);

  useEffect(() => {
    if (!db && (wearing || tab === "equipment")) loadItems().then(setDb, (e) => setGearError(`Items could not be loaded: ${String(e)}`));
  }, [wearing, tab, db]);

  // Keep the card's stats current without simulating.
  useEffect(() => {
    if (wearing && !db) return;
    let live = true;
    call<Stats>("stats", data, c, undefined, wearing && db ? subset(db, c) : undefined).then(
      (s) => { if (live) { setStats(s); setGearError(undefined); } },
      (e) => { if (live && wearing) setGearError(String(e).replace(/^Error: /, "")); });
    return () => { live = false; };
  }, [c, db]);

  // Simulations run only when asked: the Simulate button. The engine runs in a background worker.
  /** Runs a job in the background worker: the fights and buff values, or EP. */
  const start = (kind: "sim" | "ep" | "rotation" | "idea", want?: IdeaRequest) => {
    const started = performance.now();
    const key = JSON.stringify(c);
    const id = store.open;
    const mine = () => openId.current === id;
    setStatus((s) => ({ ...s, running: true, kind }));
    setProgress(undefined);
    const done = () => setStatus((s) => kind === "sim"
      ? { ...s, running: false, ms: performance.now() - started, kind }
      : kind === "ep" ? { ...s, running: false, epMs: performance.now() - started, kind } : { ...s, running: false, kind });
    const items = want?.gear ? loadItems().then((d) => { setDb(d); return d; })
      : wearing ? loadItems().then((d) => subset(d, c)) : Promise.resolve(undefined);
    const idea = want && { idea: want.idea, rule_costs: want.ruleCosts, gear_search: want.gear ? cls.proficiency : undefined };
    void items.then((items) => runLatest({
      kind, data, character: c, items, idea,
      onProgress: (fraction) => setProgress({ fraction, started }),
      onSim: (s) => {
        setStore((st) => withEntry(st, id, (e) => ({ ...e, dps: roleDps(s, c.fight.goal) })));
        const fight = roleDps(s, c.fight.goal);
        const pair = pushRun(id, { key: runKey(id, c), fight, active: hasDowntime(s) ? fight * s.duration_seconds / s.active_seconds : fight, build: c });
        if (mine()) { setRuns2(pair); setSim(s); setError(undefined); setSimulated(key); setBuffs(undefined); }
      },
      onBuffs: (b) => { if (mine()) setBuffs(b); },
      onWeights: (w) => { if (mine()) { setWeights(w); setError(undefined); setWeighed(key); } },
      onRotation: (r) => { if (mine()) { setFound({ result: r, setup: setupOf(c), applied: false }); setError(undefined); } },
      onIdea: (r) => { if (mine()) { setFoundIdea({ result: r, setup: setupOf(c), applied: false }); setError(undefined); } },
      onDone: done,
      onError: (e) => { if (mine() && !String(e).endsWith("cancelled")) setError(String(e).replace(/^Error: /, "")); setStatus((s) => ({ ...s, running: false })); },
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
    const k = foundKey(openId.current);
    if (found) localStorage.setItem(k, JSON.stringify(found)); else localStorage.removeItem(k);
  }, [found]);
  /** Fills the empty slots with the best usable, damage-raising item per slot. */
  const startSample = () => loadItems().then((d) => {
    setDb(d);
    update((n) => { n.gear = sampleGear(d, n, cls, classes, [...LEFT_SLOTS, ...RIGHT_SLOTS.filter((x) => x !== "Ammo")]); });
  }, (e) => setGearError(`Items could not be loaded: ${String(e)}`));
  const hint = wearing ? undefined : (
    <div className="firstrun">
      <ol>
        <li>Pick race, class and level on the left, then spend talent points on the <button type="button" className="linkish" onClick={() => setTab("talents")}>Talents</button> tab.</li>
        <li>Add gear on the <button type="button" className="linkish" onClick={() => setTab("equipment")}>Equipment</button> tab, or start with a sample set.</li>
        <li>Press Simulate to run the fights.</li>
      </ol>
      <button type="button" className="btn" onClick={() => void startSample()}>Start with sample gear</button>
    </div>
  );
  const stale = sim !== undefined && simulated !== JSON.stringify(c);
  /** The character as it was simulated: the result views draw its boss phases, not those of a boss picked since. */
  const ran = useMemo<Character>(() => (simulated ? JSON.parse(simulated) : c), [simulated, c]);

  /** Time the first fight first runs dry: mana below the cheapest shot. */
  const manaOut = useMemo(() => (sim && sim.stats.mana > 0 ? sim.mana.find((p) => p.mana < 250)?.time : undefined), [sim]);

  /** Arrow keys, Home and End move between the tabs. */
  const tabKeys = (e: KeyboardEvent) => {
    const i = TABS.findIndex(([id]) => id === tab);
    const to = e.key === "ArrowRight" ? (i + 1) % TABS.length : e.key === "ArrowLeft" ? (i + TABS.length - 1) % TABS.length : e.key === "Home" ? 0 : e.key === "End" ? TABS.length - 1 : -1;
    if (to < 0) return;
    e.preventDefault();
    setTab(TABS[to][0]);
    document.getElementById(`tab-${TABS[to][0]}`)?.focus();
  };

  return (
    <>
      <Header tone={tone} setTone={setTone} character={c} page={page} setPage={setPage} store={store} open={open} />
      <main className={page === "characters" ? "wrap library" : "wrap"}>
        {page === "characters" ? <Characters store={store} setStore={setStore} open={open} /> : (
        <div className="studio">
          <CharacterCard c={c} cls={cls} stats={stats} db={db} manaOut={stale ? undefined : manaOut} simulated={sim !== undefined && !stale} setC={setC}
            openTalents={() => setTab("talents")} openSheet={() => setDialog("sheet")} manage={() => setPage("characters")}
            saved={store.list.map((e) => ({ id: e.id, name: e.build.name }))} openId={store.open} open={open} create={() => setDialog("new")} />
          <div className="desk">
            {error && <p className="alert" role="alert">{error}</p>}
            <Encounter c={c} ran={ran} cls={cls} sim={sim} stale={stale} status={status} progress={progress} setC={setC} basis={basis} setBasis={setBasis} runs={runs2} restore={(b) => setC(() => structuredClone(b))} hint={hint}
              rerun={() => setRuns((x) => x + 1)} openAssumptions={() => setDialog("assumptions")} />
            <div className="tabs" role="tablist" aria-label="Simulation views" onKeyDown={tabKeys}>
              {TABS.map(([id, name]) => (
                <button key={id} type="button" role="tab" id={`tab-${id}`} aria-controls="tabpanel" aria-selected={tab === id} tabIndex={tab === id ? 0 : -1}
                  className={tab === id ? "active" : ""} title={id === "weights" ? "EP: effective points, what one point of a stat is worth" : undefined} onClick={() => setTab(id)}>{name}</button>
              ))}
            </div>
            <div className="tabpage" role="tabpanel" id="tabpanel" aria-labelledby={`tab-${tab}`}>
              {tab === "overview" && <Overview data={data} sim={sim} goal={c.fight.goal} seconds={sim ? seconds(sim, basis) : 1} gear={stats?.gear} buffs={buffs} manaOut={manaOut} openRotation={() => setTab("rotation")} />}
              {tab === "casts" && <Casts data={data} sim={sim} c={ran} />}
              {tab === "equipment" && <Equipment c={c} cls={cls} stats={stats} db={db} weights={weights} error={gearError} update={update} />}
              {tab === "talents" && data.talents && <TalentPanel tree={data.talents} data={data} level={c.level} build={c.talents ?? {}} defaultBuild={cls.talents}
                onChange={(b) => setC((old) => addTalentAbilities({ ...old, talents: b }, data, old.talents))} />}
              {tab === "fight" && <Fight c={c} cls={cls} sim={sim} update={update} />}
              {tab === "rotation" && <Rotation c={c} data={data} update={update} status={status} progress={progress}
                found={found} setFound={setFound} find={() => setFindRuns((n) => n + 1)} />}
              {tab === "ideas" && <Ideas key={`${store.open}:${c.class}`} c={c} data={data} proficiency={cls.proficiency} db={db} update={update} status={status} progress={progress}
                found={foundIdea} setFound={setFoundIdea} find={(r) => start("idea", r)} cancel={isNative() ? undefined : cancelEngine} />}
              {tab === "weights" && <Weights weights={weights} goal={c.fight.goal} status={status} progress={progress} stale={weights !== undefined && weighed !== JSON.stringify(c)}
                calculate={() => setEpRuns((x) => x + 1)} />}
            </div>
          </div>
        </div>
        )}
        <footer>
          <span>{isNative() ? "Saved in this app" : "Saved in this browser"} · v{__APP_VERSION__}{isNative() ? " desktop" : ""}</span>
          <button type="button" className="linkish" onClick={() => setDialog("assumptions")}>
            Model assumptions{sim ? ` · ${sim.gaps.filter((g) => g.status !== "verified").length} values not verified (estimate)` : ""}
          </button>
        </footer>
      </main>
      <Modal open={dialog === "new"} title="New character" onClose={() => setDialog(undefined)}>
        <NewCharacter onCreate={(b) => { const id = newId(); setStore((s) => add(s, b, id)); open(id); setDialog(undefined); }} />
      </Modal>
      <Modal open={dialog === "sheet"} title="Character details" onClose={() => setDialog(undefined)}>
        {stats && <CharacterSheet s={stats} race={cls.races.find((r) => r.id === c.race)?.status} />}
      </Modal>
      <Modal open={dialog === "assumptions"} title="Model assumptions" onClose={() => setDialog(undefined)}>
        <Assumptions c={c} cls={cls} gaps={sim?.gaps ?? []} data={data} />
      </Modal>
    </>
  );
}
