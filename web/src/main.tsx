import { StrictMode, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import hunterJson from "../../data/hunter.json";
import { call, type Character, type Gap, type HunterData, type SimResult, type WeightsResult } from "./engine";
import { presets } from "./presets";
import "./style.css";

const data = hunterJson as unknown as HunterData;
const STORAGE_KEY = "forever-theorycraft:character";
const label = (s: string) => s.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

function loadCharacter(): Character {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    // Fill fields added since the save was made; drop fields the engine no longer knows.
    if (saved) {
      const base = structuredClone(presets[0].character);
      const old = JSON.parse(saved) as Partial<Character>;
      const known = Object.fromEntries(Object.entries(old).filter(([k]) => k in base));
      return { ...base, ...known, weapon: { ...base.weapon, ...old.weapon }, fight: { ...base.fight, ...old.fight } };
    }
  } catch { /* ignore a corrupt save */ }
  return structuredClone(presets[0].character);
}

type Field = { name: string; hint?: string; get: (c: Character) => number; set: (c: Character, v: number) => void; step?: number };
const f = (name: string, get: Field["get"], set: Field["set"], hint?: string, step?: number): Field => ({ name, get, set, hint, step });

const sections: { title: string; open?: boolean; fields: Field[] }[] = [
  { title: "Stats", open: true, fields: [
    f("Level", (c) => c.level, (c, v) => (c.level = v)),
    f("Agility", (c) => c.agility, (c, v) => (c.agility = v), "sheet total"),
    f("Attack power", (c) => c.gear_ranged_attack_power, (c, v) => (c.gear_ranged_attack_power = v), "from gear"),
    f("Crit", (c) => c.gear_crit_percent, (c, v) => (c.gear_crit_percent = v), "% from gear", 0.1),
    f("Hit", (c) => c.gear_hit_percent, (c, v) => (c.gear_hit_percent = v), "% from gear", 0.1),
    f("Weapon skill", (c) => c.weapon_skill, (c, v) => (c.weapon_skill = v), "300 at level 60"),
    f("Mana", (c) => c.mana, (c, v) => (c.mana = v)),
    f("Mana per 5 s", (c) => c.mp5, (c, v) => (c.mp5 = v)),
  ] },
  { title: "Weapon & ammo", fields: [
    f("Min damage", (c) => c.weapon.min_damage, (c, v) => (c.weapon.min_damage = v)),
    f("Max damage", (c) => c.weapon.max_damage, (c, v) => (c.weapon.max_damage = v)),
    f("Speed", (c) => c.weapon.speed, (c, v) => (c.weapon.speed = v), "seconds", 0.1),
    f("Ammo DPS", (c) => c.ammo_dps, (c, v) => (c.ammo_dps = v), undefined, 0.1),
    f("Quiver haste", (c) => c.quiver_haste_percent, (c, v) => (c.quiver_haste_percent = v), "%"),
  ] },
  { title: "Fight", fields: [
    f("Target levels above you", (c) => c.target_level_diff, (c, v) => (c.target_level_diff = Math.max(0, Math.min(3, Math.round(v)))), "0 to 3"),
    f("Target armor", (c) => c.fight.target_armor, (c, v) => (c.fight.target_armor = v)),
    f("Duration", (c) => c.fight.duration_seconds, (c, v) => (c.fight.duration_seconds = v), "seconds"),
    f("Fights to average", (c) => c.fight.iterations, (c, v) => (c.fight.iterations = Math.max(1, Math.round(v)))),
    f("Random seed", (c) => c.fight.seed, (c, v) => (c.fight.seed = Math.round(v))),
  ] },
];

function App() {
  const [c, setC] = useState<Character>(loadCharacter);
  const [sim, setSim] = useState<SimResult>();
  const [weights, setWeights] = useState<WeightsResult>();
  const [error, setError] = useState<string>();
  const [showGaps, setShowGaps] = useState(false);
  const [dragFrom, setDragFrom] = useState<number>();
  const [runs, setRuns] = useState(0);
  const [status, setStatus] = useState<{ running: boolean; ms?: number }>({ running: true });
  const abilities = Object.keys(data.abilities);

  const update = (fn: (c: Character) => void) => setC((old) => { const n = structuredClone(old); fn(n); return n; });

  // The engine takes about 10 ms, so results follow every edit.
  useEffect(() => {
    let cancelled = false;
    setStatus((s) => ({ ...s, running: true }));
    const t = setTimeout(async () => {
      const started = performance.now();
      try {
        const [s, w] = await Promise.all([call<SimResult>("sim", data, c), call<WeightsResult>("weights", data, c)]);
        if (cancelled) return;
        setSim(s); setWeights(w); setError(undefined);
        setStatus({ running: false, ms: performance.now() - started });
        localStorage.setItem(STORAGE_KEY, JSON.stringify(c));
      } catch (e) {
        if (!cancelled) { setError(String(e).replace(/^Error: /, "")); setStatus({ running: false }); }
      }
    }, 120);
    return () => { cancelled = true; clearTimeout(t); };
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
          <p>Lone Wolf hunter DPS simulator for WoW Forever</p>
        </div>
        <a href="https://github.com/Arkapr-dot/forever-theorycraft">GitHub</a>
      </header>

      <div className="layout">
        <aside className="panel inputs">
          <div className="presets" role="group" aria-label="Presets">
            {presets.map((p) => (
              <button key={p.label} type="button" onClick={() => setC(structuredClone(p.character))}>{p.label}</button>
            ))}
          </div>
          <div className="runbar">
            <button type="button" className="run" onClick={() => setRuns((x) => x + 1)} disabled={status.running}>
              {status.running ? "Simulating…" : "Simulate again"}
            </button>
            <small className="muted">{status.ms !== undefined && !status.running
              ? `${c.fight.iterations} fights in ${(status.ms / 1000).toFixed(2)} s · reruns on every change`
              : "reruns on every change"}</small>
          </div>
          <input className="name" aria-label="Character name" value={c.name} onChange={(e) => update((n) => (n.name = e.target.value))} />

          {sections.map((s) => (
            <details key={s.title} open={s.open}>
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
                  <span className="abname">{label(a)}</span>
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
                <p className="muted">± {sim.dps_std_dev.toFixed(1)} between fights · average of {sim.iterations} fights of {sim.duration_seconds} s</p>
                <div className="chips">
                  <Chip k="Attack power" v={sim.stats.ranged_attack_power.toFixed(0)} />
                  <Chip k="Crit" v={`${sim.stats.crit_percent.toFixed(2)}%`} />
                  <Chip k="Miss" v={`${sim.stats.miss_percent.toFixed(2)}% (cap ${sim.stats.hit_cap_percent.toFixed(1)}% hit)`} />
                  <Chip k="Auto Shot" v={`${sim.stats.attack_interval.toFixed(2)} s`} />
                </div>
                {manaOut !== undefined && <p className="note">⚠ Out of mana after about {manaOut.toFixed(0)} s. Remove expensive shots or add mana regeneration.</p>}
                <button type="button" className={`gaps ${gaps.length ? "" : "ok"}`} onClick={() => setShowGaps((x) => !x)} aria-expanded={showGaps}>
                  {gaps.length ? `⚠ ${toCheck} values to check in game · ${gaps.length - toCheck} from public sources` : "✓ All values verified"}
                </button>
                {showGaps && <Placeholders gaps={gaps} />}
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
      <footer className="muted">Every number comes from <code>data/hunter.json</code> and is marked verified, sourced, conflict or placeholder. Results are estimates until every value is checked in WoW Forever.</footer>
    </div>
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

const groups: { status: Gap["status"]; title: string }[] = [
  { status: "conflict", title: "Sources disagree: check in game" },
  { status: "placeholder", title: "No source found: check in game" },
  { status: "sourced", title: "From a public source, not yet checked in game" },
];

function Placeholders({ gaps }: { gaps: Gap[] }) {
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
