use forever_engine::{Character, ClassData, Status, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json")).unwrap()
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn example_hunter_hand_calculated() {
    let s = derive_stats(&data(), &example()).unwrap();
    // 2*60 + 2*300 - 10 + 200
    close(s.attack_power, 910.0);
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
    close(derive_stats(&data(), &c).unwrap().miss_percent, 0.0);
    c.gear_hit_percent = 12.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 0.0);
}

#[test]
fn weapon_skill_305_removes_suppression() {
    let mut c = example();
    c.weapon_skill = 305.0;
    c.gear_hit_percent = 0.0;
    let s = derive_stats(&data(), &c).unwrap();
    // gap 10 uses the near rate: 5 + 10 * 0.1 = 6, no suppression.
    close(s.hit_cap_percent, 6.0);
    close(s.miss_percent, 6.0);
}

#[test]
fn equal_level_target() {
    let mut c = example();
    c.target_level_diff = 0;
    c.gear_hit_percent = 0.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.miss_percent, 5.0);
    close(s.crit_percent, 300.0 / 53.0 + 3.0);
}

#[test]
fn gaps_carry_status_and_verified_values_drop_out() {
    let mut d = data();
    let s = derive_stats(&d, &example()).unwrap();
    let status =
        |s: &forever_engine::Stats, n: &str| s.gaps.iter().find(|g| g.name == n).map(|g| g.status);
    assert_eq!(status(&s, "rap_offset"), Some(Status::Placeholder));
    assert_eq!(
        status(&s, "agility_per_crit_percent"),
        Some(Status::Sourced)
    );
    assert_eq!(s.gaps.iter().filter(|g| g.name == "rap_offset").count(), 1);

    d.values.get_mut("rap_offset").unwrap().status = Status::Verified;
    let s = derive_stats(&d, &example()).unwrap();
    assert_eq!(status(&s, "rap_offset"), None);
}

#[test]
fn rejects_invalid_input() {
    let mut c = example();
    c.weapon.speed = 0.0;
    assert!(derive_stats(&data(), &c).is_err());
    let mut c = example();
    c.weapon.min_damage = 200.0;
    assert!(derive_stats(&data(), &c).is_err());
}

#[test]
fn old_character_without_class_loads_as_hunter() {
    let c = Character::from_json(
        r#"{"name":"Old","level":60,"agility":100,"gear_ranged_attack_power":40,
            "weapon":{"min_damage":1,"max_damage":2,"speed":3}}"#,
    )
    .unwrap();
    assert_eq!(c.class, "hunter");
    assert_eq!(c.gear_attack_power, 40.0);
}

#[test]
fn unknown_class_and_missing_value_give_clear_errors() {
    let mut c = example();
    c.class = "paladin".into();
    let mut d = data();
    d.class = "paladin".into();
    let e = forever_engine::derive_stats(&d, &c).unwrap_err();
    assert!(e.contains("no simulation rules for class `paladin`"), "{e}");

    let mut d = data();
    d.values.remove("rap_offset");
    let e = forever_engine::derive_stats(&d, &example()).unwrap_err();
    assert!(e.contains("missing the value `rap_offset`"), "{e}");

    let mut c = example();
    c.class = "mage".into();
    let e = forever_engine::derive_stats(&data(), &c).unwrap_err();
    assert!(e.contains("data file is for hunter"), "{e}");
}
