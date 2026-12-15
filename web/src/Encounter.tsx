// The fight being simulated: boss picker, Simulate button, average DPS and the timeline.
import { ChevronDown, Clock, Info, Play } from "lucide-react";
import { useMemo, useState } from "react";
import type { Progress, Status } from "./App";
import { findBoss, phaseTimes, raids, withBoss } from "./bosses";
import { CUSTOM, type ClassInfo } from "./classes";
import type { Character, SimResult } from "./engine";
import { clock, useWidth } from "./ui";

interface Props {
  c: Character; cls: ClassInfo; sim?: SimResult; stale: boolean; status: Status; progress?: Progress;
  setC: (f: (old: Character) => Character) => void; rerun: () => void; openAssumptions: () => void;
}

export function Encounter({ c, cls, sim, stale, status, progress, setC, rerun, openAssumptions }: Props) {
  const [metric, setMetric] = useState<"dps" | "mana">("dps");
  const found = findBoss(c.boss);
  const boss = found?.boss.ready ? found.boss : undefined;
  const pick = (id: string) => setC((old) => (id === CUSTOM ? { ...old, boss: CUSTOM, fight: { ...old.fight, uptime: [] } } : withBoss(old, id, cls.family)));
  const showBar = status.running && progress && performance.now() - progress.started > 250;

  return (
    <section className="report">
      <div className="encounter">
        <div>
          <label className="bossname">
            <span>{boss ? boss.name : "Custom target"}</span>
            <ChevronDown size={22} aria-hidden />
            <select value={boss ? boss.id : CUSTOM} aria-label="Boss" onChange={(e) => pick(e.target.value)}>
              {raids.map((r) => (
                <optgroup key={r.id} label={`${r.name} (${r.players})`}>
                  {r.bosses.map((b, i) => <option key={b.id} value={b.id} disabled={!b.ready}>{i + 1}. {b.name}{b.ready ? "" : " (soon)"}</option>)}
                </optgroup>
              ))}
              <option value={CUSTOM}>Custom target</option>
            </select>
          </label>
          <button type="button" className="timing" onClick={openAssumptions}
            title={boss ? `Level +${boss.level_diff?.value} · armor ${boss.armor?.value} · enrage ${boss.enrage_seconds?.value} s. Typical full-raid kill time; see the model assumptions.` : "Set the target on the Fight tab"}>
            <Clock size={16} aria-hidden />
            {boss ? `${clock(c.fight.duration_seconds)} average kill` : `${clock(c.fight.duration_seconds)} fight · level +${c.target_level_diff} · armor ${c.fight.target_armor}`}
            <Info size={15} aria-hidden />
          </button>
        </div>
        <div className="runbox">
          <button type="button" className={`primary run${!sim || stale ? " pulse" : ""}`} onClick={rerun} disabled={status.running}>
            <Play size={15} aria-hidden /> {status.running ? "Simulating…" : "Simulate"}
          </button>
          {showBar ? <SimProgress {...progress!} /> : (
            <small className={stale ? "stalenote" : ""}>{status.running ? "Simulating…"
              : !sim ? "Set up your character, then simulate"
              : stale ? "Changed since the last run"
              : status.ms !== undefined ? `${sim.iterations.toLocaleString("en-US")} fights in ${(status.ms / 1000).toFixed(2)} s` : ""}</small>
          )}
        </div>
      </div>

      <div className={`plot${stale ? " stale" : ""}`}>
        <div className="summary">
          <div className="value">{sim ? sim.dps_mean.toFixed(1) : "–"}<span>avg. DPS</span></div>
          {sim && <small className="spread-note">± {sim.dps_std_dev.toFixed(1)} · <span title="Actions per minute: rotation abilities used, not the automatic attack">{sim.apm.toFixed(1)} APM</span></small>}
          <div className="seg" role="group" aria-label="Chart">
            <button type="button" className={metric === "dps" ? "chosen" : ""} aria-pressed={metric === "dps"} onClick={() => setMetric("dps")}>DPS</button>
            <button type="button" className={metric === "mana" ? "chosen" : ""} aria-pressed={metric === "mana"} onClick={() => setMetric("mana")}>Mana</button>
          </div>
        </div>
        {sim ? <Timeline sim={sim} c={c} metric={metric} /> : <div className="chart empty">{status.running ? "Simulating…" : "Press Simulate to run the fights."}</div>}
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
          {Array.from({ length: 5 }, (_, i) => i * ystep).map((v) => (
            <g key={v}>
              <line x1={L} x2={W - R} y1={y(v)} y2={y(v)} className="grid" />
              <text x={L - 8} y={y(v) + 4} textAnchor="end" className="axis">{v.toLocaleString("en-US")}</text>
            </g>
          ))}
          {xticks.map((t, i) => <text key={i} x={x(t)} y={H - 6} textAnchor={i === 0 ? "start" : i === 6 ? "end" : "middle"} className="axis">{clock(t)}</text>)}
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
