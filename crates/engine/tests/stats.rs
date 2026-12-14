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
    // 300/53 agility crit, gear crit 3 loses 0.6 * 3 = 1.8, everything loses 1 * 3
    close(s.crit_percent, 300.0 / 53.0 + (3.0 - 1.8) - 3.0);
    // +3 target, skill 300: defense 315, gap 15, base miss 5 + 15 * 0.2 = 8,
    // hit suppression (15 - 10) * 0.2 = 1, so 3 hit counts as 2.
    close(s.hit_cap_percent, 9.0);
    close(s.miss_percent, 8.0 - 2.0);
    // 3.0 s / 1.15
    close(s.attack_interval, 3.0 / 1.15);
}

#[test]
fn nine_hit_caps_a_plus_three_target() {
    let mut c = example();
    c.gear_hit_percent = 9.0;
    close(derive_hunter_stats(&data(), &c).unwrap().miss_percent, 0.0);
    c.gear_hit_percent = 12.0;
    close(derive_hunter_stats(&data(), &c).unwrap().miss_percent, 0.0);
}

#[test]
fn weapon_skill_305_removes_suppression() {
    let mut c = example();
    c.weapon_skill = 305.0;
    c.gear_hit_percent = 0.0;
    let s = derive_hunter_stats(&data(), &c).unwrap();
    // gap 10 uses the near rate: 5 + 10 * 0.1 = 6, no suppression.
    close(s.hit_cap_percent, 6.0);
    close(s.miss_percent, 6.0);
}

#[test]
fn equal_level_target() {
    let mut c = example();
    c.target_level_diff = 0;
    c.gear_hit_percent = 0.0;
    let s = derive_hunter_stats(&data(), &c).unwrap();
    close(s.miss_percent, 5.0);
    close(s.crit_percent, 300.0 / 53.0 + 3.0);
}

#[test]
fn gaps_carry_status_and_verified_values_drop_out() {
    let mut d = data();
    let s = derive_hunter_stats(&d, &example()).unwrap();
    let status = |s: &forever_engine::HunterStats, n: &str| {
        s.gaps.iter().find(|g| g.name == n).map(|g| g.status)
    };
    assert_eq!(status(&s, "rap_offset"), Some(Status::Placeholder));
    assert_eq!(
        status(&s, "agility_per_crit_percent"),
        Some(Status::Sourced)
    );
    assert_eq!(s.gaps.iter().filter(|g| g.name == "rap_offset").count(), 1);

    d.values.rap_offset.status = Status::Verified;
    let s = derive_hunter_stats(&d, &example()).unwrap();
    assert_eq!(status(&s, "rap_offset"), None);
}

#[test]
fn rejects_invalid_input() {
    let mut c = example();
    c.weapon.speed = 0.0;
    assert!(derive_hunter_stats(&data(), &c).is_err());
    let mut c = example();
    c.weapon.min_damage = 200.0;
    assert!(derive_hunter_stats(&data(), &c).is_err());
}
