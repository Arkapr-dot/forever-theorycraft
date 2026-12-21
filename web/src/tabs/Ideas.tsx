// Ideas: pick what the build should be, get the best build inside it and what the idea costs.
import { Sparkles, X } from "lucide-react";
import { useState } from "react";
import { setupOf, type FoundIdea, type Progress, type Status } from "../App";
import type { Character, ClassData } from "../engine";
import { applyIdea, ideasFor, ownIdea, type Idea, type IdeaBuild } from "../ideas";
import type { ItemDb } from "../items";
import { label, Meter } from "../ui";

const SCHOOLS = ["physical", "holy", "fire", "frost", "shadow", "nature", "arcane"];
export interface IdeaRequest { idea: Idea; gear: boolean; ruleCosts: boolean }

/** Points per talent tree, "Holy 31 · Shadow Magic 20". */
function points(data: ClassData, talents: Record<string, number>) {
  const sum = new Map<string, number>();
  for (const t of data.talents?.talents ?? []) sum.set(t.tree, (sum.get(t.tree) ?? 0) + (talents[t.id] ?? 0));
  return [...sum].filter(([, n]) => n > 0).sort((a, b) => b[1] - a[1]).map(([t, n]) => `${t} ${n}`).join(" · ");
}

function BuildCard({ title, b, data, max }: { title: string; b: IdeaBuild; data: ClassData; max: number }) {
  return (
    <section className="ideabuild">
      <h3>{title}</h3>
      <strong className="num">{b.dps_after.toFixed(1)} DPS</strong>
      <Meter value={b.dps_after} max={max} color="var(--bar0)" />
      <dl className="small">
        <dt>Damage</dt><dd>{b.by_school.filter((s) => s.share_percent >= 0.5).sort((x, y) => y.share_percent - x.share_percent).map((s) => `${label(s.name)} ${s.share_percent.toFixed(0)}%`).join(" · ")}</dd>
        <dt>Talents</dt><dd>{points(data, b.build.talents) || "None"}</dd>
        <dt>Rotation</dt><dd>{b.build.rotation.map(label).join(", ")}</dd>
      </dl>
    </section>
  );
}

export function Ideas({ c, data, db, update, status, progress, found, setFound, find, cancel }: {
  c: Character; data: ClassData; db?: ItemDb; update: (fn: (c: Character) => void) => void;
  status: Status; progress?: Progress; found?: FoundIdea; setFound: (f?: FoundIdea) => void;
  find: (r: IdeaRequest) => void; cancel?: () => void;
}) {
  const presets = ideasFor(c.class);
  const [pick, setPick] = useState(presets[0]?.[0] ?? "own");
  const [tree, setTree] = useState("");
  const [school, setSchool] = useState("");
  const [share, setShare] = useState(50);
  const [gear, setGear] = useState(false);
  const [ruleCosts, setRuleCosts] = useState(false);
  const own = pick === "own";
  const trees = [...new Set((data.talents?.talents ?? []).map((t) => t.tree))];
  const idea = own ? ownIdea(c.class, tree, school, share) : presets.find(([id]) => id === pick)?.[1];
  const ready = idea && (!own || tree || school);
  const busy = status.running && status.kind === "idea";
  const r = found?.result;
  const changed = found && found.setup !== setupOf(c);
  const max = r ? Math.max(r.with_idea.dps_after, r.unconstrained.dps_after) : 1;
  const icon = (id: number) => db?.items.find((i) => i.id === id);
  return (
    <div className="ideas">
      <div className="sectionhead"><h2>Build an idea</h2></div>
      <p className="muted small">Say what the build should be, not what is strongest. The search changes talents and rotation for the most DPS that still fits the idea, then does the same without the idea, so you see what it costs. It works for the current level, buffs and fight.</p>
      <fieldset className="idealist" disabled={status.running}>
        <legend className="small">Idea</legend>
        {presets.map(([id, i]) => (
          <label key={id}><input type="radio" name="idea" checked={pick === id} onChange={() => setPick(id)} /> {i.name}</label>
        ))}
        <label><input type="radio" name="idea" checked={own} onChange={() => setPick("own")} /> My own idea</label>
        {own && (
          <div className="conds">
            <label className="cond"><span>Main talent tree</span>
              <select value={tree} onChange={(e) => setTree(e.target.value)}><option value="">Any</option>{trees.map((t) => <option key={t}>{t}</option>)}</select></label>
            <label className="cond"><span>Main damage</span>
              <select value={school} onChange={(e) => setSchool(e.target.value)}><option value="">Any</option>{SCHOOLS.map((s) => <option key={s} value={s}>{label(s)}</option>)}</select></label>
            {school && <label className="cond"><span>At least % of all damage</span>
              <input type="number" min={1} max={100} value={share} onChange={(e) => setShare(Math.max(1, Math.min(100, Number(e.target.value) || 1)))} /></label>}
          </div>
        )}
      </fieldset>
      <div className="ideaopts small">
        <label><input type="checkbox" checked={gear} disabled={status.running} onChange={(e) => setGear(e.target.checked)} /> Choose gear and enchants too, from every item in the database (slower)</label>
        <label><input type="checkbox" checked={ruleCosts} disabled={status.running} onChange={(e) => setRuleCosts(e.target.checked)} /> Show what each rule costs (one more search per rule)</label>
      </div>
      <div className="foundbtns">
        <button type="button" className="primary" disabled={status.running || !ready} onClick={() => idea && find({ idea, gear, ruleCosts })}>
          <Sparkles size={15} aria-hidden /> {busy ? `Searching… ${Math.round(100 * (progress?.fraction ?? 0))}%` : "Find the build"}
        </button>
        {busy && cancel && <button type="button" className="btn" onClick={cancel}><X size={15} aria-hidden /> Cancel</button>}
      </div>
      {busy && <p className="muted small">This takes from half a minute to a few minutes. You can keep looking around.</p>}
      {r && (
        <div className="found">
          <div className="foundhead">
            <strong>{r.idea.name}</strong>
            <span className="muted small">{r.cost_dps >= 0.05 ? `costs ${r.cost_dps.toFixed(1)} DPS (${r.cost_percent.toFixed(1)}%) against the best build found without it` : "costs nothing: no better build was found without it"}</span>
          </div>
          <div className="ideapair">
            <BuildCard title="With the idea" b={r.with_idea} data={data} max={max} />
            <BuildCard title="Without the idea" b={r.unconstrained} data={data} max={max} />
          </div>
          {r.with_idea.gear && (
            <details className="small"><summary>Gear found ({r.with_idea.gear.length} items)</summary>
              <ul className="steps">{r.with_idea.gear.map((g) => <li key={g.slot}>{g.slot}: <b className={`q${icon(g.item)?.quality ?? 1}`}>{g.name}</b>{g.enchant && <span className="muted"> · {g.enchant}</span>}</li>)}</ul>
              {r.with_idea.gear_not_simulated && <p className="muted">Not simulated: {r.with_idea.gear_not_simulated.join("; ")}</p>}
            </details>
          )}
          {r.with_idea.gear_removed.length > 0 && <p className="small">Taken off: {r.with_idea.gear_removed.join("; ")}</p>}
          {r.rule_costs.length > 0 && (
            <ul className="steps small">{r.rule_costs.map((k) => <li key={k.constraint}>{label(k.constraint)}: {k.cost_dps >= 0.05 ? `−${k.cost_dps.toFixed(1)} DPS (${k.cost_percent.toFixed(1)}%)` : "no cost found"}</li>)}</ul>
          )}
          {r.rule_costs_skipped && <p className="muted small">{r.rule_costs_skipped}</p>}
          <p className="muted small">Estimate: the search does not try every build, so a better one may exist, and {r.with_idea.not_verified.filter((g) => g.status !== "verified").length} values behind it are not verified.</p>
          {found.applied && !changed && <p className="small">Applied to this character. Press Simulate to see the details.</p>}
          {changed && <p className="small stalenote">Found for an earlier setup: the level, gear, talents or fight changed since.</p>}
          <div className="foundbtns">
            {!(found.applied && !changed) && <button type="button" className="primary" onClick={() => {
              const n = structuredClone(c); applyIdea(n, r.with_idea.character);
              update((x) => applyIdea(x, structuredClone(r.with_idea.character)));
              setFound({ ...found, applied: true, setup: setupOf(n) });
            }}>Use this build</button>}
            <button type="button" className="btn" onClick={() => setFound(undefined)}>Dismiss</button>
          </div>
        </div>
      )}
    </div>
  );
}
