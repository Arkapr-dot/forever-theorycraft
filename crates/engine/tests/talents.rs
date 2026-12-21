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
    // 2*60 + 2*130 - 20, Trueshot Aura +90, Careful Aim 100% of 65 intellect.
    close(s.attack_power, 360.0 + 90.0 + 65.0);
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
    c.weapon_poisons = Default::default();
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
    // RAP 100 + Trueshot 90 (no intellect without a race). Crit 2x + 30% of the bonus.
    // Lone Wolf 15% and Weapon Specialization 5% multiply; Barrage does not touch Auto Shot.
    let shot = (100.0 + 190.0 / 14.0 * 3.0) * 1.15 * 1.05 * 2.3;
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

    // Efficiency 15%: Arcane Shot costs 160.65 instead of 189 (11% of 1720). Shots at 0 and
    // 4.5 s; the five-second rule blocks the regeneration ticks at 2 and 4 s.
    c.mp5 = 0.0;
    let at5 = |c: &Character| simulate(&data(), c).unwrap().mana[1].mana;
    assert_eq!(at5(&c), 4500.0 - 2.0 * 189.0);
    t.push(("efficiency", 5));
    c.talents = build(&t);
    close(at5(&c), 4500.0 - 2.0 * 160.65);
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
                if t.id == "trueshot_aura" {
                    // The talent tooltip shows aura rank 1 (15); the effect is the level-60 rank 5 (90).
                    continue;
                }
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
fn improved_tracking_needs_a_trackable_creature_type() {
    let mut c = plain();
    let mut t = PATH.to_vec();
    t.push(("improved_tracking", 5));
    c.talents = build(&t);
    let auto = |c: &Character| simulate(&data(), c).unwrap().sources[0].damage;
    c.fight.creature_type = Some("Dragonkin".into());
    let tracked = auto(&c);
    c.fight.creature_type = Some("Mechanical".into());
    let untracked = auto(&c);
    // 5% against a dragonkin, nothing against a mechanical; a boss with no type counts as trackable.
    close(tracked / untracked, 1.05);
    c.fight.creature_type = None;
    close(auto(&c), tracked);
    c.fight.creature_type = Some("humanoid".into());
    close(auto(&c), tracked);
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

/// Mana at 5 s and 10 s in the first fight, after every event up to then.

fn mana_at_5_and_10(c: &Character) -> (f64, f64) {
    let r = simulate(&data(), c).unwrap();
    let at = |s: f64| r.mana.iter().find(|p| p.time == s).unwrap().mana;
    (at(5.0), at(10.0))
}

/// No race, so spirit is the file's spirit: 70 gives 12.5 + 70/4 = 30 mana per 2 s tick.
fn regen_char(rotation: &str, talents: &[(&str, u32)]) -> Character {
    let mut c = plain();
    c.spirit = 70.0;
    c.mp5 = 0.0;
    c.rotation = vec![rotation.into()];
    c.talents = build(talents);
    c
}

#[test]
fn spirit_regen_pauses_for_five_seconds_after_spending_mana() {
    // Rapid Fire at 0 s costs 100: 4400. Ticks at 2 and 4 s fall within the
    // five-second rule and give nothing; 6, 8 and 10 s give 30 each.

    let c = regen_char("rapid_fire", &PATH);
    assert_eq!(mana_at_5_and_10(&c), (4400.0, 4490.0));
}

#[test]
fn below_50_spirit_regenerates_spirit_over_2_with_no_base_hand_calculated() {
    // Rapid Fire at 0 s costs 100: 4400, and the ticks at 6, 8 and 10 s give the tick each.
    // 20 spirit: 20 / 2 = 10 per tick. 49 spirit: 24.5. 50 spirit: 12.5 + 50 / 4 = 25, the
    // same as 50 / 2, so the rule is continuous there.
    for (spirit, tick) in [(20.0, 10.0), (49.0, 24.5), (50.0, 25.0)] {
        let mut c = regen_char("rapid_fire", &PATH);
        c.spirit = spirit;
        assert_eq!(mana_at_5_and_10(&c), (4400.0, 4400.0 + 3.0 * tick));
    }
}

#[test]
fn bestial_discipline_keeps_half_the_regen_while_casting() {
    // 20 Beast Mastery points open tier 4; none of them changes mana or damage here.
    let bm = [
        ("deadly_aspects", 5),
        ("endurance_training", 5),
        ("focused_fire", 2),
        ("improved_aspect_of_the_monkey", 3),
        ("improved_revive_pet", 2),
        ("pathfinding", 2),
        ("bestial_swiftness", 1),
        ("bestial_discipline", 2),
    ];
    // 4400, then 15 at 2 and 4 s (50% of 30), then 30 per tick, capped at 4500 by 10 s.
    assert_eq!(
        mana_at_5_and_10(&regen_char("rapid_fire", &bm)),
        (4430.0, 4500.0)
    );
}

#[test]
fn rapid_recuperation_starts_with_serpent_sting() {
    let mut t = PATH.to_vec();
    t.extend([
        ("careful_aim", 5),
        ("rapid_killing", 2),
        ("improved_arcane_shot", 2),
    ]);
    let without = regen_char("serpent_sting", &t);
    // Serpent Sting at 0 s costs 250: 4250. Without the talent: 0, 0, then 30 per tick.
    assert_eq!(mana_at_5_and_10(&without), (4250.0, 4340.0));
    t.push(("rapid_recuperation", 2));
    // With it: 15 at 2 and 4 s while casting, then 30.
    assert_eq!(
        mana_at_5_and_10(&regen_char("serpent_sting", &t)),
        (4280.0, 4370.0)
    );
}

#[test]
fn resourcefulness_starts_on_an_ability_crit() {
    let sv = [
        ("improved_tracking", 5),
        ("deflection", 5),
        ("survivalist", 5),
        ("savage_strikes", 2),
        ("surefooted", 3),
        ("resourcefulness", 2),
    ];
    let mut c = regen_char("arcane_shot", &sv);
    c.target_level_diff = 0;
    c.gear_hit_percent = 5.0;
    c.gear_crit_percent = 100.0; // every Arcane Shot crits; rank 2 always triggers
    // Arcane Shot at 0 s costs 189 (11% of 1720): 4311, then 15 at 2 and 4 s while casting.
    assert_eq!(mana_at_5_and_10(&c).0, 4341.0);
    c.talents = build(&sv[..5]);
    assert_eq!(mana_at_5_and_10(&c).0, 4311.0);
}

#[test]
fn mana_for_a_cast_is_spent_when_it_finishes() {
    // Aimed Shot: 2 s cast from 0 s, 310 mana taken at 2 s. The five-second
    // rule then blocks the ticks at 2, 4 and 6 s; 8 and 10 s give 30 each.
    let c = regen_char("aimed_shot", &PATH);
    let r = simulate(&data(), &c).unwrap();
    let at = |s: f64| r.mana.iter().find(|p| p.time == s).unwrap().mana;
    assert_eq!(at(0.0), 4500.0);
    assert_eq!(at(5.0), 4190.0);
    // The next Aimed Shot starts at 6 s (cooldown) and finishes at 8 s. The cast
    // finishes before the 8 s tick at the same moment, so that tick is blocked too:
    // 4190 - 310 = 3880.
    assert_eq!(at(10.0), 3880.0);
}

#[test]
fn mp5_keeps_ticking_during_the_five_second_rule() {
    // 25 mp5 gives 10 mana per 2 s tick, even right after spending mana.
    let mut c = regen_char("rapid_fire", &PATH);
    c.mp5 = 25.0;
    // 4400 at 0 s, +10 at 2 and 4 s; then +40 (30 + 10) at 6, 8 and 10 s, capped at 4500.
    assert_eq!(mana_at_5_and_10(&c), (4420.0, 4500.0));
}

#[test]
fn regen_while_casting_is_capped_at_100_percent() {
    // Bestial Discipline 50% + Rapid Recuperation 50% = 100%: Serpent Sting's
    // five-second rule costs nothing. 4250 at 0 s, then 30 per tick.
    let t = [
        ("hawk_eye", 3),
        ("improved_concussive_shot", 5),
        ("lethal_attacks", 2),
        ("careful_aim", 5),
        ("rapid_killing", 2),
        ("improved_arcane_shot", 3),
        ("rapid_recuperation", 2),
        ("deadly_aspects", 5),
        ("endurance_training", 5),
        ("focused_fire", 2),
        ("improved_aspect_of_the_monkey", 3),
        ("improved_revive_pet", 2),
        ("pathfinding", 2),
        ("bestial_swiftness", 1),
        ("bestial_discipline", 2),
    ];
    assert_eq!(
        mana_at_5_and_10(&regen_char("serpent_sting", &t)),
        (4310.0, 4400.0)
    );
}

/// 31 Marksmanship points that reach Sniper Shot; only Ranged Weapon
/// Specialization changes its damage.
const TO_SNIPER: [(&str, u32); 12] = [
    ("hawk_eye", 3),
    ("improved_concussive_shot", 5),
    ("improved_stings", 3),
    ("efficiency", 1),
    ("rapid_killing", 2),
    ("improved_arcane_shot", 5),
    ("trueshot_aura", 1),
    ("rapid_recuperation", 2),
    ("scatter_shot", 1),
    ("barrage", 3),
    ("ranged_weapon_specialization", 5),
    ("sniper_shot", 1),
];

#[test]
fn sniper_shot_needs_its_talent() {
    let mut c = plain();
    c.rotation = vec!["sniper_shot".into()];
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(r.sources.len(), 1, "skipped without the talent");
    c.talents = build(&TO_SNIPER);
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(r.sources[1].name, "sniper_shot");
    // 15 s cooldown in 29 s: casts at 0 and 15 s.
    assert_eq!(r.sources[1].casts, 2.0);
}

#[test]
fn sniper_shot_rank_follows_level_hand_calculated() {
    let mut c = plain();
    c.target_level_diff = 0;
    c.gear_hit_percent = 5.0; // no misses against an equal-level target
    c.gear_crit_percent = -50.0; // no crits
    c.rotation = vec!["sniper_shot".into()];
    c.talents = build(&TO_SNIPER);
    for (level, bonus) in [
        (47, 320.0),
        (48, 450.0),
        (57, 450.0),
        (58, 590.0),
        (60, 590.0),
    ] {
        c.level = level;
        c.agility = 0.0;
        let s = derive_stats(&data(), &c).unwrap();
        let r = simulate(&data(), &c).unwrap();
        // Weapon 100, attack power at the normalized 2.8 s, the rank's bonus;
        // Ranged Weapon Specialization 5%; no armor.
        let shot = (100.0 + s.attack_power / 14.0 * 2.8 + bonus) * 1.05;
        close(r.sources[1].damage, 2.0 * shot);
    }
}

#[test]
fn apm_counts_rotation_abilities_hand_calculated() {
    let mut c = plain();
    c.rotation = vec!["arcane_shot".into()];
    let r = simulate(&data(), &c).unwrap();
    // 5 Arcane Shots (0, 6, ..., 24 s) in 29 s; Auto Shot is not an action.
    close(r.apm, 5.0 / (29.0 / 60.0));
}

#[test]
fn mortal_shots_raises_serpent_sting_tick_crits_hand_calculated() {
    // combat-log-hyjal: Serpent Sting ticks crit for 2.3x, as Mortal Shots 5/5 gives (2 + 30% of the bonus).
    let mut c = plain();
    c.target_level_diff = 0;
    c.gear_hit_percent = 5.0;
    c.gear_crit_percent = 100.0; // every tick crits
    c.rotation = vec!["serpent_sting".into()];
    c.talents = build(&PATH);
    let base = simulate(&data(), &c).unwrap().sources[1].damage;
    let mut t = PATH.to_vec();
    t.extend([("careful_aim", 5), ("mortal_shots", 5)]);
    c.talents = build(&t);
    let more = simulate(&data(), &c).unwrap().sources[1].damage;
    close(more / base, 2.3 / 2.0);
}

#[test]
fn deadly_aspects_haste_proc_on_auto_shot_hand_calculated() {
    let mut c = plain();
    c.target_level_diff = 0;
    c.gear_hit_percent = 5.0; // no misses against an equal-level target
    let shots = |c: &Character| simulate(&data(), c).unwrap().sources[0].casts;
    // A 3 s weapon, a 29 s fight: shots at 0, 3, ... 27 s.
    assert_eq!(shots(&c), 10.0);
    // A certain 100% haste proc lasting 12 s, refreshed by every shot: the shot at 0 s is
    // followed 3 s later (the proc starts after it), then every 1.5 s: 0, 3, 4.5, ... 28.5 s.
    let mut p: forever_engine::OnHitProc = serde_json::from_str(
        r#"{"name":"deadly_aspects","chance_percent":100,"haste_percent":100,"duration":12,
            "auto_shot":true,"status":"sourced","source":"test"}"#,
    )
    .unwrap();
    c.procs = vec![p.clone()];
    assert_eq!(shots(&c), 19.0);
    // A proc that is not Auto Shot's does nothing for a hunter.
    p.auto_shot = false;
    c.procs = vec![p];
    assert_eq!(shots(&c), 10.0);
}

#[test]
fn aspect_of_the_hawk_gives_attack_power_and_deadly_aspects_chance() {
    let db = forever_engine::BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let mut c = plain();
    c.talents.clear();
    c.buffs = vec!["aspect_of_the_hawk".into()];
    // No Deadly Aspects: only the 120 ranged attack power.
    let (g, _) = forever_engine::apply_buffs(&data(), &c, &db).unwrap();
    close(g.gear_attack_power, 120.0);
    assert!(g.procs.is_empty());
    // Rank 5: 2% per rank is a 10% chance per Auto Shot.
    c.talents = build(&[("deadly_aspects", 5)]);
    let (g, _) = forever_engine::apply_buffs(&data(), &c, &db).unwrap();
    close(g.procs[0].chance_percent, 10.0);
    close(g.procs[0].haste_percent, 30.0);
    close(g.procs[0].duration, 12.0);
}

/// Fixed-seed golden: the example build with Aspect of the Hawk and Deadly Aspects 5 in
/// place of Improved Arcane Shot 5.
#[test]
fn aspect_of_the_hawk_with_deadly_aspects_golden() {
    let db = forever_engine::BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let mut c = night_elf();
    c.talents.remove("improved_arcane_shot");
    c.talents.insert("deadly_aspects".into(), 5);
    c.buffs = vec!["aspect_of_the_hawk".into()];
    let (g, _) = forever_engine::apply_buffs(&data(), &c, &db).unwrap();
    let a = simulate(&data(), &g).unwrap();
    assert_eq!(a.dps_mean, simulate(&data(), &g).unwrap().dps_mean);
    assert!(
        (a.dps_mean - 135.93179959225512).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

#[test]
fn a_mana_potion_waits_until_its_whole_amount_fits_hand_calculated() {
    let mut c = plain();
    c.mana = 2400.0;
    c.mp5 = 0.0;
    c.spirit = 10.0; // 12.5 + 10 / 4 = 15 mana a tick (the below-50 rule switched off)
    c.talents.clear();
    c.fight.duration_seconds = 61.0;
    c.rotation = vec!["major_mana_potion".into(), "arcane_shot".into()];
    let mut d = data();
    d.values.get_mut("spirit_regen_low_below").unwrap().value = 0.0;
    let r = simulate(&d, &c).unwrap();
    // Arcane Shot costs 189 every 6 s (0, 6, ... 60 s) and the tick right before each cast
    // from 6 s on gives 15 back (the five-second rule is over): after the k-th cast
    // 2400 - 189 k + 15 (k - 1) is 645 at 54 s and 471 at 60 s. The 1800 mana (the middle
    // of 1350 to 2250) fits only from 600 down, so the potion comes at 60 s: 2271.
    let mana_at = |s: f64| r.mana.iter().find(|p| p.time == s).unwrap().mana;
    close(mana_at(55.0), 645.0);
    close(mana_at(60.0), 2271.0);
    let potion = r
        .sources
        .iter()
        .find(|s| s.name == "major_mana_potion")
        .unwrap();
    assert_eq!(potion.casts, 1.0);
}

/// Fixed-seed golden: the example build on a small mana pool with a potion and a rune.
#[test]
fn mana_potion_and_rune_golden() {
    let mut c = night_elf();
    c.mana = 3000.0;
    c.rotation.splice(
        0..0,
        ["major_mana_potion".to_string(), "demonic_rune".to_string()],
    );
    let a = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, simulate(&data(), &c).unwrap().dps_mean);
    let used = |n: &str| a.sources.iter().find(|s| s.name == n).unwrap().casts;
    assert!(used("major_mana_potion") > 0.0 && used("demonic_rune") > 0.0);
    assert!(
        (a.dps_mean - 190.83115122119415).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}
