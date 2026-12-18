use forever_engine::{Character, ClassData, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

fn melee(speed: f64) -> serde_json::Value {
    serde_json::json!({"weapon": {"min_damage": 300.0, "max_damage": 300.0, "speed": speed}})
}

/// An equal-level target, no armor, 3 s ranged weapon, no abilities, 29 s fights.
fn plain() -> Character {
    let mut c =
        Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap();
    c.agility = 0.0;
    c.gear_crit_percent = 0.0;
    c.gear_hit_percent = 9.0;
    c.gear_attack_power = 0.0;
    c.weapon.as_mut().unwrap().min_damage = 100.0;
    c.weapon.as_mut().unwrap().max_damage = 100.0;
    c.ammo_dps = 0.0;
    c.quiver_haste_percent = 0.0;
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    c.talents.clear();
    c.target_level_diff = 0;
    c.fight.target_armor = 0.0;
    c.fight.duration_seconds = 29.0;
    c.fight.iterations = 3;
    c
}

fn with_weave(c: &mut Character, speed: f64, movement: f64) {
    let mut w = melee(speed);
    w["movement_speed_percent"] = movement.into();
    c.weave = Some(serde_json::from_value(w).unwrap());
}

#[test]
fn weaving_is_off_unless_set() {
    let a = simulate(&data(), &plain()).unwrap();
    assert_eq!(a.sources.len(), 1);
    assert_eq!(a.sources[0].casts, 10.0);
}

#[test]
fn a_weave_trip_delays_the_next_auto_shot_hand_calculated() {
    // One way: 6.67 yd / 7 yd/s = 0.952857 s, plus half of 0.65 s reaction = 1.277857 s.
    // Auto Shot at 0 s, the swing at 1.277857 s, back at range 2.555714 s. The swing resets the
    // ranged timer (Forever): the next Auto Shot is 3 s after it, 4.277857 s after the last.
    // Shots at 4.277857 * k for k = 0..6 (the next is at 29.9 s) and a swing 1.277857 s after
    // each: 7 shots and 7 swings.
    let mut c = plain();
    with_weave(&mut c, 3.8, 0.0);
    let a = simulate(&data(), &c).unwrap();
    assert_eq!(a.sources.len(), 2);
    assert_eq!(a.sources[0].casts, 7.0);
    assert_eq!(a.sources[1].name, "Melee weave");
    assert_eq!(a.sources[1].casts, 7.0);
    // 130% movement speed: 6.67 / 9.1 + 0.325 = 1.057967 s a leg, a 4.057967 s cycle:
    // shots at k = 0..7 (7 * 4.057967 = 28.4 s): 8 shots, but the last swing (29.46 s) is too late: 7.
    with_weave(&mut c, 3.8, 30.0);
    let a = simulate(&data(), &c).unwrap();
    assert_eq!(a.sources[0].casts, 8.0);
    assert_eq!(a.sources[1].casts, 7.0);
}

#[test]
fn a_swing_that_is_not_ready_on_arrival_waits_for_the_next_shot() {
    // The swing timer restarts at every swing: with a 6 s melee weapon the swing is ready on
    // arrival after the first trip only when the shot comes 6 s after it. First trip at 0 s
    // (swing 1.277857 s, next Auto Shot 4.277857 s): the next swing is ready at 7.277857 s, so
    // the shot at 4.277857 s does not weave, the one at 7.277857 s does (swing at 8.555714 s).
    let mut c = plain();
    with_weave(&mut c, 6.0, 0.0);
    let a = simulate(&data(), &c).unwrap();
    // Shots at 0, 4.277857, 7.277857, 11.5557 (after the swing of 8.5557 + 3), 14.5557,
    // 18.8336, 21.8336, 26.1114, 29.1 (too late): 8 shots; swings at 1.28, 8.56, 15.83, 23.11.
    assert_eq!(a.sources[0].casts, 8.0);
    assert_eq!(a.sources[1].casts, 4.0);
}

#[test]
fn a_swing_deals_weapon_damage_plus_melee_attack_power_hand_calculated() {
    let mut c = plain();
    with_weave(&mut c, 3.8, 0.0);
    let s = derive_stats(&data(), &c).unwrap();
    // Melee attack power: 2 per level + strength + agility - 20.
    let map = 2.0 * 60.0 + s.strength + s.agility - 20.0;
    let base = 300.0 + map / 14.0 * 3.8;
    let a = simulate(&data(), &c).unwrap();
    let w = &a.sources[1];
    // No crit: hits deal the base, glancing blows 91% to 99% of it, misses and dodges nothing.
    assert_eq!(w.crits, 0.0);
    let (lo, hi) = (
        w.hits * base + w.glances * base * 0.91,
        w.hits * base + w.glances * base * 0.99,
    );
    assert!(
        w.damage >= lo - 1e-6 && w.damage <= hi + 1e-6,
        "{} not in {lo}..{hi}",
        w.damage
    );
    assert!(w.hits > 0.0);
}

#[test]
fn a_swing_counts_the_gear_damage_percent() {
    let mut c = plain();
    with_weave(&mut c, 3.8, 0.0);
    c.gear_damage_percent = 10.0;
    let s = derive_stats(&data(), &c).unwrap();
    let map = 2.0 * 60.0 + s.strength + s.agility - 20.0;
    let base = (300.0 + map / 14.0 * 3.8) * 1.10;
    let a = simulate(&data(), &c).unwrap();
    let w = &a.sources[1];
    let (lo, hi) = (
        w.hits * base + w.glances * base * 0.91,
        w.hits * base + w.glances * base * 0.99,
    );
    assert!(
        w.damage >= lo - 1e-6 && w.damage <= hi + 1e-6,
        "{} not in {lo}..{hi}",
        w.damage
    );
}

#[test]
fn weaving_lists_its_placeholders() {
    let mut c = plain();
    with_weave(&mut c, 3.8, 0.0);
    let a = simulate(&data(), &c).unwrap();
    assert!(a.gaps.iter().any(|g| g.name == "ability:Melee weave"));
    assert!(a.gaps.iter().any(|g| g.name == "glance_base_percent"));
}

/// Fixed-seed golden: the example build weaving a 3.8 s melee weapon.
#[test]
fn weaving_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    with_weave(&mut c, 3.8, 0.0);
    let a = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, simulate(&data(), &c).unwrap().dps_mean);
    assert!(
        (a.dps_mean - 147.66894403262543).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}
