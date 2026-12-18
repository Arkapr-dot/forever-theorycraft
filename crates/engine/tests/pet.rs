use forever_engine::{Character, ClassData, SimResult, derive_stats, simulate};
use std::collections::BTreeMap;

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn build(list: &[(&str, u32)]) -> BTreeMap<String, u32> {
    list.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

/// An equal-level target, no armor, no crit, no misses, a 3 s weapon, no abilities, 29 s
/// fights, and a happy cat that swings every 2 s.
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
    c.pet = Some(serde_json::from_str(r#"{"family":"cat","swing_seconds":2.0}"#).unwrap());
    c
}

fn pet(a: &SimResult) -> &forever_engine::sim::SourceResult {
    a.sources.iter().find(|s| s.name == "Pet").unwrap()
}

/// Talents that reach Bestial Wrath: tiers 0 to 5 hold 30 points before it.
const BM: [(&str, u32); 10] = [
    ("endurance_training", 5),
    ("deadly_aspects", 5),
    ("focused_fire", 2),
    ("improved_aspect_of_the_monkey", 3),
    ("unleashed_fury", 5),
    ("ferocity", 5),
    ("frenzy", 5),
    ("bestial_swiftness", 1),
    ("intimidation", 1),
    ("bestial_wrath", 1),
];

#[test]
fn a_pet_swing_is_base_dps_plus_inherited_attack_power_hand_calculated() {
    let c = plain();
    let s = derive_stats(&data(), &c).unwrap();
    // Melee attack power: 2 per level + strength + agility - 20; the pet takes 10% of the
    // higher of it and the ranged attack power.
    let map = 2.0 * 60.0 + s.strength + s.agility - 20.0;
    let pet_ap = 0.10 * s.attack_power.max(map);
    // Level 60 base DPS 60.45; a 2 s swing; Happy 1.25 and cat 1.10.
    let hit = (60.45 + pet_ap / 14.0) * 2.0 * 1.25 * 1.10;
    let a = simulate(&data(), &c).unwrap();
    let p = pet(&a);
    // Swings at 0, 2, ... 28 s.
    assert_eq!(p.casts, 15.0);
    // No crit; glancing blows deal 91% to 99%; misses and dodges nothing.
    assert_eq!(p.crits, 0.0);
    let lo = p.hits * hit + p.glances * hit * 0.91;
    let hi = p.hits * hit + p.glances * hit * 0.99;
    assert!(
        p.damage >= lo - 1e-6 && p.damage <= hi + 1e-6,
        "{} not in {lo}..{hi}",
        p.damage
    );
    assert!(p.hits > 0.0);
}

#[test]
fn a_hunter_without_a_pet_has_no_pet_row_and_lone_wolf_needs_that() {
    let mut c = plain();
    c.pet = None;
    assert!(
        simulate(&data(), &c)
            .unwrap()
            .sources
            .iter()
            .all(|s| s.name != "Pet")
    );
    c.pet = plain().pet;
    c.talents = build(&[
        ("hawk_eye", 3),
        ("improved_concussive_shot", 5),
        ("lethal_attacks", 2),
        ("lone_wolf", 1),
    ]);
    let e = simulate(&data(), &c).unwrap_err();
    assert!(e.contains("Lone Wolf"), "{e}");
    c.pet.as_mut().unwrap().family = "dragon".into();
    c.talents.clear();
    assert!(
        simulate(&data(), &c)
            .unwrap_err()
            .contains("unknown pet family")
    );
}

#[test]
fn family_and_happiness_scale_pet_damage_hand_calculated() {
    // The same rolls: only the multiplier differs, so the damage ratio is exact.
    let base = simulate(&data(), &plain()).unwrap();
    let mut c = plain();
    c.pet.as_mut().unwrap().family = "turtle".into();
    c.pet.as_mut().unwrap().happiness = "unhappy".into();
    let low = simulate(&data(), &c).unwrap();
    // Turtle 0.90 and Unhappy 0.75 against cat 1.10 and Happy 1.25.
    close(
        pet(&low).damage / pet(&base).damage,
        0.90 * 0.75 / (1.10 * 1.25),
    );
}

#[test]
fn unleashed_fury_and_focused_fire_multiply_pet_damage_hand_calculated() {
    let base = simulate(&data(), &plain()).unwrap();
    let mut c = plain();
    c.talents = build(&BM[..5]);
    let a = simulate(&data(), &c).unwrap();
    // Unleashed Fury 5: +15%; Focused Fire 2: +2% (a pet is active); they multiply.
    close(pet(&a).damage / pet(&base).damage, 1.15 * 1.02);
    // Focused Fire raises the hunter's own damage too: 2% on Auto Shot.
    close(a.sources[0].damage / base.sources[0].damage, 1.02);
    // Without a pet Focused Fire does nothing.
    c.pet = None;
    let alone = simulate(&data(), &c).unwrap();
    close(alone.sources[0].damage / base.sources[0].damage, 1.0);
}

#[test]
fn ferocity_adds_pet_crit_and_frenzy_speeds_the_pet_up() {
    let mut c = plain();
    c.fight.iterations = 200;
    c.talents = build(&BM[..6]);
    let a = simulate(&data(), &c).unwrap();
    // Ferocity 5 is +10% crit on a table with room for it: 15 swings, 1.5 crits on average.
    let p = pet(&a);
    assert!((p.crits - 1.5).abs() < 0.3, "crits {}", p.crits);
    close(p.casts, 15.0);
    // Frenzy 5: every crit gives +30% attack speed for 8 s, so the pet swings more often.
    c.talents = build(&BM[..7]);
    let b = simulate(&data(), &c).unwrap();
    assert!(pet(&b).casts > 15.5, "casts {}", pet(&b).casts);
}

#[test]
fn bestial_wrath_raises_pet_damage_for_18_seconds_hand_calculated() {
    let mut c = plain();
    c.mana = 5000.0;
    c.talents = build(&BM);
    c.rotation = vec!["bestial_wrath".into()];
    // Compare each pet hit with and without the ability on the same rolls.
    let with = simulate(&data(), &c).unwrap();
    c.rotation.clear();
    let without = simulate(&data(), &c).unwrap();
    let hits = |a: &SimResult| -> Vec<(f64, f64)> {
        a.log
            .iter()
            .filter(|e| e.source == "Pet")
            .map(|e| (e.time, e.damage))
            .collect()
    };
    let (w, wo) = (hits(&with), hits(&without));
    assert_eq!(w.len(), wo.len());
    let mut boosted = 0;
    for ((t, d), (_, d0)) in w.iter().zip(&wo) {
        if *d0 > 0.0 {
            // Cast at 0 s, just after the pet's first swing: 18 s of 50% more damage.
            let want = if *t > 1e-9 && *t < 18.0 - 1e-9 {
                1.5
            } else {
                1.0
            };
            close(d / d0, want);
            boosted += (want > 1.0) as u32;
        }
    }
    assert!(boosted > 0);
}

#[test]
fn pet_results_list_their_placeholders() {
    let a = simulate(&data(), &plain()).unwrap();
    assert!(a.gaps.iter().any(|g| g.name == "ability:Pet"));
    // The default swing time is a placeholder, listed only when it is used.
    let mut c = plain();
    c.pet.as_mut().unwrap().swing_seconds = None;
    let d = simulate(&data(), &c).unwrap();
    assert!(d.gaps.iter().any(|g| g.name == "pet_swing_seconds"));
    assert!(a.gaps.iter().any(|g| g.name == "pet_swing_seconds") == false);
}

/// Fixed-seed golden: the Beast Mastery example with a cat.
#[test]
fn pet_golden() {
    let c = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-60-pet.json"
    ))
    .unwrap();
    let a = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, simulate(&data(), &c).unwrap().dps_mean);
    assert!(
        (a.dps_mean - 146.51155926371717).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}
