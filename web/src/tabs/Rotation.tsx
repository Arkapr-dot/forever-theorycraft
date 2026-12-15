// The ability priority: the first usable ability wins.
import { ArrowDown, ArrowUp, GripVertical, Plus, X } from "lucide-react";
import { useState } from "react";
import type { Character, ClassData, RotationCondition } from "../engine";
import { GameIcon, iconOf, label } from "../ui";

/** The "When" choices: the target count an entry needs (the boss counts as one). */
const when: { id: string; text: string; cond?: RotationCondition }[] = [
  { id: "always", text: "Always" },
  { id: "aoe", text: "2+ targets", cond: { min_targets: 2 } },
  { id: "single", text: "Single target only", cond: { max_targets: 1 } },
];
const whenOf = (k?: RotationCondition) => (k?.min_targets ?? 1) >= 2 ? "aoe" : (k?.max_targets ?? Infinity) <= 1 ? "single" : "always";

export function Rotation({ c, data, update }: { c: Character; data: ClassData; update: (fn: (c: Character) => void) => void }) {
  const [dragFrom, setDragFrom] = useState<number>();
  const abilities = Object.keys(data.abilities);
  /** An ability granted by a talent the build lacks: the engine skips it. */
  const needsTalent = (a: string) => {
    const t = data.abilities[a]?.value.talent;
    return typeof t === "string" && !(c.talents?.[t] ?? 0);
  };
  const move = (from: number, to: number) => update((n) => {
    if (to < 0 || to >= n.rotation.length) return;
    const [x] = n.rotation.splice(from, 1);
    n.rotation.splice(to, 0, x);
  });
  return (
    <div className="rotationpage">
      <p className="muted small">Every moment, the first ability in this list that is ready and affordable is used, if its “When” fits the targets in reach (adds next to the boss count). {label(data.auto_attack.name)} runs on its own. Drag to reorder.</p>
      <ol className="rot">
        {c.rotation.map((a, i) => (
          <li key={a} draggable title={String(data.abilities[a]?.note ?? "")}
            onDragStart={() => setDragFrom(i)} onDragOver={(e) => e.preventDefault()}
            onDrop={() => { if (dragFrom !== undefined) move(dragFrom, i); setDragFrom(undefined); }}>
            <GripVertical size={16} className="grip" aria-hidden />
            <span className="rank">{i + 1}</span>
            <GameIcon icon={iconOf(data, a)} name={label(a)} size={30} dim={needsTalent(a)} />
            <span className="abname">{label(a)}{needsTalent(a) && <small> · needs talent</small>}</span>
            {!data.abilities[a]?.value.weapon_proc && (
              <select className="when" aria-label={`When to use ${label(a)}`} value={whenOf(c.rotation_conditions?.[a])}
                title="Adds in reach count as extra targets; the boss counts as one"
                onChange={(e) => update((n) => {
                  const cond = when.find((w) => w.id === e.target.value)?.cond;
                  const all = { ...(n.rotation_conditions ?? {}) };
                  // Keep an energy limit set in the character file (Adrenaline Rush).
                  const keep = all[a]?.max_energy === undefined ? {} : { max_energy: all[a].max_energy };
                  const next = { ...keep, ...(cond ?? {}) };
                  if (Object.keys(next).length) all[a] = next; else delete all[a];
                  n.rotation_conditions = all;
                })}>
                {when.map((w) => <option key={w.id} value={w.id}>{w.text}</option>)}
              </select>
            )}
            <button type="button" className="iconbtn" aria-label={`Move ${label(a)} up`} disabled={i === 0} onClick={() => move(i, i - 1)}><ArrowUp size={16} /></button>
            <button type="button" className="iconbtn" aria-label={`Move ${label(a)} down`} disabled={i === c.rotation.length - 1} onClick={() => move(i, i + 1)}><ArrowDown size={16} /></button>
            <button type="button" className="iconbtn" aria-label={`Remove ${label(a)}`} onClick={() => update((n) => { n.rotation.splice(i, 1); })}><X size={16} /></button>
          </li>
        ))}
      </ol>
      {abilities.some((a) => !c.rotation.includes(a)) && (
        <div className="adds">
          {abilities.filter((a) => !c.rotation.includes(a)).map((a) => (
            <button type="button" className="btn" key={a} onClick={() => update((n) => { n.rotation.push(a); })}>
              <Plus size={15} aria-hidden /> {label(a)}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
