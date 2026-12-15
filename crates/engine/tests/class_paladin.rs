use forever_engine::{Character, ClassData, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/paladin/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/paladin/talents.json"))
        .unwrap()
}

fn human(level: u32, diff: u32) -> Character {
    let mut c =
        Character::from_json(include_str!("../../../examples/human-paladin-60.json")).unwrap();
    c.level = level;
    c.target_level_diff = diff;
    c
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn human_paladin_level_60_hand_calculated() {
    let s = derive_stats(&data(), &human(60, 3)).unwrap();
    // Base row: 105 strength, 65 agility, 100 stamina, 70 intellect, 78 spirit.
    close(s.attack_power, 3.0 * 60.0 + 2.0 * 105.0 - 20.0);
    // 65 / 20 agility crit, human +1% gets 0.6 * 3 = 1.8 off (floored at 0), -3 level suppression.
    close(s.crit_percent, 65.0 / 20.0 - 3.0);
    close(s.spirit, 78.0 * 1.1);
    // 1381 base + 20 + 80 * 10; 1512 base + 20 + 50 * 15.
    close(s.health, 1381.0 + 20.0 + 800.0);
    close(s.mana, 1512.0 + 20.0 + 750.0);
    // Gap 15: 5 + 15 * 0.2 = 8% miss, no hit.
    close(s.miss_percent, 8.0);
    close(s.hit_cap_percent, 9.0);
    close(s.attack_interval, 3.5);
    assert!(s.weapon.min_damage < s.weapon.max_damage);
}

#[test]
fn human_paladin_level_1_hand_calculated() {
    let mut c = human(1, 0);
    c.weapon_skill = 5.0;
    let s = derive_stats(&data(), &c).unwrap();
    // Base row: 22, 20, 22, 20, 22; health 28, mana 59.
    close(s.attack_power, 3.0 + 2.0 * 22.0 - 20.0);
    // 20 / 20 agility crit plus the human +1%.
    close(s.crit_percent, 2.0);
    close(s.health, 28.0 + 20.0 + 2.0 * 10.0);
    close(s.mana, 59.0 + 20.0);
    close(s.spirit, 22.0 * 1.1);
    // Weapon skill 5 at level 1: gap 0, base miss 5%.
    close(s.miss_percent, 5.0);
    // (3.5 + 0.55) * 3.5 average, +-25%.
    close(s.weapon.min_damage, 4.05 * 3.5 * 0.75);
}

#[test]
fn every_paladin_race_has_sixty_levels() {
    let d = data();
    for race in ["human", "dwarf", "undead"] {
        assert_eq!(d.races[race].levels.len(), 60, "{race}");
    }
}

#[test]
fn talent_tree_is_valid() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 51);
    for tree_name in ["Holy", "Protection", "Retribution"] {
        let own: Vec<_> = tree
            .talents
            .iter()
            .filter(|t| t.tree == tree_name)
            .collect();
        assert_eq!(own.len(), 17, "{tree_name}");
        for t in &own {
            assert!(t.tier <= 6 && t.col <= 3, "{} position", t.name);
            assert_eq!(t.rank_texts.len() as u32, t.max_rank, "{} ranks", t.name);
            if let Some(req) = &t.requires {
                let r = own
                    .iter()
                    .find(|x| &x.id == req)
                    .expect("prerequisite in tree");
                assert!(
                    r.tier <= t.tier,
                    "{} requires a prerequisite at or above its tier",
                    t.name
                );
            }
        }
    }
    let ids: std::collections::BTreeSet<_> = tree.talents.iter().map(|t| &t.id).collect();
    assert_eq!(ids.len(), 51, "unique ids");
}

#[test]
fn talent_prerequisites_are_enforced() {
    let mut c = human(60, 3);
    c.talents.insert("vengeance".into(), 1);
    assert!(derive_stats(&data(), &c).is_err());
    c.talents.clear();
    c.talents.insert("deflection".into(), 5);
    c.talents.insert("improved_judgement".into(), 2);
    assert!(derive_stats(&data(), &c).is_ok());
}

/// Golden values of the example character (fixed data, no randomness).
#[test]
fn example_golden() {
    let s = derive_stats(&data(), &human(60, 3)).unwrap();
    close(s.attack_power, 370.0);
    close(s.crit_percent, 0.25);
}
