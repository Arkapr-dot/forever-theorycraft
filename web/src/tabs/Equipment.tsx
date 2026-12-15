// Equipment slots. Items arrive with the item database (M8); only the stand-in weapon and ammo exist.
import type { Stats, Weapon } from "../engine";

const leftSlots = ["Head", "Neck", "Shoulders", "Back", "Chest", "Wrists", "Main hand", "Off hand", "Ranged"];
const rightSlots = ["Hands", "Waist", "Legs", "Feet", "Ring I", "Ring II", "Trinket I", "Trinket II", "Ammo"];

const weaponText = (w: Weapon) => `${w.min_damage.toFixed(0)}–${w.max_damage.toFixed(0)} damage · speed ${w.speed.toFixed(2)}${w.dagger ? " · dagger" : ""}`;

export function Equipment({ stats: s, ranged }: { stats?: Stats; ranged: boolean }) {
  // A ranged class wields its stand-in weapon and ammo in the ranged slots; a melee class in the hands.
  const filled: Record<string, [string, string]> = s ? (ranged ? {
    Ranged: ["Stand-in weapon", weaponText(s.weapon)],
    ...(s.ammo_dps > 0 ? { Ammo: ["Stand-in ammo", `+${s.ammo_dps.toFixed(1)} damage per second`] } : {}),
  } : {
    "Main hand": ["Stand-in weapon", weaponText(s.weapon)],
    ...(s.melee?.off_hand ? { "Off hand": ["Stand-in weapon", `${weaponText(s.melee.off_hand)} · ${(s.melee.off_hand_damage_multiplier * 100).toFixed(0)}% damage`] } : {}),
  }) : {};
  const left = ranged ? leftSlots : leftSlots.filter((n) => n !== "Ranged");
  const right = ranged ? rightSlots : rightSlots.filter((n) => n !== "Ammo");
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
