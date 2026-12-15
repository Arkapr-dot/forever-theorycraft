// When each ability was used in one sample fight: a lane per ability, and the event list.
import { useMemo, useState } from "react";
import type { Character, ClassData, SimResult } from "../engine";
import { clock, GameIcon, iconOf, label, useWidth } from "../ui";

type Entry = SimResult["log"][number];
type Zoom = "all" | "first" | "last";
const NAME_W = 150;
const MISSES = new Set(["miss", "dodge", "resist", "parry"]);
const secs = (t: number) => `${t.toFixed(2)} s`;

/** What one event says, for the tooltip and the list. */
function describe(e: Entry) {
  if (e.event === "buff") return e.until === undefined ? "applied" : `up until ${secs(e.until)}`;
  return e.damage > 0 ? `${e.event}, ${e.damage.toFixed(0)} damage` : e.event;
}

/** Stretches where the boss can't be hit, or only from range, from the fight's windows. */
function gaps(c: Character, end: number) {
  const out: [number, number, "none" | "ranged"][] = [];
  let from = 0;
  for (const w of c.fight.uptime ?? []) {
    const until = Math.min(w.until_seconds, end);
    // An older window with factor 0 means no access.
    const access = w.damage_factor === 0 ? "none" : (w.access ?? "all");
    if (access !== "all" && until > from) out.push([from, until, access]);
    from = until;
  }
  return out;
}

/** The mark an event leaves on its lane. */
function Mark({ e, x, x2, y, color }: { e: Entry; x: number; x2: number; y: number; color: string }) {
  const tip = <title>{`${clock(e.time)} (${secs(e.time)}) · ${label(e.source)} · ${describe(e)}`}</title>;
  if (e.event === "buff" && e.until !== undefined)
    return <rect x={x} y={y - 4} width={Math.max(2, x2 - x)} height={8} rx={3} fill={color} opacity={0.45}>{tip}</rect>;
  if (e.event === "tick") return <line x1={x} x2={x} y1={y - 5} y2={y + 5} stroke={color} strokeWidth={1.5}>{tip}</line>;
  if (MISSES.has(e.event)) return <circle cx={x} cy={y} r={3.5} fill="none" stroke={color} strokeWidth={1.5}>{tip}</circle>;
  const r = e.event === "crit" ? 5.5 : 3.5;
  return <circle cx={x} cy={y} r={r} fill={color} opacity={e.event === "glance" || e.event === "cast start" ? 0.55 : 1}>{tip}</circle>;
}

export function Casts({ data, sim, c }: { data: ClassData; sim?: SimResult; c: Character }) {
  const [zoom, setZoom] = useState<Zoom>("all");
  const [only, setOnly] = useState("");
  const [hideMinor, setHideMinor] = useState(false);
  const [ref, width] = useWidth<HTMLDivElement>();
  const lanes = useMemo(() => {
    if (!sim) return [];
    const dmg = new Map(sim.sources.map((s) => [s.name, s.damage + s.add_damage]));
    const names = [...new Set(sim.log.map((e) => e.source))];
    return names.sort((a, b) => (dmg.get(b) ?? 0) - (dmg.get(a) ?? 0));
  }, [sim]);
  if (!sim) return <p className="muted pad">No results yet. Press Simulate to see when each ability was used.</p>;
  if (sim.log.length === 0) return <p className="muted pad">This result has no event log. Simulate again.</p>;

  // Auto attacks and procs (weapon procs, and anything not in the rotation) get thin lanes and can be hidden.
  const minor = (s: string) => s === data.auto_attack.name || !c.rotation.includes(s) || data.abilities[s]?.value.weapon_proc !== undefined;
  const end = sim.duration_seconds;
  const [t0, t1] = zoom === "first" ? [0, Math.min(30, end)] : zoom === "last" ? [Math.max(0, end - 30), end] : [0, end];
  const plotW = Math.max(width - NAME_W, zoom === "all" ? 560 : 420);
  const x = (t: number) => ((Math.min(Math.max(t, t0), t1) - t0) / (t1 - t0 || 1)) * plotW;
  const step = [5, 10, 15, 30, 60, 120].find((s) => (t1 - t0) / s <= Math.max(4, plotW / 70)) ?? 120;
  const ticks: number[] = [];
  for (let t = Math.ceil(t0 / step) * step; t <= t1; t += step) ticks.push(t);
  const bands = gaps(c, end);
  const shown = lanes.filter((s) => !(hideMinor && minor(s)));
  const inView = (e: Entry) => (e.until ?? e.time) >= t0 && e.time <= t1;
  const rows = sim.log.filter((e) => inView(e) && (only ? e.source === only : !(hideMinor && minor(e.source))));
  const LIMIT = 800;

  return (
    <div className="casts">
      <div className="sectionhead spread">
        <h2>Ability timeline</h2>
        <small title="The event log of the first simulated fight (the first seed). Damage numbers above are averages of all fights.">One sample fight, not an average</small>
      </div>
      <div className="castbar">
        <div className="seg" role="group" aria-label="Zoom">
          {([["all", "Whole fight"], ["first", "First 30 s"], ["last", "Last 30 s"]] as const).map(([id, name]) => (
            <button key={id} type="button" className={zoom === id ? "chosen" : ""} aria-pressed={zoom === id} onClick={() => setZoom(id)}>{name}</button>
          ))}
        </div>
        <label className="check"><input type="checkbox" checked={hideMinor} onChange={(e) => setHideMinor(e.target.checked)} /> Hide auto attacks and procs</label>
      </div>
      <p className="castlegend muted">
        <span><svg width="12" height="12"><circle cx="6" cy="6" r="3.5" fill="currentColor" /></svg> hit</span>
        <span><svg width="14" height="14"><circle cx="7" cy="7" r="5.5" fill="currentColor" /></svg> crit</span>
        <span><svg width="12" height="12"><circle cx="6" cy="6" r="3.5" fill="none" stroke="currentColor" strokeWidth="1.5" /></svg> miss, dodge or resist</span>
        <span><svg width="8" height="12"><line x1="4" x2="4" y1="1" y2="11" stroke="currentColor" strokeWidth="1.5" /></svg> tick</span>
        <span><svg width="18" height="10"><rect x="0" y="1" width="18" height="8" rx="3" fill="currentColor" opacity="0.45" /></svg> buff up</span>
        {bands.some((g) => g[2] === "none") && <span><svg width="14" height="12"><rect width="14" height="12" fill="var(--phase)" opacity="0.25" /></svg> boss can't be hit</span>}
        {bands.some((g) => g[2] === "ranged") && <span><svg width="14" height="12"><rect width="14" height="12" fill="var(--accent)" opacity="0.18" /></svg> ranged only</span>}
      </p>
      <div className="lanes" ref={ref}>
        <div className="lane axis" style={{ gridTemplateColumns: `${NAME_W}px ${plotW}px` }}>
          <span className="lanename" />
          <svg width={plotW} height={18} aria-hidden>
            {ticks.map((t) => <text key={t} x={Math.min(x(t), plotW - 14)} y={13} fontSize={11} fill="var(--sub)" textAnchor={t === t0 ? "start" : "middle"}>{clock(t)}</text>)}
          </svg>
        </div>
        {shown.map((s) => {
          const thin = minor(s);
          const h = thin ? 22 : 28;
          const color = `var(--bar${lanes.indexOf(s) % 4})`;
          const events = sim.log.filter((e) => e.source === s && inView(e));
          return (
            <div className={`lane${thin ? " thin" : ""}`} key={s} style={{ gridTemplateColumns: `${NAME_W}px ${plotW}px` }}>
              <span className="lanename" title={label(s)}><GameIcon icon={iconOf(data, s)} name={label(s)} size={thin ? 16 : 22} /><span>{label(s)}</span></span>
              <svg width={plotW} height={h} role="img" aria-label={`${label(s)}: ${events.length} events`}>
                {bands.map(([a, b, kind]) => b > t0 && a < t1 && <rect key={a} x={x(a)} y={0} width={x(b) - x(a)} height={h} fill={kind === "ranged" ? "var(--accent)" : "var(--phase)"} opacity={kind === "ranged" ? 0.12 : 0.18} />)}
                {ticks.map((t) => <line key={t} x1={x(t)} x2={x(t)} y1={0} y2={h} stroke="var(--gridline)" />)}
                <line x1={0} x2={plotW} y1={h / 2} y2={h / 2} stroke="var(--line)" />
                {events.map((e, j) => <Mark key={j} e={e} x={x(e.time)} x2={x(e.until ?? e.time)} y={h / 2} color={color} />)}
              </svg>
            </div>
          );
        })}
      </div>

      <div className="sectionhead spread eventhead">
        <h3>Events</h3>
        <label className="check">Ability{" "}
          <select value={only} onChange={(e) => setOnly(e.target.value)}>
            <option value="">All shown</option>
            {lanes.map((s) => <option key={s} value={s}>{label(s)}</option>)}
          </select>
        </label>
      </div>
      <div className="eventlist">
        <table>
          <thead><tr><th>Time</th><th>Ability</th><th>Result</th><th className="num">Damage</th></tr></thead>
          <tbody>
            {rows.slice(0, LIMIT).map((e, j) => (
              <tr key={j} className={MISSES.has(e.event) ? "missed" : e.event === "crit" ? "crit" : ""}>
                <td className="num">{secs(e.time)}</td>
                <td>{label(e.source)}</td>
                <td>{e.event === "buff" ? `buff ${describe(e)}` : e.event}</td>
                <td className="num">{e.damage > 0 ? e.damage.toFixed(0) : ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {rows.length > LIMIT && <p className="muted">Showing the first {LIMIT} of {rows.length} events. Zoom in or pick an ability to see the rest.</p>}
      </div>
    </div>
  );
}
