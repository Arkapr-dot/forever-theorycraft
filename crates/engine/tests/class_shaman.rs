//! Shaman phase 0: derived stats and the talent tree data.

use forever_engine::{Character, ClassData, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/shaman/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/shaman/talents.json"))
        .unwrap()
}

fn orc(level: u32, diff: u32, skill: f64) -> Character {
    Character::from_json(&format!(
        r#"{{"class":"shaman","name":"t","race":"orc","level":{level},"target_level_diff":{diff},"weapon_skill":{skill}}}"#
    ))
    .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn orc_level_1_hand_calculated() {
    // Base row: str 24, agi 17, sta 23, int 18, spi 25, health 27, mana 53.
    let s = derive_stats(&data(), &orc(1, 0, 5.0)).unwrap();
    close(s.attack_power, 2.0 + 2.0 * 24.0 - 20.0);
    close(s.crit_percent, 17.0 / 4.6);
    // First 20 points of stamina and intellect give 1 each, then 10 and 15.
    close(s.health, 27.0 + 20.0 + 3.0 * 10.0);
    close(s.mana, 53.0 + 18.0);
    close(s.miss_percent, 5.0);
    // Default weapon: (3.0 + 0.45) dps * 2.6 s, 25% spread.
    close(s.weapon.min_damage, 3.45 * 2.6 * 0.75);
    close(s.weapon.max_damage, 3.45 * 2.6 * 1.25);
    close(s.attack_interval, 2.6);
}

#[test]
fn orc_level_60_hand_calculated() {
    // Base row: str 88, agi 52, sta 97, int 87, spi 103, health 1280, mana 1520.
    let mut c = orc(60, 0, 300.0);
    c.gear_attack_power = 100.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.attack_power, 120.0 + 176.0 - 20.0 + 100.0);
    close(s.crit_percent, 52.0 / 20.0);
    close(s.health, 1280.0 + 20.0 + 77.0 * 10.0);
    close(s.mana, 1520.0 + 20.0 + 67.0 * 15.0);
    close(s.spirit, 103.0);
    close(s.miss_percent, 5.0 - 0.0);
}

#[test]
fn level_60_boss_attack_table() {
    // Gap 15 > 10: 5% + 15 * 0.2% = 8% miss; hit suppression 5 * 0.2% = 1%.
    let s = derive_stats(&data(), &orc(60, 3, 300.0)).unwrap();
    close(s.miss_percent, 8.0);
    close(s.hit_cap_percent, 9.0);
    // 52 / 20 = 2.6% crit minus 3% suppression, floored at 0.
    close(s.crit_percent, 0.0);
}

#[test]
fn example_loads_and_gaps_are_listed() {
    let c = Character::from_json(include_str!("../../../examples/orc-shaman-60.json")).unwrap();
    let s = derive_stats(&data(), &c).unwrap();
    assert!(s.gaps.iter().any(|g| g.name == "ap_offset"));
}

#[test]
fn every_playable_race_has_sixty_levels() {
    let d = data();
    for race in ["dwarf", "orc", "tauren", "troll"] {
        assert_eq!(d.races[race].levels.len(), 60, "{race}");
    }
}

#[test]
fn talent_tree_is_valid() {
    let tree = data().talents.expect("talents attached");
    assert_eq!(tree.talents.len(), 50);
    let trees: std::collections::BTreeSet<_> =
        tree.talents.iter().map(|t| t.tree.as_str()).collect();
    assert_eq!(trees.len(), 3);
    for t in &tree.talents {
        assert!(t.tier <= 6 && t.col <= 3, "{} position", t.id);
        assert!((1..=5).contains(&t.max_rank), "{} rank", t.id);
        assert_eq!(t.rank_texts.len() as u32, t.max_rank, "{} rank texts", t.id);
        if let Some(req) = &t.requires {
            let p = tree
                .talents
                .iter()
                .find(|x| &x.id == req)
                .expect("prerequisite exists");
            assert_eq!(p.tree, t.tree, "{} prerequisite tree", t.id);
            assert!(p.tier < t.tier, "{} prerequisite tier", t.id);
        }
    }
    let stormstrike = tree.talents.iter().find(|t| t.id == "stormstrike").unwrap();
    assert_eq!(
        (stormstrike.tree.as_str(), stormstrike.tier),
        ("Enhancement", 3)
    );
}

#[test]
fn unknown_class_error_lists_shaman() {
    let e = forever_engine::rules_for("nobody").err().unwrap();
    assert!(e.contains("shaman"), "{e}");
}
