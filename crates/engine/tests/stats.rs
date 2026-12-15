use forever_engine::{Character, ClassData, Status, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

/// The example without talents: these tests check the base formulas.
fn example() -> Character {
    let mut c =
        Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap();
    c.talents.clear();
    c
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn example_hunter_hand_calculated() {
    let s = derive_stats(&data(), &example()).unwrap();
    // 2*60 + 2*300 - 20 + 200
    close(s.attack_power, 900.0);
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
    assert_eq!(status(&s, "base_crit_percent"), Some(Status::Placeholder));
    assert_eq!(
        status(&s, "rap_per_level"),
        None,
        "checked in game, so not listed"
    );
    assert_eq!(
        status(&s, "rap_offset"),
        None,
        "checked in game, so not listed"
    );
    assert_eq!(
        status(&s, "agility_per_crit_percent"),
        Some(Status::Sourced)
    );
    assert_eq!(
        s.gaps
            .iter()
            .filter(|g| g.name == "base_crit_percent")
            .count(),
        1
    );

    d.values.get_mut("base_crit_percent").unwrap().status = Status::Verified;
    let s = derive_stats(&d, &example()).unwrap();
    assert_eq!(status(&s, "base_crit_percent"), None);
}

#[test]
fn rejects_invalid_input() {
    let mut c = example();
    c.weapon.as_mut().unwrap().speed = 0.0;
    assert!(derive_stats(&data(), &c).is_err());
    let mut c = example();
    c.weapon.as_mut().unwrap().min_damage = 200.0;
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
    c.class = "death_knight".into();
    let mut d = data();
    d.class = "death_knight".into();
    let e = forever_engine::derive_stats(&d, &c).unwrap_err();
    assert!(
        e.contains("no simulation rules for class `death_knight`"),
        "{e}"
    );

    let mut d = data();
    d.values.remove("rap_offset");
    let e = forever_engine::derive_stats(&d, &example()).unwrap_err();
    assert!(e.contains("missing the value `rap_offset`"), "{e}");

    let mut c = example();
    c.class = "mage".into();
    let e = forever_engine::derive_stats(&data(), &c).unwrap_err();
    assert!(e.contains("data file is for hunter"), "{e}");
}

fn night_elf() -> Character {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    c.target_level_diff = 0;
    c.talents.clear();
    c
}

#[test]
fn night_elf_hunter_60_from_base_stats() {
    // Classic table, level 60: str 52, agi 130, sta 89, int 65, spi 70, health 1467, mana 1720.
    let s = forever_engine::derive_stats(&data(), &night_elf()).unwrap();
    assert_eq!(s.agility, 130.0);
    assert!((s.attack_power - (2.0 * 60.0 + 2.0 * 130.0 - 20.0)).abs() < 1e-9);
    assert!((s.crit_percent - 130.0 / 53.0).abs() < 1e-9);
    assert_eq!(s.mana, 1720.0 + 20.0 + 15.0 * 45.0);
    assert_eq!(s.health, 1467.0 + 20.0 + 15.0 * 69.0);
    // Default weapon: (3.5 + 0.55 x 60) DPS x 3.0 s = 109.5 average, +-25%.
    assert!((s.weapon.min_damage - 82.125).abs() < 1e-9);
    assert!((s.weapon.max_damage - 136.875).abs() < 1e-9);
    assert_eq!(s.weapon.speed, 3.0);
    // A Classic table is a public source, not checked in Forever yet.
    assert!(
        s.gaps
            .iter()
            .any(|g| g.name == "race:night_elf" && g.status == Status::Sourced)
    );
}

#[test]
fn human_hunter_gets_ruthless_and_is_marked_estimated() {
    let mut c = night_elf();
    c.race = Some("human".into());
    let s = forever_engine::derive_stats(&data(), &c).unwrap();
    assert!((s.crit_percent - (s.agility / 53.0 + 1.0)).abs() < 1e-9);
    assert!(
        s.gaps
            .iter()
            .any(|g| g.name == "race:human" && g.status == Status::Placeholder)
    );

    c.race = Some("gnome".into());
    let e = forever_engine::derive_stats(&data(), &c).unwrap_err();
    assert!(e.contains("no base stats for gnome hunters"), "{e}");
    c.race = Some("night_elf".into());
    c.level = 61;
    assert!(forever_engine::derive_stats(&data(), &c).is_err());
}

/// Every in-game character sheet in data/hunter/checks.json must match the
/// engine, except fields listed under `known_differences` or missing from it.
#[test]
fn in_game_character_sheets_match() {
    let checks: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/hunter/checks.json")).unwrap();
    for check in checks["checks"].as_array().unwrap() {
        let c = Character::from_json(&format!(
            r#"{{"class":"hunter","race":{},"level":{}}}"#,
            check["race"], check["level"]
        ))
        .unwrap();
        let s = forever_engine::derive_stats(&data(), &c).unwrap();
        let known = &check["known_differences"];
        let sheet = &check["sheet"];
        let engine = [
            ("strength", s.strength),
            ("agility", s.agility),
            ("stamina", s.stamina),
            ("intellect", s.intellect),
            ("spirit", s.spirit.floor()),
            ("health", s.health),
            ("mana", s.mana),
            ("ranged_attack_power", s.attack_power),
            ("crit_percent", s.crit_percent),
        ];
        for (field, value) in engine {
            if known.get(field).is_some() {
                continue;
            }
            // A sheet read only in part leaves out the fields it did not show.
            let Some(want) = sheet[field].as_f64() else {
                continue;
            };
            assert!(
                (value - want).abs() < 0.05,
                "{} level {}: {field} is {value}, the game shows {want}",
                check["race"],
                check["level"]
            );
        }
    }
}
