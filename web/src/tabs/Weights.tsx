// Stat weights: DPS per point of each stat, compared with agility.
import { Download } from "lucide-react";
import type { WeightsResult } from "../engine";
import { label, Meter } from "../ui";

function download(w: WeightsResult) {
  const rows = ["stat,step,dps_per_point,ci95,relative_to_agility",
    ...w.weights.map((x) => [x.stat, x.step, x.dps_per_point, x.ci95, x.relative_to_agility].join(","))];
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([rows.join("\n") + "\n"], { type: "text/csv" }));
  a.download = "stat-weights.csv";
  a.click();
  URL.revokeObjectURL(a.href);
}

export function Weights({ weights, running }: { weights?: WeightsResult; running: boolean }) {
  if (!weights) return <p className="muted pad">{running ? "Measuring stat weights…" : "Stat weights are measured after each simulation. Press Simulate."}</p>;
  const max = Math.max(...weights.weights.map((w) => w.relative_to_agility), 1);
  return (
    <div className="weights">
      <div className="sectionhead spread">
        <h2>What is a stat worth?</h2>
        <button type="button" className="btn" onClick={() => download(weights)}><Download size={15} aria-hidden /> CSV</button>
      </div>
      <p className="muted small">DPS gained per point, compared with 1 agility. The ± is the 95% interval of the simulation noise. Crit and hit can be worth 0 against a boss: level suppression removes them first.</p>
      <div className="damage legend weightsrow" aria-hidden><span>Stat</span><span>Worth in agility</span><span>DPS per point</span><span /></div>
      {weights.weights.map((x, i) => (
        <div className="damage weightsrow" key={x.stat}>
          <b>{label(x.stat)}</b>
          <span className="row"><Meter value={x.relative_to_agility} max={max} color={`var(--bar${i % 4})`} /><span className="num">{x.relative_to_agility.toFixed(2)}</span></span>
          <span className="num strong">{x.dps_per_point.toFixed(3)}</span>
          <small className="num">± {x.ci95.toFixed(3)}</small>
        </div>
      ))}
    </div>
  );
}
