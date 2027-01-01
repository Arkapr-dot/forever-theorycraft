use forever_engine::items::{GearSummary, ItemDb, apply_gear};
use forever_engine::{Character, ClassData, derive_stats, simulate};

fn hunter() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json")).unwrap()
}

fn rogue() -> ClassData {
    ClassData::from_json(include_str!("../../../data/rogue/class.json")).unwrap()
}

/// A tiny database: every number is easy to add by hand.
fn db() -> ItemDb {
    ItemDb::from_json(
        r#"{
        "items": [
          {"id": 1, "name": "Helm", "slot": "Head", "type": "Mail", "required_level": 50, "quality": 4,
           "stats": {"agility": 10, "attack_power": 20, "armor": 300}, "set_id": 9, "sources": []},
          {"id": 2, "name": "Legs", "slot": "Legs", "type": "Mail", "required_level": 50,
           "stats": {"stamina": 7, "hit_percent": 1, "ranged_attack_power": 30}, "set_id": 9},
          {"id": 3, "name": "Bow", "slot": "Ranged", "type": "Bow", "required_level": 55,
           "stats": {"skill_bow": 5}, "weapon": {"min_damage": 100, "max_damage": 200, "speed": 3.0}},
          {"id": 4, "name": "Shiv", "slot": "One-Hand", "type": "Dagger", "required_level": 50,
           "stats": {"skill_dagger": 4}, "weapon": {"min_damage": 50, "max_damage": 70, "speed": 1.8}},
          {"id": 18, "name": "Cutlass", "slot": "One-Hand", "type": "Sword",
           "weapon": {"min_damage": 60, "max_damage": 80, "speed": 2.6}},
          {"id": 5, "name": "Greatsword", "slot": "Two-Hand", "type": "Sword", "required_level": 50,
           "weapon": {"min_damage": 150, "max_damage": 230, "speed": 3.6}},
          {"id": 6, "name": "Charm", "slot": "Trinket", "required_level": 40, "unique": true,
           "effects": [{"text": "Use: Increases attack power by 260 for 20 sec.", "kind": "on_use"}]},
          {"id": 7, "name": "Band A", "slot": "Finger", "unique": true, "unique_category": "Band", "unique_count": 1,
           "stats": {"crit_percent": 1}},
          {"id": 8, "name": "Band B", "slot": "Finger", "unique": true, "unique_category": "Band", "unique_count": 1},
          {"id": 10, "name": "Totem", "slot": "Relic", "type": "Totem", "classes": ["Shaman"]},
          {"id": 11, "name": "Arrows", "slot": "Ammo", "type": "Arrow", "ammo_dps": 17.5},
          {"id": 12, "name": "Ring", "slot": "Finger", "stats": {"agility": 3}},
          {"id": 13, "name": "Card", "slot": "Trinket", "effects": [{"text": "Equip: Chance on hit to strike.", "kind": "damage_proc", "simulated": true}],
           "proc": {"name": "card", "chance_percent": 2, "min_damage": 200, "max_damage": 300,
                    "status": "placeholder", "source": "test"}},
          {"id": 14, "name": "Cowl", "slot": "Head", "type": "Leather", "set_id": 20},
          {"id": 15, "name": "Vest", "slot": "Chest", "type": "Leather", "set_id": 20},
          {"id": 16, "name": "New Gloves", "slot": "Hands", "type": "Leather", "set_id": 21},
          {"id": 17, "name": "New Boots", "slot": "Feet", "type": "Leather", "set_id": 21},
          {"id": 19, "name": "Wyrm Mantle", "slot": "Shoulder", "type": "Leather",
           "stats": {"attack_power": 10, "attack_power_vs_dragonkin": 30}},
          {"id": 20, "name": "Bracers", "slot": "Wrist", "type": "Leather", "stats": {"weapon_damage": 2}},
          {"id": 21, "name": "Quick Ring", "slot": "Finger", "stats": {"haste_percent": 1}},
          {"id": 22, "name": "Swift Ring", "slot": "Finger", "stats": {"haste_percent": 1}},
          {"id": 24, "name": "Slayer Helm", "slot": "Head", "type": "Mail", "set_id": 22},
          {"id": 25, "name": "Slayer Legs", "slot": "Legs", "type": "Mail", "set_id": 22},
          {"id": 23, "name": "Quick Gloves", "slot": "Hands", "type": "Leather", "stats": {"haste_percent": 1}}
        ],
        "sets": [
          {"id": 9, "name": "Wild Set", "items": [1, 2, 99],
           "bonuses": [{"pieces": 2, "stats": {"agility": 5}},
                       {"pieces": 3, "stats": {"agility": 50}}]},
          {"id": 22, "name": "Slayer Set", "items": [24, 25],
           "bonuses": [{"pieces": 2, "stats": {"attack_power_vs_dragonkin": 36}}]},
          {"id": 20, "name": "Shadow Set", "items": [14, 15],
           "bonuses": [{"pieces": 2, "effects": [{"text": "Chance on melee attack to restore 20 Energy.", "kind": "stat_proc", "simulated": true}],
                        "proc": {"name": "energize", "procs_per_minute": 3, "energy": 20,
                                 "swings_only": true, "status": "sourced", "source": "test"}}]},
          {"id": 21, "name": "Shadow Set", "items": [16, 17],
           "bonuses": [{"pieces": 2, "effects": [{"text": "Chance on melee attack to restore 20 Energy.", "kind": "stat_proc", "simulated": true}],
                        "proc": {"name": "energize", "procs_per_minute": 3, "energy": 20,
                                 "swings_only": true, "status": "sourced", "source": "test"}}]}
        ],
        "enchants": [
          {"name": "Scope", "slots": ["Ranged"], "stats": {"weapon_damage": 7}},
          {"name": "Crusader", "slots": ["One-Hand", "Two-Hand", "Main Hand"], "stats": {},
           "effect": "Chance on hit to heal and gain 100 Strength."},
          {"name": "Head Agility", "slots": ["Head"], "stats": {"agility": 8}},
          {"name": "Holy", "slots": ["One-Hand", "Main Hand", "Off Hand"], "stats": {},
           "effect": "Often gain 100 Strength.",
           "proc": {"name": "holy", "procs_per_minute": 1, "strength": 100, "duration": 15,
                    "status": "sourced", "source": "test"}}
        ]
      }"#,
    )
    .unwrap()
}

fn character(class: &str, gear: &[(&str, u32)]) -> Character {
    let mut c = Character::from_json(&format!(
        r#"{{"class":"{class}","race":"night_elf","level":60}}"#
    ))
    .unwrap();
    for (slot, id) in gear {
        c.gear.insert(slot.to_string(), *id);
    }
    c
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn items_set_bonus_and_enchant_add_up_hand_calculated() {
    let mut c = character("hunter", &[("Head", 1), ("Legs", 2), ("Finger 1", 7)]);
    c.enchants.insert("Head".into(), "Head Agility".into());
    let (g, s) = apply_gear(&hunter(), &c, &db()).unwrap();
    // agility 10 + 2-piece 5 + enchant 8; the 3-piece bonus needs a piece not worn.
    close(g.agility, 23.0);
    close(g.stamina, 7.0);
    // attack power 20 + ranged attack power 30 (a hunter's auto attack is ranged).
    close(g.gear_attack_power, 50.0);
    close(g.gear_hit_percent, 1.0);
    close(g.gear_crit_percent, 1.0);
    assert_eq!(s.active_sets.len(), 1);
    assert_eq!((s.active_sets[0].pieces, s.active_sets[0].bonuses), (2, 1));
    assert_eq!(s.other.get("armor"), Some(&300.0));
    assert!(g.gear.is_empty() && g.enchants.is_empty());
    // The stats see the gear: agility and stamina add to the night elf's base.
    let base = derive_stats(&hunter(), &character("hunter", &[])).unwrap();
    let worn = derive_stats(&hunter(), &g).unwrap();
    close(worn.agility - base.agility, 23.0);
    close(worn.stamina - base.stamina, 7.0);
}

#[test]
fn a_set_bonus_against_a_type_is_also_ranged_attack_power_for_a_melee_class() {
    // Hotfix 17 Dec 2026: a set's +36 against a dragonkin is 36 melee and 36 for Shoot.
    let mut c = character("rogue", &[("Head", 24), ("Legs", 25)]);
    c.fight.creature_type = Some("dragonkin".into());
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.gear_attack_power, 36.0);
    close(g.ranged_only_attack_power, 36.0);
    // A ranged class counts it once, as its ranged attack power.
    let mut h = character("hunter", &[("Head", 24), ("Legs", 25)]);
    h.fight.creature_type = Some("dragonkin".into());
    let (g, _) = apply_gear(&hunter(), &h, &db()).unwrap();
    close(g.gear_attack_power, 36.0);
    close(g.ranged_only_attack_power, 0.0);
    // Another creature type: nothing.
    c.fight.creature_type = Some("beast".into());
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.gear_attack_power, 0.0);
    close(g.ranged_only_attack_power, 0.0);
}

#[test]
fn an_item_against_a_type_stays_melee_only() {
    // The hotfix names set bonuses: Wyrm Mantle's +30 against a dragonkin is not ranged.
    let mut c = character("rogue", &[("Shoulder", 19)]);
    c.fight.creature_type = Some("dragonkin".into());
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.gear_attack_power, 40.0);
    close(g.ranged_only_attack_power, 0.0);
}

#[test]
fn ranged_attack_power_counts_only_for_a_ranged_class() {
    // A melee class keeps it apart, for Shoot only.
    let (g, s) = apply_gear(&rogue(), &character("rogue", &[("Legs", 2)]), &db()).unwrap();
    close(g.gear_attack_power, 0.0);
    close(g.ranged_only_attack_power, 30.0);
    assert_eq!(s.other.get("ranged_attack_power"), None);
}

#[test]
fn weapon_items_replace_the_stand_in() {
    let mut c = character("hunter", &[("Ranged", 3), ("Ammo", 11)]);
    c.enchants.insert("Ranged".into(), "Scope".into());
    let (g, _) = apply_gear(&hunter(), &c, &db()).unwrap();
    let w = g.weapon.unwrap();
    // The scope adds 7 to both ends.
    close(w.min_damage, 107.0);
    close(w.max_damage, 207.0);
    close(w.speed, 3.0);
    assert!(!w.dagger);
    close(g.ammo_dps, 17.5);
    // Bow skill counts with a bow in hand.
    close(g.weapon_skill, 305.0);

    let c = character("rogue", &[("Main Hand", 4), ("Off Hand", 4)]);
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    assert!(g.weapon.unwrap().dagger);
    assert!(g.off_hand.unwrap().dagger);
    // Dagger skill: 4 from each dagger, as the main hand is a dagger.
    close(g.weapon_skill, 308.0);
}

#[test]
fn gear_weapon_skill_raises_only_the_hand_of_that_type() {
    // A sword main hand and a dagger off hand with Dagger +4: only the off hand gains.
    let c = character("rogue", &[("Main Hand", 18), ("Off Hand", 4)]);
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.weapon_skill, 300.0);
    close(g.off_hand_weapon_skill.unwrap(), 304.0);
    // The other way round, only the main hand gains.
    let c = character("rogue", &[("Main Hand", 4), ("Off Hand", 18)]);
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.weapon_skill, 304.0);
    close(g.off_hand_weapon_skill.unwrap(), 300.0);
    // Two daggers share one skill.
    let c = character("rogue", &[("Main Hand", 4), ("Off Hand", 4)]);
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    assert_eq!(g.off_hand_weapon_skill, None);
}

#[test]
fn a_rogue_bow_gets_its_own_skill_for_shoot() {
    // Bow +5 raises the bow's skill only; the daggers keep 300.
    let c = character("rogue", &[("Main Hand", 4), ("Ranged", 3)]);
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.weapon_skill, 304.0);
    close(g.ranged_weapon_skill.unwrap(), 305.0);
}

#[test]
fn weapon_skill_needs_the_matching_weapon() {
    // A hunter swings the ranged weapon, so a melee dagger's skill does not count.
    let (g, s) = apply_gear(&hunter(), &character("hunter", &[("Main Hand", 4)]), &db()).unwrap();
    close(g.weapon_skill, 300.0);
    assert_eq!(s.other.get("skill_dagger"), Some(&4.0));
}

#[test]
fn a_bow_without_ammo_keeps_the_stand_in_ammo() {
    let (g, _) = apply_gear(&hunter(), &character("hunter", &[("Ranged", 3)]), &db()).unwrap();
    let per_level = hunter().values["default_ammo_dps_per_level"].value;
    close(g.ammo_dps, per_level * 60.0);
}

#[test]
fn effects_are_listed_as_not_simulated() {
    let mut c = character("rogue", &[("Trinket 1", 6), ("Main Hand", 4)]);
    c.enchants.insert("Main Hand".into(), "Crusader".into());
    let (_, s) = apply_gear(&rogue(), &c, &db()).unwrap();
    assert_eq!(
        s.not_simulated,
        [
            "Charm: Use: Increases attack power by 260 for 20 sec.",
            "Crusader: Chance on hit to heal and gain 100 Strength."
        ]
    );
}

#[test]
fn an_item_proc_is_simulated_instead_of_listed() {
    let c = character("rogue", &[("Trinket 1", 13)]);
    let (g, s) = apply_gear(&rogue(), &c, &db()).unwrap();
    assert!(s.not_simulated.is_empty());
    assert_eq!(g.procs.len(), 1);
    assert_eq!(g.procs[0].name, "card");
    assert_eq!(g.procs[0].crit_multiplier, 1.5);
}

fn error(class: &str, data: &ClassData, gear: &[(&str, u32)], enchants: &[(&str, &str)]) -> String {
    let mut c = character(class, gear);
    for (slot, name) in enchants {
        c.enchants.insert(slot.to_string(), name.to_string());
    }
    apply_gear(data, &c, &db()).unwrap_err()
}

#[test]
fn gear_rules_are_enforced() {
    let r = rogue();
    let h = hunter();
    assert!(error("rogue", &r, &[("Main Hand", 5), ("Off Hand", 4)], &[]).contains("two-handed"));
    assert!(error("hunter", &h, &[("Trinket 1", 6), ("Trinket 2", 6)], &[]).contains("unique"));
    assert!(error("hunter", &h, &[("Finger 1", 7), ("Finger 2", 8)], &[]).contains("\"Band\""));
    assert!(error("hunter", &h, &[("Head", 2)], &[]).contains("Legs slot"));
    assert!(error("hunter", &h, &[("Ranged", 10)], &[]).contains("Shaman only"));
    assert!(error("hunter", &h, &[("Off Hand", 5)], &[]).contains("Two-Hand slot"));
    assert!(
        error(
            "hunter",
            &h,
            &[("Ranged", 3)],
            &[("Ranged", "Head Agility")]
        )
        .contains("does not fit")
    );
    assert!(error("hunter", &h, &[], &[("Head", "Head Agility")]).contains("needs an item"));
    assert!(error("hunter", &h, &[("Shirt", 1)], &[]).contains("unknown gear slot"));
    assert!(error("hunter", &h, &[("Head", 404)], &[]).contains("not in the item database"));
    let mut low = character("hunter", &[("Ranged", 3)]);
    low.level = 54;
    assert!(
        apply_gear(&h, &low, &db())
            .unwrap_err()
            .contains("needs level 55")
    );
    // Two different rings, and one item twice when it is not unique.
    assert!(
        apply_gear(
            &h,
            &character("hunter", &[("Finger 1", 7), ("Finger 2", 12)]),
            &db()
        )
        .is_ok()
    );
    assert!(
        apply_gear(
            &h,
            &character("hunter", &[("Finger 1", 12), ("Finger 2", 12)]),
            &db()
        )
        .is_ok()
    );
}

#[test]
fn gear_must_be_applied_before_the_stats() {
    let c = character("hunter", &[("Head", 1)]);
    assert!(
        derive_stats(&hunter(), &c)
            .unwrap_err()
            .contains("item database")
    );
}

#[test]
fn no_gear_changes_nothing() {
    let c = character("hunter", &[]);
    let (g, s) = apply_gear(&hunter(), &c, &db()).unwrap();
    assert_eq!(
        derive_stats(&hunter(), &g).unwrap(),
        derive_stats(&hunter(), &c).unwrap()
    );
    assert_eq!(s, Default::default());
}

#[test]
fn real_gear_golden() {
    let data = ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap();
    let db = ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-60-gear.json"
    ))
    .unwrap();
    let (g, _) = apply_gear(&data, &c, &db).unwrap();
    let r = simulate(&data, &g).unwrap();
    assert!((r.dps_mean - GOLDEN_DPS).abs() < 1e-6, "{}", r.dps_mean);
}

// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const GOLDEN_DPS: f64 = 195.60481731096235;

#[test]
fn weapon_enchant_and_set_bonus_procs_are_simulated_instead_of_listed() {
    let mut c = character(
        "rogue",
        &[
            ("Main Hand", 4),
            ("Off Hand", 4),
            ("Head", 14),
            ("Chest", 15),
        ],
    );
    c.enchants.insert("Main Hand".into(), "Holy".into());
    c.enchants.insert("Off Hand".into(), "Holy".into());
    let (g, s) = apply_gear(&rogue(), &c, &db()).unwrap();
    assert!(s.not_simulated.is_empty(), "{:?}", s.not_simulated);
    let names: Vec<&str> = g.procs.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["energize", "holy", "holy_off_hand"]);
    // Each enchant procs only from the weapon it is on.
    assert!(g.procs[1].main_hand_only && !g.procs[1].off_hand_only);
    assert!(g.procs[2].off_hand_only && !g.procs[2].main_hand_only);
    // Two sets with the same bonus give it once.
    let both = character(
        "rogue",
        &[("Head", 14), ("Chest", 15), ("Hands", 16), ("Feet", 17)],
    );
    let g = apply_gear(&rogue(), &both, &db()).unwrap().0;
    let names: Vec<&str> = g.procs.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["energize"]);
    // One set piece: no bonus.
    let one = character("rogue", &[("Head", 14)]);
    assert!(
        apply_gear(&rogue(), &one, &db())
            .unwrap()
            .0
            .procs
            .is_empty()
    );
}

#[test]
fn attack_power_against_a_creature_counts_only_on_that_boss() {
    let mut c = character("rogue", &[("Shoulder", 19)]);
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.gear_attack_power, 10.0);
    c.fight.creature_type = Some("humanoid".into());
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.gear_attack_power, 10.0);
    // raids.json writes it capitalized.
    c.fight.creature_type = Some("Dragonkin".into());
    let (g, s) = apply_gear(&rogue(), &c, &db()).unwrap();
    close(g.gear_attack_power, 40.0);
    assert!(s.not_simulated.is_empty());
}

#[test]
fn item_procs_uses_and_creature_attack_power_golden() {
    // Real items: Bloodrazor (bleed), Hand of Justice (extra attack),
    // Earthstrike (on use) and Wyrmhide Spaulders against a dragon.
    let data = rogue()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap();
    let db = ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let mut c =
        Character::from_json(include_str!("../../../examples/human-rogue-60-combat.json")).unwrap();
    for (slot, id) in [
        ("Main Hand", 809),
        ("Trinket 1", 11815),
        ("Trinket 2", 21180),
        ("Shoulder", 12082),
    ] {
        c.gear.insert(slot.into(), id);
    }
    c.fight.creature_type = Some("dragonkin".into());
    c.fight.iterations = 300;
    let (g, s) = apply_gear(&data, &c, &db).unwrap();
    assert!(s.not_simulated.is_empty(), "{:?}", s.not_simulated);
    assert_eq!(g.uses.len(), 1);
    let r = simulate(&data, &g).unwrap();
    for name in ["bloodrazor", "hand_of_justice"] {
        assert!(
            r.sources.iter().any(|x| x.name == name && x.casts > 0.0),
            "{name}"
        );
    }
    assert!((r.dps_mean - ITEM_PROCS_DPS).abs() < 1e-6, "{}", r.dps_mean);
}

const ITEM_PROCS_DPS: f64 = 299.4724805991128;

#[test]
fn item_weapon_damage_goes_on_every_weapon_hand_calculated() {
    let c = character(
        "rogue",
        &[
            ("Wrist", 20),
            ("Main Hand", 4),
            ("Off Hand", 4),
            ("Ranged", 3),
        ],
    );
    let (g, s) = apply_gear(&rogue(), &c, &db()).unwrap();
    // Shiv 50-70 in both hands, Bow 100-200: each gets +2.
    for (w, lo, hi) in [
        (g.weapon, 52.0, 72.0),
        (g.off_hand, 52.0, 72.0),
        (g.ranged_weapon, 102.0, 202.0),
    ] {
        let w = w.unwrap();
        close(w.min_damage, lo);
        close(w.max_damage, hi);
    }
    assert!(s.other.is_empty(), "{:?}", s.other);
}

#[test]
fn attack_speed_from_each_item_multiplies_hand_calculated() {
    let c = character(
        "rogue",
        &[("Finger 1", 21), ("Finger 2", 22), ("Hands", 23)],
    );
    let (g, _) = apply_gear(&rogue(), &c, &db()).unwrap();
    // 1.01 x 1.01 x 1.01 = 1.030301.
    close(g.gear_haste_percent, 3.0301);
}

#[test]
fn ranged_weapon_proc_golden() {
    // Featherstorm Longbow's Storm Shot (placeholder rate) on a hunter's Auto Shot.
    let data = ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap();
    let db = ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let mut c = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-60-gear.json"
    ))
    .unwrap();
    c.gear.insert("Ranged".into(), 278219);
    let (g, s) = apply_gear(&data, &c, &db).unwrap();
    assert!(g.procs.iter().any(|p| p.ranged_only));
    assert!(s.not_simulated.iter().all(|e| !e.contains("Storm Shot")));
    let r = simulate(&data, &g).unwrap();
    assert!(
        r.sources
            .iter()
            .any(|x| x.name == "featherstorm_longbow" && x.casts > 0.0)
    );
    assert!(r.gaps.iter().any(|x| x.name == "proc:featherstorm_longbow"));
    assert!(
        (r.dps_mean - RANGED_PROC_DPS).abs() < 1e-6,
        "{}",
        r.dps_mean
    );
}

// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const RANGED_PROC_DPS: f64 = 198.2317425625988;

#[test]
fn on_use_agility_and_crit_golden() {
    // Flamebreak Talisman (+33 Agility) and Blackhand's Breadth (+5% crit) on a rogue.
    let data = rogue()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap();
    let db = ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let mut c =
        Character::from_json(include_str!("../../../examples/human-rogue-60-combat.json")).unwrap();
    c.gear.insert("Trinket 1".into(), 280071);
    c.gear.insert("Trinket 2".into(), 13965);
    c.fight.iterations = 300;
    let (g, s) = apply_gear(&data, &c, &db).unwrap();
    assert!(s.not_simulated.is_empty(), "{:?}", s.not_simulated);
    assert_eq!(g.uses.len(), 2);
    let r = simulate(&data, &g).unwrap();
    assert!(r.gaps.iter().any(|x| x.name.starts_with("use:")));
    assert!(
        (r.dps_mean - ON_USE_CRIT_DPS).abs() < 1e-6,
        "{}",
        r.dps_mean
    );
}

const ON_USE_CRIT_DPS: f64 = 306.37561248684915;

fn combat_rogue(enchants: &[(&str, &str)], creature: &str) -> (ClassData, Character, GearSummary) {
    let data = rogue()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap();
    let db = ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let mut c =
        Character::from_json(include_str!("../../../examples/human-rogue-60-combat.json")).unwrap();
    for (slot, name) in enchants {
        c.enchants.insert((*slot).into(), (*name).into());
    }
    c.fight.creature_type = Some(creature.into());
    c.fight.iterations = 300;
    let (g, s) = apply_gear(&data, &c, &db).unwrap();
    (data, g, s)
}

#[test]
fn slayer_enchants_add_weapon_damage_only_against_their_creature_hand_calculated() {
    let (_, plain, _) = combat_rogue(&[], "beast");
    let beastslayer = [("Main Hand", "Enchant Weapon - Lesser Beastslayer")];
    let (_, g, s) = combat_rogue(&beastslayer, "beast");
    assert!(s.not_simulated.iter().all(|e| !e.contains("Beastslay")));
    // +6 on every hit against a beast, from either hand (the example has no ranged weapon).
    for (w, p) in [
        (g.weapon, plain.weapon.clone()),
        (g.off_hand, plain.off_hand),
    ] {
        let (w, p) = (w.unwrap(), p.unwrap());
        close(w.min_damage, p.min_damage + 6.0);
        close(w.max_damage, p.max_damage + 6.0);
    }
    let (_, g, _) = combat_rogue(&beastslayer, "dragonkin");
    close(
        g.weapon.unwrap().min_damage,
        plain.weapon.unwrap().min_damage,
    );
}

#[test]
fn demonslaying_procs_only_against_demons() {
    let demonslaying = [("Main Hand", "Enchant Weapon - Demonslaying")];
    for (creature, procs) in [("demon", true), ("beast", false)] {
        let (d, g, s) = combat_rogue(&demonslaying, creature);
        assert!(s.not_simulated.iter().all(|e| !e.contains("Demonslaying")));
        let r = simulate(&d, &g).unwrap();
        let casts = r
            .sources
            .iter()
            .find(|x| x.name == "demonslaying")
            .map_or(0.0, |x| x.casts);
        assert_eq!(casts > 0.0, procs, "{creature}");
    }
}

#[test]
fn effect_weapon_enchants_golden() {
    // Lifestealing in the main hand and Lesser Beastslayer in the off hand against a beast.
    let (d, g, s) = combat_rogue(
        &[
            ("Main Hand", "Enchant Weapon - Lifestealing"),
            ("Off Hand", "Enchant Weapon - Lesser Beastslayer"),
        ],
        "beast",
    );
    assert!(s.not_simulated.is_empty(), "{:?}", s.not_simulated);
    let r = simulate(&d, &g).unwrap();
    assert!(
        r.sources
            .iter()
            .any(|x| x.name == "lifestealing" && x.casts > 0.0)
    );
    assert!(r.gaps.iter().any(|x| x.name == "proc:lifestealing"));
    assert!(
        (r.dps_mean - EFFECT_ENCHANTS_DPS).abs() < 1e-6,
        "{}",
        r.dps_mean
    );
}

const EFFECT_ENCHANTS_DPS: f64 = 315.5320096087809;

#[test]
fn set_bonus_energy_cost_and_damage_against_undead_hand_calculated() {
    let items = ItemDb::from_json(
        r#"{
        "items": [
          {"id": 1, "name": "Hands", "slot": "Hands", "type": "Leather", "set_id": 5},
          {"id": 2, "name": "Legs", "slot": "Legs", "type": "Leather", "set_id": 5}
        ],
        "sets": [
          {"id": 5, "name": "Test Set", "items": [1, 2],
           "bonuses": [{"pieces": 2,
                        "stats": {"energy_cost_eviscerate": -5, "energy_cost_rupture": -5, "damage_percent_vs_undead": 2},
                        "effects": [{"text": "Decrease the energy cost of Eviscerate and Rupture by 5.", "kind": "unknown", "simulated": true}]}]}
        ]}"#,
    )
    .unwrap();
    let mut c = character("rogue", &[("Hands", 1), ("Legs", 2)]);
    // Not an undead boss: the energy cost counts, the damage does not.
    let (g, s) = apply_gear(&rogue(), &c, &items).unwrap();
    close(g.gear_energy_cost["eviscerate"], -5.0);
    close(g.gear_energy_cost["rupture"], -5.0);
    close(g.gear_damage_percent, 0.0);
    assert!(s.not_simulated.is_empty());
    c.fight.creature_type = Some("Undead".into());
    let (g, _) = apply_gear(&rogue(), &c, &items).unwrap();
    close(g.gear_damage_percent, 2.0);
    // One piece: no bonus.
    let one = character("rogue", &[("Hands", 1)]);
    assert!(
        apply_gear(&rogue(), &one, &items)
            .unwrap()
            .0
            .gear_energy_cost
            .is_empty()
    );
}

/// Spell damage against one creature type counts only on that boss; a paladin's Holy spell
/// damage is its general spell damage, a mage's is not.
#[test]
fn spell_damage_against_creatures_and_by_school() {
    let item = r#"{"items":[{"id":1,"name":"Ring","quality":4,"item_level":70,"required_level":60,"slot":"Finger",
        "forever":"new","status":"sourced","stats":{"spell_damage_vs_undead":48,"holy_spell_damage":20},"sources":[]}],"sets":[],"enchants":[]}"#;
    let items = forever_engine::items::ItemDb::from_json(item).unwrap();
    for (class, file, undead, other) in [
        (
            "paladin",
            include_str!("../../../data/paladin/class.json"),
            68.0,
            20.0,
        ),
        (
            "mage",
            include_str!("../../../data/mage/class.json"),
            48.0,
            0.0,
        ),
    ] {
        let data = ClassData::from_json(file).unwrap();
        for (creature, want) in [("Undead", undead), ("Beast", other)] {
            let c = Character::from_json(&format!(
                r#"{{"class":"{class}","race":"human","level":60,"gear":{{"Finger 1":1}}}}"#
            ));
            let mut c = c.unwrap();
            c.fight.creature_type = Some(creature.into());
            let (out, _) = forever_engine::items::apply_gear(&data, &c, &items).unwrap();
            assert_eq!(out.gear_spell_power, want, "{class} {creature}");
        }
    }
}
