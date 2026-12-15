// Clickable talent trees. Click adds a rank, right-click (or the − button) removes one.
import { useState } from "react";
import type { ClassData } from "./engine";
import { budget, change, iconUrl, inTree, problem, rankText, resetTree, spent, treeNames, type Build, type Talent, type TalentTree } from "./talents";

interface Props {
  tree: TalentTree;
  data: ClassData;
  level: number;
  build: Build;
  onChange: (b: Build) => void;
  defaultBuild: Build;
}

const initials = (name: string) => name.replace(/'s\b/g, "").split(/[\s-]+/).map((w) => w[0]).join("").slice(0, 3);

/** The talent's game icon, or its initials when there is none or it fails to load. */
function TalentIcon({ t }: { t: Talent }) {
  const [failed, setFailed] = useState(false);
  if (!t.icon || failed) return <span className="ab" aria-hidden>{initials(t.name)}</span>;
  return <img className="icon" src={iconUrl(t.icon)} alt="" loading="lazy" referrerPolicy="no-referrer" onError={() => setFailed(true)} />;
}

export function TalentSummary({ tree, data, level, build, onChange, defaultBuild }: Props) {
  const per = treeNames(tree).map((t) => inTree(tree, build, t)).join(" / ");
  return (
    <details open>
      <summary>Talents <small>{per} · {spent(build)} of {budget(data, level)} points</small></summary>
      <div className="talentbar">
        <a href="#talents">Edit the tree ↓</a>
        <button type="button" onClick={() => onChange(defaultBuild)}>Lone Wolf build</button>
        <button type="button" onClick={() => onChange({})} disabled={spent(build) === 0}>Reset</button>
      </div>
      {level < 10 && <p className="muted small">Talent points start at level 10.</p>}
    </details>
  );
}

export function TalentPanel({ tree, data, level, build, onChange }: Props) {
  const [selected, setSelected] = useState<string>();
  const left = budget(data, level) - spent(build);
  const apply = (x: Talent, by: 1 | -1) => {
    setSelected(x.id);
    const next = change(tree, data, build, level, x.id, by);
    if (next) onChange(next);
  };
  const sel = tree.talents.find((x) => x.id === selected);
  const rank = (x: Talent) => build[x.id] ?? 0;
  const issue = problem(tree, data, build, level);

  return (
    <section className="panel talents" id="talents">
      <div className="talenthead">
        <h2>Talents <small>{left} of {budget(data, level)} points left · click adds, right-click removes</small></h2>
        <button type="button" onClick={() => onChange({})} disabled={spent(build) === 0}>Reset all</button>
      </div>
      {issue && <p className="note">⚠ {issue}</p>}
      <div className="trees">
        {treeNames(tree).map((name) => {
          const items = tree.talents.filter((x) => x.tree === name);
          const tiers = Math.max(...items.map((x) => x.tier)) + 1;
          return (
            <div className="tree" key={name}>
              <h3>{name} <small>{inTree(tree, build, name)}</small>
                <button type="button" className="treereset" aria-label={`Reset ${name}`} title={`Reset ${name}`}
                  disabled={inTree(tree, build, name) === 0} onClick={() => onChange(resetTree(tree, build, name))}>Reset</button>
              </h3>
              <div className="grid" style={{ gridTemplateRows: `repeat(${tiers}, auto)` }}>
                {items.map((x) => {
                  const r = rank(x);
                  const canAdd = !!change(tree, data, build, level, x.id, 1);
                  const state = r === x.max_rank ? "max" : r > 0 ? "some" : canAdd ? "open" : "locked";
                  return (
                    <button type="button" key={x.id}
                      className={`talent ${state}${x.effects ? "" : " nosim"}${selected === x.id ? " sel" : ""}`}
                      style={{ gridRow: x.tier + 1, gridColumn: x.col + 1 }}
                      title={`${x.name} ${r}/${x.max_rank}\n${rankText(x, r || 1)}${x.effects ? "" : `\nNot simulated: ${x.sim_note ?? ""}`}`}
                      aria-label={`${x.name}, rank ${r} of ${x.max_rank}`}
                      onClick={() => apply(x, 1)}
                      onContextMenu={(e) => { e.preventDefault(); apply(x, -1); }}>
                      <TalentIcon t={x} />
                      <span className="rk">{r}/{x.max_rank}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>
      {sel && (
        <div className="talentinfo">
          <div className="head">
            {sel.icon && <img className="icon small" src={iconUrl(sel.icon)} alt="" referrerPolicy="no-referrer" onError={(e) => { e.currentTarget.style.display = "none"; }} />}
            <b>{sel.name}</b> <small>{sel.tree} · rank {rank(sel)}/{sel.max_rank}</small>
            <span className="pm">
              <button type="button" aria-label={`Remove a rank of ${sel.name}`} disabled={!change(tree, data, build, level, sel.id, -1)} onClick={() => apply(sel, -1)}>−</button>
              <button type="button" aria-label={`Add a rank of ${sel.name}`} disabled={!change(tree, data, build, level, sel.id, 1)} onClick={() => apply(sel, 1)}>+</button>
            </span>
          </div>
          {rank(sel) > 0 && <p>{rankText(sel, rank(sel))}</p>}
          {rank(sel) < sel.max_rank && <p className="muted">Next rank: {rankText(sel, rank(sel) + 1)}</p>}
          <p className="small">
            {sel.effects
              ? <>Simulated ({sel.effects.status}){sel.effects.note ? `: ${sel.effects.note}` : ""}</>
              : <>Not simulated: {sel.sim_note}</>}
          </p>
        </div>
      )}
      <p className="muted small">Talents from ForeverChanges (build {tree.build}), read from the game client by the site. Icons load from Blizzard's icon server. Dashed talents do not change the simulation yet (pets, utility, Sniper Shot).</p>
    </section>
  );
}
