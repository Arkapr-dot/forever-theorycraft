use forever_engine::{Character, ClassData, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/mage/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/mage/talents.json"))
        .unwrap()
}

fn human(level: u32, diff: u32) -> Character {
    Character::from_json(&format!(
        r#"{{"class":"mage","race":"human","level":{level},"target_level_diff":{diff}}}"#
    ))
    .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn human_mage_level_1() {
    let s = derive_stats(&data(), &human(1, 0)).unwrap();
    // Base row: 20 str, 20 agi, 20 sta, 23 int, 22 spi, 31 health, 100 mana.
    close(s.strength, 20.0);
    close(s.intellect, 23.0);
    // The Human Spirit: +10%.
    close(s.spirit, 22.0 * 1.1);
    // 31 + 20 (first 20 stamina) ; 100 + 20 + 3 * 15.
    close(s.health, 51.0);
    close(s.mana, 165.0);
    // Melee attack power: 20 - 10.
    close(s.attack_power, 10.0);
    // 0.91 base + 23 / 59.5 intellect + 1 Human crit, equal level.
    close(s.crit_percent, 0.91 + 23.0 / 59.5 + 1.0);
    close(s.miss_percent, 4.0);
}

#[test]
fn human_mage_level_60_against_plus_three() {
    let mut c = human(60, 3);
    c.gear_crit_percent = 5.0;
    c.gear_hit_percent = 3.0;
    let s = derive_stats(&data(), &c).unwrap();
    // Base row: 30 str, 35 agi, 45 sta, 125 int, 126 spi, 1360 health, 1273 mana.
    close(s.spirit, 126.0 * 1.1);
    close(s.health, 1360.0 + 20.0 + 25.0 * 10.0);
    close(s.mana, 1273.0 + 20.0 + 105.0 * 15.0);
    // Intellect crit loses 3; gear and racial crit (5 + 1) lose 0.6 * 3 more.
    close(s.crit_percent, 0.91 + 125.0 / 59.5 + (6.0 - 1.8) - 3.0);
    // +3 target: 17% miss, none of it irreducible in Forever (log study), 3% hit.
    close(s.hit_cap_percent, 17.0);
    close(s.miss_percent, 14.0);
    close(s.attack_interval, 1.5);
    assert_eq!(s.weapon.speed, 1.5);
}

#[test]
fn miss_table_follows_level_difference() {
    for (diff, miss) in [(0, 4.0), (1, 5.0), (2, 6.0), (3, 17.0), (4, 17.0)] {
        let s = derive_stats(&data(), &human(60, diff)).unwrap();
        close(s.miss_percent, miss);
    }
}

#[test]
fn talent_tree_is_valid() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 53);
    let mut ids = std::collections::BTreeSet::new();
    for t in &tree.talents {
        assert!(ids.insert(t.id.clone()), "duplicate id {}", t.id);
        assert!(t.tier <= 6 && t.col <= 3, "{} sits off the grid", t.name);
        assert!(["Arcane", "Fire", "Frost"].contains(&t.tree.as_str()));
        assert!(t.max_rank >= 1 && t.rank_texts.len() as u32 == t.max_rank);
    }
    for t in &tree.talents {
        if let Some(r) = &t.requires {
            let p = tree
                .talents
                .iter()
                .find(|p| &p.id == r)
                .expect("prerequisite exists");
            assert_eq!(p.tree, t.tree, "{} crosses trees", t.name);
            assert!(p.tier < t.tier, "{} needs a higher-tier talent", t.name);
            assert_eq!(p.col, t.col, "{} prerequisite is not in its column", t.name);
        }
    }
}

#[test]
fn picking_a_talent_without_effects_loads() {
    let mut c = human(60, 0);
    c.talents.insert("wand_specialization".into(), 2);
    derive_stats(&data(), &c).unwrap();
}

/// Spell damage of one school raises that school's spells only, and there by as much as
/// general spell damage does.
#[test]
fn school_spell_damage_counts_for_its_school() {
    let d = data();
    let dps = |rotation: &str, general: f64, school: &[(&str, f64)]| {
        let mut c =
            Character::from_json(include_str!("../../../examples/human-mage-60.json")).unwrap();
        c.rotation = vec![rotation.into()];
        c.gear_spell_power += general;
        for (s, v) in school {
            c.gear_school_spell_power.insert(s.to_string(), *v);
        }
        c.fight.iterations = 50;
        forever_engine::simulate(&d, &c).unwrap().dps_mean
    };
    for (spell, school, other) in [
        ("fireball", "fire", "frost"),
        ("frostbolt", "frost", "fire"),
    ] {
        let base = dps(spell, 0.0, &[]);
        close(dps(spell, 0.0, &[(school, 100.0)]), dps(spell, 100.0, &[]));
        close(dps(spell, 0.0, &[(other, 100.0)]), base);
        assert!(dps(spell, 100.0, &[]) > base);
    }
}

/// Frostfire Bolt is both Fire and Frost; the higher school bonus counts.
#[test]
fn frostfire_bolt_takes_the_higher_school() {
    let d = data();
    let dps = |fire: f64, frost: f64| {
        let mut c =
            Character::from_json(include_str!("../../../examples/human-mage-60.json")).unwrap();
        c.rotation = vec!["frostfire_bolt".into()];
        c.gear_school_spell_power.insert("fire".into(), fire);
        c.gear_school_spell_power.insert("frost".into(), frost);
        c.fight.iterations = 50;
        forever_engine::simulate(&d, &c).unwrap().dps_mean
    };
    assert!(dps(0.0, 100.0) > dps(0.0, 0.0));
    close(dps(100.0, 60.0), dps(0.0, 100.0));
}
