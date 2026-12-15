// EP (effective points): what one point of a stat adds, in points of attack
// power (1 attack power = 1.00 EP), measured by the simulation for this
// character and fight. Casters, with no attack power, count in their first stat.
import type { WeightsResult } from "./engine";
import type { Item } from "./items";

export interface Ep { base: string; per: Record<string, number> }

export function epOf(w?: WeightsResult): Ep | undefined {
  if (!w?.weights.length) return undefined;
  const base = w.weights.find((x) => x.stat === "attack_power" || x.stat === "ranged_attack_power") ?? w.weights[0];
  if (!(Math.abs(base.dps_per_point) > 1e-12)) return undefined;
  return { base: base.stat, per: Object.fromEntries(w.weights.map((x) => [x.stat, x.dps_per_point / base.dps_per_point])) };
}

/** Attack power worth one point of weapon damage per second: a swing adds attack power / 14 per second of weapon speed. */
const AP_PER_WEAPON_DPS = 14;

/**
 * An item's EP from its stats, plus its weapon damage when the character swings it
 * (approximated as 14 attack power per weapon DPS, half for the off hand).
 */
export function itemEp(item: Item, slot: string, ep: Ep, ranged: boolean, dualWield: boolean): number {
  const ap = ep.per.attack_power ?? ep.per.ranged_attack_power ?? 0;
  let sum = 0;
  for (const [k, v] of Object.entries(item.stats)) {
    const per = k === "attack_power" ? ap : k === "ranged_attack_power" ? (ranged ? ap : 0) : ep.per[k] ?? 0;
    sum += v * per;
  }
  const w = item.weapon;
  if (w && w.max_damage && w.speed > 0 && ap > 0) {
    const share = ranged ? (slot === "Ranged" ? 1 : 0) : slot === "Main Hand" ? 1 : slot === "Off Hand" && dualWield ? 0.5 : 0;
    sum += share * ((w.min_damage ?? 0) + w.max_damage) / 2 / w.speed * AP_PER_WEAPON_DPS * ap;
  }
  if (item.ammo_dps && ranged) sum += item.ammo_dps * AP_PER_WEAPON_DPS * ap;
  return sum;
}
