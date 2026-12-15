use forever_engine::{Character, ClassData, derive_stats};
use std::collections::BTreeSet;

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/warlock/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/warlock/talents.json"))
        .unwrap()
}

fn human(level: u32, diff: u32) -> Character {
    let text = format!(
        r#"{{"class":"warlock","race":"human","level":{level},"target_level_diff":{diff}}}"#
    );
    Character::from_json(&text).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

/// Human warlock level 60 against a level 63 target, by hand from the data:
/// base row [45, 50, 65, 110, 120, 1414, 1373], spirit +10% (Human Spirit).
#[test]
fn level_60_human_stats() {
    let s = derive_stats(&data(), &human(60, 3)).unwrap();
    close(s.strength, 45.0);
    close(s.intellect, 110.0);
    close(s.spirit, 132.0);
    // 1414 + 20 + (65 - 20) * 10
    close(s.health, 1884.0);
    // 1373 + 20 + (110 - 20) * 15
    close(s.mana, 2743.0);
    // strength - 10
    close(s.attack_power, 35.0);
    // 110 / 60.6 + 1% Ruthless
    close(s.crit_percent, 110.0 / 60.6 + 1.0);
    // 4 + 2 * 1 + 1 * 11
    close(s.miss_percent, 17.0);
    close(s.hit_cap_percent, 16.0);
    close(s.attack_interval, 1.5);
}

/// Level 1 against a same-level target: row [20, 20, 21, 22, 22, 23, 59].
#[test]
fn level_1_human_stats() {
    let s = derive_stats(&data(), &human(1, 0)).unwrap();
    close(s.stamina, 21.0);
    // 23 + 20 + (21 - 20) * 10
    close(s.health, 53.0);
    // 59 + 20 + (22 - 20) * 15
    close(s.mana, 109.0);
    close(s.spirit, 22.0 * 1.1);
    close(s.attack_power, 10.0);
    close(s.crit_percent, 22.0 / 60.6 + 1.0);
    close(s.miss_percent, 4.0);
}

#[test]
fn hit_reduces_miss_down_to_the_floor() {
    let mut c = human(60, 3);
    c.gear_hit_percent = 10.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 7.0);
    c.gear_hit_percent = 30.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 1.0);
}

#[test]
fn every_playable_race_has_sixty_levels() {
    let d = data();
    let races: Vec<_> = d.races.keys().cloned().collect();
    assert_eq!(races, ["gnome", "human", "orc", "troll", "undead"]);
    assert!(d.races.values().all(|r| r.levels.len() == 60));
}

#[test]
fn talent_tree_is_valid() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 52);
    let ids: BTreeSet<_> = tree.talents.iter().map(|t| &t.id).collect();
    assert_eq!(ids.len(), tree.talents.len(), "duplicate ids");
    let trees: BTreeSet<_> = tree.talents.iter().map(|t| t.tree.as_str()).collect();
    assert_eq!(
        trees,
        BTreeSet::from(["Affliction", "Demonology", "Destruction"])
    );
    let mut cells = BTreeSet::new();
    for t in &tree.talents {
        assert!(t.tier <= 6 && t.col <= 3, "{} is off the grid", t.id);
        assert!(
            cells.insert((&t.tree, t.tier, t.col)),
            "{} shares a cell",
            t.id
        );
        assert!(
            t.max_rank >= 1 && t.rank_texts.len() as u32 == t.max_rank,
            "{}",
            t.id
        );
        if let Some(req) = &t.requires {
            let r = tree
                .talents
                .iter()
                .find(|x| &x.id == req)
                .expect("prerequisite exists");
            assert_eq!(r.tree, t.tree);
            assert!(r.tier < t.tier, "{} needs {req} from a lower tier", t.id);
        }
    }
}

#[test]
fn talent_build_is_checked() {
    let mut c = human(60, 3);
    c.talents.insert("improved_shadow_bolt".into(), 5);
    c.talents.insert("ruin".into(), 5);
    assert!(
        derive_stats(&data(), &c).is_err(),
        "ruin needs 10 points above it"
    );
    c.talents.remove("ruin");
    assert!(derive_stats(&data(), &c).is_ok());
}
