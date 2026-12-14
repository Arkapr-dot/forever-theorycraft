import { StrictMode, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import hunterJson from "../../data/hunter.json";
import exampleJson from "../../examples/lone-wolf-hunter.json";
import { call, type Character, type HunterData, type SimResult, type WeightsResult } from "./engine";
import "./style.css";

const data = hunterJson as unknown as HunterData;
const label = (s: string) => s.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

type Field = [string, (c: Character) => number, (c: Character, v: number) => void, number?];
const groups: [string, Field[]][] = [
  ["Character", [
    ["Level", (c) => c.level, (c, v) => (c.level = v)],
    ["Agility (sheet total)", (c) => c.agility, (c, v) => (c.agility = v)],
    ["Mana", (c) => c.mana, (c, v) => (c.mana = v)],
    ["Mana per 5 s", (c) => c.mp5, (c, v) => (c.mp5 = v)],
  ]],
  ["Gear bonuses", [
    ["Ranged attack power", (c) => c.gear_ranged_attack_power, (c, v) => (c.gear_ranged_attack_power = v)],
    ["Crit %", (c) => c.gear_crit_percent, (c, v) => (c.gear_crit_percent = v), 0.1],
    ["Hit %", (c) => c.gear_hit_percent, (c, v) => (c.gear_hit_percent = v), 0.1],
  ]],
  ["Weapon", [
    ["Min damage", (c) => c.weapon.min_damage, (c, v) => (c.weapon.min_damage = v)],
    ["Max damage", (c) => c.weapon.max_damage, (c, v) => (c.weapon.max_damage = v)],
    ["Speed (s)", (c) => c.weapon.speed, (c, v) => (c.weapon.speed = v), 0.1],
    ["Ammo DPS", (c) => c.ammo_dps, (c, v) => (c.ammo_dps = v), 0.1],
    ["Quiver haste %", (c) => c.quiver_haste_percent, (c, v) => (c.quiver_haste_percent = v)],
  ]],
  ["Fight", [
    ["Target levels above you (0–3)", (c) => c.target_level_diff, (c, v) => (c.target_level_diff = v)],
    ["Target armor", (c) => c.fight.target_armor, (c, v) => (c.fight.target_armor = v)],
    ["Duration (s)", (c) => c.fight.duration_seconds, (c, v) => (c.fight.duration_seconds = v)],
    ["Fights to average", (c) => c.fight.iterations, (c, v) => (c.fight.iterations = v)],
    ["Seed", (c) => c.fight.seed, (c, v) => (c.fight.seed = v)],
  ]],
];

function App() {
  const [c, setC] = useState<Character>(() => structuredClone(exampleJson as Character));
  const [sim, setSim] = useState<SimResult>();
  const [weights, setWeights] = useState<WeightsResult>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const abilities = Object.keys(data.abilities);

  const update = (f: (c: Character) => void) => setC((old) => { const n = structuredClone(old); f(n); return n; });

  async function run(kind: "sim" | "weights") {
    setBusy(true); setError(undefined);
    try {
      if (kind === "sim") setSim(await call<SimResult>("sim", data, c));
      else setWeights(await call<WeightsResult>("weights", data, c));
    } catch (e) { setError(String(e)); }
    setBusy(false);
  }

  const placeholders = [...new Set([...(sim?.placeholders ?? []), ...(weights?.placeholders ?? [])])];

  return (
    <div className="page">
      <header>
        <h1>Forever Theorycraft</h1>
        <p>Lone Wolf hunter DPS simulator for WoW Forever · engine v0.3 running in your browser</p>
      </header>
      <div className="layout">
        <form onSubmit={(e) => { e.preventDefault(); run("sim"); }}>
          {groups.map(([title, fields]) => (
            <fieldset key={title}>
              <legend>{title}</legend>
              {fields.map(([name, get, set, step]) => (
                <label key={name}>{name}
                  <input type="number" step={step ?? 1} value={get(c)}
                    onChange={(e) => update((n) => set(n, Number(e.target.value)))} />
                </label>
              ))}
            </fieldset>
          ))}
          <fieldset>
            <legend>Rotation (priority order)</legend>
            {c.rotation.map((a, i) => (
              <div className="rot" key={a}>
                <span>{i + 1}. {label(a)}</span>
                <button type="button" aria-label={`Move ${label(a)} up`} disabled={i === 0}
                  onClick={() => update((n) => { [n.rotation[i - 1], n.rotation[i]] = [n.rotation[i], n.rotation[i - 1]]; })}>↑</button>
                <button type="button" aria-label={`Remove ${label(a)}`}
                  onClick={() => update((n) => { n.rotation.splice(i, 1); })}>✕</button>
              </div>
            ))}
            {abilities.filter((a) => !c.rotation.includes(a)).map((a) => (
              <button type="button" className="add" key={a} onClick={() => update((n) => { n.rotation.push(a); })}>+ {label(a)}</button>
            ))}
          </fieldset>
          <div className="actions">
            <button type="submit" disabled={busy}>Simulate</button>
            <button type="button" disabled={busy} onClick={() => run("weights")}>Stat weights</button>
          </div>
        </form>

        <section className="results">
          {error && <p className="error">⚠ {error}</p>}
          {!sim && !weights && !error && <p className="muted">Enter your hunter and press Simulate.</p>}
          {sim && <SimView r={sim} />}
          {weights && <WeightsView w={weights} />}
          {placeholders.length > 0 && <Placeholders names={placeholders} />}
        </section>
      </div>
    </div>
  );
}

function SimView({ r }: { r: SimResult }) {
  return (
    <>
      <div className="hero">
        <span className="big">{r.dps_mean.toFixed(1)}</span> DPS
        <span className="muted"> ± {r.dps_std_dev.toFixed(1)} std dev · {r.iterations} fights of {r.duration_seconds} s</span>
      </div>
      <p className="muted">
        Attack power {r.stats.ranged_attack_power.toFixed(0)} · crit {r.stats.crit_percent.toFixed(2)}% · miss {r.stats.miss_percent.toFixed(2)}% · Auto Shot every {r.stats.attack_interval.toFixed(2)} s
      </p>
      <h2>Damage by source</h2>
      <table>
        <thead><tr><th>Source</th><th>DPS</th><th className="barcol">Share</th><th>Casts</th><th>Crits</th><th>Misses</th></tr></thead>
        <tbody>
          {r.sources.map((s) => (
            <tr key={s.name}>
              <td>{label(s.name)}</td><td>{s.dps.toFixed(1)}</td>
              <td className="barcol"><Bar value={s.share_percent} max={100} text={`${s.share_percent.toFixed(1)}%`} title={`${label(s.name)}: ${s.share_percent.toFixed(1)}% of damage`} /></td>
              <td>{s.casts.toFixed(1)}</td><td>{s.crits.toFixed(1)}</td><td>{s.misses.toFixed(1)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <h2>Mana, first fight</h2>
      <Sparkline points={r.mana.map((p) => [p.time, p.mana])} />
    </>
  );
}

function WeightsView({ w }: { w: WeightsResult }) {
  const max = Math.max(...w.weights.map((x) => x.relative_to_agility), 1);
  return (
    <>
      <h2>Stat weights</h2>
      <p className="muted">Base {w.base_dps.toFixed(1)} DPS · {w.iterations} paired fights per stat · ± is the 95% interval</p>
      <table>
        <thead><tr><th>Stat</th><th>DPS per point</th><th className="barcol">Value vs 1 agility</th></tr></thead>
        <tbody>
          {w.weights.map((x) => (
            <tr key={x.stat}>
              <td>{label(x.stat)}</td>
              <td>{x.dps_per_point.toFixed(3)} ± {x.ci95.toFixed(3)}</td>
              <td className="barcol"><Bar value={x.relative_to_agility} max={max} text={x.relative_to_agility.toFixed(2)} title={`1 ${label(x.stat)} ≈ ${x.relative_to_agility.toFixed(2)} agility`} /></td>
            </tr>
          ))}
        </tbody>
      </table>
      <button type="button" onClick={() => download(w)}>Download CSV</button>
    </>
  );
}

function download(w: WeightsResult) {
  const rows = ["stat,step,dps_per_point,ci95,relative_to_agility",
    ...w.weights.map((x) => [x.stat, x.step, x.dps_per_point, x.ci95, x.relative_to_agility].join(","))];
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([rows.join("\n") + "\n"], { type: "text/csv" }));
  a.download = "stat-weights.csv";
  a.click();
}

function Placeholders({ names }: { names: string[] }) {
  const note = (n: string) =>
    n.startsWith("ability:") ? data.abilities[n.slice(8)]?.note : data.values[n]?.note;
  return (
    <details className="warn" open>
      <summary>⚠ {names.length} placeholder values used: results are estimates until these are measured in WoW Forever</summary>
      <ul>{names.map((n) => <li key={n}><b>{label(n.replace("ability:", ""))}</b> — {note(n)}</li>)}</ul>
    </details>
  );
}

function Bar({ value, max, text, title }: { value: number; max: number; text: string; title: string }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, (100 * value) / max)) : 0;
  return (
    <div className="bar" title={title}>
      <div className="fill" style={{ width: `${pct}%` }} />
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
