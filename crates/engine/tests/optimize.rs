use forever_engine::optimize::{MAX_SEARCH_FIGHTS, SEARCH_FIGHTS};
use forever_engine::{Character, ClassData, optimize_rotation, simulate};

fn rogue() -> ClassData {
    ClassData::from_json(include_str!("../../../data/rogue/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap()
}

fn hunter() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

fn subtlety() -> Character {
    Character::from_json(include_str!("../../../examples/human-rogue-60.json")).unwrap()
}

fn combat() -> (ClassData, Character) {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c =
        Character::from_json(include_str!("../../../examples/human-rogue-60-combat.json")).unwrap();
    let (g, _) = forever_engine::items::apply_gear(&rogue(), &c, &db).unwrap();
    (rogue(), g)
}

fn dps(d: &ClassData, c: &Character) -> f64 {
    let r = simulate(d, c).unwrap();
    r.total_dps_mean
}

#[test]
fn the_search_is_deterministic() {
    let (d, c) = (rogue(), subtlety());
    let a = optimize_rotation(&d, &c).unwrap();
    let b = optimize_rotation(&d, &c).unwrap();
    assert_eq!(a.rotation, b.rotation);
    assert_eq!(a.dps_after, b.dps_after);
    assert_eq!(a.steps.len(), b.steps.len());
}

#[test]
fn every_kept_step_raises_dps_on_the_search_fights() {
    let (d, c) = combat();
    let r = optimize_rotation(&d, &c).unwrap();
    let mut last = r.search_start_dps;
    for s in &r.steps {
        // Removing an entry the rotation never used gives the very same fights.
        if s.change.ends_with("(never used)") {
            assert!(s.dps == last, "{} changed DPS", s.change);
        } else {
            assert!(s.dps > last, "{} did not raise DPS", s.change);
        }
        last = s.dps;
    }
    assert!(r.dps_after >= r.dps_before);
    // The budget can run over by the step it stops in: its finalists.
    assert!(r.search_fights <= MAX_SEARCH_FIGHTS + 4 * SEARCH_FIGHTS);
}

#[test]
fn subtlety_search_beats_the_rotation_without_slice_and_dice() {
    let (d, c) = (rogue(), subtlety());
    let mut without = c.clone();
    without.rotation.retain(|id| id != "slice_and_dice");
    let floor = dps(&d, &without);
    let r = optimize_rotation(&d, &c).unwrap();
    let mut found = c.clone();
    found.rotation = r.rotation.clone();
    found.rotation_conditions = r.rotation_conditions.clone();
    // The result as the simulator sees it matches what the search reports.
    assert!((dps(&d, &found) - r.dps_after).abs() < 1e-9);
    assert!(r.dps_after >= floor, "{} < {floor}", r.dps_after);
}

#[test]
fn a_hunter_rotation_with_serpent_sting_above_sniper_shot_is_fixed() {
    let d = hunter();
    let mut c =
        Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap();
    c.rotation = ["hunters_mark", "serpent_sting", "sniper_shot"]
        .map(String::from)
        .to_vec();
    let r = optimize_rotation(&d, &c).unwrap();
    // The search finds a better order (the mana potion and rune it adds pay for Sniper Shot's
    // mana, so Sniper Shot no longer has to come first).
    assert!(r.dps_after > r.dps_before);
    assert!(
        r.rotation.iter().any(|x| x == "sniper_shot"),
        "{:?}",
        r.rotation
    );
    assert!(
        r.rotation.iter().any(|x| x == "major_mana_potion"),
        "{:?}",
        r.rotation
    );
}

/// Fixed-seed golden for the Combat example's search (moved when the search began screening candidates).
// Moved when the first energy tick began to come at a random point of its interval,
// when Expose Armor became a candidate (the example has no Sunder Armor), and when
// Thistle Tea became one.
// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const COMBAT_SEARCH_DPS: f64 = 392.6312704408607;

#[test]
fn combat_search_matches_its_golden() {
    let (d, c) = combat();
    let r = optimize_rotation(&d, &c).unwrap();
    assert!(r.rotation.iter().any(|id| id == "shank"));
    assert!(r.rotation.iter().any(|id| id == "thistle_tea"));
    assert!(
        (r.dps_after - COMBAT_SEARCH_DPS).abs() < 1e-6,
        "{}",
        r.dps_after
    );
}

#[test]
fn net_changes_name_each_ability_once_and_match_the_found_rotation() {
    let (d, c) = combat();
    let r = optimize_rotation(&d, &c).unwrap();
    let names: Vec<&str> = r
        .changes
        .iter()
        .map(|x| x.change.split(':').next().unwrap())
        .collect();
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "{names:?}");
    for id in &r.rotation {
        if !c.rotation.contains(id) {
            let at = r.rotation.iter().position(|x| x == id).unwrap() + 1;
            assert!(
                r.changes
                    .iter()
                    .any(|x| x.change.ends_with(&format!("added at place {at}"))),
                "{id}"
            );
        }
    }
    let removed = c
        .rotation
        .iter()
        .filter(|id| !r.rotation.contains(id))
        .count();
    assert_eq!(
        r.changes
            .iter()
            .filter(|x| x.change.ends_with(": removed"))
            .count(),
        removed
    );
    let total: f64 = r.changes.iter().map(|x| x.gain).sum();
    let steps = r.steps.last().map_or(r.search_start_dps, |s| s.dps) - r.search_start_dps;
    assert!((total - steps).abs() < 1e-9, "{total} vs {steps}");
}

#[test]
fn entries_the_rotation_never_uses_are_removed() {
    let (d, mut c) = (rogue(), subtlety());
    // Hemorrhage comes first and costs less, so Sinister Strike after it is never used.
    c.rotation.push("sinister_strike".into());
    let r = optimize_rotation(&d, &c).unwrap();
    let step = r
        .steps
        .iter()
        .position(|s| s.change == "Sinister strike: removed (never used)")
        .expect("Sinister Strike removed as never used");
    // The very same fights: DPS does not move.
    let before = if step == 0 {
        r.search_start_dps
    } else {
        r.steps[step - 1].dps
    };
    assert_eq!(r.steps[step].dps, before);
    assert!(!r.rotation.contains(&"sinister_strike".to_string()));
}

#[test]
fn a_spell_too_dear_at_its_highest_rank_is_downranked() {
    // 200 mana and no regen: the highest Serpent Sting (250 mana, 212.5 after the
    // example's Efficiency) is never cast; rank 8 (195.5, learned at 58) is the dearest that fits.
    let d = hunter();
    let mut c =
        Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap();
    c.rotation = vec!["serpent_sting".into()];
    c.mana = 200.0;
    c.mp5 = 0.0;
    c.spirit = 0.0;
    c.fight.duration_seconds = 16.0;
    let r = optimize_rotation(&d, &c).unwrap();
    assert_eq!(
        r.ability_ranks.get("serpent_sting"),
        Some(&58),
        "{:?}",
        r.steps
    );
    assert!(
        r.changes
            .iter()
            .any(|x| x.change.contains("rank 8 (was the highest rank)")),
        "{:?}",
        r.changes
    );
    assert!(r.dps_after > r.dps_before);
}

/// Consecration costs more mana than the paladin has and a mana potion alone changes little:
/// only the pair is worth adding.
#[test]
fn two_abilities_can_be_added_at_once() {
    let d = ClassData::from_json(include_str!("../../../data/paladin/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/paladin/talents.json"))
        .unwrap();
    let c = Character::from_json(include_str!("../../../examples/human-paladin-60.json")).unwrap();
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let (c, _) = forever_engine::items::apply_gear(&d, &c, &db).unwrap();
    let r = optimize_rotation(&d, &c).unwrap();
    assert!(r.steps.iter().any(|s| s.change.contains(": added with ")));
}

/// The hunter's search ends with a spell that only pays off while there is mana to spare.
#[test]
fn an_ability_can_be_added_held_back_for_mana() {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    let (c, _) = forever_engine::items::apply_gear(&hunter(), &c, &db).unwrap();
    let r = optimize_rotation(&hunter(), &c).unwrap();
    let held = |s: &str| s.contains(": added at place ") && s.contains("only with 40%+ mana");
    assert!(r.steps.iter().any(|s| held(&s.change)));
}
