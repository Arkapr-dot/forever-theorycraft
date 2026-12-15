use forever_engine::{Character, ClassData, derive_stats, talent_points};
use std::collections::{BTreeMap, BTreeSet};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/druid/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/druid/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn night_elf_level_1_hand_calculated() {
    // Base row: 18 str, 25 agi, 19 sta, 22 int, 22 spi, 33 health, 17 mana.
    let c =
        Character::from_json(r#"{"class":"druid","race":"night_elf","level":1,"weapon_skill":5}"#)
            .unwrap();
    let s = derive_stats(&data(), &c).unwrap();
    close(s.attack_power, 2.0 * 18.0 - 20.0);
    close(s.crit_percent, 25.0 / 20.0);
    close(s.health, 33.0 + 19.0);
    // first 20 intellect give 1 mana each, the other 2 give 15
    close(s.mana, 17.0 + 20.0 + 2.0 * 15.0);
    close(s.miss_percent, 5.0);
    close(s.attack_interval, 3.0);
}

#[test]
fn night_elf_level_60_hand_calculated() {
    // Base row: 62 str, 65 agi, 69 sta, 100 int, 110 spi, 1483 health, 1244 mana.
    let c =
        Character::from_json(include_str!("../../../examples/night-elf-druid-60.json")).unwrap();
    let s = derive_stats(&data(), &c).unwrap();
    // strength 62 + 80 = 142: 2 * 142 - 20 + 100 gear
    close(s.attack_power, 364.0);
    // agility 125 / 20, gear crit 2 loses 0.6 * 3, everything loses 3
    close(s.crit_percent, 125.0 / 20.0 + (2.0 - 1.8) - 3.0);
    close(s.health, 1483.0 + 20.0 + 49.0 * 10.0);
    close(s.mana, 1244.0 + 20.0 + (100.0 + 120.0 - 20.0) * 15.0);
    // +3 target, skill 300: gap 15, miss 5 + 15 * 0.2 = 8, suppression 1; 4 hit counts as 3.
    close(s.hit_cap_percent, 9.0);
    close(s.miss_percent, 5.0);
    // placeholders are listed
    assert!(s.gaps.iter().any(|g| g.name == "ap_per_strength"));
}

#[test]
fn talent_tree_is_valid() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 52);
    let ids: BTreeMap<_, _> = tree.talents.iter().map(|t| (t.id.as_str(), t)).collect();
    assert_eq!(ids.len(), 52, "ids are unique");
    let trees: BTreeSet<_> = tree.talents.iter().map(|t| t.tree.as_str()).collect();
    assert_eq!(
        trees,
        BTreeSet::from(["Balance", "Feral Combat", "Restoration"])
    );
    let mut places = BTreeSet::new();
    for t in &tree.talents {
        assert!(t.tier <= 6 && t.col <= 3, "{} is off the grid", t.name);
        assert!(
            places.insert((&t.tree, t.tier, t.col)),
            "{} overlaps",
            t.name
        );
        assert!(t.max_rank >= 1);
        assert_eq!(t.rank_texts.len() as u32, t.max_rank, "{}", t.name);
        if let Some(r) = &t.requires {
            let p = ids
                .get(r.as_str())
                .unwrap_or_else(|| panic!("{} needs {r}", t.name));
            assert_eq!(p.tree, t.tree);
            assert!(
                p.tier < t.tier,
                "{} needs a talent in a higher tier",
                t.name
            );
        }
    }
    let mut used = Default::default();
    assert_eq!(talent_points(&d, 60, &mut used).unwrap(), 51);
}

#[test]
fn spellbook_ranks_have_unique_spell_ids() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/druid/spellbook.json")).unwrap();
    let ids: BTreeSet<_> = v["spells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["spell_id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids.len(), v["spells"].as_array().unwrap().len());
}
