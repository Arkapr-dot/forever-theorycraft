// Equipment slots. Items arrive with the item database (M8); only the stand-in weapon and ammo exist.
import type { Stats } from "../engine";

const left = ["Head", "Neck", "Shoulders", "Back", "Chest", "Wrists", "Main hand", "Off hand", "Ranged"];
const right = ["Hands", "Waist", "Legs", "Feet", "Ring I", "Ring II", "Trinket I", "Trinket II", "Ammo"];

export function Equipment({ stats: s }: { stats?: Stats }) {
  const filled: Record<string, [string, string]> = s ? {
    Ranged: ["Stand-in weapon", `${s.weapon.min_damage.toFixed(0)}–${s.weapon.max_damage.toFixed(0)} damage · speed ${s.weapon.speed.toFixed(2)}`],
    ...(s.ammo_dps > 0 ? { Ammo: ["Stand-in ammo", `+${s.ammo_dps.toFixed(1)} damage per second`] } : {}),
  } : {};
  const slot = (name: string) => {
    const item = filled[name];
    return (
      <div className={`equiprow${item ? "" : " empty"}`} key={name}>
        <span className={`slotbox${item ? " filled" : ""}`} aria-hidden />
        <span>
          <small>{name}</small>
          <b>{item ? item[0] : "Empty"}</b>
          {item && <small className="detail">{item[1]}</small>}
        </span>
      </div>
    );
  };
  return (
    <div className="equipment">
      <p className="muted small">Gear comes with the item database (milestone M8). Until then the character wears nothing but a stand-in weapon that scales with level.</p>
      <div className="slots">
        <div>{left.map(slot)}</div>
        <div>{right.map(slot)}</div>
      </div>
    </div>
  );
}
