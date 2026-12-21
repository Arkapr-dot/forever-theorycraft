// Clickable talent trees. Click adds a rank, right-click (or the − button) removes one.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ClassData } from "./engine";
import { budget, change, fit, iconUrl, inTree, problem, rankText, requirements, resetTree, spent, treeNames, type Build, type Talent, type TalentTree } from "./talents";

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


interface Tip { x: Talent; box: DOMRect }

/** A game-style tooltip beside the hovered talent: rank, unmet requirements, this and the next rank, and whether it is simulated. */
function TalentTooltip({ tip, rank, needs }: { tip: Tip; rank: number; needs: { text: string; met: boolean }[] }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: -9999, top: 0 });
  const { x, box } = tip;
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const w = el.offsetWidth, h = el.offsetHeight, gap = 10, pad = 8;
    const right = box.right + gap + w <= window.innerWidth - pad;
    const left = right ? box.right + gap : Math.max(pad, box.left - gap - w);
    const top = Math.min(Math.max(pad, box.top), window.innerHeight - h - pad);
    setPos({ left, top });
  }, [box, rank, x]);
  const unmet = needs.filter((n) => !n.met);
  return (
    <div className="talenttip" role="tooltip" ref={ref} style={pos}>
      <div className="tipname">{x.name}</div>
      <div className="tiprank">Rank {rank}/{x.max_rank}</div>
      {unmet.map((n) => <div className="tipneed" key={n.text}>{n.text}</div>)}
      <p>{rankText(x, rank || 1)}</p>
      {rank > 0 && rank < x.max_rank && <><div className="tiplabel">Next rank:</div><p>{rankText(x, rank + 1)}</p></>}
      <div className={x.effects ? "tipsim" : "tipsim no"}>{x.effects ? "Simulated" : `Not simulated: ${x.sim_note ?? ""}`}</div>
      {(() => {
        const hint = [rank >= x.max_rank ? "Fully learned" : unmet.length ? "" : "Click to learn", rank > 0 ? "right-click to unlearn" : ""].filter(Boolean).join(" · ");
        return hint && <div className="tiphint">{hint}</div>;
      })()}
    </div>
  );
}

export function TalentPanel({ tree, data, level, build, onChange, defaultBuild }: Props) {
  const [selected, setSelected] = useState<string>();
  const [tip, setTip] = useState<Tip>();
  // Touch: a long press removes a rank (there is no right-click).
  const press = useRef<{ timer?: number; fired: boolean; down: boolean }>({ fired: false, down: false });
  const touch = typeof window !== "undefined" && !!window.matchMedia?.("(pointer: coarse)").matches;
  const show = (x: Talent, el: HTMLElement) => setTip({ x, box: el.getBoundingClientRect() });
  useEffect(() => {
    if (!tip) return;
    const hide = () => setTip(undefined);
    window.addEventListener("scroll", hide, { capture: true, passive: true });
    return () => window.removeEventListener("scroll", hide, { capture: true });
  }, [tip]);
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
    <section className="talents" id="talents">
      <div className="talenthead">
        <h2>Talents <small>{left} of {budget(data, level)} points left · {touch ? "tap adds, press and hold removes" : "click adds, right-click removes"}</small></h2>
        <button type="button" className="btn" onClick={() => onChange(fit(tree, data, defaultBuild, level))} title="The default build for this class, trimmed to your level">Default build</button>
        <button type="button" className="btn" onClick={() => onChange({})} disabled={spent(build) === 0}>Reset all</button>
      </div>
      {level < 10 && <p className="muted small">Talent points start at level 10.</p>}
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
                      onPointerEnter={(e) => { if (e.pointerType === "mouse") show(x, e.currentTarget); }}
                      onPointerLeave={() => setTip(undefined)}
                      onFocus={(e) => { if (e.currentTarget.matches(":focus-visible")) show(x, e.currentTarget); }}
                      onBlur={() => setTip(undefined)}
                      aria-label={`${x.name}, rank ${r} of ${x.max_rank}`}
                      onPointerDown={(e) => {
                        if (e.pointerType === "mouse") return;
                        press.current.fired = false; press.current.down = true;
                        window.clearTimeout(press.current.timer);
                        press.current.timer = window.setTimeout(() => { press.current.fired = true; apply(x, -1); }, 450);
                      }}
                      onPointerUp={() => { press.current.down = false; window.clearTimeout(press.current.timer); }}
                      onPointerCancel={() => { press.current.down = false; window.clearTimeout(press.current.timer); }}
                      onClick={() => { if (press.current.fired) { press.current.fired = false; return; } apply(x, 1); }}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        if (press.current.fired) return;
                        if (press.current.down) { window.clearTimeout(press.current.timer); press.current.fired = true; }
                        apply(x, -1);
                      }}>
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
      {tip && <TalentTooltip tip={tip} rank={rank(tip.x)} needs={requirements(tree, data, build, level, tip.x)} />}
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
      <p className="muted small">Talents from ForeverChanges (build {tree.build}), read from the game client by the site. Icons load from Blizzard's icon server. Dashed talents do not change the simulation yet (pets, Aspect of the Hawk, utility).</p>
    </section>
  );
}
