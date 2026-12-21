use forever_engine::{Character, ClassData, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/paladin/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/paladin/talents.json"))
        .unwrap()
}

fn human(level: u32, diff: u32) -> Character {
    Character::from_json(&format!(
        r#"{{"class": "paladin", "race": "human", "level": {level}, "target_level_diff": {diff}}}"#
    ))
    .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn human_paladin_level_60_hand_calculated() {
    let s = derive_stats(&data(), &human(60, 3)).unwrap();
    // Base row: 105 strength, 65 agility, 100 stamina, 70 intellect, 78 spirit.
    close(s.attack_power, 3.0 * 60.0 + 2.0 * 105.0 - 20.0);
    // 65 / 19.8 agility crit, human +1% gets 0.6 * 3 = 1.8 off (floored at 0), -3 level suppression.
    close(s.crit_percent, 65.0 / 19.8 - 3.0);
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
    // 20 / 19.8 agility crit plus the human +1%.
    close(s.crit_percent, 20.0 / 19.8 + 1.0);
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

#[test]
fn spell_crit_comes_from_intellect_and_gear() {
    // Human level 60: 70 intellect and the human +1% crit; no suppression at equal level.
    let s = derive_stats(&data(), &human(60, 0)).unwrap();
    close(s.spell_crit_percent, 70.0 / 59.9 + 1.0);
    // 540 / 59.9 intellect crit, 5% gear crit and 2% gear spell crit lose 0.6 per level (diff 3).
    let mut c = human(60, 3);
    c.race = None;
    c.intellect = 540.0;
    c.gear_crit_percent = 5.0;
    c.gear_spell_crit_percent = 2.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.spell_crit_percent, 540.0 / 59.9 + (7.0 - 0.6 * 3.0) - 3.0);
    // Melee crit ignores intellect and the spell-only gear crit.
    close(s.crit_percent, (5.0 - 0.6 * 3.0) - 3.0);
}

#[test]
fn spell_damage_is_gear_plus_champion_of_the_light() {
    let mut c = human(60, 0);
    c.race = None;
    c.intellect = 200.0;
    c.gear_spell_power = 30.0;
    let d = data();
    close(derive_stats(&d, &c).unwrap().spell_power, 30.0);
    // Rank 5: 12% of intellect per rank, so 60% of 200 intellect.
    c.talents.insert("champion_of_the_light".into(), 5);
    let mut d = d;
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        t.tier = 0;
        t.requires = None;
    }
    close(
        derive_stats(&d, &c).unwrap().spell_power,
        30.0 + 0.6 * 200.0,
    );
}

#[test]
fn divine_strength_and_conviction_hand_calculated() {
    let mut c = human(60, 0);
    c.race = None;
    c.strength = 100.0;
    c.talents.insert("divine_strength".into(), 5);
    c.talents.insert("conviction".into(), 3);
    let mut d = data();
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        t.tier = 0;
        t.requires = None;
    }
    let s = derive_stats(&d, &c).unwrap();
    // Strength 100 x 1.10 = 110: 3 x 60 + 2 x 110 - 20.
    close(s.attack_power, 380.0);
    close(s.strength, 110.0);
    // Conviction: 3 x 2% crit on melee and spell, no suppression at equal level.
    close(s.crit_percent, 6.0);
    close(s.spell_crit_percent, 6.0);
}

#[test]
fn spell_damage_gear_stats_reach_only_classes_with_spells() {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    // Fist of Cenarius (21188): a two-hand mace with 40 spell damage and 2% crit.
    let mut c = human(60, 3);
    c.gear.insert("Main Hand".into(), 21188);
    let (out, _) = forever_engine::items::apply_gear(&data(), &c, &db).unwrap();
    close(out.gear_spell_power, 40.0);
    assert!(out.two_handed);
    // A hunter has no spell abilities: the stat stays unused.
    let hunter = ClassData::from_json(include_str!("../../../data/hunter/class.json")).unwrap();
    assert!(!hunter.reads_spell_damage());
    assert!(data().reads_spell_damage());
}

/// Golden values of the example character (fixed data, no randomness).
#[test]
fn example_golden() {
    let s = derive_stats(&data(), &human(60, 3)).unwrap();
    close(s.attack_power, 370.0);
    close(s.crit_percent, 65.0 / 19.8 - 3.0);
}
