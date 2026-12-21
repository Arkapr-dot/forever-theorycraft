// Equipment: a slot list; a slot opens a picker of the items the character can wear there.
import { useMemo, useState } from "react";
import { classes, type ClassInfo } from "../classes";
import type { Character, Stats, Weapon, WeightsResult } from "../engine";
import { epOf, itemEp, type Ep } from "../ep";
import { LEFT_SLOTS, RIGHT_SLOTS, cannotUse, effectNote, enchantsFor, fits, relevant, sourceText, statText, type Item, type ItemDb } from "../items";
import { GameIcon, Modal, label } from "../ui";

const weaponText = (w: Weapon) => `${w.min_damage.toFixed(0)}–${w.max_damage.toFixed(0)} damage · speed ${w.speed.toFixed(2)}${w.dagger ? " · dagger" : ""}`;
const itemWeaponText = (i: Item) => i.weapon ? `${i.weapon.min_damage ?? "?"}–${i.weapon.max_damage ?? "?"} damage · speed ${i.weapon.speed.toFixed(2)}` : "";
const twin: Record<string, string> = { "Finger 1": "Finger 2", "Finger 2": "Finger 1", "Trinket 1": "Trinket 2", "Trinket 2": "Trinket 1", "Main Hand": "Off Hand", "Off Hand": "Main Hand" };

interface Props { c: Character; cls: ClassInfo; stats?: Stats; db?: ItemDb; weights?: WeightsResult; error?: string; update: (fn: (c: Character) => void) => void }

export function Equipment({ c, cls, stats: s, db, weights, error, update }: Props) {
  const ep = useMemo(() => epOf(weights), [weights]);
  const [picking, setPicking] = useState<string>();
  const ranged = cls.data?.auto_attack.ranged ?? false;
  const byId = useMemo(() => new Map(db?.items.map((i) => [i.id, i]) ?? []), [db]);
  const worn = (slot: string) => byId.get(c.gear?.[slot] ?? -1);
  const gearCount = Object.keys(c.gear ?? {}).length;
  // A melee class with Shoot uses ammo for a bow, gun or crossbow too.
  const right = ranged || cls.data?.shoot ? RIGHT_SLOTS : RIGHT_SLOTS.filter((n) => n !== "Ammo");
  // Poisons the class can put on its weapons before the fight.
  const poisons = Object.entries(cls.data?.abilities ?? {}).filter(([, a]) => a.value.weapon_proc).map(([id]) => id);
  const coatOf = (slot: string) => slot === "Main Hand" ? c.weapon_poisons?.[0] : slot === "Off Hand" ? c.weapon_poisons?.[1] : undefined;
  const setCoat = (h: 0 | 1, id: string) => update((n) => {
    const w: [string | null, string | null] = [...(n.weapon_poisons ?? [null, null])];
    w[h] = id || null;
    if (w.some(Boolean)) n.weapon_poisons = w; else delete n.weapon_poisons;
  });

  const standIn = (slot: string): string | undefined => {
    if (!s) return undefined;
    if (slot === (ranged ? "Ranged" : "Main Hand")) return weaponText(s.weapon);
    if (slot === "Ammo" && s.ammo_dps > 0) return `+${s.ammo_dps.toFixed(1)} damage per second`;
    if (slot === "Off Hand" && s.melee?.off_hand) return weaponText(s.melee.off_hand);
    return undefined;
  };

  const row = (slot: string) => {
    const item = worn(slot);
    const stand = item ? undefined : standIn(slot);
    const enchant = c.enchants?.[slot];
    return (
      <button type="button" className={`equiprow${item ? "" : " empty"}`} key={slot} onClick={() => setPicking(slot)}>
        {item?.icon ? <GameIcon icon={item.icon} name={item.name} size={38} /> : <span className={`slotbox${item || stand ? " filled" : ""}`} aria-hidden />}
        <span>
          <small>{slot}</small>
          <b className={item ? `q${item.quality}` : undefined}>{item ? item.name : stand ? (slot === "Ammo" ? "Stand-in ammo" : "Stand-in weapon") : c.gear?.[slot] ? `Item ${c.gear[slot]}` : "Empty"}</b>
          {item && <small className="detail">{[itemWeaponText(item), statText(item.stats)].filter(Boolean).join(" · ")}</small>}
          {stand && <small className="detail">{stand}</small>}
          {enchant && <small className="detail enchant">{enchant}</small>}
          {coatOf(slot) && <small className="detail enchant">{label(coatOf(slot)!)}</small>}
        </span>
      </button>
    );
  };

  return (
    <div className="equipment">
      <div className="equiphead">
        <p className="muted small">{db ? `Pick an item per slot from ${db.items.length} items. An empty weapon slot uses a stand-in weapon that scales with level.` : "Loading the item database…"}</p>
        {gearCount > 0 && <button type="button" className="btn" onClick={() => update((n) => { delete n.gear; delete n.enchants; })}>Remove all gear</button>}
      </div>
      {error && <p className="alert" role="alert">{error}</p>}
      <div className="slots">
        <div>{LEFT_SLOTS.map(row)}</div>
        <div>{right.map(row)}</div>
      </div>
      {poisons.length > 0 && (
        <div className="gearnotes coatings">
          <h3>{cls.id === "shaman" ? "Weapon imbues" : "Weapon poisons"}</h3>
          <p className="muted small">Put on the weapons before the fight. A poison or imbue takes the place of a sharpening stone or weightstone on its weapon.</p>
          {(["Main hand", "Off hand"] as const).map((name, h) => (
            <label key={name} className="cond">{name}{" "}
              <select value={c.weapon_poisons?.[h] ?? ""} onChange={(e) => setCoat(h as 0 | 1, e.target.value)}>
                <option value="">None</option>
                {poisons.map((p) => <option key={p} value={p}>{label(p)}</option>)}
              </select>
            </label>
          ))}
        </div>
      )}
      {s?.gear && (s.gear.active_sets.length > 0 || s.gear.not_simulated.length > 0) && (
        <div className="gearnotes">
          {s.gear.active_sets.length > 0 && <>
            <h3>Set bonuses</h3>
            <ul>{s.gear.active_sets.map((x) => <li key={x.name}>{x.name}: {x.pieces} pieces, {x.bonuses} {x.bonuses === 1 ? "bonus" : "bonuses"} active</li>)}</ul>
          </>}
          {s.gear.not_simulated.length > 0 && <>
            <h3>Not simulated yet</h3>
            <p className="muted small">These effects do not count in the DPS yet.</p>
            <ul>{s.gear.not_simulated.map((x) => <li key={x}>{x}</li>)}</ul>
          </>}
        </div>
      )}
      <Modal open={picking !== undefined} title={picking ?? ""} onClose={() => setPicking(undefined)}>
        {picking && db && <Picker slot={picking} c={c} cls={cls} db={db} byId={byId} ep={ep} update={update} close={() => setPicking(undefined)} />}
      </Modal>
    </div>
  );
}

function Picker({ slot, c, cls, db, byId, ep, update, close }: {
  slot: string; c: Character; cls: ClassInfo; db: ItemDb; byId: Map<number, Item>; ep?: Ep; update: Props["update"]; close: () => void;
}) {
  const ranged = cls.data?.auto_attack.ranged ?? false;
  const dualWield = cls.data?.auto_attack.dual_wield ?? false;
  const [query, setQuery] = useState("");
  const [showAll, setShowAll] = useState(false);
  const current = byId.get(c.gear?.[slot] ?? -1);
  const other = byId.get(c.gear?.[twin[slot]] ?? -1);
  const setNames = useMemo(() => new Map(db.sets.map((x) => [x.id, x.name])), [db]);

  const list = useMemo(() => {
    const q = query.trim().toLowerCase();
    return db.items
      .filter((i) => fits(slot, i.slot) && (!q || i.name.toLowerCase().includes(q)))
      .map((i) => {
        let why = cannotUse(i, slot, c, cls.proficiency, classes);
        if (!why && other) {
          if (other.id === i.id && i.unique) why = "unique: already equipped";
          else if (i.unique_category && other.unique_category === i.unique_category && (i.unique_count ?? 1) <= 1) why = `unique (${i.unique_category}): already equipped`;
        }
        if (!why && slot === "Off Hand" && other?.slot === "Two-Hand") why = "a two-handed weapon is equipped";
        return { i, why, ep: ep ? itemEp(i, slot, ep, ranged, dualWield) : 0, rel: relevant(i, cls.family) };
      })
      .filter((x) => showAll || !x.why)
      // Highest EP first once EP has been calculated, else items that raise this class's damage, then highest item level.
      .sort((a, b) => b.ep - a.ep || Number(b.rel) - Number(a.rel) || b.i.item_level - a.i.item_level || b.i.quality - a.i.quality || a.i.name.localeCompare(b.i.name));
  }, [db, slot, query, showAll, c, cls, other, ep, ranged, dualWield]);

  const equip = (i: Item) => update((n) => {
    n.gear = { ...(n.gear ?? {}), [slot]: i.id };
    // A two-hander takes both hands; a new item drops an enchant that does not fit it.
    if (slot === "Main Hand" && i.slot === "Two-Hand") { delete n.gear["Off Hand"]; if (n.enchants) delete n.enchants["Off Hand"]; }
    const e = n.enchants?.[slot];
    if (e && !enchantsFor(db, i).some((x) => x.name === e)) delete n.enchants![slot];
  });
  const clear = () => update((n) => {
    if (n.gear) { delete n.gear[slot]; if (!Object.keys(n.gear).length) delete n.gear; }
    if (n.enchants) { delete n.enchants[slot]; if (!Object.keys(n.enchants).length) delete n.enchants; }
  });
  const enchants = current ? enchantsFor(db, current) : [];

  return (
    <div className="picker">
      {current && (
        <div className="pickcurrent">
          <span>Worn: <b className={`q${current.quality}`}>{current.name}</b></span>
          {enchants.length > 0 && (
            <label>Enchant{" "}
              <select value={c.enchants?.[slot] ?? ""} onChange={(e) => update((n) => {
                const v = e.target.value;
                n.enchants = { ...(n.enchants ?? {}) };
                if (v) n.enchants[slot] = v; else delete n.enchants[slot];
                if (!Object.keys(n.enchants).length) delete n.enchants;
              })}>
                <option value="">None</option>
                {enchants.map((e) => <option key={e.name} value={e.name}>{e.name}{Object.keys(e.stats).length ? ` (${statText(e.stats)})` : e.effect ? " (not simulated)" : ""}</option>)}
              </select>
            </label>
          )}
          <button type="button" className="btn" onClick={() => { clear(); close(); }}>Remove</button>
        </div>
      )}
      <div className="pickfilter">
        <input type="search" placeholder="Search items" value={query} onChange={(e) => setQuery(e.target.value)} autoFocus />
        <label className="small"><input type="checkbox" checked={showAll} onChange={(e) => setShowAll(e.target.checked)} /> Show items I cannot use</label>
      </div>
      <p className="muted small">{list.length} items{list.length > 200 ? ", the first 200 shown: search to narrow" : ""}. {ep
        ? "Sorted by EP from your last EP calculation: stats in attack power points, weapon damage as 14 attack power per DPS (half in the off hand). Use and proc effects and set bonuses are not counted in EP."
        : "EP not calculated yet: items that raise this class's damage come first, then by item level. Calculate EP (effective points) on the EP tab to sort by it."}</p>
      <ul className="picklist">
        {list.slice(0, 200).map(({ i, why, ep: points }) => (
          <li key={i.id}>
            <button type="button" disabled={!!why} className={i.id === current?.id ? "chosen" : ""} onClick={() => { equip(i); close(); }}>
              {i.icon ? <GameIcon icon={i.icon} name={i.name} size={32} /> : <span className="slotbox" aria-hidden />}
              <span>
                <b className={`q${i.quality}`}>{i.name}</b>{ep && <span className="ep">{points.toFixed(0)} EP</span>}
                <small>Item level {i.item_level}{i.required_level ? ` · level ${i.required_level}` : ""}{i.type ? ` · ${i.type}` : ""}{i.unique ? " · unique" : ""}</small>
                {(i.weapon || Object.keys(i.stats).length > 0 || i.ammo_dps) && <small>{[itemWeaponText(i), i.ammo_dps ? `+${i.ammo_dps} damage per second` : "", statText(i.stats)].filter(Boolean).join(" · ")}</small>}
                {i.effects?.map((e) => <small key={e.text} className="effect">{e.text} <em>({effectNote(i, e)})</em></small>)}
                {i.set_id !== undefined && <small className="set">Set: {setNames.get(i.set_id) ?? i.set}</small>}
                {i.sources.length > 0 && <small className="muted">{i.sources.slice(0, 2).map(sourceText).join(" · ")}{i.sources.length > 2 ? ` · +${i.sources.length - 2} more` : ""}</small>}
                {why && <small className="why">{why}</small>}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
