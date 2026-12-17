use forever_engine::{Character, ClassData, derive_stats, talent_points};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/warrior/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/warrior/talents.json"))
        .unwrap()
}

fn orc(level: u32, diff: u32) -> Character {
    Character::from_json(&format!(
        r#"{{"class": "warrior", "race": "orc", "level": {level}, "target_level_diff": {diff}}}"#
    ))
    .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn orc_level_60_stats() {
    // Base row: 123 str, 77 agi, 112 sta, 27 int, 48 spi, 1689 health.
    let s = derive_stats(&data(), &orc(60, 3)).unwrap();
    close(s.attack_power, 3.0 * 60.0 + 2.0 * 123.0 - 20.0); // 406
    close(s.health, 1689.0 + 20.0 + 92.0 * 10.0); // 2629
    close(s.mana, 0.0);
    // 77 / 20 agility, plus 3% Berserker Stance less 1.8 level suppression (it counts like talent crit), less 3.
    close(s.crit_percent, 77.0 / 20.0 + (3.0 - 1.8) - 3.0); // 2.05
    close(s.hit_cap_percent, 5.0 + 15.0 * 0.2 + 5.0 * 0.2); // 9
    close(s.miss_percent, 8.0); // 3 points of hit suppression are not hit
    close(s.attack_interval, 2.6);
    assert!(s.gaps.iter().any(|g| g.name == "ap_offset"));
}

#[test]
fn orc_level_1_stats() {
    // Base row: 26 str, 17 agi, 24 sta, 17 int, 23 spi, 20 health.
    let s = derive_stats(&data(), &orc(1, 0)).unwrap();
    close(s.attack_power, 3.0 + 2.0 * 26.0 - 20.0); // 35
    close(s.health, 20.0 + 20.0 + 4.0 * 10.0); // 80
    close(s.crit_percent, 17.0 / 20.0); // no Berserker Stance before level 30
    close(s.miss_percent, 0.0); // defense 5 is far below weapon skill 300
}

#[test]
fn gear_adds_attack_power_and_hit() {
    let mut c = orc(60, 3);
    c.gear_attack_power = 100.0;
    c.gear_hit_percent = 4.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.attack_power, 506.0);
    close(s.miss_percent, 8.0 - (4.0 - 1.0)); // 1 point suppression, 3 reduce miss
}

#[test]
fn every_class_race_has_60_levels() {
    let d = data();
    assert_eq!(d.races.len(), 8);
    assert!(d.races.values().all(|r| r.levels.len() == 60));
    assert!(d.abilities.contains_key("bloodthirst"));
}

#[test]
fn talent_tree_loads_and_is_consistent() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 53);
    for tree_name in ["Arms", "Fury", "Protection"] {
        assert!(tree.talents.iter().any(|t| t.tree == tree_name));
    }
    let mut ids = std::collections::BTreeSet::new();
    for t in &tree.talents {
        assert!(ids.insert(&t.id), "duplicate id {}", t.id);
        assert!(t.tier <= 6 && t.col <= 3, "{} off the grid", t.id);
        assert_eq!(t.rank_texts.len() as u32, t.max_rank, "{}", t.id);
        if let Some(req) = &t.requires {
            let r = tree.talents.iter().find(|x| &x.id == req).unwrap();
            assert_eq!(r.tree, t.tree, "{} requires across trees", t.id);
            assert!(r.tier < t.tier, "{} requires a talent not above it", t.id);
        }
    }
    let at = |tier, col, name: &str| {
        tree.talents
            .iter()
            .filter(|t| t.tree == name)
            .filter(|t| t.tier == tier && t.col == col)
            .count()
    };
    for name in ["Arms", "Fury", "Protection"] {
        for tier in 0..=6 {
            for col in 0..=3 {
                assert!(
                    at(tier, col, name) <= 1,
                    "two talents in {name} {tier}/{col}"
                );
            }
        }
    }
    let mut used = Default::default();
    assert_eq!(talent_points(&d, 60, &mut used).unwrap(), 51);
}

#[test]
fn talent_prerequisites_are_enforced() {
    let mut c = orc(60, 3);
    c.talents.insert("mortal_strike".into(), 1);
    let e = derive_stats(&data(), &c).unwrap_err();
    assert!(e.contains("Mortal Strike"), "{e}");
}
