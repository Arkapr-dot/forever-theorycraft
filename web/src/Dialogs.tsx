// Dialog contents: the full character sheet and the list of values not yet verified.
import { bossGaps, findBoss } from "./bosses";
import { useState } from "react";
import { classById, classes, newCharacter, stageOf, versionOf, type ClassInfo } from "./classes";
import type { Character, ClassData, Gap, Stats } from "./engine";
import { label } from "./ui";

export function CharacterSheet({ s, race }: { s: Stats; race?: string }) {
  const sheet: [string, string][] = [
    ["Strength", s.strength.toFixed(0)], ["Agility", s.agility.toFixed(0)], ["Stamina", s.stamina.toFixed(0)],
    ["Intellect", s.intellect.toFixed(0)], ["Spirit", s.spirit.toFixed(0)],
    ["Health", s.health.toFixed(0)], s.energy ? ["Energy", s.energy.max.toFixed(0)] : ["Mana", s.mana.toFixed(0)],
    ["Attack power", s.attack_power.toFixed(0)], ["Critical strike", `${s.sheet_crit_percent.toFixed(2)}%`],
    ["Hit", `+${s.hit_percent.toFixed(1)}%`], ["Attack interval", `${s.attack_interval.toFixed(2)} s`],
  ];
  const boss: [string, string][] = [
    ["Crit chance", `${s.crit_percent.toFixed(2)}%`],
    ...(s.spell_crit_percent > 0 ? [["Spell crit chance", `${s.spell_crit_percent.toFixed(2)}%`], ["Spell damage", s.spell_power.toFixed(0)]] as [string, string][] : []),
    ["Miss chance", `${s.miss_percent.toFixed(2)}%`], ["Hit to cap", `${s.hit_cap_percent.toFixed(1)}%`],
    ...(s.melee ? [
      ["Auto-attack miss", `${s.melee.auto_miss_percent.toFixed(2)}%`], ["Dodge", `${s.melee.dodge_percent.toFixed(2)}%`],
      ["Glancing blow", `${s.melee.glance_percent.toFixed(1)}% for ${(s.melee.glance_low * 100).toFixed(0)}–${(s.melee.glance_high * 100).toFixed(0)}%`],
    ] as [string, string][] : []),
    ...(s.melee?.off_hand_table ? [
      ["Off-hand miss", `${s.melee.off_hand_table.auto_miss_percent.toFixed(2)}%`], ["Off-hand dodge", `${s.melee.off_hand_table.dodge_percent.toFixed(2)}%`],
      ["Off-hand glancing", `${s.melee.off_hand_table.glance_percent.toFixed(1)}% for ${(s.melee.off_hand_table.glance_low * 100).toFixed(0)}–${(s.melee.off_hand_table.glance_high * 100).toFixed(0)}%`],
    ] as [string, string][] : []),
  ];
  return (
    <div className="sheet">
      {race === "placeholder" && <p className="muted small">Base stats are estimated for this race and class.</p>}
      <dl>{sheet.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      <h4>Against this boss</h4>
      <p className="muted small">The numbers the simulation uses: a boss above your level lowers crit and needs more hit.</p>
      <dl>{boss.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      <p className="muted small">Weapon: {s.weapon.min_damage.toFixed(0)}–{s.weapon.max_damage.toFixed(0)} damage, {s.weapon.speed.toFixed(1)} s{s.ammo_dps > 0 ? `, ammo ${s.ammo_dps.toFixed(1)} DPS` : ""}.
        {s.melee?.off_hand && ` Off hand: ${s.melee.off_hand.min_damage.toFixed(0)}–${s.melee.off_hand.max_damage.toFixed(0)} damage, ${s.melee.off_hand.speed.toFixed(1)} s, ${(s.melee.off_hand_damage_multiplier * 100).toFixed(0)}% of normal damage.`}</p>
    </div>
  );
}

const groups: { status: Gap["status"]; title: string }[] = [
  { status: "conflict", title: "Sources disagree: check in game" },
  { status: "placeholder", title: "No source found: check in game" },
  { status: "sourced", title: "From a public source, not yet checked in game" },
];

export function Assumptions({ c, cls, gaps, data }: { c: Character; cls: ClassInfo; gaps: Gap[]; data: ClassData }) {
  const info = (g: Gap) => (g.name.startsWith("ability:") ? data.abilities[g.name.slice(8)] : data.values[g.name]);
  const b = findBoss(c.boss)?.boss;
  const boss = b?.ready ? bossGaps(b, cls.family) : [];
  return (
    <div className="gaplist">
      <p className="muted small">Every number comes from <code>data/{cls.id}/class.json</code> and is marked verified, sourced, conflict or placeholder. Results are estimates until every value is checked in WoW Forever.</p>
      {gaps.length === 0 && boss.length === 0 && <p>All values used are verified.</p>}
      {groups.map(({ status, title }) => {
        const list = gaps.filter((g) => g.status === status);
        return list.length === 0 ? null : (
          <section key={status}>
            <h3>{title} <small>{list.length}</small></h3>
            <ul>
              {list.map((g) => (
                <li key={g.name}><b>{label(g.name.replace("ability:", ""))}</b> {info(g)?.note}{g.source && <small> ({g.source})</small>}</li>
              ))}
            </ul>
          </section>
        );
      })}
      {boss.length > 0 && (
        <section>
          <h3>{b!.name} model <small>{boss.length}</small></h3>
          <ul>{boss.map((g) => <li key={g.name}><b>{g.name}</b> <span className={`tag ${g.status}`}>{g.status}</span> {g.note}</li>)}</ul>
        </section>
      )}
    </div>
  );
}

/** Makes a character: name, class, a race that class can be, and a note on the planned talent specialization (not simulated yet). */
export function NewCharacter({ onCreate }: { onCreate: (c: Character) => void }) {
  const [name, setName] = useState("");
  const [classId, setClassId] = useState(classes.find((k) => k.ready)!.id);
  const cls = classById(classId);
  const [race, setRace] = useState<string>();
  const usable = cls.races.filter((r) => r.status !== "missing");
  const raceId = usable.some((r) => r.id === race) ? race : (usable.find((r) => r.id === cls.defaultRace) ?? usable[0])?.id;
  const [note, setNote] = useState("");
  const submit = () => {
    if (!name.trim()) return;
    const c = newCharacter(cls, raceId, 60);
    onCreate({ ...c, name: name.trim(), ...(note.trim() ? { spec_note: note.trim() } : {}) });
  };
  return (
    <form className="newchar" onSubmit={(e) => { e.preventDefault(); submit(); }}>
      <label>Name
        <input autoFocus value={name} maxLength={40} aria-label="Name" onChange={(e) => setName(e.target.value)} />
      </label>
      <label>Class
        <select value={classId} aria-label="Class" onChange={(e) => setClassId(e.target.value)}>
          {classes.map((k) => <option key={k.id} value={k.id} disabled={!k.ready}>{k.name} · {k.ready ? versionOf[k.id] ?? stageOf[k.id] ?? "alpha" : "coming soon"}</option>)}
        </select>
      </label>
      <label>Race
        <select value={raceId ?? ""} aria-label="Race" onChange={(e) => setRace(e.target.value)}>
          {cls.races.map((r) => (
            <option key={r.id} value={r.id} disabled={r.status === "missing"} title={r.note}>
              {r.name}{r.status === "missing" ? " (no data yet)" : r.status === "placeholder" ? " (estimated)" : ""}
            </option>
          ))}
        </select>
      </label>
      <label>Talent specialization
        <input value={note} maxLength={80} aria-label="Talent specialization" placeholder="e.g. Beast Mastery, 31/20/0"
          onChange={(e) => setNote(e.target.value)} />
        <small>A note for you. The simulation does not use it yet.</small>
      </label>
      <button type="submit" className="primary" disabled={!name.trim()}>Create</button>
    </form>
  );
}
