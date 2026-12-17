//! Mutilate, Vanish, Preparation and Expose Armor (Phase 3b, group 2).

use forever_engine::stats::{RotationCondition, Weapon};
use forever_engine::{BuffDb, Character, ClassData, SimResult, apply_buffs, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/rogue/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

/// No miss, dodge, glancing blow or crit, no talents needed for the talent abilities,
/// and two 100-damage daggers: every attack lands for a fixed amount.
fn certain() -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
    ] {
        set(&mut d, name, 0.0);
    }
    set(&mut d, "base_crit_percent", 0.0);
    for a in d.abilities.values_mut() {
        a.value.talent = None;
    }
    let mut c =
        Character::from_json(include_str!("../../../examples/human-rogue-60.json")).unwrap();
    c.race = None;
    c.talents.clear();
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.energy_tick_phase = Some(2.0); // energy ticks at 2, 4, 6 s
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    c.weapon = Some(dagger());
    c.off_hand = Some(dagger());
    (d, c)
}

fn dagger() -> Weapon {
    Weapon {
        min_damage: 100.0,
        max_damage: 100.0,
        speed: 2.0,
        dagger: true,
        kind: String::new(),
    }
}

fn rotation(c: &mut Character, ids: &[&str]) {
    c.rotation = ids.iter().map(|s| s.to_string()).collect();
}

fn source<'a>(r: &'a SimResult, name: &str) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

fn times(r: &SimResult, name: &str) -> Vec<f64> {
    r.log
        .iter()
        .filter(|e| e.source == name && !e.event.contains("off hand"))
        .map(|e| e.time)
        .collect()
}

fn take(d: &mut ClassData, c: &mut Character, list: &[(&str, u32)]) {
    for (id, rank) in list {
        let t = d
            .talents
            .as_mut()
            .unwrap()
            .talents
            .iter_mut()
            .find(|t| t.id == *id)
            .unwrap();
        t.tier = 0;
        t.requires = None;
        c.talents.insert(id.to_string(), *rank);
    }
}

/// The dagger hit with 100 attack power: 100 + 100 / 14 x 1.7 (normalized).
fn weapon_hit() -> f64 {
    100.0 + 100.0 / 14.0 * 1.7
}

#[test]
fn mutilate_strikes_with_both_daggers_hand_calculated() {
    let (d, mut c) = certain();
    rotation(&mut c, &["mutilate"]);
    c.fight.duration_seconds = 0.5;
    let r = simulate(&d, &c).unwrap();
    // 60 Energy: one cast at 0 s. Main hand: the weapon hit plus 88 (rank 3); off hand: half
    // the weapon hit (the off-hand share) plus the full 88.
    let m = source(&r, "mutilate");
    assert_eq!(m.casts, 1.0);
    assert_eq!(m.hits, 2.0);
    close(m.damage, weapon_hit() + 88.0 + weapon_hit() * 0.5 + 88.0);
    // Rank 1 (level 40) adds 44.
    close(d.abilities["mutilate"].value.at_level(45).flat_damage, 44.0);
}

#[test]
fn mutilate_needs_a_dagger_in_each_hand() {
    let (d, mut c) = certain();
    rotation(&mut c, &["mutilate"]);
    c.fight.duration_seconds = 0.5;
    let mut sword = dagger();
    sword.dagger = false;
    c.off_hand = Some(sword.clone());
    assert_eq!(source(&simulate(&d, &c).unwrap(), "mutilate").casts, 0.0);
    c.off_hand = Some(dagger());
    c.weapon = Some(sword);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "mutilate").casts, 0.0);
}

#[test]
fn mutilate_deals_half_again_on_a_poisoned_target_hand_calculated() {
    let (mut d, mut c) = certain();
    for id in ["deadly_poison", "instant_poison"] {
        let p = d
            .abilities
            .get_mut(id)
            .unwrap()
            .value
            .weapon_proc
            .as_mut()
            .unwrap();
        p.chance_percent = 100.0;
        p.resist_percent = 0.0;
    }
    rotation(&mut c, &["mutilate"]);
    c.fight.duration_seconds = 0.5;
    let one = weapon_hit() * 1.5 + 2.0 * 88.0;
    close(source(&simulate(&d, &c).unwrap(), "mutilate").damage, one);
    // The swings at the pull come first: the off hand's Deadly Poison stack is on the
    // target when Mutilate lands, x1.5.
    c.weapon_poisons = [None, Some("deadly_poison".into())];
    close(
        source(&simulate(&d, &c).unwrap(), "mutilate").damage,
        one * 1.5,
    );
    // Instant Poison leaves no poison on the target.
    c.weapon_poisons = [Some("instant_poison".into()), None];
    close(source(&simulate(&d, &c).unwrap(), "mutilate").damage, one);
}

#[test]
fn cold_blood_makes_both_mutilate_hands_crit() {
    let (mut d, mut c) = certain();
    set(&mut d, "energy_max", 1000.0);
    rotation(&mut c, &["cold_blood", "mutilate"]);
    c.min_combo_points.insert("cold_blood".into(), 2);
    c.fight.duration_seconds = 1.5;
    // Mutilate at 0 s (2 points), Cold Blood after it, then both hands of the second
    // Mutilate at 1 s crit.
    let r = simulate(&d, &c).unwrap();
    let m = source(&r, "mutilate");
    assert_eq!((m.hits, m.crits), (2.0, 2.0));
}

#[test]
fn seal_fate_adds_one_point_however_many_mutilate_hands_crit() {
    let (mut d, mut c) = certain();
    set(&mut d, "energy_max", 1000.0);
    set(&mut d, "base_crit_percent", 100.0);
    take(&mut d, &mut c, &[("seal_fate", 3)]);
    rotation(&mut c, &["eviscerate", "mutilate"]);
    c.min_combo_points.insert("eviscerate".into(), 4);
    c.fight.duration_seconds = 3.5;
    // Both hands crit: 2 + 1 = 3 points from each Mutilate (0 and 1 s), so 4 are there
    // only after the second and Eviscerate follows at 2 s (at 1 s with 2 extra points).
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "eviscerate")[0], 2.0);
}

/// Armor multiplier against `armor` at level 60.
fn armor_factor(d: &ClassData, armor: f64) -> f64 {
    let k =
        d.values["armor_constant_base"].value + d.values["armor_constant_per_level"].value * 60.0;
    1.0 - armor / (armor + k)
}

#[test]
fn expose_armor_takes_450_per_point_off_the_target_hand_calculated() {
    let (d, mut c) = certain();
    c.fight.target_armor = 3731.0;
    c.weapon = Some(Weapon {
        speed: 100.0, // no swings in the window
        ..dagger()
    });
    c.off_hand = None;
    rotation(&mut c, &["expose_armor", "sinister_strike"]);
    c.min_combo_points.insert("expose_armor".into(), 1);
    c.fight.duration_seconds = 2.5;
    let r = simulate(&d, &c).unwrap();
    // Sinister Strike at 0 s (55 Energy left), Expose Armor with its 1 point at 1 s (30),
    // Sinister Strike at 2 s after the tick (50).
    assert_eq!(times(&r, "expose_armor"), vec![1.0, 1.0]); // the roll and the debuff
    let ss: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "sinister_strike")
        .map(|e| e.damage)
        .collect();
    close(
        ss[1] / ss[0],
        armor_factor(&d, 3731.0 - 450.0) / armor_factor(&d, 3731.0),
    );
}

#[test]
fn expose_armor_does_not_stack_with_sunder_armor() {
    let (d, mut c) = certain();
    c.fight.target_armor = 3731.0;
    c.weapon = Some(Weapon {
        speed: 100.0,
        ..dagger()
    });
    c.off_hand = None;
    c.fight.duration_seconds = 40.0;
    rotation(&mut c, &["sinister_strike"]);
    c.buffs = vec!["sunder_armor".into()];
    let db = BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let sim = |c: &Character| simulate(&d, &apply_buffs(&d, c, &db).unwrap().0).unwrap();
    let plain = sim(&c);
    // With 1 point Expose (450) is smaller than Sunder's 2250: Sinister Strike hits the
    // same once Sunder is fully on.
    rotation(&mut c, &["expose_armor", "sinister_strike"]);
    c.min_combo_points.insert("expose_armor".into(), 1);
    let r = sim(&c);
    // At 1 s and again when it runs out at 31 s.
    assert_eq!(source(&r, "expose_armor").casts, 2.0);
    let late = |r: &SimResult| {
        r.log
            .iter()
            .filter(|e| e.source == "sinister_strike" && e.time > 30.0)
            .map(|e| e.damage)
            .next()
            .unwrap()
    };
    close(late(&r), late(&plain));
    // With 5 points Expose (2250) equals Sunder: still no gain. Without Sunder it counts.
    c.min_combo_points.insert("expose_armor".into(), 5);
    let r = sim(&c);
    close(late(&r), late(&plain));
    c.buffs.clear();
    let bare = sim(&c);
    rotation(&mut c, &["sinister_strike"]);
    let none = sim(&c);
    close(
        late(&bare) / late(&none),
        armor_factor(&d, 3731.0 - 2250.0) / armor_factor(&d, 3731.0),
    );
}

#[test]
fn improved_expose_armor_costs_less_and_refunds_points_at_five() {
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", 0.0);
    take(&mut d, &mut c, &[("improved_expose_armor", 2)]);
    c.weapon = Some(Weapon {
        speed: 100.0,
        ..dagger()
    });
    c.off_hand = None;
    c.fight.target_armor = 3731.0;
    rotation(&mut c, &["expose_armor", "eviscerate", "sinister_strike"]);
    c.min_combo_points.insert("eviscerate".into(), 2);
    let k = RotationCondition {
        buff_up: Some("expose_armor".into()),
        ..Default::default()
    };
    c.rotation_conditions.insert("eviscerate".into(), k);
    set(&mut d, "energy_max", 1000.0);
    c.fight.duration_seconds = 6.5;
    // Five Sinister Strikes (0 to 4 s), Expose Armor with 5 points at 5 s: it gives 2
    // points back, so Eviscerate (2 points, only while Expose is up) follows at 6 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "expose_armor")[0], 5.0);
    assert_eq!(times(&r, "eviscerate"), vec![6.0]);
    // Without the talent no points come back.
    c.talents.clear();
    let r = simulate(&d, &c).unwrap();
    assert!(times(&r, "eviscerate").is_empty());
    // Energy: 25 Energy, 10 less at rank 2. With 50 Energy and no regeneration,
    // Hemorrhage (35) leaves 15: enough for Expose Armor at rank 2 only.
    set(&mut d, "energy_max", 50.0);
    set(&mut d, "energy_per_tick", 0.0);
    rotation(&mut c, &["expose_armor", "hemorrhage"]);
    c.rotation_conditions.clear();
    c.min_combo_points.insert("expose_armor".into(), 1);
    c.fight.duration_seconds = 5.0;
    let casts =
        |d: &ClassData, c: &Character| source(&simulate(d, c).unwrap(), "expose_armor").casts;
    assert_eq!(casts(&d, &c), 0.0);
    take(&mut d, &mut c, &[("improved_expose_armor", 1)]);
    assert_eq!(casts(&d, &c), 0.0);
    take(&mut d, &mut c, &[("improved_expose_armor", 2)]);
    assert_eq!(casts(&d, &c), 1.0);
}

#[test]
fn vanish_lets_ambush_open_again_hand_calculated() {
    let (d, mut c) = certain();
    rotation(&mut c, &["ambush", "vanish"]);
    let k = RotationCondition {
        min_energy: Some(60.0),
        ..Default::default()
    };
    c.rotation_conditions.insert("vanish".into(), k);
    c.fight.duration_seconds = 2.5;
    let r = simulate(&d, &c).unwrap();
    // Ambush at 0 s (Poised: 50 left), the tick at 2 s brings 70: Vanish, and Ambush at
    // once at its full 60.
    assert_eq!(times(&r, "ambush"), vec![0.0, 2.0]);
    assert_eq!(times(&r, "vanish"), vec![2.0]);
    assert_eq!(source(&r, "vanish").casts, 1.0);
    // Without Vanish, Ambush opens once.
    rotation(&mut c, &["ambush"]);
    assert_eq!(times(&simulate(&d, &c).unwrap(), "ambush"), vec![0.0]);
}

#[test]
fn preparation_finishes_the_vanish_cooldown() {
    let (d, mut c) = certain();
    rotation(&mut c, &["hemorrhage", "vanish", "preparation"]);
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "vanish").casts, 2.0);
    assert_eq!(source(&r, "preparation").casts, 1.0);
    rotation(&mut c, &["hemorrhage", "vanish"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "vanish").casts, 1.0);
}

#[test]
fn elusiveness_shortens_vanish_by_90_seconds() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("elusiveness", 2)]);
    rotation(&mut c, &["hemorrhage", "vanish"]);
    c.fight.duration_seconds = 215.0;
    // 300 - 90 = 210 s: Vanish at 0 and at 210 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "vanish").casts, 2.0);
}

/// The dagger example with its gear, the talent abilities usable without their talents.
fn daggers(ids: &[&str]) -> (ClassData, Character) {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let mut d = data();
    for a in d.abilities.values_mut() {
        a.value.talent = None;
    }
    let mut c = Character::from_json(include_str!(
        "../../../examples/human-rogue-60-daggers.json"
    ))
    .unwrap();
    rotation(&mut c, ids);
    let (g, _) = forever_engine::items::apply_gear(&d, &c, &db).unwrap();
    (d, g)
}

fn golden(d: &ClassData, c: &Character, want: f64) {
    let a = simulate(d, c).unwrap();
    let b = simulate(d, c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!((a.dps_mean - want).abs() < 1e-6, "dps {}", a.dps_mean);
}

#[test]
fn mutilate_and_expose_armor_golden() {
    let (d, mut c) = daggers(&[
        "ambush",
        "expose_armor",
        "slice_and_dice",
        "cold_blood",
        "eviscerate",
        "mutilate",
    ]);
    c.weapon_poisons = [Some("instant_poison".into()), Some("deadly_poison".into())];
    golden(&d, &c, MUTILATE_DPS);
}

// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const MUTILATE_DPS: f64 = 394.94896888247314;

#[test]
fn vanish_and_preparation_golden() {
    let (d, mut c) = daggers(&[
        "ambush",
        "vanish",
        "preparation",
        "slice_and_dice",
        "cold_blood",
        "eviscerate",
        "backstab",
    ]);
    let k = RotationCondition {
        min_energy: Some(60.0),
        ..Default::default()
    };
    c.rotation_conditions.insert("vanish".into(), k);
    let r = simulate(&d, &c).unwrap();
    // A 180 s fight: Vanish at its first chance and again after Preparation.
    close(source(&r, "vanish").casts, 2.0);
    close(source(&r, "preparation").casts, 1.0);
    assert!(
        source(&r, "ambush").casts > 2.9,
        "{}",
        source(&r, "ambush").casts
    );
    golden(&d, &c, VANISH_DPS);
}

// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const VANISH_DPS: f64 = 293.58944081564954;
