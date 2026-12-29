//! The fantasy-goal search: the objective counts what the goal names, the talent climb
//! finds the obvious talent, every move is legal, and the result is the same on every run
//! and with or without the cache.

use forever_engine::goal::{Goal, talent_moves, talents_legal};
use forever_engine::{Character, ClassData, EvalCache, optimize_goal};

fn real_data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/priest/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/priest/talents.json"))
        .unwrap()
}

fn presets() -> std::collections::BTreeMap<String, Goal> {
    Goal::presets_from_json(include_str!("../../../data/goals.json")).unwrap()
}

/// A level 60 priest on a fixed Smite: 1000 Holy damage, no crit or miss, no mana worry.
fn tiny() -> (ClassData, Character) {
    let mut d = real_data();
    d.values.get_mut("base_spell_crit_percent").unwrap().value = 0.0;
    d.values.get_mut("spell_min_miss_percent").unwrap().value = 0.0;
    let a = &mut d.abilities.get_mut("smite").unwrap().value;
    a.ranks.clear();
    a.min_damage = 1000.0;
    a.max_damage = 1000.0;
    a.sp_coefficient = 0.0;
    a.cooldown = 0.0;
    a.cast_time = 1.5;
    // Two talents only: Holy Specialization (crit on Smite) and a Shadow decoy.
    d.talents
        .as_mut()
        .unwrap()
        .talents
        .retain(|t| t.id == "holy_specialization" || t.id == "shadow_focus");
    let mut c = Character::from_json(
        r#"{"class":"priest","level":60,"mana":100000,"fight":{"target_armor":0,"iterations":20}}"#,
    )
    .unwrap();
    c.gear_hit_percent = 4.0;
    c.gear_crit_percent = 20.0;
    c.rotation = vec!["smite".into()];
    c.fight.duration_seconds = 60.0;
    c.talents = [("shadow_focus".to_string(), 5)].into();
    (d, c)
}

fn run(d: &ClassData, c: &Character, goal: &Goal, cache: &mut EvalCache) -> serde_json::Value {
    let mut v = serde_json::to_value(optimize_goal(d, c, goal, cache).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("seconds");
    v
}

#[test]
fn objective_counts_schools_kinds_and_exclusions() {
    let p = presets();
    let holy = &p["holy_damage"];
    assert!(holy.counts(Some("holy"), Some("direct")));
    assert!(!holy.counts(Some("shadow"), Some("direct")));
    assert!(!holy.counts(None, None));
    let dot = &p["dot_damage"];
    assert!(dot.counts(Some("shadow"), Some("dot")) && !dot.counts(Some("shadow"), Some("direct")));
    let total = &p["total"];
    assert!(total.counts(Some("fire"), Some("direct")) && total.counts(None, None));
    assert!(!total.counts(Some("physical"), Some("pet")));
    assert!(!total.counts(None, Some("trap")));
}

#[test]
fn climb_picks_the_obvious_talent() {
    let (d, c) = tiny();
    let goal = &presets()["holy_damage"];
    let r = optimize_goal(&d, &c, goal, &mut EvalCache::new(0)).unwrap();
    // Smite is all Holy damage, so the objective is the whole DPS and the school share is 100%.
    assert!(r.objective_before > 0.0);
    assert!((r.objective_before - r.dps_before).abs() < 1e-6);
    let holy = r.by_school.iter().find(|g| g.name == "holy").unwrap();
    assert!((holy.share_percent - 100.0).abs() < 1e-9);
    assert_eq!(r.build.talents.get("holy_specialization"), Some(&5));
    assert!(r.objective_after > r.objective_before);
    // Crit raises 1000-damage hits by the crit chance: 5% more crits, at least +1% damage.
    assert!(r.objective_after > 1.01 * r.objective_before);
    assert!(!r.talent_moves.is_empty());
}

#[test]
fn a_goal_for_another_class_is_refused() {
    let (d, c) = tiny();
    let mut goal = presets()["holy_damage"].clone();
    goal.constraints.class = Some("mage".into());
    assert!(optimize_goal(&d, &c, &goal, &mut EvalCache::new(0)).is_err());
}

#[test]
fn every_move_is_legal() {
    let d = real_data();
    let c =
        Character::from_json(include_str!("../../../examples/night-elf-priest-60.json")).unwrap();
    let spent = |c: &Character| c.talents.values().sum::<u32>();
    let moves = talent_moves(&d, &c);
    assert!(!moves.is_empty());
    for (m, label) in moves {
        assert!(talents_legal(&d, &m), "{label}");
        assert!(spent(&m) <= 51 && spent(&m) >= spent(&c), "{label}");
        assert_ne!(m.talents, c.talents, "{label}");
    }
}

/// Penance sits in tier 4 of Discipline: 4 tiers x 5 points = 20 points below it. The
/// shadow example has none, so no one-point move reaches it, but a target move does, with
/// the 20 Discipline points paid from other trees and no more than 51 points in all.
#[test]
fn a_target_move_reaches_a_talent_behind_a_gate() {
    let d = real_data();
    let c =
        Character::from_json(include_str!("../../../examples/night-elf-priest-60.json")).unwrap();
    let moves = talent_moves(&d, &c);
    let (m, _) = moves
        .iter()
        .find(|(_, label)| label == "target Penance")
        .expect("a move to Penance");
    assert!(talents_legal(&d, m));
    assert_eq!(m.talents.get("penance"), Some(&1));
    let tree = &d.talents.as_ref().unwrap().talents;
    let disc_below: u32 = tree
        .iter()
        .filter(|t| t.tree == "Discipline" && t.tier < 4)
        .map(|t| m.talents.get(&t.id).copied().unwrap_or(0))
        .sum();
    assert!(disc_below >= 20);
    assert_eq!(m.talents.values().sum::<u32>(), 51);
}

/// Swift Judgement teaches a judgement for each Seal: the one for Seal of Command, a
/// Retribution talent, stays out when that talent is not there.
#[test]
fn a_talent_move_puts_the_taught_abilities_in_the_rotation() {
    let d = ClassData::from_json(include_str!("../../../data/paladin/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/paladin/talents.json"))
        .unwrap();
    let mut c =
        Character::from_json(include_str!("../../../examples/human-paladin-60.json")).unwrap();
    c.talents.clear();
    let moves = talent_moves(&d, &c);
    let (m, _) = moves
        .iter()
        .find(|(m, _)| m.talents.contains_key("swift_judgement"))
        .expect("a move to Swift Judgement");
    let has = |id: &str| m.rotation.iter().any(|x| x == id);
    assert!(has("swift_judgement_of_righteousness"));
    assert!(!has("swift_judgement_of_command"));
}

#[test]
fn same_seed_same_result_and_the_cache_changes_nothing() {
    let (d, c) = tiny();
    let goal = &presets()["holy_damage"];
    let a = run(&d, &c, goal, &mut EvalCache::new(0));
    let b = run(&d, &c, goal, &mut EvalCache::new(0));
    assert_eq!(a, b);
    let mut cache = EvalCache::new(4096);
    let cold = run(&d, &c, goal, &mut cache);
    let warm = run(&d, &c, goal, &mut cache);
    assert_eq!(a, cold);
    assert_eq!(cold, warm);
    assert!(cache.hits > 0);
}

/// The shipped example: the shadow priest asked for the most Holy damage moves into Holy
/// talents and casts Holy Fire and Smite, so all its damage is Holy.
#[test]
fn the_shadow_priest_example_becomes_a_holy_build() {
    let d = real_data();
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-priest-60.json")).unwrap();
    c.fight.iterations = 100;
    let goal: Goal =
        serde_json::from_str(include_str!("../../../examples/goal-holy-priest.json")).unwrap();
    let r = optimize_goal(&d, &c, &goal, &mut EvalCache::new(4096)).unwrap();
    assert_eq!(r.objective_before, 0.0);
    assert!(r.objective_after > 100.0);
    assert!(
        r.build
            .talents
            .get("holy_specialization")
            .is_some_and(|r| *r > 0)
    );
    assert!(r.build.rotation.contains(&"smite".to_string()));
    assert!(talents_legal(
        &d,
        &Character {
            talents: r.build.talents.clone(),
            ..c
        }
    ));
}
