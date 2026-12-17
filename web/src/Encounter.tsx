// The fight being simulated: boss picker, Simulate button, average DPS and the timeline.
import { ChevronDown, ChevronRight, Clock, Info, Play } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Progress, Status } from "./App";
import { findBoss, phaseTimes, raids, withBoss } from "./bosses";
import { CUSTOM, type ClassInfo } from "./classes";
import type { Character, Goal, SimResult } from "./engine";
import { clock, useWidth } from "./ui";
import barrowArt from "./art/barrow-deeps.webp";
import hyjalArt from "./art/hyjal-summit.webp";
import onyxiaArt from "./art/onyxias-lair.webp";

/** Ink landscape per raid; bosses of one raid share it. */
const ART: Record<string, string> = { barrow_deeps: barrowArt, hyjal_summit: hyjalArt, onyxias_lair: onyxiaArt };

interface Props {
  c: Character; /** The character the result was simulated with. */ ran: Character; cls: ClassInfo; sim?: SimResult; stale: boolean; status: Status; progress?: Progress;
  setC: (f: (old: Character) => Character) => void; rerun: () => void; openAssumptions: () => void;
  basis: Basis; setBasis: (b: Basis) => void;
}

/** What the big DPS divides by: the whole fight, or the time something the role counts can be hit. */
export type Basis = "fight" | "active";

/** Whether some of the fight has nothing the role counts to hit. */
export const hasDowntime = (sim: SimResult) => sim.active_seconds > 0 && sim.active_seconds < sim.duration_seconds - 1e-9;

/** Seconds the DPS figures divide by. */
export const seconds = (sim: SimResult, basis: Basis) => (basis === "active" && hasDowntime(sim) ? sim.active_seconds : sim.duration_seconds);

/** Whether any damage went to adds. */
export const hasAdds = (sim: SimResult) => sim.total_dps_mean > sim.dps_mean + 1e-9;

/** The DPS the character's role counts: boss damage when it ignores adds, else boss and adds. */
export const roleDps = (sim: SimResult, goal?: Goal) => (goal === "boss" ? sim.dps_mean : sim.total_dps_mean);

/** The character's role on a fight with adds, from its add plan and goal. */
type Role = "boss" | "adds" | "ignore";
const ROLES: [Role, string, string][] = [
  ["boss", "Boss first (AoE on adds)", "Stay on the boss; abilities that hit several targets also hit adds in reach. While the boss cannot be hit, attack the adds. Counts boss and add damage."],
  ["adds", "Adds first (boss as bonus)", "Attack the add while adds are up; abilities that hit several targets also hit the boss when it stands in reach. Counts boss and add damage."],
  ["ignore", "Ignore adds (boss damage only)", "Stay on the boss and count boss damage only. While the boss cannot be hit, attack the adds; that damage does not count."],
];
const roleOf = (c: Character): Role => (c.fight.adds === "focus" ? "adds" : c.fight.goal === "boss" ? "ignore" : "boss");
/** Whether the fight has adds the character could attack or hit. */
const fightHasAdds = (c: Character) => (c.fight.targets ?? []).some((t) => t.extra_targets > 0) || (c.fight.uptime ?? []).some((w) => w.add);

export function Encounter({ c, ran, cls, sim, stale, status, progress, setC, rerun, openAssumptions, basis, setBasis }: Props) {
  const [metric, setMetric] = useState<"dps" | "mana">("dps");
  const found = findBoss(c.boss);
  const boss = found?.boss.ready ? found.boss : undefined;
  const raid = boss ? found!.raid : undefined;
  const pick = (id: string) => setC((old) => (id === CUSTOM ? { ...old, boss: CUSTOM, buffs: old.buffs ?? [], fight: { ...old.fight, uptime: [], targets: [] } } : withBoss(old, id, cls.family)));
  const simulating = status.running && status.kind === "sim";
  const other = status.kind === "rotation" ? "Finding rotation…" : "Calculating EP…";
  const showBar = simulating && progress && performance.now() - progress.started > 250;
  const role = roleOf(c);
  const setRole = (r: Role) => setC((old) => ({ ...old, fight: { ...old.fight, adds: r === "adds" ? "focus" : "boss", goal: r === "ignore" ? "boss" : "all_targets" } }));
  const bossOnly = c.fight.goal === "boss";

  return (
    <section className="report">
      <div className="encounter">
        {raid && <img className="land" src={ART[raid.id]} alt="" />}
        <div className="context">
          <label className="raidpick">
            <span>{raid ? raid.name : "Custom target"}</span><ChevronDown size={14} aria-hidden />
            <select aria-label="Raid" value={raid ? raid.id : CUSTOM} onChange={(e) => pick(raids.find((r) => r.id === e.target.value)?.bosses.find((b) => b.ready)?.id ?? CUSTOM)}>
              {raids.map((r) => <option key={r.id} value={r.id} disabled={!r.bosses.some((b) => b.ready)}>{r.name}</option>)}
              <option value={CUSTOM}>Custom target</option>
            </select>
          </label>
          <BossMenu current={boss ? boss.id : CUSTOM} label={boss ? boss.name : "Custom target"} pick={pick} />
          <button type="button" className="timing" onClick={openAssumptions}
            title={boss ? `Level +${boss.level_diff?.value} · armor ${boss.armor?.value} · enrage ${boss.enrage_seconds?.value} s. Typical full-raid kill time; see the model assumptions.` : "Set the target on the Fight tab"}>
            <Clock size={15} aria-hidden />
            {boss ? `${raid!.players} players · ${clock(c.fight.duration_seconds)} average kill` : `${clock(c.fight.duration_seconds)} fight · level +${c.target_level_diff} · armor ${c.fight.target_armor}`}
            <Info size={14} aria-hidden />
          </button>
        </div>
        <div className="runbox">
          {fightHasAdds(c) && (
            <label className="role" title={ROLES.find(([r]) => r === role)![2]}>
              <span className="muted small">Role</span>
              <select aria-label="Role on adds" value={role} onChange={(e) => setRole(e.target.value as Role)}>
                {ROLES.map(([r, name, help]) => <option key={r} value={r} title={help}>{name}</option>)}
              </select>
            </label>
          )}
          <button type="button" className={`primary run${!sim || stale ? " pulse" : ""}`} onClick={rerun} disabled={status.running}>
            <Play size={15} aria-hidden /> {simulating ? "Simulating…" : status.running ? other : "Simulate"}
          </button>
          {showBar ? <SimProgress {...progress!} /> : (
            <small className={stale ? "stalenote" : ""}>{simulating ? "Simulating…" : status.running ? other
              : !sim ? "Set up your character, then simulate"
              : stale ? "Changed since the last run"
              : status.ms !== undefined ? `${sim.iterations.toLocaleString("en-US")} fights in ${(status.ms / 1000).toFixed(2)} s` : ""}</small>
          )}
        </div>
      </div>

      <div className={`plot${stale ? " stale" : ""}`}>
        <div className="summary">
          <div className="value">{sim ? (roleDps(sim, c.fight.goal) * sim.duration_seconds / seconds(sim, basis)).toFixed(1) : "–"}<span>{sim && hasAdds(sim) ? (bossOnly ? "boss DPS" : "total DPS") : "avg. DPS"}{sim && hasDowntime(sim) && basis === "active" ? ", active" : ""}</span></div>
          {sim && hasDowntime(sim) && (
            <div className="seg" role="group" aria-label="DPS over">
              <button type="button" className={basis === "fight" ? "chosen" : ""} aria-pressed={basis === "fight"} onClick={() => setBasis("fight")}
                title={`Damage divided by the whole fight, ${sim.duration_seconds.toFixed(0)} s, as Warcraft Logs counts it: ${roleDps(sim, c.fight.goal).toFixed(1)}`}>Fight</button>
              <button type="button" className={basis === "active" ? "chosen" : ""} aria-pressed={basis === "active"} onClick={() => setBasis("active")}
                title={`Damage divided by the ${sim.active_seconds.toFixed(0)} s in which ${bossOnly ? "the boss" : "the boss or an add"} can be hit: ${(roleDps(sim, c.fight.goal) * sim.duration_seconds / sim.active_seconds).toFixed(1)}`}>Active</button>
            </div>
          )}
          {sim && <small className="spread-note">{hasDowntime(sim) && (basis === "active"
            ? <><span title="Damage divided by the whole fight">fight {roleDps(sim, c.fight.goal).toFixed(1)}</span> · </>
            : <><span title="Damage divided by the time something counted can be hit">active {(roleDps(sim, c.fight.goal) * sim.duration_seconds / sim.active_seconds).toFixed(1)}</span> · </>)}{hasAdds(sim) && (bossOnly
            ? <><span title="Boss and add damage over the whole fight; the big number counts the boss alone (role: ignore adds)">total {sim.total_dps_mean.toFixed(1)}</span> · </>
            : <><span title="Damage to the boss alone; the big number adds damage to adds">boss {(sim.dps_mean * sim.duration_seconds / seconds(sim, basis)).toFixed(1)}</span> · </>)}± {(sim.dps_std_dev * sim.duration_seconds / seconds(sim, basis)).toFixed(1)} · <span title="Actions per minute: rotation abilities used, not the automatic attack">{sim.apm.toFixed(1)} APM</span></small>}
          <div className="seg" role="group" aria-label="Chart">
            <button type="button" className={metric === "dps" ? "chosen" : ""} aria-pressed={metric === "dps"} onClick={() => setMetric("dps")}>DPS</button>
            {(!sim || sim.stats.mana > 0) && <button type="button" className={metric === "mana" ? "chosen" : ""} aria-pressed={metric === "mana"} onClick={() => setMetric("mana")}>Mana</button>}
          </div>
        </div>
        {sim ? <Timeline sim={sim} c={ran} metric={sim.stats.mana > 0 ? metric : "dps"} /> : <div className="chart empty">{simulating ? "Simulating…" : status.running ? other : "Press Simulate to run the fights."}</div>}
      </div>
    </section>
  );
}

/** Progress of a long simulation job, with the time left estimated from the pace so far. */
function SimProgress({ fraction, started }: Progress) {
  const elapsed = (performance.now() - started) / 1000;
  const left = fraction > 0.05 ? (elapsed / fraction) * (1 - fraction) : undefined;
  return (
    <div className="progress" role="progressbar" aria-label="Simulation progress" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fraction * 100)}>
      <div className="track"><div className="fill" style={{ width: `${(fraction * 100).toFixed(1)}%` }} /></div>
      <small>{Math.round(fraction * 100)}%{left !== undefined ? ` · ${left < 1 ? "<1" : left.toFixed(0)} s left` : ""}</small>
    </div>
  );
}

/** A round upper bound for an axis and its step. */
function niceMax(v: number): [number, number] {
  const raw = Math.max(v, 1) / 4;
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * p).find((s) => s >= raw)!;
  return [step * 4, step];
}

/** The boss picker: raids fold open to their bosses (all folded at first), plus a custom target. */
function BossMenu({ current, label, pick }: { current: string; label: string; pick: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  const [unfolded, setUnfolded] = useState<string[]>([]);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  const toggle = (id: string) => setUnfolded((u) => (u.includes(id) ? u.filter((x) => x !== id) : [...u, id]));
  const allOpen = unfolded.length === raids.length;
  const choose = (id: string) => { pick(id); setOpen(false); };
  return (
    <div className="bossmenu" ref={ref}>
      <button type="button" className="bossname" aria-haspopup="true" aria-expanded={open} aria-label={`Boss: ${label}`} onClick={() => setOpen((o) => !o)}>
        <span>{label}</span><ChevronDown size={22} aria-hidden />
      </button>
      {open && (
        <div className="bosspop">
          <div className="bosspophead">
            <small>Raids</small>
            <button type="button" className="linkish" onClick={() => setUnfolded(allOpen ? [] : raids.map((r) => r.id))}>{allOpen ? "Collapse all" : "Expand all"}</button>
          </div>
          {raids.map((r) => {
            const on = unfolded.includes(r.id);
            const ready = r.bosses.filter((b) => b.ready).length;
            return (
              <div key={r.id} className="raidgroup">
                <button type="button" className="raidrow" aria-expanded={on} onClick={() => toggle(r.id)}>
                  <ChevronRight size={16} aria-hidden className={on ? "turned" : ""} />
                  <b>{r.name}</b>
                  <small>{r.players} players · {ready === r.bosses.length ? `${ready} ${ready === 1 ? "boss" : "bosses"}` : `${ready} of ${r.bosses.length} bosses`}</small>
                </button>
                {on && (
                  <ol>
                    {r.bosses.map((b, i) => (
                      <li key={b.id}>
                        <button type="button" disabled={!b.ready} className={b.id === current ? "on" : ""} onClick={() => choose(b.id)}>
                          <span>{i + 1}. {b.name}</span><small>{b.ready ? clock(b.kill_seconds!.value) : "soon"}</small>
                        </button>
                      </li>
                    ))}
                  </ol>
                )}
              </div>
            );
          })}
          <button type="button" className={`raidrow custom${current === CUSTOM ? " on" : ""}`} onClick={() => choose(CUSTOM)}>
            <b>Custom target</b><small>set level, armor and length</small>
          </button>
        </div>
      )}
    </div>
  );
}

/** DPS (mean of all fights) or mana (first fight) over the fight, with the boss phases behind it. */
function Timeline({ sim, c, metric }: { sim: SimResult; c: Character; metric: "dps" | "mana" }) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number>();
  const end = sim.duration_seconds;
  const points: [number, number][] = useMemo(() => metric === "dps"
    ? sim.dps_timeline.map((v, i) => [Math.min(i * 5 + 2.5, end), v])
    : sim.mana.map((p) => [p.time, p.mana]), [sim, metric, end]);
  const boss = findBoss(c.boss)?.boss;
  const phases = boss?.ready && boss.phase_seconds ? phaseTimes(boss) : undefined;

  const W = Math.max(width, 280), H = 170, L = 44, R = 8, T = 26, B = 24;
  const [ymax, ystep] = niceMax(Math.max(...points.map((p) => p[1]), 1));
  const x = (t: number) => L + (t / end) * (W - L - R);
  const y = (v: number) => T + (1 - v / ymax) * (H - T - B);
  const path = points.map(([t, v], i) => `${i ? "L" : "M"}${x(t).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const xticks = Array.from({ length: 7 }, (_, i) => (end * i) / 6);
  const hp = hover !== undefined ? points[hover] : undefined;
  const unit = metric === "dps" ? "DPS" : "mana";

  return (
    <div className="chart" ref={ref}>
      {width > 0 && (
        <svg width={W} height={H} role="img" aria-label={metric === "dps" ? "Average DPS over the fight" : "Mana over the first fight"}
          onMouseMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            const t = ((e.clientX - r.left - L) / (W - L - R)) * end;
            let best = 0;
            points.forEach((q, i) => { if (Math.abs(q[0] - t) < Math.abs(points[best][0] - t)) best = i; });
            setHover(best);
          }}
          onMouseLeave={() => setHover(undefined)}>
          {phases && (() => {
            const bands: [number, number, string][] = [[0, phases[0], "Ground"], [phases[0], phases[1], "Flight"], [phases[1], end, "Ground"]];
            return bands.map(([a, b, name], i) => (
              <g key={i}>
                {i === 1 && <rect x={x(a)} y={T} width={x(b) - x(a)} height={H - T - B} className="band" />}
                {i > 0 && <line x1={x(a)} x2={x(a)} y1={T} y2={H - B} className="phaseline" />}
                <text x={(x(a) + x(b)) / 2} y={12} className={`phaselabel${i === 1 ? " air" : ""}`} textAnchor="middle">{name}</text>
              </g>
            ));
          })()}
          {!phases && (c.fight.uptime ?? []).map((w, i, all) => {
            const a = i ? all[i - 1].until_seconds : 0, b = Math.min(w.until_seconds, end);
            const factor = w.damage_factor ?? 1, access = factor === 0 ? "none" : (w.access ?? "all");
            if (b <= a || (access === "all" && Math.abs(factor - 1) < 0.02)) return null;
            const what = access === "none" ? "boss out of reach" : access === "ranged" ? "ranged attacks only" : `${(factor * 100).toFixed(0)}% damage`;
            return <rect key={i} x={x(a)} y={T} width={Math.max(1, x(b) - x(a))} height={H - T - B} className={access === "all" ? "band bonus" : "band"}>
              <title>{clock(a)}–{clock(b)}: {what} (assumed mechanic)</title>
            </rect>;
          })}
          {(c.fight.targets ?? []).map((w, i, all) => {
            const a = i ? all[i - 1].until_seconds : 0, b = Math.min(w.until_seconds, end);
            if (b <= a || w.extra_targets === 0) return null;
            return <g key={`adds${i}`}>
              <rect x={x(a)} y={H - B - 6} width={Math.max(1, x(b) - x(a))} height={6} className="addsband">
                <title>{clock(a)}–{clock(b)}: {w.extra_targets} add{w.extra_targets === 1 ? "" : "s"} in reach (multi-target abilities hit them)</title>
              </rect>
            </g>;
          })}
          {Array.from({ length: 5 }, (_, i) => i * ystep).map((v) => (
            <g key={v}>
              <line x1={L} x2={W - R} y1={y(v)} y2={y(v)} className="grid" />
              <text x={L - 8} y={y(v) + 4} textAnchor="end" className="axis">{v.toLocaleString("en-US")}</text>
            </g>
          ))}
          {xticks.map((t, i) => <text key={i} x={x(t)} y={H - 6} textAnchor={i === 0 ? "start" : i === 6 ? "end" : "middle"} className={i % 2 ? "axis odd" : "axis"}>{clock(t)}</text>)}
          <path d={path} className={`line ${metric}`} />
          {hp && (
            <g>
              <line x1={x(hp[0])} x2={x(hp[0])} y1={T} y2={H - B} className="cross" />
              <circle cx={x(hp[0])} cy={y(hp[1])} r={4} className={`dot ${metric}`} />
              <text x={Math.min(Math.max(x(hp[0]), L + 60), W - R - 60)} y={T - 4 + 14} textAnchor="middle" className="readout">
                {clock(hp[0])} · {hp[1].toFixed(0)} {unit}
              </text>
            </g>
          )}
        </svg>
      )}
    </div>
  );
}
