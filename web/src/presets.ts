import exampleJson from "../../examples/lone-wolf-hunter.json";
import type { Character } from "./engine";

const base = exampleJson as Character;
const make = (name: string, f: (c: Character) => void): Character => {
  const c = structuredClone(base);
  c.name = name;
  f(c);
  return c;
};

// Illustrative characters, not real gear sets.
export const presets: { label: string; character: Character }[] = [
  { label: "Example hunter", character: make("Example Lone Wolf hunter", () => {}) },
  {
    label: "Fresh 60",
    character: make("Fresh 60", (c) => {
      c.agility = 200; c.gear_ranged_attack_power = 0; c.gear_crit_percent = 0; c.gear_hit_percent = 0;
      c.weapon = { min_damage: 60, max_damage: 110, speed: 2.8 }; c.ammo_dps = 10; c.quiver_haste_percent = 0;
      c.mana = 3000; c.mp5 = 0;
    }),
  },
  {
    label: "Raid geared",
    character: make("Raid geared", (c) => {
      c.agility = 450; c.gear_ranged_attack_power = 500; c.gear_crit_percent = 5; c.gear_hit_percent = 8;
      c.weapon = { min_damage: 150, max_damage: 250, speed: 3.0 }; c.ammo_dps = 20; c.quiver_haste_percent = 15;
      c.mana = 6000; c.mp5 = 40;
    }),
  },
];
