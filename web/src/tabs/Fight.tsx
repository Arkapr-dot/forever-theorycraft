// Fight settings: the target for a custom fight, buffs and debuffs, and how many fights to average.
import { bossGaps, findBoss, phaseTimes } from "../bosses";
import { buffsFor, describeBuff, presetBuffs, presetOf, presets, toggleBuff, type BuffDef } from "../buffs";
import { CUSTOM, fightFields, type ClassInfo } from "../classes";
import type { Character, Goal, SimResult } from "../engine";
import { clock } from "../ui";

const mechanicLabel: Record<string, string> = {
  move: "Moving", adds: "On adds", pause: "Short pause", swap: "Target swap", range: "Out of range", off: "No target", double: "Takes double damage",
};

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
        {b?.ready ? (
          <p className="muted">
            Level +{b.level_diff?.value} · armor {b.armor?.value} · kill time {clock(b.kill_seconds!.value)} (typical kill)
            {b.enrage_seconds ? ` · enrage ${clock(b.enrage_seconds.value)}` : ""}{b.health ? ` · ${(b.health.value / 1e6).toFixed(2)} million health` : ""}.
            {b.phase_seconds && (() => { const [ground, air] = phaseTimes(b); return ` Ground until ${clock(ground)}, in the air until ${clock(air)}, then ground again.`; })()}
            {" "}Time with full access: {sim ? `${sim.uptime_percent.toFixed(0)}%` : "–"}, ranged only: {sim ? `${(sim.ranged_only_percent ?? 0).toFixed(0)}%` : "–"}, no access: {sim ? `${Math.max(0, 100 - sim.uptime_percent - (sim.ranged_only_percent ?? 0)).toFixed(0)}%` : "–"}.
          </p>
        ) : <p className="muted">Set the target by hand. Pick a raid boss in the encounter header to use its level, armor and kill time.</p>}
        {b?.mechanics && (
          <ul className="small mechlist">
            {b.mechanics.value.map((m, i) => (
              <li key={i}>{mechanicLabel[m.kind] ?? m.kind}: from {typeof m.start === "number" ? clock(m.start) : m.start.startsWith("end-") ? `${m.start.slice(4)} s before the end` : `${m.start} of the fight`}
                {m.repeat_seconds ? `, every ${m.repeat_seconds} s` : ", once"}, {m.length_seconds} s, {m.kind === "adds" && m.count
                  ? `${m.count} adds${m.cleave ? " in cleave reach (you stay on the boss)" : " away from the boss"}${m.add_status && m.add_status !== "verified" ? ` (${m.add_status})` : ""}`
                  : `${Math.round(m.affected * 100)}% of players`}</li>
            ))}
          </ul>
        )}
      </section>
      <section className="fields">
        {fields.map((fd) => (
          <label key={fd.name}>
            <span>{fd.name}{fd.hint && <small> {fd.hint}</small>}</span>
            <input type="number" inputMode="decimal" step={fd.step ?? 1} value={fd.get(c)}
              onChange={(e) => update((n) => fd.set(n, Number(e.target.value) || 0))} />
          </label>
        ))}
        <label>
          <span>Optimize for<small> EP and rotation search</small></span>
          <select value={c.fight.goal ?? "all_targets"} onChange={(e) => update((n) => { n.fight.goal = e.target.value as Goal; })}>
            <option value="all_targets">Total damage (boss and adds)</option>
            <option value="boss">Boss damage only</option>
          </select>
        </label>
      </section>
      <Buffs c={c} family={cls.family} update={update} />
      <section>
        <h3>What these mean</h3>
        <dl className="legendlist small">
          {custom && <>
            <dt>Target levels above you</dt><dd>Raid bosses are 3 levels above a level 60 player. Each level makes your shots miss more and crit less.</dd>
            <dt>Target armor</dt><dd>Armor reduces physical damage (Auto Shot, Aimed Shot, Multi-Shot, Sniper Shot). Serpent Sting and Arcane Shot ignore it.</dd>
            <dt>Duration</dt><dd>How long the fight lasts. Longer fights depend more on mana.</dd>
          </>}
          <dt>Total and boss DPS</dt>
          <dd>When adds stand in reach of the boss, abilities that hit several targets (Multi-Shot: up to 3) also hit them. The big number is then total DPS (boss and adds); boss DPS stands beside it. Each rotation entry's “When” decides whether it is used with adds up, alone, or always. “Optimize for” sets which of the two EP and the rotation search maximise.</dd>
          <dt>Precast</dt>
          <dd>How much of your first cast-time ability you start before the pull. At 50%, a 2 s Aimed Shot lands 1 s into the fight, and its cooldown counts from the real start. 0 turns it off; it does nothing for a rotation without cast times.</dd>
          <dt>Fights to average</dt>
          <dd>The simulator plays the same fight many times. Each fight has its own random hits, crits and misses, and the DPS shown is the average. More fights give a steadier number (a smaller ±) but take longer. 1,000 is enough for most uses; use 10,000 or more to compare two builds that are close.</dd>
          <dt>Random seed</dt>
          <dd>The starting number for the dice rolls. The same seed and the same setup always give exactly the same result, so a change you make is not hidden by luck. Change the seed to play a different set of random fights.</dd>
        </dl>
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

const groupTitle: [BuffDef["group"], string][] = [["raid", "Raid buffs"], ["debuff", "Boss debuffs"], ["consumable", "Consumables"]];

/** Raid buffs, boss debuffs and consumables: a preset or one by one. */
function Buffs({ c, family, update }: { c: Character; family: string; update: (fn: (c: Character) => void) => void }) {
  const on = c.buffs ?? [];
  const list = buffsFor(family);
  const current = presetOf(family, on);
  return (
    <section className="bufflist">
      <h3>Buffs and debuffs</h3>
      <p className="muted small">What the rest of the raid gives you. Buffs that do not stack replace each other. Values marked sourced or placeholder are not checked in game yet.</p>
      <div className="seg" role="group" aria-label="Buff preset">
        {presets.map(([id, name]) => (
          <button key={id} type="button" className={current === id ? "chosen" : ""} aria-pressed={current === id}
            onClick={() => update((n) => { n.buffs = presetBuffs(family, id); })}>{name}</button>
        ))}
      </div>
      <div className="buffgroups">
        {groupTitle.map(([group, title]) => {
          const items = list.filter((b) => b.group === group);
          return items.length > 0 && (
            <fieldset key={group}>
              <legend>{title}</legend>
              {items.map((b) => (
                <label key={b.id} className="buff" title={[b.note, b.effect, b.source].filter(Boolean).join("\n")}>
                  <input type="checkbox" checked={on.includes(b.id)} onChange={() => update((n) => { n.buffs = toggleBuff(n.buffs ?? [], b.id); })} />
                  <span><b>{b.name}</b> {b.status !== "verified" && <span className={`tag ${b.status}`}>{b.status}</span>}<small>{describeBuff(b)}</small></span>
                </label>
              ))}
            </fieldset>
          );
        })}
      </div>
    </section>
  );
}
