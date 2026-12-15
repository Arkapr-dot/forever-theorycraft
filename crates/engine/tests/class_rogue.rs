use forever_engine::talents::EffectKind;
use forever_engine::{Character, ClassData, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/rogue/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap()
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/human-rogue-60.json")).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

/// Data without chance: no miss, dodge or glancing blow, and a character
/// without race, gear or crit, so every attack lands for a fixed amount.
fn certain() -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
    ] {
        set(&mut d, name, 0.0);
    }
    for a in d.abilities.values_mut() {
        a.value.talent = None; // the tests use Hemorrhage without its talent path
    }
    let mut c = example();
    c.race = None;
    c.talents.clear();
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.rotation.clear();
    (d, c)
}

fn weapon(damage: f64, speed: f64) -> forever_engine::stats::Weapon {
    forever_engine::stats::Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: true,
    }
}

#[test]
fn attack_table_against_a_plus_3_boss_hand_calculated() {
    let mut c = example();
    c.talents.clear();
    let s = derive_stats(&data(), &c).unwrap();
    // Defense 315, skill 300: gap 15. Miss 5 + 15 x 0.2 = 8; hit can remove only 8 of
    // the 9 needed to cap (1 is suppressed).
    close(s.miss_percent, 8.0);
    close(s.hit_cap_percent, 9.0);
    let m = s.melee.as_ref().unwrap();
    close(m.auto_miss_percent, 8.0 + 19.0); // dual wield adds 19
    close(m.dodge_percent, 5.0 + 15.0 * 0.1);
    close(m.glance_percent, 10.0 + 15.0 * 2.0);
    close(m.glance_high, 1.2 - 0.03 * 15.0);
    close(m.glance_low, 1.3 - 0.05 * 15.0);
    // Attack power 2 x 60 + 80 + 130 - 20; crit 130 / 29 agility + 1% Human, minus 3 for the level gap
    // (the 1% racial is lost to the extra 1.8 of suppression).
    close(s.attack_power, 310.0);
    close(s.crit_percent, 130.0 / 29.0 - 3.0);

    let auto = s.outcomes(true).unwrap();
    close(auto.miss, 27.0);
    close(auto.dodge, 6.5);
    close(auto.glance, 40.0);
    close(auto.crit, 130.0 / 29.0 - 3.0);
    close(
        auto.miss + auto.dodge + auto.glance + auto.crit + auto.hit,
        100.0,
    );
    let special = s.outcomes(false).unwrap();
    close(special.miss, 8.0);
    close(special.glance, 0.0);
    // A special attack crits only when it lands: (100 - 8 - 6.5)% of attacks, times the crit chance.
    close(special.dodge, 6.5);
    close(special.crit, 85.5 * (130.0 / 29.0 - 3.0) / 100.0);
    close(
        special.miss + special.dodge + special.crit + special.hit,
        100.0,
    );
    close(special.hit, 85.5 - special.crit);
}

#[test]
fn hit_removes_miss_but_not_the_suppressed_part_or_dodge() {
    let mut c = example();
    c.talents.clear();
    c.gear_hit_percent = 10.0; // 1 is lost to suppression, 9 removes the 8 miss plus 1 of the 19
    let s = derive_stats(&data(), &c).unwrap();
    close(s.miss_percent, 0.0);
    let m = s.melee.as_ref().unwrap();
    close(m.auto_miss_percent, 27.0 - 9.0);
    close(m.dodge_percent, 6.5);
}

#[test]
fn off_hand_swings_for_half_damage_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 9.0;
    // Attack power 2 x 60 - 20 = 100 adds 100 / 14 x 2 s to each swing. Swings at 0, 2, 4, 6, 8 s.
    let swing = 100.0 + 100.0 / 14.0 * 2.0;
    let r = simulate(&d, &c).unwrap();
    close(r.sources[0].damage, 5.0 * swing + 5.0 * swing * 0.5);
    assert_eq!(r.sources[0].casts, 10.0);
    assert_eq!(r.sources[0].glances, 0.0);
}

#[test]
fn dual_wield_specialization_raises_the_off_hand_share() {
    let mut c = example();
    let base = derive_stats(&data(), &c).unwrap();
    close(base.melee.unwrap().off_hand_damage_multiplier, 0.5 * 2.0);
    // 2 ranks: the off hand's damage doubles (50% becomes 100%).
    c.talents.remove("dual_wield_specialization");
    let none = derive_stats(&data(), &c).unwrap();
    close(none.melee.unwrap().off_hand_damage_multiplier, 0.5);
}

#[test]
fn energy_gain_over_nine_seconds_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 9.0;
    // 100 energy at the start, +20 at 2, 4, 6 and 8 s; Hemorrhage costs 35.
    // Casts at 0 s (65 left), 1 s (30), 2 s (50, then 15), 4 s (35, then 0) and 8 s (40, then 5).
    let r = simulate(&d, &c).unwrap();
    let h = r.sources.iter().find(|s| s.name == "hemorrhage").unwrap();
    assert_eq!(h.casts, 5.0);
}

#[test]
fn eviscerate_with_five_points_hand_calculated() {
    let (mut d, mut c) = certain();
    // A fixed damage roll: rank 9 for 5 points is 249 + 4 x 189 = 1005.
    let a = &mut d.abilities.get_mut("eviscerate").unwrap().value;
    let cd = a.combo_damage.as_mut().unwrap();
    cd.max_one_point = cd.min_one_point;
    for r in &mut a.ranks {
        if let Some(cd) = r.combo_damage.as_mut() {
            cd.max_one_point = cd.min_one_point;
        }
    }
    c.rotation = vec!["eviscerate".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 13.0;
    // Hemorrhage at 0, 1, 2, 4 and 8 s gives 5 points (it waits at 5); the 12 s energy
    // tick pays for Eviscerate: 1005 + 100 attack power x 0.03 x 5 points.
    let r = simulate(&d, &c).unwrap();
    let e = r.sources.iter().find(|s| s.name == "eviscerate").unwrap();
    assert_eq!(e.casts, 1.0);
    close(e.damage, 1005.0 + 100.0 * 0.03 * 5.0);
    // Energy 5 after the fifth Hemorrhage: 5 + 20 + 20 = 45 at 12 s covers it.
    let hemo = r.sources.iter().find(|s| s.name == "hemorrhage").unwrap();
    assert_eq!(hemo.casts, 5.0);
}

#[test]
fn eviscerate_rank_follows_level() {
    let d = data();
    let a = &d.abilities["eviscerate"].value;
    // Level 56 trains rank 8: 222-328 for one point, +168 per extra point.
    let (lo, hi) = a.at_level(56).combo_damage.unwrap().range(5);
    close(lo, 222.0 + 4.0 * 168.0);
    close(hi, 328.0 + 4.0 * 168.0);
    let (lo, hi) = a.at_level(60).combo_damage.unwrap().range(5);
    close(lo, 1005.0);
    close(hi, 1125.0);
}

#[test]
fn slice_and_dice_lasts_six_plus_three_per_point() {
    let (d, mut c) = certain();
    c.rotation = vec!["slice_and_dice".into(), "hemorrhage".into()];
    c.min_combo_points.insert("slice_and_dice".into(), 2);
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    let buffs: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "slice_and_dice" && e.event == "buff")
        .map(|e| e.time)
        .collect();
    // Hemorrhage at 0 and 1 s gives 2 points, so it is cast at 2 s for 6 + 3 x 2 = 12 s.
    close(buffs[0], 2.0);
    assert!(buffs[1] >= 14.0 - 1e-9, "recast at {}", buffs[1]);
    // It is not recast while it lasts.
    assert!(buffs.iter().all(|t| *t < 2.0 + 1e-9 || *t >= 14.0 - 1e-9));
}

#[test]
fn rogue_golden() {
    let a = simulate(&data(), &example()).unwrap();
    let b = simulate(&data(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 143.400_266_375_021_94;

#[test]
fn example_build_is_a_legal_51_point_build() {
    let c = example();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    derive_stats(&data(), &c).unwrap();
}

#[test]
fn every_effect_matches_its_tooltip() {
    let tree = data().talents.unwrap();
    assert_eq!(tree.talents.len(), 54);
    let n = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
    for t in &tree.talents {
        assert!(t.rank_texts.len() as u32 == t.max_rank, "{}", t.id);
        let Some(e) = &t.effects else {
            assert!(t.sim_note.is_some(), "{} needs effects or a sim_note", t.id);
            continue;
        };
        for effect in &e.value {
            for rank in 1..=t.max_rank {
                let v = effect.amount(rank).unwrap().abs();
                let shown = match effect.kind {
                    EffectKind::MaxEnergy | EffectKind::EnergyCost => format!("by {}", n(v)),
                    _ => format!("{}%", n(v)),
                };
                let text = &t.rank_texts[&rank.to_string()];
                assert!(
                    text.contains(&shown),
                    "{} rank {rank}: `{shown}` not in {text}",
                    t.id
                );
            }
        }
    }
}

#[test]
fn white_crit_is_capped_by_the_single_roll_table() {
    let mut c = example();
    c.talents.clear();
    // Gear crit that makes the total 30%: 130/29 agility, 1% Human and the gear, minus 3 and the 1.8 gear suppression.
    c.gear_crit_percent = 30.0 - (130.0 / 29.0 - 3.0) + 1.8 - 1.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.crit_percent, 30.0);
    // Miss 27, dodge 6.5 and glance 40 leave 26.5% for crit and hit.
    close(s.outcomes(true).unwrap().crit, 26.5);
    close(s.outcomes(true).unwrap().hit, 0.0);
    // A special attack is not capped: 85.5% of attacks land and 30% of those crit.
    close(s.outcomes(false).unwrap().crit, 85.5 * 0.3);
}

#[test]
fn a_dodged_finisher_keeps_its_combo_points() {
    let (mut d, mut c) = certain();
    set(&mut d, "dodge_base_percent", 50.0);
    c.rotation = vec!["eviscerate".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 120.0;
    let r = simulate(&d, &c).unwrap();
    let events: Vec<_> = r
        .log
        .iter()
        .filter(|e| e.source == "eviscerate" || e.source == "hemorrhage")
        .collect();
    let dodged = events
        .iter()
        .position(|e| e.source == "eviscerate" && e.event == "dodge")
        .expect("a dodged Eviscerate in the first fight");
    // Hemorrhage is skipped at 5 points, so the next Eviscerate follows the dodged one directly.
    let next = &events[dodged + 1];
    assert_eq!(next.source, "eviscerate", "{next:?}");
}
