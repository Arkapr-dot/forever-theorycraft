use forever_engine::{BuffDb, Character, ClassData, Status, apply_buffs, derive_stats};
use std::collections::BTreeSet;

fn class(name: &str) -> ClassData {
    let path = format!(
        "{}/../../data/{name}/class.json",
        env!("CARGO_MANIFEST_DIR")
    );
    ClassData::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A tiny database: every number is easy to add by hand.
fn db() -> BuffDb {
    BuffDb::from_json(
        r#"{"buffs": [
      {"id": "kings", "name": "Kings", "group": "raid", "for": ["melee"], "stat_percent": 10,
       "status": "verified", "source": "test"},
      {"id": "shout", "name": "Shout", "group": "raid", "for": ["melee"],
       "stats": {"melee_attack_power": 100}, "status": "sourced", "source": "test"},
      {"id": "aura", "name": "Aura", "group": "raid", "for": ["ranged"],
       "stats": {"ranged_attack_power": 50}, "talent": "trueshot_aura", "status": "sourced", "source": "test"},
      {"id": "wild", "name": "Wild", "group": "raid", "for": ["melee"],
       "stats": {"agility": 20, "crit_percent": 2, "spell_damage": 30}, "status": "verified", "source": "test"},
      {"id": "sunder", "name": "Sunder", "group": "debuff", "for": ["melee"], "armor_reduction": 2250,
       "exclusive": "major_armor", "status": "verified", "source": "test"},
      {"id": "expose", "name": "Expose", "group": "debuff", "for": ["melee"], "armor_reduction": 1700,
       "exclusive": "major_armor", "status": "verified", "source": "test"},
      {"id": "fire", "name": "Fire", "group": "debuff", "for": ["melee"], "armor_reduction": 505,
       "status": "placeholder", "source": "test"},
      {"id": "slow_sunder", "name": "Slow Sunder", "group": "debuff", "for": ["melee"],
       "armor_reduction": 2250, "ramp": {"seconds": [2, 4], "status": "placeholder", "source": "test"},
       "status": "verified", "source": "test"},
      {"id": "late_fire", "name": "Late Fire", "group": "debuff", "for": ["melee"], "armor_reduction": 505,
       "ramp": {"seconds": [3], "status": "verified", "source": "test"}, "status": "verified", "source": "test"},
      {"id": "stone", "name": "Stone", "group": "consumable", "for": ["melee"], "weapon_damage": 8,
       "weapon_kinds": ["dagger"], "status": "verified", "source": "test"},
      {"id": "keen", "name": "Keen", "group": "consumable", "for": ["melee"],
       "stats": {"crit_percent": 2}, "weapon_kinds": ["dagger", "sword"], "status": "verified", "source": "test"},
      {"id": "totem", "name": "Totem", "group": "raid", "for": ["melee"], "effect": "Extra attacks.",
       "status": "verified", "source": "test"},
      {"id": "wind", "name": "Wind", "group": "raid", "for": ["melee"],
       "proc": {"name": "windfury", "chance_percent": 20, "extra_attack_power": 246,
                "main_hand_only": true, "status": "sourced", "source": "test"},
       "status": "sourced", "source": "test"}
    ]}"#,
    )
    .unwrap()
}

fn rogue(buffs: &[&str]) -> Character {
    let mut c = Character::from_json(
        r#"{"class":"rogue","race":"night_elf","level":60,"agility":100,
            "weapon":{"min_damage":50,"max_damage":70,"speed":1.8,"dagger":true},
            "off_hand":{"min_damage":40,"max_damage":60,"speed":2.6,"kind":"sword"},
            "fight":{"target_armor":3000}}"#,
    )
    .unwrap();
    c.buffs = buffs.iter().map(|s| s.to_string()).collect();
    c
}

#[test]
fn kings_multiplies_attributes_after_flat_bonuses_hand_calculated() {
    let data = class("rogue");
    let plain = derive_stats(&data, &rogue(&[])).unwrap();
    let (c, _) = apply_buffs(&data, &rogue(&["wild", "kings"]), &db()).unwrap();
    let s = derive_stats(&data, &c).unwrap();
    // (base + gear 100 + Wild 20) * 1.1
    assert!((s.agility - (plain.agility + 20.0) * 1.1).abs() < 1e-9);
    assert!((s.strength - plain.strength * 1.1).abs() < 1e-9);
}

#[test]
fn flat_stats_go_to_the_matching_fields() {
    let data = class("rogue");
    let (c, sum) = apply_buffs(&data, &rogue(&["shout", "aura", "wild"]), &db()).unwrap();
    // A rogue swings in melee: melee AP counts, ranged AP does not.
    assert_eq!(c.gear_attack_power, 100.0);
    assert_eq!(c.agility, 120.0);
    assert_eq!(c.gear_crit_percent, 2.0);
    assert_eq!(sum.other.get("spell_damage"), Some(&30.0));
    assert!(c.buffs.is_empty());
    assert_eq!(sum.applied, ["Shout", "Aura", "Wild"]);
}

#[test]
fn melee_attack_power_does_not_reach_a_hunter() {
    let data = class("hunter");
    let mut c = Character::from_json(r#"{"class":"hunter","level":60}"#).unwrap();
    c.buffs = vec!["shout".into(), "aura".into()];
    let (c, _) = apply_buffs(&data, &c, &db()).unwrap();
    assert_eq!(c.gear_attack_power, 50.0);
}

#[test]
fn a_raid_buff_is_not_added_to_the_talent_that_gives_it() {
    let data = class("hunter");
    let mut c = Character::from_json(r#"{"class":"hunter","level":60}"#).unwrap();
    c.buffs = vec!["aura".into()];
    let (without, _) = apply_buffs(&data, &c, &db()).unwrap();
    assert_eq!(without.gear_attack_power, 50.0);
    c.talents.insert("trueshot_aura".into(), 1);
    let (with, summary) = apply_buffs(&data, &c, &db()).unwrap();
    assert_eq!(with.gear_attack_power, 0.0);
    assert!(summary.applied.is_empty());
    assert!(summary.not_simulated[0].starts_with("Aura: your talent"));
}

#[test]
fn armor_debuffs_lower_target_armor_to_no_less_than_zero() {
    let data = class("rogue");
    let (c, _) = apply_buffs(&data, &rogue(&["sunder", "fire"]), &db()).unwrap();
    assert_eq!(c.fight.target_armor, 3000.0 - 2250.0 - 505.0);
    let mut low = rogue(&["sunder", "fire"]);
    low.fight.target_armor = 1000.0;
    let (c, _) = apply_buffs(&data, &low, &db()).unwrap();
    assert_eq!(c.fight.target_armor, 0.0);
}

#[test]
fn debuffs_with_timings_lower_the_armor_step_by_step_hand_calculated() {
    let data = class("rogue");
    let (c, summary) = apply_buffs(&data, &rogue(&["slow_sunder", "late_fire"]), &db()).unwrap();
    // 3000 armor; half of 2250 at 2 s and 4 s, 505 at 3 s.
    let steps: Vec<(f64, f64)> = c
        .fight
        .armor_ramp
        .iter()
        .map(|s| (s.until_seconds, s.armor))
        .collect();
    assert_eq!(steps, [(2.0, 3000.0), (3.0, 1875.0), (4.0, 1370.0)]);
    assert_eq!(c.fight.target_armor, 245.0);
    // Only the timing that is not verified is listed.
    let timings: Vec<&str> = summary
        .gaps
        .iter()
        .filter(|g| g.name.starts_with("Debuff timing"))
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(timings, ["Debuff timing: Slow Sunder"]);

    // Armor stops at 0, so no step is left after it reaches 0.
    let mut low = rogue(&["slow_sunder", "late_fire"]);
    low.fight.target_armor = 1000.0;
    let (c, _) = apply_buffs(&data, &low, &db()).unwrap();
    assert_eq!(c.fight.armor_ramp.len(), 1);
    assert_eq!(c.fight.armor_ramp[0].armor, 1000.0);
    assert_eq!(c.fight.target_armor, 0.0);
}

#[test]
fn exclusive_buffs_do_not_stack() {
    let err = apply_buffs(&class("rogue"), &rogue(&["sunder", "expose"]), &db()).unwrap_err();
    assert_eq!(err, "Expose and Sunder do not stack");
    let err = apply_buffs(&class("rogue"), &rogue(&["nope"]), &db()).unwrap_err();
    assert_eq!(err, "unknown buff `nope`");
}

#[test]
fn a_stone_adds_damage_only_to_weapons_of_its_kind() {
    let (c, sum) = apply_buffs(&class("rogue"), &rogue(&["stone"]), &db()).unwrap();
    let w = c.weapon.unwrap();
    assert_eq!((w.min_damage, w.max_damage), (58.0, 78.0));
    let o = c.off_hand.unwrap();
    assert_eq!((o.min_damage, o.max_damage), (40.0, 60.0));
    assert!(sum.not_simulated.is_empty());
}

#[test]
fn effects_and_non_verified_values_are_reported() {
    let (_, sum) =
        apply_buffs(&class("rogue"), &rogue(&["totem", "fire", "shout"]), &db()).unwrap();
    assert_eq!(sum.not_simulated, ["Totem: Extra attacks."]);
    let gaps: Vec<_> = sum
        .gaps
        .iter()
        .map(|g| (g.name.as_str(), g.status))
        .collect();
    assert_eq!(
        gaps,
        [
            ("Buff: Fire", Status::Placeholder),
            ("Buff: Shout", Status::Sourced)
        ]
    );
}

#[test]
fn the_buff_data_file_is_consistent() {
    let path = format!("{}/../../data/buffs.json", env!("CARGO_MANIFEST_DIR"));
    let db = BuffDb::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut ids = BTreeSet::new();
    for b in &db.buffs {
        assert!(ids.insert(&b.id), "duplicate id {}", b.id);
        assert!(
            ["raid", "debuff", "consumable"].contains(&b.group.as_str()),
            "{}",
            b.id
        );
        assert!(!b.roles.is_empty(), "{} helps no one", b.id);
        assert!(!b.source.is_empty(), "{} has no source", b.id);
    }
    // Each preset applies without a conflict when, as the web app does, the
    // first buff of an exclusive group wins.
    let mut taken = BTreeSet::new();
    let preset: Vec<String> = db
        .buffs
        .iter()
        .filter(|b| b.preset.is_some())
        .filter(|b| b.exclusive.as_ref().is_none_or(|g| taken.insert(g.clone())))
        .map(|b| b.id.clone())
        .collect();
    for name in ["rogue", "hunter", "mage", "warrior"] {
        let mut c = Character::from_json(&format!(r#"{{"class":"{name}","level":60}}"#)).unwrap();
        c.buffs = preset.clone();
        apply_buffs(&class(name), &c, &db).unwrap();
    }
}

#[test]
fn a_buff_proc_reaches_the_character() {
    let (c, sum) = apply_buffs(&class("rogue"), &rogue(&["wind"]), &db()).unwrap();
    assert!(sum.not_simulated.is_empty());
    assert_eq!(c.procs.len(), 1);
    assert_eq!(c.procs[0].extra_attack_power, Some(246.0));
    assert!(c.procs[0].main_hand_only);
}

#[test]
fn a_stone_has_no_room_on_poisoned_weapons() {
    let mut c = rogue(&["stone"]);
    c.rotation = vec!["instant_poison".into()];
    let (g, sum) = apply_buffs(&class("rogue"), &c, &db()).unwrap();
    assert_eq!(g.weapon.unwrap().min_damage, 50.0);
    assert_eq!(
        sum.not_simulated,
        ["Stone: the weapons carry poisons or another stone"]
    );
}

#[test]
fn a_stone_still_fits_the_hand_without_poison() {
    let mut c = rogue(&["stone"]);
    // Both weapons daggers; the poison is on the off hand only.
    c.off_hand = c.weapon.clone();
    c.weapon_poisons = [None, Some("instant_poison".into())];
    let (g, sum) = apply_buffs(&class("rogue"), &c, &db()).unwrap();
    assert_eq!(g.weapon.unwrap().min_damage, 58.0);
    assert_eq!(g.off_hand.unwrap().min_damage, 50.0);
    assert!(sum.not_simulated.is_empty());
}

#[test]
fn a_crit_stone_needs_a_free_weapon_and_one_stone_fits_a_hand() {
    // On a free weapon: +2 crit for the character (cmangos applies a weapon-bound
    // crit aura to every fitting hand).
    let (c, sum) = apply_buffs(&class("rogue"), &rogue(&["keen"]), &db()).unwrap();
    assert_eq!(c.gear_crit_percent, 2.0);
    assert_eq!(c.melee_only_crit_percent, 2.0);
    assert!(sum.not_simulated.is_empty());
    // Poisons on both hands: no room, no crit.
    let mut p = rogue(&["keen"]);
    p.rotation = vec!["instant_poison".into()];
    let (c, sum) = apply_buffs(&class("rogue"), &p, &db()).unwrap();
    assert_eq!(c.gear_crit_percent, 0.0);
    assert_eq!(
        sum.not_simulated,
        ["Keen: the weapons carry poisons or another stone"]
    );
    // The dagger takes the first stone listed; the sword is left for the second.
    let (c, sum) = apply_buffs(&class("rogue"), &rogue(&["stone", "keen"]), &db()).unwrap();
    assert_eq!(c.weapon.unwrap().min_damage, 58.0);
    assert_eq!(c.gear_crit_percent, 2.0);
    assert!(sum.not_simulated.is_empty());
    let mut d = rogue(&["stone", "keen"]);
    d.off_hand = None;
    let (c, sum) = apply_buffs(&class("rogue"), &d, &db()).unwrap();
    assert_eq!(c.gear_crit_percent, 0.0);
    assert_eq!(
        sum.not_simulated,
        ["Keen: the weapons carry poisons or another stone"]
    );
}

fn warrior(buffs: &[&str]) -> Character {
    let mut c = Character::from_json(
        r#"{"class":"warrior","race":"orc","level":60,"fight":{"target_armor":3000}}"#,
    )
    .unwrap();
    c.buffs = buffs.iter().map(|s| s.to_string()).collect();
    c
}

#[test]
fn a_warrior_takes_the_melee_armor_debuffs_and_they_do_not_stack() {
    // Sunder 2250 and Fire 505 off 3000 armor; Sunder with Expose is an error as for the rogue.
    let data = class("warrior");
    let (c, _) = apply_buffs(&data, &warrior(&["sunder", "fire"]), &db()).unwrap();
    assert_eq!(c.fight.target_armor, 3000.0 - 2250.0 - 505.0);
    let err = apply_buffs(&data, &warrior(&["sunder", "expose"]), &db()).unwrap_err();
    assert_eq!(err, "Expose and Sunder do not stack");
}
