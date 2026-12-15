use forever_engine::{Character, ClassData, derive_stats, simulate, talent_points};
use std::collections::BTreeMap;

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

fn night_elf() -> Character {
    Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap()
}

fn build(list: &[(&str, u32)]) -> BTreeMap<String, u32> {
    list.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

/// The shortest path to Lone Wolf: 10 Marksmanship points in tiers 1 and 2.
const PATH: [(&str, u32); 4] = [
    ("hawk_eye", 3),
    ("improved_concussive_shot", 5),
    ("lethal_attacks", 2),
    ("lone_wolf", 1),
];

#[test]
fn points_start_at_level_10_and_reach_51() {
    let mut used = Default::default();
    let d = data();
    assert_eq!(talent_points(&d, 9, &mut used).unwrap(), 0);
    assert_eq!(talent_points(&d, 10, &mut used).unwrap(), 1);
    assert_eq!(talent_points(&d, 60, &mut used).unwrap(), 51);
}

#[test]
fn example_build_stats_hand_calculated() {
    // 51 points: 38 Marksmanship, 13 Survival, against a +3 boss.
    let c = night_elf();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    let s = derive_stats(&data(), &c).unwrap();
    // 2*60 + 2*130 - 20, Trueshot Aura +15, Careful Aim 100% of 65 intellect.
    close(s.attack_power, 360.0 + 15.0 + 65.0);
    // 130/53 from agility; Lethal Attacks 5% loses 0.6*3; all crit loses 3.
    close(s.crit_percent, 130.0 / 53.0 + (5.0 - 1.8) - 3.0);
    // Miss 8%; Surefooted 3% hit minus 1% suppression.
    close(s.miss_percent, 6.0);
}

#[test]
fn lightning_reflexes_raises_total_agility() {
    let mut c = night_elf();
    c.target_level_diff = 0;
    c.talents = build(&[
        ("improved_tracking", 5),
        ("survivalist", 5),
        ("surefooted", 3),
        ("deflection", 5),
        ("savage_strikes", 2),
        ("survival_tactics", 2),
        ("deterrence", 1),
        ("resourcefulness", 2),
        ("lightning_reflexes", 5),
    ]);
    let s = derive_stats(&data(), &c).unwrap();
    close(s.agility, 130.0 * 1.15);
}

#[test]
fn rule_breaking_builds_are_rejected() {
    let d = data();
    let err = |t: &[(&str, u32)], level: u32| {
        let mut c = night_elf();
        c.level = level;
        c.talents = build(t);
        derive_stats(&d, &c).unwrap_err()
    };
    assert_eq!(
        err(&[("lone_wolf", 1)], 60),
        "Lone Wolf needs 10 points in Marksmanship first (0 spent)"
    );
    assert_eq!(
        err(&[("lethal_attacks", 6)], 60),
        "Lethal Attacks has 5 ranks, not 6"
    );
    assert_eq!(
        err(&[("flying_kick", 1)], 60),
        "unknown talent: flying_kick"
    );
    assert_eq!(
        err(&PATH, 19),
        "11 talent points spent but a level 19 character has 10"
    );
    // Mortal Shots needs Careful Aim at full rank.
    let mut t = PATH.to_vec();
    t.extend([("careful_aim", 4), ("efficiency", 1), ("mortal_shots", 1)]);
    assert_eq!(err(&t, 60), "Mortal Shots needs Careful Aim first");
}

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
    c.talents = build(&PATH);
    c.fight.target_armor = 0.0;
    c.fight.duration_seconds = 29.0;
    c.fight.iterations = 3;
    c
}

#[test]
fn mortal_shots_and_weapon_specialization_hand_calculated() {
    let mut c = plain();
    c.target_level_diff = 0;
    c.gear_hit_percent = 5.0; // no misses against an equal-level target
    c.gear_crit_percent = 100.0; // every shot crits
    let mut t = PATH.to_vec();
    t.extend([
        ("careful_aim", 5),
        ("mortal_shots", 5),
        ("efficiency", 5),
        ("barrage", 3),
        ("trueshot_aura", 1),
        ("ranged_weapon_specialization", 5),
    ]);
    c.talents = build(&t);
    let r = simulate(&data(), &c).unwrap();
    // RAP 100 + Trueshot 15 (no intellect without a race). Crit 2x + 30% of the bonus.
    // Lone Wolf 15% and Weapon Specialization 5% multiply; Barrage does not touch Auto Shot.
    let shot = (100.0 + 115.0 / 14.0 * 3.0) * 1.15 * 1.05 * 2.3;
    close(r.dps_mean, 10.0 * shot / 29.0);
}

#[test]
fn improved_arcane_shot_and_efficiency_change_the_ability() {
    let mut c = plain();
    c.rotation = vec!["arcane_shot".into()];
    let base = simulate(&data(), &c).unwrap();
    // 6 s cooldown: casts at 0, 6, ..., 24.
    assert_eq!(base.sources[1].casts, 5.0);
    let mut t = PATH.to_vec();
    t.push(("improved_arcane_shot", 5));
    c.talents = build(&t);
    // 4.5 s: casts at 0, 4.5, ..., 27.
    assert_eq!(simulate(&data(), &c).unwrap().sources[1].casts, 7.0);

    // Efficiency 15%: 230 mana per Arcane Shot becomes 195.5; 4500 mana covers 23 shots instead of 19.
    c.fight.duration_seconds = 200.0;
    c.mp5 = 0.0;
    let casts = |c: &Character| simulate(&data(), c).unwrap().sources[1].casts;
    assert_eq!(casts(&c), 19.0);
    t.push(("efficiency", 5));
    c.talents = build(&t);
    assert_eq!(casts(&c), 23.0);
}

#[test]
fn every_effect_matches_its_tooltip() {
    use forever_engine::talents::EffectKind::*;
    let tree = data().talents.unwrap();
    let n = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
    for t in &tree.talents {
        let Some(e) = &t.effects else {
            assert!(t.sim_note.is_some(), "{} needs effects or a sim_note", t.id);
            continue;
        };
        for effect in &e.value {
            for rank in 1..=t.max_rank {
                let v = effect.amount(rank).unwrap().abs();
                // The exact wording each kind must show, so a percent stored as a fraction fails.
                let shown = match effect.kind {
                    AttackPowerPerIntellect => format!("{}%", n(v * 100.0)),
                    AttackPower => format!("by {}", n(v)),
                    CooldownSeconds if v >= 60.0 => format!("{} min", n(v / 60.0)),
                    CooldownSeconds => format!("{} sec", n(v)),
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
fn talent_crit_is_suppressed_like_gear_crit() {
    // Against +3, crit from gear and talents loses 1.8 first: Lethal Attacks 2 adds 0.2, 3 adds 1.2.
    let crit = |rank: u32| {
        let mut c = night_elf();
        c.agility = 100.0; // keeps total crit above 0 against +3
        c.talents = build(&[("hawk_eye", 3), ("lethal_attacks", rank)]);
        derive_stats(&data(), &c).unwrap().crit_percent
    };
    let base = 230.0 / 53.0 - 3.0;
    close(crit(2), base + 0.2);
    close(crit(3), base + 1.2);
}

#[test]
fn rapid_killing_shortens_rapid_fire() {
    let mut c = plain();
    c.rotation = vec!["rapid_fire".into()];
    c.fight.duration_seconds = 400.0;
    let casts = |c: &Character| simulate(&data(), c).unwrap().sources[1].casts;
    assert_eq!(casts(&c), 2.0); // 0 and 300 s
    let mut t = PATH.to_vec();
    t.push(("rapid_killing", 2));
    c.talents = build(&t);
    assert_eq!(casts(&c), 3.0); // 0, 180 and 360 s
}

#[test]
fn separate_damage_talents_multiply() {
    let mut c = plain();
    c.rotation = vec!["serpent_sting".into()];
    let run = |c: &Character| simulate(&data(), c).unwrap();
    let base = run(&c);
    let mut t = PATH.to_vec();
    t.extend([("improved_stings", 3), ("improved_tracking", 5)]);
    c.talents = build(&t);
    let more = run(&c);
    // Serpent Sting: 1.20 x 1.05 on top of Lone Wolf; Auto Shot only gets Improved Tracking.
    close(more.sources[1].damage / base.sources[1].damage, 1.20 * 1.05);
    close(more.sources[0].damage / base.sources[0].damage, 1.05);
}

#[test]
fn a_prerequisite_with_no_points_blocks() {
    let mut c = night_elf();
    let mut t = PATH.to_vec();
    t.extend([("efficiency", 5), ("mortal_shots", 1)]);
    c.talents = build(&t);
    assert_eq!(
        derive_stats(&data(), &c).unwrap_err(),
        "Mortal Shots needs Careful Aim first"
    );
}
