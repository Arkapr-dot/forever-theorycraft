// The ability priority: the first usable ability wins.
import { ArrowDown, ArrowUp, GripVertical, Plus, SlidersHorizontal, X } from "lucide-react";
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

type NumKey = "min_energy" | "max_energy" | "min_combo_points" | "max_combo_points" | "min_mana_percent" | "refresh_below";
type IdKey = "buff_up" | "buff_down" | "ready" | "not_ready";

/** A short summary of an entry's conditions beyond the target count, for example "energy ≥ 60 · 5+ CP · Slice and dice up". */
function summary(k?: RotationCondition) {
  if (!k) return "";
  const out: string[] = [];
  if (k.min_energy !== undefined) out.push(`energy ≥ ${k.min_energy}`);
  if (k.max_energy !== undefined) out.push(`energy ≤ ${k.max_energy}`);
  if (k.min_combo_points !== undefined) out.push(`${k.min_combo_points}+ CP`);
  if (k.max_combo_points !== undefined) out.push(`≤ ${k.max_combo_points} CP`);
  if (k.min_mana_percent !== undefined) out.push(`mana ≥ ${k.min_mana_percent}%`);
  if (k.refresh_below !== undefined) out.push(`refresh ≤ ${k.refresh_below} s left`);
  if (k.buff_up) out.push(`${label(k.buff_up)} up`);
  if (k.buff_down) out.push(`${label(k.buff_down)} down`);
  if (k.ready) out.push(`${label(k.ready)} ready`);
  if (k.not_ready) out.push(`${label(k.not_ready)} not ready`);
  return out.join(" · ");
}

export function Rotation({ c, data, update }: { c: Character; data: ClassData; update: (fn: (c: Character) => void) => void }) {
  const [dragFrom, setDragFrom] = useState<number>();
  const [editing, setEditing] = useState<string>();
  const vals = Object.values(data.abilities).map((x) => x.value);
  const usesEnergy = vals.some((v) => v.energy_cost !== undefined);
  const usesCombo = vals.some((v) => v.finisher);
  const usesMana = vals.some((v) => v.mana_cost !== undefined);
  const lasts = (a: string) => Boolean(data.abilities[a]?.value.buff || data.abilities[a]?.value.dot);
  const hasCooldown = (a: string) => Number(data.abilities[a]?.value.cooldown ?? 0) > 0;
  /** Sets or clears one condition field of entry `a`. */
  const setCond = (a: string, key: NumKey | IdKey, value: number | string | undefined) => update((n) => {
    const all = { ...(n.rotation_conditions ?? {}) };
    const next: RotationCondition = { ...(all[a] ?? {}) };
    if (value === undefined || value === "" || (typeof value === "number" && Number.isNaN(value))) delete next[key];
    else (next as Record<string, number | string>)[key] = value;
    if (Object.keys(next).length) all[a] = next; else delete all[a];
    n.rotation_conditions = all;
  });
  const num = (a: string, key: NumKey, text: string, step = 1) => (
    <label className="cond">
      <span>{text}</span>
      <input type="number" min={0} step={step} inputMode="decimal" value={c.rotation_conditions?.[a]?.[key] ?? ""}
        onChange={(e) => setCond(a, key, e.target.value === "" ? undefined : Number(e.target.value))} />
    </label>
  );
  const pick = (a: string, key: IdKey, text: string, options: string[]) => (
    <label className="cond">
      <span>{text}</span>
      <select value={c.rotation_conditions?.[a]?.[key] ?? ""} onChange={(e) => setCond(a, key, e.target.value || undefined)}>
        <option value="">—</option>
        {options.filter((o) => o !== a).map((o) => <option key={o} value={o}>{label(o)}</option>)}
      </select>
    </label>
  );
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
      <p className="muted small">Every moment, the first ability in this list that is ready and affordable is used, if its “When” fits the targets in reach (adds next to the boss count) and all its conditions hold. Conditions (the sliders button) make the list a decision tree: pool energy, wait for combo points, refresh a buff before it runs out, or wait on another buff or cooldown. {label(data.auto_attack.name)} runs on its own. Drag to reorder.</p>
      <ol className="rot">
        {c.rotation.map((a, i) => (
          <li key={a} draggable title={String(data.abilities[a]?.note ?? "")}
            onDragStart={() => setDragFrom(i)} onDragOver={(e) => e.preventDefault()}
            onDrop={() => { if (dragFrom !== undefined) move(dragFrom, i); setDragFrom(undefined); }}>
            <GripVertical size={16} className="grip" aria-hidden />
            <span className="rank">{i + 1}</span>
            <GameIcon icon={iconOf(data, a)} name={label(a)} size={30} dim={needsTalent(a)} />
            <span className="abname">{label(a)}{needsTalent(a) && <small> · needs talent</small>}
              {summary(c.rotation_conditions?.[a]) && <small className="condsum">{summary(c.rotation_conditions?.[a])}</small>}</span>
            {!data.abilities[a]?.value.weapon_proc && (
              <select className="when" aria-label={`When to use ${label(a)}`} value={whenOf(c.rotation_conditions?.[a])}
                title="Adds in reach count as extra targets; the boss counts as one"
                onChange={(e) => update((n) => {
                  const cond = when.find((w) => w.id === e.target.value)?.cond;
                  const all = { ...(n.rotation_conditions ?? {}) };
                  // Keep the other conditions; only the target count changes here.
                  const { min_targets: _lo, max_targets: _hi, ...keep } = all[a] ?? {};
                  const next = { ...keep, ...(cond ?? {}) };
                  if (Object.keys(next).length) all[a] = next; else delete all[a];
                  n.rotation_conditions = all;
                })}>
                {when.map((w) => <option key={w.id} value={w.id}>{w.text}</option>)}
              </select>
            )}
            {!data.abilities[a]?.value.weapon_proc && (
              <button type="button" className={`iconbtn${editing === a ? " on" : ""}`} aria-label={`Conditions for ${label(a)}`} aria-expanded={editing === a}
                title="Conditions" onClick={() => setEditing(editing === a ? undefined : a)}><SlidersHorizontal size={16} /></button>
            )}
            <button type="button" className="iconbtn" aria-label={`Move ${label(a)} up`} disabled={i === 0} onClick={() => move(i, i - 1)}><ArrowUp size={16} /></button>
            <button type="button" className="iconbtn" aria-label={`Move ${label(a)} down`} disabled={i === c.rotation.length - 1} onClick={() => move(i, i + 1)}><ArrowDown size={16} /></button>
            <button type="button" className="iconbtn" aria-label={`Remove ${label(a)}`} onClick={() => update((n) => { n.rotation.splice(i, 1); })}><X size={16} /></button>
            {editing === a && (
              <div className="conds" draggable onDragStart={(e) => { e.preventDefault(); e.stopPropagation(); }}>
                {usesEnergy && num(a, "min_energy", "Energy at least")}
                {usesEnergy && num(a, "max_energy", "Energy at most")}
                {usesCombo && num(a, "min_combo_points", "Combo points at least")}
                {usesCombo && num(a, "max_combo_points", "Combo points at most")}
                {usesMana && num(a, "min_mana_percent", "Mana at least %")}
                {lasts(a) && num(a, "refresh_below", "Refresh with s left", 0.5)}
                {pick(a, "buff_up", "Only while up", c.rotation.filter(lasts))}
                {pick(a, "buff_down", "Only while down", c.rotation.filter(lasts))}
                {pick(a, "ready", "Only when ready", c.rotation.filter(hasCooldown))}
                {pick(a, "not_ready", "Only when not ready", c.rotation.filter(hasCooldown))}
              </div>
            )}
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
