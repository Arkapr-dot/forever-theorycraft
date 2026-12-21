// The active character: class art, name, level/race/class, talent summary and key stats.
import { ArrowRight, ChevronDown, ChevronRight, BookOpen, Pencil, Network } from "lucide-react";
import { useEffect, useState } from "react";
import { classById, classes, newCharacter, stageOf, type ClassInfo } from "./classes";
import type { Character, ClassData, Stats, Weapon } from "./engine";
import type { Item, ItemDb } from "./items";
import { budget, fit, inTree, spent, treeNames, type Build } from "./talents";
import { classColor, clock } from "./ui";
import hunterArt from "./art/hunter.webp";

/** Ink artwork per class; the others show their initial until they have art. */
/** Class portraits; a class without one shows its initial. */
export const ART: Record<string, string> = { hunter: hunterArt };

interface Props {
  c: Character; cls: ClassInfo; stats?: Stats; manaOut?: number; db?: ItemDb;
  /** True when the shown simulation matches the current character. */
  simulated: boolean;
  setC: (f: (old: Character) => Character) => void;
  openTalents: () => void; openSheet: () => void; manage: () => void;
}

const num = (d: ClassData, name: string) => {
  const v = d.values[name]?.value;
  return typeof v === "number" ? v : 0;
};

/** Mana per 5 s from spirit while not casting, plus mp5 (the engine's formula, from the class data). */
function manaPer5(d: ClassData, spirit: number, mp5: number) {
  const tick = num(d, "mana_tick_seconds") || 2;
  return ((num(d, "spirit_regen_base") + num(d, "spirit_regen_per_spirit") * spirit) * 5) / tick + mp5;
}

/** The melee weapon a hunter weaves with: the worn Main Hand item, when it has damage and a speed. */
function weaveWeapon(i: Item | undefined): Weapon | undefined {
  const w = i?.weapon;
  if (!i || !w || !(w.max_damage! > 0) || !(w.speed > 0)) return undefined;
  const type = i.type ?? "";
  return { min_damage: w.min_damage ?? w.max_damage!, max_damage: w.max_damage!, speed: w.speed, dagger: type === "Dagger", kind: type.toLowerCase().replace(/ /g, "_") };
}

const pretty = (id: string) => id.replace(/_/g, " ").replace(/^./, (x) => x.toUpperCase());

/** Hunter options the engine takes as character settings: a pet and melee weaving. */
function HunterOptions({ c, data, db, setC }: { c: Character; data: ClassData; db?: ItemDb; setC: Props["setC"] }) {
  const families = Object.keys(data.values).filter((k) => k.startsWith("pet_family_damage_")).map((k) => k.slice("pet_family_damage_".length));
  const mainId = c.gear?.["Main Hand"];
  const main = weaveWeapon(db?.items.find((i) => i.id === mainId));
  const weaving = !!c.weave;
  // Keep the weave weapon equal to the worn Main Hand item.
  useEffect(() => {
    if (!weaving || !main) return;
    setC((o) => (o.weave && JSON.stringify(o.weave.weapon) !== JSON.stringify(main) ? { ...o, weave: { ...o.weave, weapon: main } } : o));
  }, [weaving, main && JSON.stringify(main)]);
  const pet = c.pet;
  return (
    <section className="statblock hunteropts">
      <h3>Hunter options</h3>
      <label className="stat">
        <span>Pet</span>
        <select aria-label="Pet family" value={pet?.family ?? ""}
          onChange={(e) => setC((o) => {
            const { pet: _p, ...rest } = o;
            return e.target.value ? { ...rest, pet: { ...(o.pet ?? {}), family: e.target.value } } : rest;
          })}>
          <option value="">None (Lone Wolf)</option>
          {families.map((f) => <option key={f} value={f}>{pretty(f)}</option>)}
        </select>
      </label>
      {pet && (
        <>
          <label className="stat">
            <span>Happiness</span>
            <select aria-label="Pet happiness" value={pet.happiness ?? "happy"}
              onChange={(e) => setC((o) => (o.pet ? { ...o, pet: { ...o.pet, happiness: e.target.value as "happy" } } : o))}>
              <option value="happy">Happy</option><option value="content">Content</option><option value="unhappy">Unhappy</option>
            </select>
          </label>
          <label className="stat" title="Seconds between the pet's white attacks; empty uses the class data's default">
            <span>Pet swing (s)</span>
            <input type="number" min={0.5} max={5} step={0.1} aria-label="Pet swing time" value={pet.swing_seconds ?? ""} placeholder="default"
              onChange={(e) => setC((o) => {
                if (!o.pet) return o;
                const { swing_seconds: _s, ...rest } = o.pet;
                const v = Number(e.target.value);
                return { ...o, pet: e.target.value && v > 0 ? { ...rest, swing_seconds: v } : rest };
              })} />
          </label>
          {(["bite", "claw"] as const).map((id) => (
            <label className="stat" key={id} title="Autocast at the pet's attack times, Bite before Claw; costs Focus">
              <span>Pet {id === "bite" ? "Bite" : "Claw"}</span>
              <input type="checkbox" aria-label={`Pet ${id}`} checked={(pet.abilities ?? []).includes(id)}
                onChange={(e) => setC((o) => {
                  if (!o.pet) return o;
                  const on = new Set(o.pet.abilities ?? []);
                  if (e.target.checked) on.add(id); else on.delete(id);
                  const { abilities: _a, ...rest } = o.pet;
                  const list = (["bite", "claw"] as const).filter((x) => on.has(x));
                  return { ...o, pet: list.length ? { ...rest, abilities: [...list] } : rest };
                })} />
            </label>
          ))}
        </>
      )}
      <label className="stat" title={main ? "Run through the dead zone after an Auto Shot and swing the Main Hand weapon" : "Wear a Main Hand weapon to weave"}>
        <span>Melee weaving</span>
        <input type="checkbox" aria-label="Melee weaving" checked={weaving} disabled={!weaving && !main}
          onChange={(e) => setC((o) => {
            const { weave: _w, ...rest } = o;
            return e.target.checked && main ? { ...rest, weave: { weapon: main } } : rest;
          })} />
      </label>
      <small>Pet: white attack, plus Claw and Bite when ticked (no family abilities). Weaving uses Classic melee numbers; see the results for what is a placeholder.</small>
    </section>
  );
}


const DEMONS = ["imp", "succubus", "voidwalker", "felhunter"];
const STANCES = ["berserker", "battle", "defensive"] as const;

/** Warrior options the engine takes as settings: stance, a shield and the boss attacking back. */
function WarriorOptions({ c, db, setC }: { c: Character; db?: ItemDb; setC: Props["setC"] }) {
  const ba = c.fight.boss_attacks;
  const offId = c.gear?.["Off Hand"];
  const worn = offId !== undefined && !!db?.items.find((i) => i.id === offId);
  const setBoss = (b: Character["fight"]["boss_attacks"]) => setC((o) => {
    const { boss_attacks: _b, ...fight } = o.fight;
    return { ...o, fight: b ? { ...fight, boss_attacks: b } : fight };
  });
  return (
    <section className="statblock hunteropts">
      <h3>Warrior options</h3>
      <label className="stat" title="Abilities of another stance change it and back, and lose rage">
        <span>Stance</span>
        <select aria-label="Stance" value={c.stance ?? "berserker"}
          onChange={(e) => setC((o) => {
            const { stance: _s, ...rest } = o;
            return e.target.value === "berserker" ? rest : { ...rest, stance: e.target.value as typeof STANCES[number] };
          })}>
          {STANCES.map((s) => <option key={s} value={s}>{pretty(s)}</option>)}
        </select>
      </label>
      <label className="stat" title={worn ? "The Off Hand item decides" : "A shield in the off hand: Shield Slam needs it"}>
        <span>Shield</span>
        <input type="checkbox" aria-label="Shield" checked={!!c.shield} disabled={worn}
          onChange={(e) => setC((o) => {
            const { shield: _s, ...rest } = o;
            return e.target.checked ? { ...rest, shield: true } : rest;
          })} />
      </label>
      <label className="stat" title="The boss attacks you: Enrage and Revenge depend on it">
        <span>Boss attacks</span>
        <input type="checkbox" aria-label="Boss attacks" checked={!!ba}
          onChange={(e) => setBoss(e.target.checked ? { interval_seconds: 2 } : undefined)} />
      </label>
      {ba && (
        <>
          <label className="stat"><span>Every (s)</span>
            <input type="number" min={0.5} max={10} step={0.1} aria-label="Boss attack interval" value={ba.interval_seconds}
              onChange={(e) => { const v = Number(e.target.value); if (v > 0) setBoss({ ...ba, interval_seconds: v }); }} />
          </label>
          <label className="stat" title="Blocked, dodged or parried: no damage, no Enrage, opens Revenge"><span>Avoided %</span>
            <input type="number" min={0} max={100} step={1} aria-label="Boss attacks avoided" value={ba.avoided_percent ?? 0}
              onChange={(e) => setBoss({ ...ba, avoided_percent: Math.max(0, Math.min(100, Number(e.target.value) || 0)) })} />
          </label>
        </>
      )}
    </section>
  );
}

/** Warlock options: the summoned demon and the demon sacrificed to Demonic Sacrifice. */
function WarlockOptions({ c, setC }: { c: Character; setC: Props["setC"] }) {
  return (
    <section className="statblock hunteropts">
      <h3>Warlock options</h3>
      <label className="stat">
        <span>Demon</span>
        <select aria-label="Demon" value={c.demon ?? "imp"}
          onChange={(e) => setC((o) => ({ ...o, demon: e.target.value }))}>
          {DEMONS.map((d) => <option key={d} value={d}>{pretty(d)}</option>)}
        </select>
      </label>
      <label className="stat" title="The demon given up to Demonic Sacrifice (needs the talent)">
        <span>Sacrificed</span>
        <select aria-label="Sacrificed demon" value={c.demon_sacrificed ?? ""}
          onChange={(e) => setC((o) => { const { demon_sacrificed: _d, ...rest } = o; return e.target.value ? { ...rest, demon_sacrificed: e.target.value } : rest; })}>
          <option value="">None</option>
          {["imp", "succubus"].map((d) => <option key={d} value={d}>{pretty(d)}</option>)}
        </select>
      </label>
    </section>
  );
}

export function CharacterCard({ c, cls, stats, manaOut, db, simulated, setC, openTalents, openSheet, manage }: Props) {
  const [editing, setEditing] = useState(false);
  const [levelHint, setLevelHint] = useState(false);
  const data = cls.data as ClassData;
  const tree = data.talents;
  const names = tree ? treeNames(tree) : [];
  const per = tree ? names.map((n) => inTree(tree, c.talents ?? {}, n)) : [];
  const top = per.length ? names[per.indexOf(Math.max(...per))] : undefined;
  const total = budget(data, c.level);
  const s = stats;
  // A druid casts only as a Moonkin; every other caster class with spell crit shows spell power.
  const casts = !!data.values.base_spell_crit_percent && (cls.id !== "druid" || c.form === "moonkin");
  const spells = Object.values(data.abilities).some((a) => a.value.spell === true);

  return (
    <aside className="profile" aria-label="Active character" style={{ ["--cls" as string]: classColor[cls.id] ?? "#8a98ca" }}>
      <div className="portrait">
        {ART[cls.id] ? <img src={ART[cls.id]} alt="" /> : <span aria-hidden>{cls.name[0]}</span>}
      </div>
      <div className="identity">
        {editing ? (
          <input className="nameinput" autoFocus defaultValue={c.name} aria-label="Character name" maxLength={40}
            onBlur={(e) => { const v = e.target.value.trim(); setC((o) => ({ ...o, name: v || o.name })); setEditing(false); }}
            onKeyDown={(e) => { if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur(); }} />
        ) : (
          <div className="namerow">
            <h2 className="who">{c.name}</h2>
            <button type="button" className="iconbtn" aria-label="Rename" title="Rename" onClick={() => setEditing(true)}><Pencil size={16} /></button>
          </div>
        )}
        <div className="idline">
          <label className="inline">
            Level
            <input type="number" min={1} max={60} value={c.level} aria-label="Level" aria-describedby={levelHint ? "levelhint" : undefined}
              onBlur={() => setLevelHint(false)}
              onChange={(e) => { const v = Number(e.target.value); setLevelHint(!(v >= 1 && v <= 60)); setC((o) => newCharacter(cls, o.race, v || 1, o)); }} />
          </label>
          <span aria-hidden>·</span>
          <label className="inline pick">
            <span>{cls.races.find((r) => r.id === c.race)?.name ?? "Race"}</span>
            <ChevronDown size={14} aria-hidden />
            <select value={c.race ?? ""} aria-label="Race" onChange={(e) => setC((o) => newCharacter(cls, e.target.value, o.level, o))}>
              {cls.races.map((r) => (
                <option key={r.id} value={r.id} disabled={r.status === "missing"} title={r.note}>
                  {r.name}{r.status === "missing" ? " (no data yet)" : r.status === "placeholder" ? " (estimated)" : ""}
                </option>
              ))}
            </select>
          </label>
          <label className="inline pick classname">
            <span>{cls.name}</span>
            <ChevronDown size={14} aria-hidden />
            <select value={cls.id} aria-label="Class" onChange={(e) => setC((o) => newCharacter(classById(e.target.value), o.race, o.level, o))}>
              {classes.map((k) => <option key={k.id} value={k.id} disabled={!k.ready}>{k.name} · {k.ready ? stageOf[k.id] ?? "alpha" : "coming soon"}</option>)}
            </select>
          </label>
        </div>
        {levelHint && <small id="levelhint" className="stalenote" role="status">Level must be 1 to 60.</small>}
        {cls.altForms && (
          <div className="seg formseg" role="group" aria-label="Form">
            {[{ id: "", name: "Cat" }, ...cls.altForms].map((f) => (
              <button key={f.id} type="button" className={(c.form ?? "") === f.id ? "chosen" : ""} aria-pressed={(c.form ?? "") === f.id}
                onClick={() => setC((o) => {
                  const alt = cls.altForms!.find((x) => x.id === f.id);
                  const { form: _f, rotation_conditions: _k, ...rest } = o;
                  const talents = (b: Build) => (tree ? fit(tree, data, b, o.level) : {});
                  return alt
                    ? { ...rest, form: alt.id, rotation: [...alt.rotation], talents: alt.talents ? talents(alt.talents) : cls.altForms!.find((x) => x.id === o.form)?.talents ? talents(cls.talents) : o.talents,
                        ...(alt.conditions && { rotation_conditions: structuredClone(alt.conditions) }) }
                    : { ...rest, rotation: [...cls.rotation], talents: talents(cls.talents) };
                })}>{f.name}</button>
            ))}
          </div>
        )}
      </div>

      <div className="cardbody">
        {tree && (
          <button type="button" className="spec" onClick={openTalents} aria-label="Open the talent tree">
            <span className="spread">
              <span className="row"><Network size={17} aria-hidden /><b>{spent(c.talents ?? {}) ? top : "No talents"}</b></span>
              <span className="row sub">{per.join(" / ")} <ChevronRight size={15} aria-hidden /></span>
            </span>
            <span className="treebar" aria-hidden>
              {per.map((p, i) => <span key={names[i]} style={{ width: `${total ? (100 * p) / Math.max(total, 51) : 0}%`, background: `var(--bar${i})` }} />)}
            </span>
            <small>{c.level < 10 ? "Talent points start at level 10" : `${spent(c.talents ?? {})} of ${total} points spent`}</small>
          </button>
        )}

        {data.values.pet_swing_seconds && <HunterOptions c={c} data={data} db={db} setC={setC} />}
        {cls.id === "warrior" && <WarriorOptions c={c} db={db} setC={setC} />}
        {cls.id === "warlock" && <WarlockOptions c={c} setC={setC} />}

        <details className="builddetails" open={!window.matchMedia("(max-width: 660px)").matches}>
        <summary>Build details</summary>
        <section className="statblock">
          <h3>Offense</h3>
          {casts && !spells
            ? <div className="stat" title="Spell damage from gear and buffs"><span>Spell power</span><b>{s ? s.spell_power.toFixed(0) : "–"}</b></div>
            : <div className="stat"><span>Attack power</span><b>{s ? s.attack_power.toFixed(0) : "–"}</b></div>}
          <div className="stat"><span>Critical strike</span><b>{s ? `${s.sheet_crit_percent.toFixed(2)}%` : "–"}</b></div>
          <div className="stat"><span>Hit</span><b>{s ? `+${s.hit_percent.toFixed(1)}%` : "–"}</b></div>
          {spells && <div className="stat" title="Holy damage from gear and talents, before the share each spell uses"><span>Spell damage</span><b>{s ? s.spell_power.toFixed(0) : "–"}</b></div>}
          {spells && <div className="stat" title="Spell crit against the chosen target, from intellect, gear and talents"><span>Spell crit</span><b>{s ? `${s.spell_crit_percent.toFixed(2)}%` : "–"}</b></div>}
          <div className="stat"><span>{data.auto_attack.ranged ? "Ranged speed" : "Attack speed"}</span><b>{s ? `${s.attack_interval.toFixed(2)} s` : "–"}</b></div>
        </section>

        {s?.energy || (!s && data.values.energy_max && c.form !== "moonkin") ? (
          <section className="statblock">
            <h3>Resources</h3>
            <div className="stat"><span>Energy</span><b>{s?.energy ? s.energy.max.toFixed(0) : "–"}</b></div>
            <div className="stat" title="No five-second rule: energy refills in fixed ticks"><span>Energy per second</span><b>{s?.energy ? (s.energy.per_tick / s.energy.tick_seconds).toFixed(1) : "–"}</b></div>
          </section>
        ) : data.values.rage_max ? (
          <section className="statblock">
            <h3>Resources</h3>
            <div className="stat" title="Rage comes from hits dealt and taken and does not regenerate"><span>Rage cap</span><b>{String(data.values.rage_max.value)}</b></div>
          </section>
        ) : (
        <section className="statblock">
          <h3>Resources</h3>
          <div className="stat"><span>Mana pool</span><b>{s ? s.mana.toLocaleString("en-US", { maximumFractionDigits: 0 }) : "–"}</b></div>
          <div className="stat" title="Spirit regeneration while not casting, plus mp5"><span>Mana per 5 sec</span><b>{s ? manaPer5(data, s.spirit, c.mp5).toFixed(1) : "–"}</b></div>
          <div className={`stat${manaOut !== undefined ? " warn" : ""}`} title="First fight: when mana first drops below 250">
            <span>Mana runs out</span><b>{simulated ? (manaOut !== undefined ? clock(manaOut) : "Never") : "Simulate"}</b>
          </div>
        </section>
        )}
        </details>

        <button type="button" className="detailslink" onClick={openSheet} disabled={!stats}>
          <span className="row"><BookOpen size={17} aria-hidden /> Character details</span><ChevronRight size={16} aria-hidden />
        </button>
        <button type="button" className="managelink" onClick={manage}>Manage characters <ArrowRight size={15} aria-hidden /></button>
      </div>
    </aside>
  );
}
