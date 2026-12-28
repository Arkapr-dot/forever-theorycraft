// Classes and races the app knows, and the character they make.
import classList from "../../data/classes.json";
import type { Proficiency } from "./items";
import raceList from "../../data/races.json";
import { defaultBoss, withBoss } from "./bosses";
import type { Character, ClassData, Status } from "./engine";
import { fit, type Build, type TalentTree } from "./talents";

const dataFiles = import.meta.glob<ClassData>("../../data/*/class.json", { eager: true, import: "default" });
const talentFiles = import.meta.glob<TalentTree>("../../data/*/talents.json", { eager: true, import: "default" });

export type Field = { name: string; hint?: string; get: (c: Character) => number; set: (c: Character, v: number) => void; step?: number };
const f = (name: string, get: Field["get"], set: Field["set"], hint?: string, step?: number): Field => ({ name, get, set, hint, step });

export interface RaceOption {
  id: string;
  name: string;
  faction: string;
  /** sourced: Classic base stats; placeholder: estimated for a new Forever pairing; missing: no data yet. */
  status: Status | "missing";
  note?: string;
}

export interface ClassInfo {
  id: string;
  name: string;
  /** False until the engine has rules and data for the class. */
  ready: boolean;
  subtitle?: string;
  /** What the sim leaves out for this class, shown on the character card. */
  notice?: string;
  data?: ClassData;
  races: RaceOption[];
  /** Ability priority a new character starts with. */
  rotation: string[];
  /** A class that can play a second form for the whole fight: its id and the rotation (with conditions) it starts with. */
  /** The forms besides the first (Cat): each with its id, the rotation and conditions it starts with, and talents it needs. */
  altForms?: { id: string; name: string; rotation: string[]; conditions?: Character["rotation_conditions"]; talents?: Build }[];
  /** Rotation conditions a new character starts with (a Seal is renewed before it ends). */
  conditions?: Character["rotation_conditions"];
  /** Poisons a new character puts on [main hand, off hand]. */
  poisons?: [string, string];
  defaultRace?: string;
  /** The demon a new warlock summons (the demon spells cast themselves). */
  demon?: string;
  /** Spec family for boss uptime (shots, melee, casters, mobile_casters). */
  family: string;
  /** Armor and weapon types the class may use, for the item picker. */
  proficiency?: Proficiency;
  /** Talents a new level 60 character starts with; trimmed for lower levels. */
  talents: Build;
}

/** Share of the first cast-time ability cast before the pull (the user's game rule, 15 Dec 2026). */
export const DEFAULT_PRECAST = 50;

export const fightFields: Field[] = [
  f("Target levels above you", (c) => c.target_level_diff, (c, v) => (c.target_level_diff = Math.max(0, Math.min(3, Math.round(v)))), "0 to 3, bosses are +3"),
  f("Target armor", (c) => c.fight.target_armor, (c, v) => (c.fight.target_armor = v)),
  f("Duration", (c) => c.fight.duration_seconds, (c, v) => (c.fight.duration_seconds = v), "seconds"),
  f("Precast", (c) => c.fight.precast_percent ?? 0, (c, v) => (c.fight.precast_percent = Math.max(0, Math.min(100, v))), "% of the first cast"),
  f("Reaction time", (c) => c.fight.reaction_seconds ?? 0, (c, v) => (c.fight.reaction_seconds = Math.max(0, Math.min(2, v))), "seconds before each press, 0 to 2", 0.05),
  f("Fights to average", (c) => c.fight.iterations, (c, v) => (c.fight.iterations = Math.max(1, Math.round(v)))),
  f("Random seed", (c) => c.fight.seed, (c, v) => (c.fight.seed = Math.round(v))),
];

const ui: Record<string, Pick<ClassInfo, "demon" | "subtitle" | "rotation" | "defaultRace" | "family" | "talents" | "poisons" | "notice" | "altForms" | "conditions">> = {
  hunter: {
    family: "shots",
    // 38 Marksmanship / 13 Survival Lone Wolf build, as in examples/night-elf-hunter-60.json.
    talents: {
      lethal_attacks: 5, careful_aim: 5, efficiency: 5, lone_wolf: 1, improved_arcane_shot: 5, rapid_killing: 2,
      trueshot_aura: 1, mortal_shots: 5, barrage: 3, ranged_weapon_specialization: 5, sniper_shot: 1,
      improved_tracking: 5, survivalist: 5, surefooted: 3,
    },
    defaultRace: "night_elf",
    subtitle: "Lone Wolf hunter DPS simulator for WoW Forever",
    // The potion and the rune wait until their whole amount fits in the mana pool.
    rotation: ["major_mana_potion", "demonic_rune", "hunters_mark", "rapid_fire", "serpent_sting", "aimed_shot", "multi_shot", "arcane_shot", "sniper_shot"],
  },
  mage: {
    family: "casters",
    // 31 Fire points: Ignite, Improved Scorch, Combustion, as in examples/gnome-mage-60-fire.json.
    talents: {
      incineration: 5, accelerant: 5, ignite: 5, flame_throwing: 1, improved_fire_blast: 2, improved_scorch: 3,
      master_of_elements: 3, critical_mass: 3, fire_power: 3, combustion: 1,
    },
    defaultRace: "gnome",
    subtitle: "Fire mage DPS simulator for WoW Forever",
    // Frost mages: replace Scorch, Fire Blast and Fireball with Frostbolt. Set "Mana at most %" on Evocation (20). The wand shoots when nothing else can be cast.
    rotation: ["mage_armor", "major_mana_potion", "demonic_rune", "evocation", "combustion", "scorch", "fire_blast", "fireball", "shoot"],
  },
  priest: {
    family: "mobile_casters",
    // 32 Shadow / 19 Discipline points, as in examples/night-elf-priest-60.json.
    talents: {
      shadow_focus: 5, spirit_tap: 5, improved_mind_blast: 5, improved_shadow_word_pain: 2, mind_flay: 1, improved_mind_flay: 2,
      vampiric_embrace: 1, shadow_weaving: 3, devouring_contagion: 2, darkness: 5, shadowform: 1,
      twin_disciplines: 5, mental_strength: 5, mental_agility: 3, meditation: 3, silent_resolve: 3,
    },
    defaultRace: "night_elf",
    subtitle: "Shadow priest DPS simulator for WoW Forever",
    notice:
      "Damage only: healing and Vampiric Embrace are left out, and Shadowform is assumed on from the pull. " +
      "Spell crit, the spell miss table, Mind Flay's tick length and the Devouring Plague spell power share are Classic stand-ins until checked in game.",
    // Smite fills in for a build without Mind Flay; Mind Flay is a 3 s channel; the wand shoots when no mana is left.
    rotation: ["major_mana_potion", "demonic_rune", "shadow_word_pain", "devouring_plague", "mind_blast", "mind_flay", "smite", "shoot"],
    // Also available: inner_focus, power_infusion, shadow_word_death, holy_fire, penance (talent abilities are added when learned).
  },
  rogue: {
    family: "melee",
    // 21 Subtlety / 23 Combat / 7 Assassination Hemorrhage build, as in examples/human-rogue-60.json.
    talents: {
      setup: 3, master_of_deception: 3, opportunity: 1, dirty_deeds: 2, camouflage: 3,
      serrated_blades: 3, premeditation: 1, initiative: 1, elusiveness: 2, ghostly_strike: 1, hemorrhage: 1,
      coup_de_grace: 3, efficient_strikes: 2, lightning_reflexes: 5, precision: 3, improved_sprint: 2,
      flawless_execution: 1, aggression: 3, weapon_expertise: 2, dual_wield_specialization: 2,
      malice: 5, improved_slice_and_dice: 2,
    },
    defaultRace: "human",
    subtitle: "Subtlety rogue DPS simulator for WoW Forever",
    // Every spec in one list: abilities without their talent or weapon (Backstab needs a dagger) are skipped.
    rotation: ["ambush", "garrote", "blade_flurry", "adrenaline_rush", "slice_and_dice", "rupture", "cold_blood", "eviscerate",
      "shank", "hemorrhage", "backstab", "sinister_strike"],
    poisons: ["instant_poison", "deadly_poison"],
  },
  warlock: {
    family: "mobile_casters",
    // 31 Affliction / 20 Destruction shadow build, as in examples/human-warlock-60.json.
    talents: {
      improved_life_tap: 2, suppression: 5, improved_corruption: 5, grim_reach: 2, soul_harvest: 2,
      improved_bane_of_agony: 2, pandemic: 3, malevolence: 5, shadow_mastery: 5,
      improved_shadow_bolt: 5, bane: 5, cataclysm: 3, ruin: 5, destructive_reach: 2,
    },
    defaultRace: "human",
    subtitle: "Affliction and Destruction warlock DPS simulator for WoW Forever",
    notice:
      "Shadow Bolt, Corruption, Bane of Agony, Immolate, Life Tap and the talent spells are simulated; the Imp and Succubus spells use the spellbook damage with a placeholder spell damage share, and the Voidwalker and Felhunter deal no damage here. " +
      "Health is not modelled: Life Tap is used when mana runs out and is always affordable. Spell damage comes from gear only (the Equipment tab). " +
      "Spell coefficients above rank 3, tick lengths, Bane of Agony's ramp, damage over time crits and spirit regeneration are Classic stand-ins or guesses until checked in game.",
    // Damage over time first, then the filler; Life Tap only when the spells no longer fit the mana.
    rotation: ["major_mana_potion", "demonic_rune", "amplify_curse", "corruption", "bane_of_agony", "siphon_life", "immolate", "conflagrate", "incinerate", "shadowburn", "shadow_bolt", "life_tap"],
    demon: "imp",
  },
  warrior: {
    family: "melee",
    // 32 Fury / 18 Arms Bloodthirst build, as in examples/orc-warrior-60.json.
    talents: {
      cruelty: 5, unbridled_wrath: 5, furious_precision: 3, enrage: 5, dual_wield_specialization: 5,
      improved_execute: 2, death_wish: 1, flurry: 3, improved_whirlwind: 2, bloodthirst: 1,
      improved_heroic_strike: 3, improved_rend: 3, improved_tactical_mastery: 3, improved_overpower: 2,
      anger_management: 1, deep_wounds: 3, impale: 2, improved_charge: 2,
    },
    defaultRace: "orc",
    subtitle: "Fury warrior DPS simulator for WoW Forever",
    // Execute only works in the last 20% of the fight; Heroic Strike only above 40 rage, so Bloodthirst and Whirlwind are not starved.
    rotation: ["bloodrage", "death_wish", "bloodthirst", "mortal_strike", "whirlwind", "execute", "heroic_strike"],
    conditions: { heroic_strike: { min_rage: 40 } },
  },
  shaman: {
    family: "melee",
    // 31 Enhancement / 20 Elemental dual-wield build, as in examples/orc-shaman-60.json.
    talents: {
      thundering_strikes: 5, ancestral_knowledge: 3, mental_dexterity: 3, elemental_weapons: 3, shamanistic_focus: 1,
      toughness: 5, flurry: 5, stormstrike: 1, improved_stormstrike: 2, mental_quickness: 2, rage_of_the_farseer: 1,
      convection: 5, concussion: 5, reverberation: 5, elemental_devastation: 3, elemental_alacrity: 2,
    },
    defaultRace: "orc",
    subtitle: "Shaman DPS simulator for WoW Forever",
    notice:
      "Enhancement and Elemental: dual wield, Stormstrike, shocks, imbues, Lightning Bolt, Chain Lightning, Maelstrom Weapon and the damage talents are simulated. Spell crit uses the melee crit chance, spell power coefficients and imbue scaling are Classic stand-ins, and mana runs dry in a long fight, so treat shaman DPS as an estimate.",
    // Windfury Weapon goes on the weapons (Weapon imbues on the Equipment tab); Earth Shock is the cheapest shock.
    rotation: ["major_mana_potion", "demonic_rune", "rage_of_the_farseer", "stormstrike", "earth_shock"],
    poisons: ["windfury_weapon", "windfury_weapon"],
  },
  paladin: {
    family: "melee",
    // 34 Retribution / 12 Holy / 5 Protection two-hander build, as in examples/human-paladin-60.json.
    talents: {
      benediction: 5, deflection: 3, improved_judgement: 2, conviction: 3, sanctified_judgement: 3, seal_of_command: 1,
      vindication: 3, two_handed_weapon_specialization: 3, sacred_arbiter: 1, repentance: 1, vengeance: 3,
      champion_of_the_light: 5, unsealed_wrath: 1, divine_strength: 5, improved_seals: 5,
      calc_paladin_retribution_holy_conduit: 2, calc_paladin_holy_divine_intellect: 5,
    },
    defaultRace: "human",
    subtitle: "Retribution paladin DPS simulator for WoW Forever",
    notice:
      "Retribution with a two-hander. Seal of Command and Judgement of Command, Seal of Righteousness, Seal of the Crusader, Holy Strike, Hammer of Wrath and Consecration are simulated; " +
      "a Judgement is its own rotation entry per Seal and waits for that Seal. Judgement of the Crusader, Sanctified Judgement's mana, Vengeance and Unsealed Wrath are not. " +
      "Seal of Command's proc rate, Seal of Righteousness's weapon speed scaling, spell power shares and the spell hit table are Classic stand-ins or guesses until checked in game.",
    // The Seal first, renewed before it ends; its Judgement, then Holy Strike; Hammer of Wrath only in the last 20%.
    rotation: ["major_mana_potion", "demonic_rune", "seal_of_command", "judgement_of_command", "holy_strike", "hammer_of_wrath"],
    conditions: { seal_of_command: { refresh_below: 2 } },
  },
  druid: {
    family: "melee",
    // 35 Feral Combat / 16 Restoration Cat Form build, as in examples/night-elf-druid-60.json.
    talents: {
      ferocity: 5, feral_swiftness: 2, feral_instinct: 3, brutal_impact: 2, thick_hide: 3,
      shredding_attacks: 3, savage_fury: 2, sharpened_claws: 2, predatory_strikes: 3, blood_frenzy: 2,
      leader_of_the_pack: 1, natural_instinct: 2, rend_and_tear: 5,
      calc_druid_feral_combat_heart_of_the_wild: 5, nature_s_focus: 5, naturalist: 5, natural_shapeshifter: 1,
    },
    defaultRace: "night_elf",
    subtitle: "Feral cat druid DPS simulator for WoW Forever",
    notice:
      "The druid stays in one form for the whole fight: no powershifting, so Furor and shifting for energy are not simulated, and neither is Omen of Clarity. " +
      "Bear is a fun DPS option (Dire Bear Form, Maul and Swipe): it does not shift, and rage from damage taken is not counted, only rage from damage dealt. " +
      "Many cat and bear numbers (attack power, attack speed, energy, bleeds) are Classic stand-ins until checked in game, so treat druid DPS as an estimate.",
    // Bleeds first, Ferocious Bite at 5 points while Rip runs, Shred (from behind) builds the points.
    rotation: ["rake", "rip", "ferocious_bite", "shred"],
    // Maul takes the next swing; Swipe only spends rage above Maul's 15.
    altForms: [
      { id: "bear", name: "Dire Bear", rotation: ["enrage", "maul", "swipe"], conditions: { swipe: { min_rage: 35 } } },
      // Balance: Moonkin Form needs 30 points in the tree, so choosing it swaps in a Balance build.
      {
        id: "moonkin", name: "Moonkin", rotation: ["major_mana_potion", "demonic_rune", "insect_swarm", "moonfire", "starfire", "wrath"],
        talents: {
          starlight_wrath: 5, genesis: 5, moonglow: 3, moon_and_stars: 2, nature_s_majesty: 2, improved_entangling_roots: 3,
          nature_s_splendor: 1, insect_swarm: 1, vengeance: 5, improved_starfire: 2, overgrowth: 2, nature_s_grace: 1,
          eclipse: 3, dreamstate: 5, moonkin_form: 1,
        },
      },
    ],
  },
};

export const classes: ClassInfo[] = classList.classes.map(({ id, name, ready, proficiency }) => {
  const file = dataFiles[`../../data/${id}/class.json`];
  const tree = talentFiles[`../../data/${id}/talents.json`];
  const data = file && { ...file, talents: tree };
  const races: RaceOption[] = raceList.races
    .filter((r) => r.classes.includes(id))
    .map((r) => {
      const row = data?.races?.[r.id];
      return { id: r.id, name: r.name, faction: r.faction, status: row ? row.status : "missing", note: row?.note ?? r.note };
    });
  const parts = ui[id];
  return parts && data && ready
    ? { id, name, ready: true, data, races, proficiency: proficiency as Proficiency, ...parts }
    : { id, name, ready: false, races, rotation: [], family: "", talents: {}, proficiency: proficiency as Proficiency };
});

/** Each class's own simulation version: "alpha" = early, mostly placeholders; "beta" = partly checked against combat
 * logs; "1.0" = close enough to the game to rely on. Nothing is 1.0 yet. */
export const versionOf: Record<string, string> = {
  rogue: "beta 0.5", hunter: "beta 0.5", warrior: "alpha 0.3", druid: "alpha 0.3", warlock: "alpha 0.3",
  mage: "alpha 0.2", priest: "alpha 0.2", paladin: "alpha 0.2", shaman: "alpha 0.2",
};
export const stageOf: Record<string, "alpha" | "beta" | "release"> = Object.fromEntries(
  Object.entries(versionOf).map(([id, v]) => [id, v.startsWith("beta") ? "beta" : v.startsWith("alpha") ? "alpha" : "release"]),
);
export const stageHelp: Record<"alpha" | "beta" | "release", string> = {
  alpha: "Alpha: early; most numbers are still placeholders.",
  beta: "Beta: partly checked against combat logs.",
  release: "1.0: close to the game.",
};

export const defaultClass = classes.find((c) => c.ready)!;
export const classById = (id: string | undefined) => classes.find((c) => c.id === id && c.ready) ?? defaultClass;

/** A character with no gear: everything follows from class, race and level. */
/** Fight settings: a raid boss, or "custom" for a hand-set target. */
export const CUSTOM = "custom";

/**
 * Adds abilities granted by talents learned since `before` (such as Sniper Shot) to the rotation, at their
 * place in the class's default order (cooldowns such as Adrenaline Rush near the top), else at the end.
 * The player can still remove or move them; unlearning keeps them, and the engine skips them without the talent.
 */
export function addTalentAbilities(c: Character, data: ClassData, before: Record<string, number> = {}): Character {
  const learned = (t: string) => (c.talents?.[t] ?? 0) > 0 && (before[t] ?? 0) === 0;
  const add = Object.entries(data.abilities)
    .filter(([id, a]) => typeof a.value.talent === "string" && !a.value.passive && learned(a.value.talent) && !c.rotation.includes(id))
    .map(([id]) => id);
  if (!add.length) return c;
  const order = classById(c.class).rotation;
  const rotation = [...c.rotation];
  for (const id of add) {
    const at = order.indexOf(id);
    const next = at < 0 ? -1 : rotation.findIndex((r) => { const k = order.indexOf(r); return k > at; });
    rotation.splice(next < 0 ? rotation.length : next, 0, id);
  }
  return { ...c, rotation };
}

/** The saved build format. Version 1 (unnumbered) saves predate it. */
export const BUILD_VERSION = 2;

/**
 * Reads a saved or imported build. Every setting the user made is kept. A version 1
 * save may predate a talent ability (Sniper Shot), so its learned talents' abilities
 * are added; a newer save keeps an ability the user took out.
 */
export function migrateBuild(saved: Partial<Character>): Character {
  const cls = classById(saved.class);
  const c = newCharacter(cls, saved.race, saved.level ?? 60, { ...saved, buffs: saved.buffs ?? [] });
  return (saved.version ?? 1) < 2 ? addTalentAbilities(c, cls.data as ClassData) : c;
}

export function newCharacter(cls: ClassInfo, race?: string, level = 60, keep?: Partial<Character>): Character {
  const usable = cls.races.filter((r) => r.status !== "missing");
  const pick = usable.find((r) => r.id === race) ?? usable.find((r) => r.id === cls.defaultRace)
    ?? usable.find((r) => r.status === "sourced") ?? usable[0];
  // A name the user typed survives race, level and class changes; the automatic "Race Class" name follows them.
  const autoName = (k: ClassInfo, raceId?: string) => `${k.races.find((r) => r.id === raceId)?.name ?? ""} ${k.name}`.trim();
  const custom = keep?.name && keep.name !== autoName(classById(keep.class), keep.race) ? keep.name : undefined;
  const c: Character = {
    version: BUILD_VERSION,
    class: cls.id,
    name: custom ?? autoName(cls, pick?.id),
    ...(keep?.spec_note ? { spec_note: keep.spec_note } : {}),
    race: pick?.id,
    level: Math.max(1, Math.min(60, Math.round(level))),
    agility: 0, gear_attack_power: 0, gear_crit_percent: 0, gear_hit_percent: 0,
    weapon_skill: 5 * Math.max(1, Math.min(60, Math.round(level))),
    ammo_dps: 0, quiver_haste_percent: 0, mana: 0, mp5: 0,
    target_level_diff: keep?.target_level_diff ?? 3,
    rotation: keep?.rotation && (keep.class ?? "hunter") === cls.id ? [...keep.rotation] : [...cls.rotation],
    talents: {},
    ...(cls.demon ? { demon: keep?.demon ?? cls.demon } : {}),
    boss: keep?.boss ?? defaultBoss,
    fight: { ...(keep?.fight ?? { duration_seconds: 180, target_armor: 3731, iterations: 1000, seed: 1 }), precast_percent: keep?.fight?.precast_percent ?? DEFAULT_PRECAST },
  };
  const sameClass = (keep?.class ?? "hunter") === cls.id;
  // The boss attacking back is a warrior option: another class does not carry it along unseen.
  if (!(sameClass && cls.id === "warrior")) delete c.fight.boss_attacks;
  // Poisons coat the weapons. Older saves list them in the rotation: the first goes on
  // the main hand, the second (else the first) on the off hand, as the engine reads them.
  const isPoison = (id: string) => cls.data?.abilities[id]?.value.weapon_proc !== undefined;
  const listed = c.rotation.filter(isPoison);
  c.rotation = c.rotation.filter((id) => !isPoison(id));
  const coats: [string | null, string | null] | undefined = sameClass && keep?.weapon_poisons ? keep.weapon_poisons
    : listed.length ? [listed[0], listed[1] ?? listed[0]]
    : sameClass && keep?.rotation ? undefined : cls.poisons;
  if (coats?.some(Boolean)) c.weapon_poisons = [...coats];
  // Gear stays with the class; the engine reports an item the new level cannot wear.
  if (sameClass && keep?.gear && Object.keys(keep.gear).length) c.gear = { ...keep.gear };
  if (sameClass && keep?.enchants && Object.keys(keep.enchants).length) c.enchants = { ...keep.enchants };
  // Buffs stay with the class; another class starts from its raid's buffs.
  if (sameClass && keep?.buffs) c.buffs = [...keep.buffs];
  // Rotation settings stay with the class, for abilities it still has.
  const known = <T,>(m?: Record<string, T>) => {
    const kept = Object.entries(m ?? {}).filter(([id]) => cls.data?.abilities[id] !== undefined);
    return kept.length ? Object.fromEntries(kept) : undefined;
  };
  if (sameClass && keep?.pet) c.pet = structuredClone(keep.pet);
  if (sameClass && keep?.stance) c.stance = keep.stance;
  if (sameClass && keep?.shield) c.shield = keep.shield;
  if (sameClass && keep?.demon_sacrificed) c.demon_sacrificed = keep.demon_sacrificed;
  if (sameClass && keep?.weave) c.weave = structuredClone(keep.weave);
  if (sameClass && keep?.form && cls.altForms?.some((f) => f.id === keep.form)) c.form = keep.form;
  if (!(sameClass && keep?.rotation_conditions) && cls.conditions) c.rotation_conditions = { ...cls.conditions };
  if (sameClass) {
    const conditions = known(keep?.rotation_conditions), ranks = known(keep?.ability_ranks), combo = known(keep?.min_combo_points);
    if (conditions) c.rotation_conditions = conditions;
    if (ranks) c.ability_ranks = ranks;
    if (combo) c.min_combo_points = combo;
  }
  const wanted = keep?.talents && sameClass ? keep.talents : cls.talents;
  c.talents = cls.data?.talents ? fit(cls.data.talents, cls.data, wanted, c.level) : {};
  return c.boss === CUSTOM ? c : withBoss(c, c.boss!, cls.family);
}
