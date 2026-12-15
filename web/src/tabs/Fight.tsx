// Fight settings: the target for a custom fight, and how many fights to average.
import { bossGaps, findBoss, phaseTimes } from "../bosses";
import { CUSTOM, fightFields, type ClassInfo } from "../classes";
import type { Character, SimResult } from "../engine";
import { clock } from "../ui";

export function Fight({ c, cls, sim, update }: { c: Character; cls: ClassInfo; sim?: SimResult; update: (fn: (c: Character) => void) => void }) {
  const custom = c.boss === CUSTOM;
  const b = findBoss(c.boss)?.boss;
  // A raid boss sets level, armor and duration; only the averaging fields stay editable.
  const fields = custom ? fightFields : fightFields.slice(3);
  const gaps = b?.ready ? bossGaps(b, cls.family) : [];
  return (
    <div className="fightpage">
      <section>
        <h2>{custom ? "Custom target" : b?.name}</h2>
        {b?.ready && b.phase_seconds ? (() => {
          const [ground, air] = phaseTimes(b);
          return (
            <p className="muted">
              Level +{b.level_diff?.value} · armor {b.armor?.value} · kill time {clock(b.kill_seconds!.value)} (typical full raid) · enrage {clock(b.enrage_seconds?.value ?? 0)}.
              Ground until {clock(ground)}, in the air until {clock(air)}, then ground again. Damage uptime over the fight: {sim ? `${sim.uptime_percent.toFixed(0)}%` : "–"}.
            </p>
          );
        })() : <p className="muted">Set the target by hand. Pick a raid boss in the encounter header to use its level, armor and kill time.</p>}
      </section>
      <section className="fields">
        {fields.map((fd) => (
          <label key={fd.name}>
            <span>{fd.name}{fd.hint && <small> {fd.hint}</small>}</span>
            <input type="number" inputMode="decimal" step={fd.step ?? 1} value={fd.get(c)}
              onChange={(e) => update((n) => fd.set(n, Number(e.target.value) || 0))} />
          </label>
        ))}
      </section>
      {gaps.length > 0 && (
        <section>
          <h3>Boss model values</h3>
          <ul className="gaplist small">{gaps.map((g) => <li key={g.name}><b>{g.name}</b> <span className={`tag ${g.status}`}>{g.status}</span> {g.note}</li>)}</ul>
        </section>
      )}
    </div>
  );
}
