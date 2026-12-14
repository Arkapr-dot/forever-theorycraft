use forever_engine::{Character, HunterData, simulate, stat_weights, weights_csv};

fn data() -> HunterData {
    HunterData::from_json(include_str!("../../../data/hunter.json")).unwrap()
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap()
}

/// Auto Shot only, no randomness: no miss, no crit, fixed weapon damage.
fn plain() -> Character {
    let mut c = example();
    c.agility = 0.0;
    c.gear_crit_percent = 0.0;
    c.gear_hit_percent = 9.0;
    c.gear_ranged_attack_power = 0.0;
    c.weapon.min_damage = 100.0;
    c.weapon.max_damage = 100.0;
    c.ammo_dps = 0.0;
    c.quiver_haste_percent = 0.0;
    c.rotation.clear();
    c.fight.target_armor = 0.0;
    c.fight.duration_seconds = 29.0;
    c.fight.iterations = 3;
    c
}

#[test]
fn auto_shot_hand_calculated() {
    let r = simulate(&data(), &plain()).unwrap();
    // RAP = 2*60 - 10 = 110. Shot = (100 + 110/14 * 3) * 1.15 (Lone Wolf).
    // Shots at 0, 3, ..., 27 s: 10 shots in 29 s.
    let shot = (100.0 + 110.0 / 14.0 * 3.0) * 1.15;
    assert!((r.dps_mean - 10.0 * shot / 29.0).abs() < 1e-9);
    assert_eq!(r.sources[0].casts, 10.0);
    assert_eq!(r.dps_std_dev, 0.0);
}

#[test]
fn armor_reduces_physical_damage() {
    let mut c = plain();
    c.fight.target_armor = 5500.0; // equals 400 + 85 * 60, so 50% reduction
    let r = simulate(&data(), &c).unwrap();
    let shot = (100.0 + 110.0 / 14.0 * 3.0) * 1.15 * 0.5;
    assert!((r.dps_mean - 10.0 * shot / 29.0).abs() < 1e-9);
}

#[test]
fn same_seed_same_result_golden() {
    let a = simulate(&data(), &example()).unwrap();
    let b = simulate(&data(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 141.814_495_399_717_97;

#[test]
fn no_mana_means_no_abilities_with_cost() {
    let mut c = example();
    c.mana = 0.0;
    c.mp5 = 0.0;
    let r = simulate(&data(), &c).unwrap();
    assert!(r.sources[1..].iter().all(|s| s.casts == 0.0));
    assert!(r.sources[0].casts > 0.0);
}

#[test]
fn aimed_shot_blocks_and_resets_auto_shot() {
    let mut c = plain();
    c.mana = 10_000.0;
    c.rotation = vec!["aimed_shot".into()];
    let r = simulate(&data(), &c).unwrap();
    // Auto Shot never fires during a 3 s Aimed Shot cast.
    let casts: Vec<(f64, f64)> = r
        .log
        .iter()
        .filter(|e| e.source == "aimed_shot" && e.event == "cast start")
        .map(|e| (e.time, e.time + 3.0))
        .collect();
    assert!(!casts.is_empty());
    for e in r.log.iter().filter(|e| e.source == "auto_shot") {
        assert!(
            casts
                .iter()
                .all(|(s, f)| e.time <= *s + 1e-9 || e.time >= *f - 1e-9)
        );
    }
}

#[test]
fn weights_are_positive_and_hit_is_zero_when_capped() {
    let mut c = example();
    c.fight.iterations = 300;
    let w = stat_weights(&data(), &c).unwrap();
    let get = |n: &str| {
        w.weights
            .iter()
            .find(|x| x.stat == n)
            .unwrap()
            .dps_per_point
    };
    assert!(get("agility") > 0.0);
    assert!(get("ranged_attack_power") > 0.0);
    assert!(get("crit_percent") > 0.0);
    assert!(weights_csv(&w).starts_with("stat,step,"));

    let mut capped = plain();
    capped.gear_hit_percent = 20.0;
    let w = stat_weights(&data(), &capped).unwrap();
    assert_eq!(w.weights[3].dps_per_point, 0.0);
}
