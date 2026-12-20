// EP (effective points): DPS per point of each stat, in points of attack power.
import { Calculator, Download } from "lucide-react";
import type { Progress, Status } from "../App";
import type { Goal, WeightsResult } from "../engine";
import { epOf } from "../ep";
import { label, Meter } from "../ui";

const STAT_LABEL: Record<string, string> = {
  crit_percent: "Critical strike (1%)", hit_percent: "Hit (1%)", dodge_reduction_percent: "Expertise: fewer dodges and parries (1%)",
  spell_crit_percent: "Spell critical strike (1%)", haste_percent: "Haste (1%)",
};
const statName = (stat: string) => STAT_LABEL[stat] ?? label(stat);

function download(w: WeightsResult) {
  const ep = epOf(w);
  const rows = ["stat,step,dps_per_point,ci95,ep",
    ...w.weights.map((x) => [x.stat, x.step, x.dps_per_point, x.ci95, ep?.per[x.stat] ?? ""].join(","))];
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([rows.join("\n") + "\n"], { type: "text/csv" }));
  a.download = "ep.csv";
  a.click();
  URL.revokeObjectURL(a.href);
}

export function Weights({ weights, goal, status, progress, stale, calculate }: {
  weights?: WeightsResult; goal?: Goal; status: Status; progress?: Progress; stale: boolean; calculate: () => void;
}) {
  const busy = status.running && status.kind === "ep";
  const button = (
    <button type="button" className={weights && !stale ? "btn" : "primary"} onClick={calculate} disabled={status.running}>
      <Calculator size={15} aria-hidden /> {busy ? `Calculating… ${Math.round(100 * (progress?.fraction ?? 0))}%` : weights ? "Recalculate EP" : "Calculate EP"}
    </button>
  );
  if (!weights) return (
    <div className="weights">
      <div className="sectionhead spread"><h2>EP: what is a stat worth?</h2>{button}</div>
      <p className="muted small">EP runs the fights again once per stat, so it takes several times as long as a simulation and runs only when you ask. Calculate it after you settle the talents, rotation and fight; the Equipment picker then sorts items by it.</p>
    </div>
  );
  const ep = epOf(weights);
  const value = (stat: string) => ep?.per[stat] ?? 0;
  const max = Math.max(...weights.weights.map((w) => value(w.stat)), 1);
  return (
    <div className="weights">
      <div className="sectionhead spread">
        <h2>EP: what is a stat worth?</h2>
        <span className="row">
          {button}
          <button type="button" className="btn" onClick={() => download(weights)}><Download size={15} aria-hidden /> CSV</button>
        </span>
      </div>
      {stale && <p className="stalenote small">Calculated for an earlier setup. Recalculate after changing gear, talents, the rotation or the fight.</p>}
      <p className="muted small">EP (effective points): the DPS one more point of a stat adds to this character as geared now, in points of {label(ep?.base ?? "attack_power").toLowerCase()} (1 {label(ep?.base ?? "attack_power").toLowerCase()} = 1.00 EP). Add up an item's stats times their EP to compare items; the Equipment picker sorts by it. Measured on {goal === "boss" ? "boss damage only" : "total damage (boss and adds)"}, as set by the role next to Simulate. The ± is the 95% interval of the simulation noise. Crit and hit can be worth 0 against a boss: level suppression removes them first.</p>
      <div className="damage legend weightsrow" aria-hidden><span>Stat</span><span>EP</span><span>DPS per point</span><span /></div>
      {weights.weights.map((x, i) => (
        <div className="damage weightsrow" key={x.stat}>
          <b>{statName(x.stat)}</b>
          <span className="row"><Meter value={value(x.stat)} max={max} color={`var(--bar${i % 4})`} /><span className="num">{value(x.stat).toFixed(2)}</span></span>
          <span className="num strong">{x.dps_per_point.toFixed(3)}</span>
          <small className="num">± {x.ci95.toFixed(3)}</small>
        </div>
      ))}
    </div>
  );
}
