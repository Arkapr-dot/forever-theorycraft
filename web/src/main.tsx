import { StrictMode, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { bossGaps, findBoss, phaseTimes, raids, withBoss } from "./bosses";
import { CUSTOM, classById, classes, fightFields, newCharacter, type ClassInfo } from "./classes";
import { runLatest, type Character, type ClassData, type Gap, type SimResult, type WeightsResult } from "./engine";
import { TalentPanel, TalentSummary } from "./TalentPanel";
import "./style.css";

const STORAGE_KEY = "forever-theorycraft:character";
const label = (s: string) => s.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

function loadCharacter(): Character {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    // Older saves had gear and sheet stats; keep only class, race, level, rotation and fight.
    if (saved) {
      const old = JSON.parse(saved) as Partial<Character>;
      return newCharacter(classById(old.class), old.race, old.level ?? 60, old);
    }
  } catch { /* ignore a corrupt save */ }
  return newCharacter(classById(undefined));
}

function App() {
  const [c, setC] = useState<Character>(loadCharacter);
  const [sim, setSim] = useState<SimResult>();
  const [weights, setWeights] = useState<WeightsResult>();
  const [error, setError] = useState<string>();
  const [showGaps, setShowGaps] = useState(false);
  const [dragFrom, setDragFrom] = useState<number>();
  const [runs, setRuns] = useState(0);
  const [status, setStatus] = useState<{ running: boolean; ms?: number }>({ running: true });
  /** Share of the current job done and when it started; shown only for jobs longer than a blink. */
  const [progress, setProgress] = useState<{ fraction: number; started: number }>();
  const cls: ClassInfo = classById(c.class);
  const data = cls.data as ClassData;
  const abilities = Object.keys(data.abilities);
  /** An ability granted by a talent the build lacks: the engine skips it. */
  const needsTalent = (a: string) => {
    const t = data.abilities[a]?.value.talent;
    return typeof t === "string" && !(c.talents?.[t] ?? 0);
  };

  const update = (fn: (c: Character) => void) => setC((old) => { const n = structuredClone(old); fn(n); return n; });

  // The engine runs in a background worker; only the newest character is simulated.
  useEffect(() => {
    setStatus((s) => ({ ...s, running: true }));
    const t = setTimeout(() => {
      const started = performance.now();
      setProgress(undefined);
      runLatest({
        data, character: c,
        onProgress: (fraction) => setProgress({ fraction, started }),
        onSim: (s) => { setSim(s); setError(undefined); localStorage.setItem(STORAGE_KEY, JSON.stringify(c)); },
        onWeights: (w) => { setWeights(w); setStatus({ running: false, ms: performance.now() - started }); },
        onError: (e) => { setError(String(e).replace(/^Error: /, "")); setStatus({ running: false }); },
      });
    }, 60);
    return () => clearTimeout(t);
  }, [c, runs]);

  const manaOut = useMemo(() => sim?.mana.find((p) => p.mana < 250)?.time, [sim]);
  const gaps = sim?.gaps ?? [];
  const toCheck = gaps.filter((g) => g.status === "placeholder" || g.status === "conflict").length;

  const move = (from: number, to: number) => update((n) => {
    if (to < 0 || to >= n.rotation.length) return;
    const [x] = n.rotation.splice(from, 1);
    n.rotation.splice(to, 0, x);
  });

  return (
    <div className="page">
      <header className="top">
        <div>
          <h1>Forever Theorycraft</h1>
          <p>{cls.subtitle ?? `${cls.name} DPS simulator for WoW Forever`}</p>
        </div>
        <a href="https://github.com/Arkapr-dot/forever-theorycraft">GitHub</a>
      </header>

      <div className="layout">
        <aside className="panel inputs">
          <label className="classpick">
            <span>Class</span>
            <select value={cls.id} onChange={(e) => setC((old) => newCharacter(classById(e.target.value), old.race, old.level, old))}>
              {classes.map((k) => (
                <option key={k.id} value={k.id} disabled={!k.ready}>{k.name}{k.ready ? "" : " (coming soon)"}</option>
              ))}
            </select>
          </label>
          <label className="classpick">
            <span>Race</span>
            <select value={c.race ?? ""} onChange={(e) => setC((old) => newCharacter(cls, e.target.value, old.level, old))}>
              {cls.races.map((r) => (
                <option key={r.id} value={r.id} disabled={r.status === "missing"} title={r.note}>
                  {r.name}{r.status === "missing" ? " (no data yet)" : r.status === "placeholder" ? " (estimated)" : ""}
                </option>
              ))}
            </select>
          </label>
          <label className="classpick">
            <span>Level</span>
            <span className="levelpick">
              <input type="range" min={1} max={60} value={c.level} aria-label="Level slider"
                onChange={(e) => setC((old) => newCharacter(cls, old.race, Number(e.target.value), old))} />
              <input type="number" min={1} max={60} value={c.level} aria-label="Level"
                onChange={(e) => setC((old) => newCharacter(cls, old.race, Number(e.target.value) || 1, old))} />
            </span>
          </label>
          <div className="runbar">
            <button type="button" className="run" onClick={() => setRuns((x) => x + 1)} disabled={status.running}>
              {status.running ? "Simulating…" : "Simulate again"}
            </button>
            {status.running && progress && performance.now() - progress.started > 250 && <SimProgress {...progress} />}
            <small className="muted">{status.ms !== undefined && !status.running
              ? `${c.fight.iterations} fights in ${(status.ms / 1000).toFixed(2)} s · reruns on every change`
              : "reruns on every change"}</small>
          </div>
          {sim && <CharacterSheet s={sim.stats} race={cls.races.find((r) => r.id === c.race)?.status} />}

          {data.talents && <TalentSummary tree={data.talents} data={data} level={c.level} build={c.talents ?? {}} defaultBuild={cls.talents}
            onChange={(b) => setC((old) => newCharacter(cls, old.race, old.level, { ...old, talents: b }))} />}

          <Benchmark c={c} cls={cls} setC={setC} />

          {[{ title: c.boss === CUSTOM ? "Target" : "Simulation", fields: c.boss === CUSTOM ? fightFields : fightFields.slice(3) }].map((s) => (
            <details key={s.title}>
              <summary>{s.title}</summary>
              <div className="fields">
                {s.fields.map((fd) => (
                  <label key={fd.name}>
                    <span>{fd.name}{fd.hint && <small> {fd.hint}</small>}</span>
                    <input type="number" inputMode="decimal" step={fd.step ?? 1} value={fd.get(c)}
                      onChange={(e) => update((n) => fd.set(n, Number(e.target.value) || 0))} />
                  </label>
                ))}
              </div>
            </details>
          ))}

          <details open>
            <summary>Rotation <small>first usable ability wins</small></summary>
            <ul className="rotation">
              {c.rotation.map((a, i) => (
                <li key={a} draggable title={String(data.abilities[a]?.note ?? "")}
                  onDragStart={() => setDragFrom(i)} onDragOver={(e) => e.preventDefault()}
                  onDrop={() => { if (dragFrom !== undefined) move(dragFrom, i); setDragFrom(undefined); }}>
                  <span className="grip" aria-hidden>⋮⋮</span>
                  <span className="rank">{i + 1}</span>
                  <span className="abname">{label(a)}{needsTalent(a) && <small className="muted"> · needs talent</small>}</span>
                  <button type="button" aria-label={`Move ${label(a)} up`} disabled={i === 0} onClick={() => move(i, i - 1)}>↑</button>
                  <button type="button" aria-label={`Move ${label(a)} down`} disabled={i === c.rotation.length - 1} onClick={() => move(i, i + 1)}>↓</button>
                  <button type="button" aria-label={`Remove ${label(a)}`} onClick={() => update((n) => { n.rotation.splice(i, 1); })}>✕</button>
                </li>
              ))}
            </ul>
            <div className="adds">
              {abilities.filter((a) => !c.rotation.includes(a)).map((a) => (
                <button type="button" key={a} onClick={() => update((n) => { n.rotation.push(a); })}>+ {label(a)}</button>
              ))}
            </div>
          </details>
        </aside>

        <main className="results">
          {error && <p className="error" role="alert">⚠ {error}</p>}
          {!sim && !error && <p className="muted">Running the simulation…</p>}
          {sim && (
            <>
              <section className="panel hero">
                <div className="dps"><span className="big">{sim.dps_mean.toFixed(1)}</span><span className="unit">DPS</span></div>
                <p className="muted">± {sim.dps_std_dev.toFixed(1)} between fights · average of {sim.iterations} fights of {sim.duration_seconds} s{findBoss(c.boss) ? ` against ${findBoss(c.boss)!.boss.name}` : ""}{sim.uptime_percent < 99.95 ? ` · ${sim.uptime_percent.toFixed(0)}% damage uptime` : ""} · <span title="Actions per minute: abilities used from the rotation, not Auto Shot">{sim.apm.toFixed(1)} APM</span></p>
                <div className="chips">
                  <Chip k="Attack power" v={sim.stats.attack_power.toFixed(0)} />
                  <Chip k="Crit" v={`${sim.stats.crit_percent.toFixed(2)}%`} />
                  <Chip k="Miss" v={`${sim.stats.miss_percent.toFixed(2)}% (cap ${sim.stats.hit_cap_percent.toFixed(1)}% hit)`} />
                  <Chip k={label(data.auto_attack.name)} v={`${sim.stats.attack_interval.toFixed(2)} s`} />
                </div>
                {manaOut !== undefined && <p className="note">⚠ Out of mana after about {manaOut.toFixed(0)} s. Remove expensive shots or add mana regeneration.</p>}
                <button type="button" className={`gaps ${gaps.length ? "" : "ok"}`} onClick={() => setShowGaps((x) => !x)} aria-expanded={showGaps}>
                  {gaps.length ? `⚠ ${toCheck} values to check in game · ${gaps.length - toCheck} from public sources` : "✓ All values verified"}
                </button>
                {showGaps && <Placeholders gaps={gaps} data={data} />}
              </section>

              <section className="panel">
                <h2>Damage by source</h2>
                <table>
                  <thead><tr><th>Source</th><th>DPS</th><th className="barcol">Share</th><th className="hide-s">Casts</th><th className="hide-s">Crits</th><th className="hide-s">Misses</th></tr></thead>
                  <tbody>
                    {sim.sources.map((s) => (
                      <tr key={s.name}>
                        <td>{label(s.name)}</td><td>{s.dps.toFixed(1)}</td>
                        <td className="barcol"><Bar value={s.share_percent} max={100} text={`${s.share_percent.toFixed(1)}%`} title={`${label(s.name)}: ${s.share_percent.toFixed(1)}% of damage`} /></td>
                        <td className="hide-s">{s.casts.toFixed(1)}</td><td className="hide-s">{s.crits.toFixed(1)}</td><td className="hide-s">{s.misses.toFixed(1)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </section>

              <section className="panel">
                <h2>Mana, first fight</h2>
                <Sparkline points={sim.mana.map((p) => [p.time, p.mana])} />
                {c.fight.uptime && c.fight.uptime.length > 0 && <PhaseStrip c={c} />}
              </section>
            </>
          )}

          {weights && (
            <section className="panel">
              <h2>What is a stat worth?</h2>
              <p className="muted">DPS gained per point, compared with 1 agility. The ± is the 95% interval of the simulation noise.</p>
              <table>
                <thead><tr><th>Stat</th><th>DPS per point</th><th className="barcol">Worth in agility</th></tr></thead>
                <tbody>
                  {weights.weights.map((x) => (
                    <tr key={x.stat}>
                      <td>{label(x.stat)}</td>
                      <td>{x.dps_per_point.toFixed(3)} <small>± {x.ci95.toFixed(3)}</small></td>
                      <td className="barcol"><Bar value={x.relative_to_agility} max={Math.max(...weights.weights.map((w) => w.relative_to_agility), 1)} text={x.relative_to_agility.toFixed(2)} title={`1 ${label(x.stat)} ≈ ${x.relative_to_agility.toFixed(2)} agility`} /></td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <button type="button" className="link" onClick={() => download(weights)}>Download CSV</button>
            </section>
          )}
        </main>
      </div>
      {data.talents && <TalentPanel tree={data.talents} data={data} level={c.level} build={c.talents ?? {}} defaultBuild={cls.talents}
        onChange={(b) => update((n) => { n.talents = b; })} />}
      <footer className="muted">Every number comes from <code>data/{cls.id}/class.json</code> and is marked verified, sourced, conflict or placeholder. Results are estimates until every value is checked in WoW Forever.</footer>
    </div>
  );
}

function Benchmark({ c, cls, setC }: { c: Character; cls: ClassInfo; setC: (f: (old: Character) => Character) => void }) {
  const current = findBoss(c.boss);
  const [raidId, setRaidId] = useState(current?.raid.id ?? CUSTOM);
  const raid = raids.find((r) => r.id === raidId);
  const pick = (boss: string) => setC((old) => (boss === CUSTOM ? { ...old, boss: CUSTOM, fight: { ...old.fight, uptime: [] } } : withBoss(old, boss, cls.family)));
  const b = current?.boss;
  const gaps = b ? bossGaps(b, cls.family) : [];
  return (
    <details open>
      <summary>Benchmark <small>raid boss</small></summary>
      <label className="classpick">
        <span>Raid</span>
        <select value={raidId} onChange={(e) => {
          const id = e.target.value; setRaidId(id);
          const first = raids.find((r) => r.id === id)?.bosses.find((x) => x.ready);
          pick(first ? first.id : CUSTOM);
        }}>
          {raids.map((r) => {
            const ready = r.bosses.some((x) => x.ready);
            return <option key={r.id} value={r.id} disabled={!ready}>{r.name} ({r.players}){ready ? "" : " (coming soon)"}</option>;
          })}
          <option value={CUSTOM}>Custom target</option>
        </select>
      </label>
      {raid && (
        <label className="classpick">
          <span>Boss</span>
          <select value={c.boss} onChange={(e) => pick(e.target.value)}>
            {raid.bosses.map((x, i) => <option key={x.id} value={x.id} disabled={!x.ready}>{i + 1}. {x.name}{x.ready ? "" : " (coming soon)"}</option>)}
          </select>
        </label>
      )}
      {b?.ready && (
        <>
          <p className="muted small">Level +{b.level_diff!.value} · armor {b.armor!.value} · kill time {b.kill_seconds!.value} s (typical full raid) · enrage {b.enrage_seconds?.value} s</p>
          {gaps.length > 0 && (
            <details className="bossgaps">
              <summary className="small">⚠ {gaps.filter((g) => g.status === "placeholder").length} model guesses · {gaps.filter((g) => g.status !== "placeholder").length} from sources</summary>
              <ul className="small">{gaps.map((g) => <li key={g.name}><b>{g.name}</b> ({g.status}) {g.note}</li>)}</ul>
            </details>
          )}
        </>
      )}
    </details>
  );
}

function PhaseStrip({ c }: { c: Character }) {
  const b = findBoss(c.boss)?.boss;
  const end = c.fight.duration_seconds;
  let start = 0;
  const parts = (c.fight.uptime ?? []).map((w) => { const p = { from: start, to: Math.min(w.until_seconds, end), f: w.damage_factor }; start = p.to; return p; }).filter((p) => p.to > p.from);
  const [ground, air] = b?.phase_seconds ? phaseTimes(b) : [0, 0];
  return (
    <div className="phasestrip" aria-label="Damage uptime over the fight">
      <div className="bar">{parts.map((p, i) => <span key={i} style={{ width: `${(100 * (p.to - p.from)) / end}%`, opacity: 0.15 + 0.85 * p.f }} title={`${p.from.toFixed(0)}-${p.to.toFixed(0)} s: ${(100 * p.f).toFixed(0)}% damage`} />)}</div>
      <div className="muted small">Damage uptime{b?.phase_seconds ? `: ground until ${ground.toFixed(0)} s, air until ${air.toFixed(0)} s, then ground` : ""}</div>
    </div>
  );
}

function CharacterSheet({ s, race }: { s: SimResult["stats"]; race?: string }) {
  const rows: [string, string][] = [
    ["Strength", s.strength.toFixed(0)], ["Agility", s.agility.toFixed(0)], ["Stamina", s.stamina.toFixed(0)],
    ["Intellect", s.intellect.toFixed(0)], ["Spirit", s.spirit.toFixed(0)],
    ["Health", s.health.toFixed(0)], ["Mana", s.mana.toFixed(0)],
  ];
  return (
    <details open className="sheet">
      <summary>Character <small>no gear{race === "placeholder" ? " · estimated base stats" : ""}</small></summary>
      <dl>
        {rows.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}
      </dl>
      <p className="muted small">Weapon (stand-in until items exist): {s.weapon.min_damage.toFixed(0)}–{s.weapon.max_damage.toFixed(0)} damage, {s.weapon.speed.toFixed(1)} s{s.ammo_dps > 0 ? `, ammo ${s.ammo_dps.toFixed(1)} DPS` : ""}</p>
    </details>
  );
}

function Chip({ k, v }: { k: string; v: string }) {
  return <div className="chip"><span>{k}</span><b>{v}</b></div>;
}

function download(w: WeightsResult) {
  const rows = ["stat,step,dps_per_point,ci95,relative_to_agility",
    ...w.weights.map((x) => [x.stat, x.step, x.dps_per_point, x.ci95, x.relative_to_agility].join(","))];
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([rows.join("\n") + "\n"], { type: "text/csv" }));
  a.download = "stat-weights.csv";
  a.click();
}

/** Progress of a long simulation job, with the time left estimated from the pace so far. */
function SimProgress({ fraction, started }: { fraction: number; started: number }) {
  const elapsed = (performance.now() - started) / 1000;
  const left = fraction > 0.05 ? (elapsed / fraction) * (1 - fraction) : undefined;
  return (
    <div className="progress" role="progressbar" aria-label="Simulation progress" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fraction * 100)}>
      <div className="track"><div className="fill" style={{ width: `${(fraction * 100).toFixed(1)}%` }} /></div>
      <small className="muted">{Math.round(fraction * 100)}%{left !== undefined ? ` · ${left < 1 ? "<1" : left.toFixed(0)} s left` : ""}</small>
    </div>
  );
}

const groups: { status: Gap["status"]; title: string }[] = [
  { status: "conflict", title: "Sources disagree: check in game" },
  { status: "placeholder", title: "No source found: check in game" },
  { status: "sourced", title: "From a public source, not yet checked in game" },
];

function Placeholders({ gaps, data }: { gaps: Gap[]; data: ClassData }) {
  const info = (g: Gap) => (g.name.startsWith("ability:") ? data.abilities[g.name.slice(8)] : data.values[g.name]);
  return (
    <div className="gaplist">
      {groups.map(({ status, title }) => {
        const list = gaps.filter((g) => g.status === status);
        return list.length === 0 ? null : (
          <section key={status}>
            <h3>{title}</h3>
            <ul>
              {list.map((g) => (
                <li key={g.name}><b>{label(g.name.replace("ability:", ""))}</b> {info(g)?.note}{g.source && <small> ({g.source})</small>}</li>
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

function Bar({ value, max, text, title }: { value: number; max: number; text: string; title: string }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, (100 * value) / max)) : 0;
  return (
    <div className="bar" title={title}>
      <div className="track"><div className="fill" style={{ width: `${pct}%` }} /></div>
      <span>{text}</span>
    </div>
  );
}

function Sparkline({ points }: { points: [number, number][] }) {
  const [hover, setHover] = useState<number>();
  const w = 560, h = 90, pad = 4;
  const { path, x, y } = useMemo(() => {
    const maxT = Math.max(...points.map((p) => p[0]), 1);
    const maxM = Math.max(...points.map((p) => p[1]), 1);
    const x = (t: number) => pad + (t / maxT) * (w - 2 * pad);
    const y = (m: number) => h - pad - (m / maxM) * (h - 2 * pad);
    return { path: points.map(([t, m], i) => `${i ? "L" : "M"}${x(t).toFixed(1)},${y(m).toFixed(1)}`).join(""), x, y };
  }, [points]);
  if (points.length < 2) return null;
  const p = hover !== undefined ? points[hover] : undefined;
  return (
    <div className="spark">
      <svg viewBox={`0 0 ${w} ${h}`} role="img" aria-label="Mana over the first fight"
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          const t = ((e.clientX - r.left) / r.width) * w;
          let best = 0;
          points.forEach((q, i) => { if (Math.abs(x(q[0]) - t) < Math.abs(x(points[best][0]) - t)) best = i; });
          setHover(best);
        }}
        onMouseLeave={() => setHover(undefined)}>
        <line x1={pad} x2={w - pad} y1={h - pad} y2={h - pad} className="axis" />
        <path d={path} className="line" />
        {p && <><line x1={x(p[0])} x2={x(p[0])} y1={pad} y2={h - pad} className="cross" /><circle cx={x(p[0])} cy={y(p[1])} r={4} className="dot" /></>}
      </svg>
      <div className="muted">{p ? `${p[0].toFixed(0)} s: ${p[1].toFixed(0)} mana` : `Start ${points[0][1].toFixed(0)} · end ${points[points.length - 1][1].toFixed(0)} mana`}</div>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
