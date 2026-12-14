use forever_engine::{Character, HunterData, Status, derive_hunter_stats};

fn data() -> HunterData {
    HunterData::from_json(include_str!("../../../data/hunter.json")).unwrap()
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn example_hunter_hand_calculated() {
    let s = derive_hunter_stats(&data(), &example()).unwrap();
    // 2*60 + 2*300 - 10 + 200
    close(s.ranged_attack_power, 910.0);
    // 0 + 300/53 + 3
    close(s.crit_percent, 300.0 / 53.0 + 3.0);
    // 9% against +3, minus 3% hit
    close(s.miss_percent, 6.0);
    // 3.0 s / 1.15
    close(s.attack_interval, 3.0 / 1.15);
}

#[test]
fn hit_cannot_push_miss_below_zero() {
    let mut c = example();
    c.target_level_diff = 0;
    c.gear_hit_percent = 8.0;
    close(derive_hunter_stats(&data(), &c).unwrap().miss_percent, 0.0);
}

#[test]
fn lists_each_placeholder_once_and_skips_verified() {
    let mut d = data();
    d.values.rap_offset.status = Status::Verified;
    let s = derive_hunter_stats(&d, &example()).unwrap();
    assert_eq!(
        s.placeholders,
        [
            "rap_per_level",
            "rap_per_agility",
            "base_crit_percent",
            "agility_per_crit_percent",
            "miss_percent_by_level_diff"
        ]
    );
}

#[test]
fn rejects_invalid_input() {
    let mut c = example();
    c.target_level_diff = 4;
    assert!(derive_hunter_stats(&data(), &c).is_err());
    let mut c = example();
    c.weapon.speed = 0.0;
    assert!(derive_hunter_stats(&data(), &c).is_err());
}
