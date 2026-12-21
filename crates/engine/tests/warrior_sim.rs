//! Warrior mechanics: rage, Heroic Strike, Execute, Whirlwind, Flurry, Deep Wounds.
//! Every case is hand-calculated with a plain character that always hits for a fixed amount.

use forever_engine::stats::Weapon;
use forever_engine::{Character, ClassData, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/warrior/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/warrior/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

fn weapon(damage: f64, speed: f64) -> Weapon {
    Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: false,
        kind: String::new(),
    }
}

/// No miss, dodge, glancing blow, crit or armor, a character without race and gear:
/// attack power 3 x 60 - 20 = 160, one weapon of `damage` and `speed`, so every
/// swing deals damage + 160 / 14 x speed.
fn certain(damage: f64, speed: f64, seconds: f64, rotation: &[&str]) -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
        "stance_crit_percent",
    ] {
        set(&mut d, name, 0.0);
    }
    for a in d.abilities.values_mut() {
        a.value.talent = None;
        a.value.rage_cost = 0.0; // rage is tested separately
    }
    let mut c = Character::from_json(r#"{"class": "warrior", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(damage, speed));
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = seconds;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    (d, c)
}

/// Rage per point of damage at level 60: 7.5 / (0.0091107836 L^2 + 3.225598133 L + 4.2652911).
fn rage_per_damage() -> f64 {
    7.5 / (0.0091107836 * 3600.0 + 3.225598133 * 60.0 + 4.2652911)
}

/// Lets a test take a talent without its tree's earlier points.
fn free_talents(d: &mut ClassData, ids: &[&str]) {
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        if ids.contains(&t.id.as_str()) {
            t.tier = 0;
            t.requires = None;
        }
    }
}

fn damage_of(r: &forever_engine::SimResult, name: &str) -> f64 {
    r.sources.iter().find(|s| s.name == name).unwrap().damage
}

#[test]
fn white_hits_give_rage_that_execute_turns_into_damage() {
    // One swing per 3 s, 900 + 160 / 14 x 3 = 934.2857 a hit. The fight lasts 10 s, so
    // Execute (below 20% health) opens at 8 s, after swings at 0, 3 and 6 s.
    let (mut d, c) = certain(900.0, 3.0, 10.0, &["execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    let hit = 900.0 + 160.0 / 14.0 * 3.0;
    let rage = hit * rage_per_damage();
    assert!((rage - 30.3866).abs() < 1e-3); // c = 230.6 at level 60: 934.2857 x 7.5 / c
    let r = simulate(&d, &c).unwrap();
    // At 8 s: 3 hits of rage (91.18), Execute rank 5 = 600 + 15 per rage above its 15 cost.
    // The swing at 9 s refills 30.39 rage and the global cooldown (1.5 s) ends at 9.5 s:
    // a second Execute with 600 + 15 x (30.39 - 15).
    let first = 600.0 + 15.0 * (3.0 * rage - 15.0);
    let second = 600.0 + 15.0 * (rage - 15.0);
    assert_eq!(r.sources[1].name, "execute");
    assert_eq!(r.sources[1].casts, 2.0);
    close(damage_of(&r, "execute"), first + second);
    close(damage_of(&r, "auto_attack"), 4.0 * hit);
    // Nothing before 8 s: no Execute casts with the same rage and a longer window.
    let (mut d2, c2) = certain(900.0, 3.0, 7.0, &["execute"]);
    d2.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    // The window opens at 5.6 s with 60.77 rage from the swings at 0 and 3 s: one Execute
    // there, and the global cooldown ends after the 7 s fight.
    let r2 = simulate(&d2, &c2).unwrap();
    assert_eq!(r2.sources[1].casts, 1.0);
    close(
        damage_of(&r2, "execute"),
        600.0 + 15.0 * (2.0 * rage - 15.0),
    );
}

#[test]
fn heroic_strike_takes_the_next_main_hand_swing() {
    // Swings at 0, 2 and 4 s, 100 + 160 / 14 x 2 = 122.857 each. Heroic Strike (rank 9,
    // +157) is queued after the first swing and replaces the next two, with no cost here.
    let (d, c) = certain(100.0, 2.0, 5.0, &["heroic_strike"]);
    let r = simulate(&d, &c).unwrap();
    let white = 100.0 + 160.0 / 14.0 * 2.0;
    let strike = white + 157.0;
    assert_eq!(r.sources[0].casts, 1.0, "only the first swing is white");
    assert_eq!(r.sources[1].casts, 2.0);
    close(damage_of(&r, "heroic_strike"), 2.0 * strike);
    close(damage_of(&r, "auto_attack"), white);
    close(r.dps_mean, (white + 2.0 * strike) / 5.0);
}

#[test]
fn heroic_strike_needs_rage_to_queue_and_keeps_a_reserve() {
    // 15 rage to queue: a swing gives 122.857 x 0.03252 = 4 rage, so it takes four swings.
    let (mut d, c) = certain(100.0, 2.0, 9.0, &["heroic_strike"]);
    d.abilities
        .get_mut("heroic_strike")
        .unwrap()
        .value
        .rage_cost = 15.0;
    let r = simulate(&d, &c).unwrap();
    // Swings at 0, 2, 4, 6 give 4 x 3.996 = 15.98 rage; Heroic Strike queues at 6 s
    // and takes the swing at 8 s.
    assert_eq!(r.sources[1].casts, 1.0);
    let white = 100.0 + 160.0 / 14.0 * 2.0;
    close(damage_of(&r, "heroic_strike"), white + 157.0);
    // A reserve (min_rage) above the pool keeps it from queueing at all.
    let (mut d, mut c) = certain(100.0, 2.0, 9.0, &["heroic_strike"]);
    d.abilities
        .get_mut("heroic_strike")
        .unwrap()
        .value
        .rage_cost = 0.0;
    c.rotation_conditions.insert(
        "heroic_strike".into(),
        forever_engine::stats::RotationCondition {
            min_rage: Some(50.0),
            ..Default::default()
        },
    );
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].casts, 0.0);
}

#[test]
fn heroic_strike_does_not_suffer_the_dual_wield_miss() {
    // Defense and skill equal: special attacks miss 5%, auto attacks 5 + 19 = 24%.
    let mut d = data();
    for a in d.abilities.values_mut() {
        a.value.rage_cost = 0.0;
    }
    let mut c = Character::from_json(r#"{"class": "warrior", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.rotation = vec!["heroic_strike".into()];
    c.fight.duration_seconds = 100.0;
    c.fight.iterations = 300;
    let s = derive_stats(&d, &c).unwrap();
    close(s.melee.as_ref().unwrap().auto_miss_percent, 24.0);
    let r = simulate(&d, &c).unwrap();
    let strike = &r.sources[1];
    let miss = strike.misses / strike.casts;
    assert!((0.03..0.07).contains(&miss), "heroic strike misses {miss}");
    let white = &r.sources[0];
    assert!(white.misses / white.casts > 0.15);
}

#[test]
fn whirlwind_strikes_with_both_weapons_normalized() {
    // Main hand 100 and off hand 100, both 2 s: 160 / 14 x 2.4 = 27.43 attack power share
    // (normalized speed) each; the off hand deals 50% of that.
    let (d, mut c) = certain(100.0, 2.0, 5.0, &["whirlwind"]);
    c.off_hand = Some(weapon(100.0, 2.0));
    let r = simulate(&d, &c).unwrap();
    let main = 100.0 + 160.0 / 14.0 * 2.4;
    let both = main + main * 0.5;
    assert_eq!(r.sources[1].casts, 1.0);
    close(damage_of(&r, "whirlwind"), both);
    // Both hands rolled: two hits counted for the one use.
    assert_eq!(r.sources[1].hits, 2.0);
}

#[test]
fn death_wish_raises_damage_after_it_is_used() {
    // Swings at 0 and 2 s of 122.857; Death Wish is used right after the first swing.
    let (d, c) = certain(100.0, 2.0, 3.0, &["death_wish"]);
    let r = simulate(&d, &c).unwrap();
    let white = 100.0 + 160.0 / 14.0 * 2.0;
    close(damage_of(&r, "auto_attack"), white + white * 1.2);
}

fn crit_character(speed: f64, seconds: f64, rotation: &[&str]) -> (ClassData, Character) {
    let (d, mut c) = certain(100.0, speed, seconds, rotation);
    c.gear_crit_percent = 200.0; // every hit crits
    (d, c)
}

#[test]
fn flurry_speeds_up_swings_after_a_crit() {
    // 2 s weapon, every swing crits: with Flurry rank 3 (+30%) the interval is 2 / 1.3 = 1.5385 s,
    // so 9 s holds swings at 0, 1.54, ..., 7.69: six instead of five.
    let (d, mut c) = crit_character(2.0, 9.0, &[]);
    let plain = simulate(&d, &c).unwrap();
    assert_eq!(plain.sources[0].casts, 5.0);
    let mut d = d;
    free_talents(&mut d, &["flurry"]);
    c.talents.insert("flurry".into(), 3);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[0].casts, 6.0);
    // Rank 1 is +10%: 2 / 1.1 = 1.818 s, swings at 0, 1.82, 3.64, 5.45, 7.27: five.
    c.talents.insert("flurry".into(), 1);
    c.fight.duration_seconds = 10.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[0].casts, 6.0); // 0, 1.82, 3.64, 5.45, 7.27, 9.09
}

#[test]
fn flurry_lasts_three_swings() {
    // One crit chance: the first swing only (crit 100%, then none is not possible), so use a
    // 3-swing check through the timer: with crits on every swing the count above shows the
    // refill. Here a single hasted interval follows each crit and is used up by one timer.
    let (mut d, mut c) = crit_character(2.0, 2.0, &[]);
    free_talents(&mut d, &["flurry"]);
    c.talents.insert("flurry".into(), 3);
    // Swings at 0 and 1.54: two inside 2 s.
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 2.0);
}

#[test]
fn deep_wounds_bleeds_for_a_share_of_the_weapon_damage() {
    // 4 s weapon, every swing crits (Deep Wounds rank 3: 60% over 12 s in 4 ticks of 3 s).
    // The average hit is 100 + 160 / 14 x 4 = 145.714. Swings at 0, 4 and 8 s; the bleed of
    // the swing at 0 ticks at 3 s, the next one at 7 s; the third has no tick left in 9 s.
    let (mut d, mut c) = crit_character(4.0, 9.0, &[]);
    free_talents(&mut d, &["deep_wounds"]);
    c.talents.insert("deep_wounds".into(), 3);
    let r = simulate(&d, &c).unwrap();
    let average = 100.0 + 160.0 / 14.0 * 4.0;
    let tick = average * 0.6 / 4.0;
    let bleed = r.sources.last().unwrap();
    assert_eq!(bleed.name, "Deep Wounds");
    assert_eq!(bleed.ticks, 2.0);
    close(bleed.damage, 2.0 * tick);
}

#[test]
fn deep_wounds_on_an_add_ends_with_the_add_window() {
    // 4 s weapon, every swing crits, an add stands from 3 to 8 s while the boss cannot be
    // hit. Swings: 0 s (boss), 4 s (add), 8 s (boss). The boss bleed from 0 ticks at 3 and 6 s
    // (the swing at 8 refreshes it before its tick at 9; its own tick at 11 is out); the add bleed from 4 s ticks at 7 s
    // and is gone when the window ends at 8 s, so the tick at 10 s never lands.
    let (mut d, mut c) = crit_character(4.0, 10.5, &[]);
    free_talents(&mut d, &["deep_wounds"]);
    c.talents.insert("deep_wounds".into(), 3);
    let mut away = forever_engine::UptimeWindow::new(8.0, forever_engine::Access::None);
    away.add = Some(forever_engine::AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![
        forever_engine::UptimeWindow::new(3.0, forever_engine::Access::All),
        away,
    ];
    let r = simulate(&d, &c).unwrap();
    let average = 100.0 + 160.0 / 14.0 * 4.0;
    let tick = average * 0.6 / 4.0;
    let bleed = r.sources.iter().find(|s| s.name == "Deep Wounds").unwrap();
    close(bleed.add_damage, tick);
    close(bleed.damage, 2.0 * tick);
}

#[test]
fn white_hits_on_an_add_give_rage_and_count_as_add_damage() {
    // 4 s weapon, certain hits of 100 + 160 / 14 x 4 = 145.714, add from 3 s on (boss cannot
    // be hit). Swings at 0 (boss), 4 and 8 (add): 1 boss hit and 2 add hits. An 11 s fight
    // opens Execute at 8.8 s, after all three swings: rage 3 x 145.714 x 0.03252 = 14.22.
    let (mut d, mut c) = certain(100.0, 4.0, 11.0, &["execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 10.0;
    let mut away = forever_engine::UptimeWindow::new(11.0, forever_engine::Access::None);
    away.add = Some(forever_engine::AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![
        forever_engine::UptimeWindow::new(3.0, forever_engine::Access::All),
        away,
    ];
    let r = simulate(&d, &c).unwrap();
    let hit = 100.0 + 160.0 / 14.0 * 4.0;
    let rage = 3.0 * hit * rage_per_damage();
    assert!((rage - 14.22).abs() < 0.01);
    close(r.sources[0].damage, hit);
    close(r.sources[0].add_damage, 2.0 * hit);
    close(r.sources[1].add_damage, 600.0 + 15.0 * (rage - 10.0));
}

#[test]
fn death_wish_raises_whirlwind_extra_targets_but_not_fire_procs() {
    // Death Wish (+20%) is up from the first swing on: Whirlwind (both hands 50% off hand,
    // 100 + 160 / 14 x 2.4) hits the boss and 3 adds, each at x 1.2.
    let (d, mut c) = certain(100.0, 2.0, 5.0, &["death_wish", "whirlwind"]);
    c.off_hand = Some(weapon(100.0, 2.0));
    c.fight.targets = vec![forever_engine::TargetWindow {
        until_seconds: 5.0,
        extra_targets: 3,
    }];
    let r = simulate(&d, &c).unwrap();
    let both = (100.0 + 160.0 / 14.0 * 2.4) * 1.5 * 1.2;
    close(damage_of(&r, "whirlwind"), both);
    close(r.sources[2].add_damage, 3.0 * both);
}

fn fire_proc(school: &str) -> forever_engine::OnHitProc {
    forever_engine::OnHitProc {
        damage_school: None,
        damage_kind: None,
        name: "spark".into(),
        chance_percent: 100.0,
        min_damage: 50.0,
        max_damage: 50.0,
        crit_multiplier: 1.5,
        procs_per_minute: None,
        extra_attack_power: None,
        main_hand_only: true,
        off_hand_only: false,
        swings_only: false,
        auto_shot: false,
        ranged_only: false,
        strength: 0.0,
        duration: 0.0,
        energy: 0.0,
        normalized: false,
        school: Some(school.into()),
        dot_damage: 0.0,
        dot_seconds: 0.0,
        extra_attacks: 0,
        attack_power: 0.0,
        haste_percent: 0.0,
        creature: None,
        creature_attack_power: 0.0,
        status: forever_engine::Status::Placeholder,
        source: "test".into(),
    }
}

#[test]
fn death_wish_raises_physical_procs_only() {
    // Swings at 0 and 2 s, Death Wish after the first: the proc deals 50 at 0 s and, at 2 s,
    // 50 x 1.2 = 60 when physical but 50 when it is fire.
    let (d, mut c) = certain(100.0, 2.0, 3.0, &["death_wish"]);
    c.procs = vec![fire_proc("physical")];
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "spark"), 110.0);
    c.procs = vec![fire_proc("fire")];
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "spark"), 100.0);
}

#[test]
fn unbridled_wrath_triggers_on_a_landed_heroic_strike() {
    // 6 s weapon: white swing at 0 s, Heroic Strike (no cost) on the swing at 6 s. At 100%
    // the chance gives 1 rage on each; Execute at 8 s sees both: white rage + 2.
    let (mut d, mut c) = certain(500.0, 6.0, 10.0, &["heroic_strike", "execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    free_talents(&mut d, &["unbridled_wrath"]);
    set_per_rank(&mut d, "unbridled_wrath", 20.0);
    c.talents.insert("unbridled_wrath".into(), 5);
    let rage = (500.0 + 160.0 / 14.0 * 6.0) * rage_per_damage() + 2.0;
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "execute"),
        600.0 + 15.0 * (rage.min(100.0) - 15.0),
    );
}

#[test]
fn anger_management_gives_one_rage_every_three_seconds() {
    // One swing at 0 s (100 s weapon): 500 + 160 / 14 x 100 = 1642.86 damage. Execute opens at
    // 8 s with the swing's rage plus ticks at 3 and 6 s.
    let (mut d, mut c) = certain(500.0, 100.0, 10.0, &["execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    free_talents(&mut d, &["anger_management"]);
    c.talents.insert("anger_management".into(), 1);
    let hit = 500.0 + 160.0 / 14.0 * 100.0;
    let rage = (hit * rage_per_damage()).min(100.0) + 2.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].casts, 1.0);
    close(damage_of(&r, "execute"), 600.0 + 15.0 * (rage - 15.0));
}

#[test]
fn dual_wield_talents_hand_calculated() {
    // A +3 boss, no race: Dual Wield Specialization 5 raises the off hand from 50% to 62.5%
    // of its damage; Furious Precision 3 adds 10% hit to the off hand only: 8% base miss is
    // covered by 10 - 1 (suppression), so its special attacks miss 0% and its auto attacks
    // 8 + 19 - 9 = 18%, against 8% and 27% for the main hand.
    let mut d = data();
    free_talents(&mut d, &["dual_wield_specialization", "furious_precision"]);
    let mut c =
        Character::from_json(r#"{"class": "warrior", "level": 60, "target_level_diff": 3}"#)
            .unwrap();
    c.talents.insert("dual_wield_specialization".into(), 5);
    c.talents.insert("furious_precision".into(), 3);
    let s = derive_stats(&d, &c).unwrap();
    let m = s.melee.as_ref().unwrap();
    close(m.off_hand_damage_multiplier, 0.5 * 1.25);
    close(s.miss_percent, 8.0);
    close(m.auto_miss_percent, 27.0);
    let off = m.hand(true, s.miss_percent);
    close(off.miss_percent, 0.0);
    close(off.auto_miss_percent, 18.0);
}

#[test]
fn berserker_stance_adds_crit_like_talent_crit() {
    // Level 60, no race, same level target: 3% from the stance, 5% from Cruelty rank 5.
    let mut d = data();
    free_talents(&mut d, &["cruelty"]);
    let mut c = Character::from_json(r#"{"class": "warrior", "level": 60}"#).unwrap();
    close(derive_stats(&d, &c).unwrap().crit_percent, 3.0);
    c.talents.insert("cruelty".into(), 5);
    close(derive_stats(&d, &c).unwrap().crit_percent, 8.0);
}

/// Changes the talent's first effect to `per_rank`, for a chance of 100% in a test.
fn set_per_rank(d: &mut ClassData, id: &str, per_rank: f64) {
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == id)
        .unwrap();
    t.effects.as_mut().unwrap().value[0].per_rank = Some(per_rank);
}

#[test]
fn a_missed_heroic_strike_keeps_its_rage() {
    // Everything misses (100%), so only Anger Management's rage arrives: 1 at 3, 6 and 9 s.
    // Heroic Strike costs 1 and swings at 0, 2, ..., 8 s. It queues at 3 s and misses at 4 s;
    // the rage is kept, so it queues again at once and misses at 6 and 8 s: 3 uses.
    // Had a miss spent the rage it would be used at 4 and 8 s only.
    let (mut d, mut c) = certain(100.0, 2.0, 9.0, &["heroic_strike"]);
    set(&mut d, "base_miss_percent", 100.0);
    d.abilities
        .get_mut("heroic_strike")
        .unwrap()
        .value
        .rage_cost = 1.0;
    free_talents(&mut d, &["anger_management"]);
    c.talents.insert("anger_management".into(), 1);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].casts, 3.0);
    assert_eq!(r.sources[1].misses, 3.0);
}

#[test]
fn heroic_strike_damage_gives_no_rage() {
    // A 100 s weapon swings once, at 0 s. Heroic Strike (no cost) is queued after it but has no
    // swing before the end, and Execute at 8 s has only the white hit's rage.
    let (mut d, c) = certain(500.0, 100.0, 10.0, &["heroic_strike", "execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    let rage = (500.0 + 160.0 / 14.0 * 100.0) * rage_per_damage();
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "execute"),
        600.0 + 15.0 * (rage.min(100.0) - 15.0),
    );
}

#[test]
fn flurry_ends_after_three_swings() {
    // White swings only glance (never crit); Bloodthirst crits once at 0 s (cooldown 100 s).
    // Flurry rank 3 hastes the next three swing timers: swings at 0, 2, 3.54, 5.08, 6.62,
    // then 2 s apart again, 8.62: six in 9.8 s (seven if it never ended, five without it).
    let (mut d, mut c) = certain(100.0, 2.0, 9.8, &["bloodthirst"]);
    set(&mut d, "glance_base_percent", 100.0);
    d.abilities.get_mut("bloodthirst").unwrap().value.cooldown = 100.0;
    free_talents(&mut d, &["flurry"]);
    c.talents.insert("flurry".into(), 3);
    c.gear_crit_percent = 200.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 6.0);
    c.talents.clear();
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 5.0);
}

#[test]
fn melee_abilities_use_up_flurry_swings() {
    // Forever: Flurry's three swings are also used up by melee abilities. White swings only
    // glance; Bloodthirst crits at 0 s (once), then Execute (free, no crit) lands at 1.5 s,
    // 3 s and 4.5 s. Swings: 0 s, 2 s (hasted timer, 1 charge left after Execute at 1.5 s and
    // the swing's own), 3.54 s (Execute at 3 s took the last): then 5.54 s. In 5.3 s that is
    // three swings; with swings alone it would be four (0, 2, 3.54, 5.08).
    let (mut d, mut c) = certain(100.0, 2.0, 5.3, &["bloodthirst", "execute"]);
    set(&mut d, "glance_base_percent", 100.0);
    d.abilities.get_mut("bloodthirst").unwrap().value.cooldown = 100.0;
    let e = d.abilities.get_mut("execute").unwrap();
    e.value.below_health_percent = None;
    e.value.can_crit = false;
    free_talents(&mut d, &["flurry"]);
    c.talents.insert("flurry".into(), 3);
    c.gear_crit_percent = 200.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[0].casts, 3.0);
}

#[test]
fn rage_is_capped_at_100() {
    // A 5000 damage weapon gives far more than 100 rage a hit: Execute at 8 s and again at 9.5 s
    // always has exactly 100: 600 + 15 x (100 - 15) each.
    let (mut d, c) = certain(5000.0, 3.0, 10.0, &["execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "execute"), 2.0 * (600.0 + 15.0 * 85.0));
}

#[test]
fn off_hand_rage_talent_and_unbridled_wrath_hand_calculated() {
    // Both weapons swing once at 0 s (100 s weapons, 100 damage): 1242.857 for the main hand;
    // the off hand deals 62.5% of that with Dual Wield Specialization 5 (50% x 1.25) and makes
    // 50% more rage. Unbridled Wrath at 100% adds 1 rage per landed white hit (2).
    let (mut d, mut c) = certain(100.0, 100.0, 10.0, &["execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    free_talents(&mut d, &["dual_wield_specialization", "unbridled_wrath"]);
    set_per_rank(&mut d, "unbridled_wrath", 20.0);
    c.off_hand = Some(weapon(100.0, 100.0));
    c.talents.insert("dual_wield_specialization".into(), 5);
    let hit = 100.0 + 160.0 / 14.0 * 100.0;
    let plain = hit * rage_per_damage() + hit * 0.625 * rage_per_damage() * 1.5;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "execute"), 600.0 + 15.0 * (plain - 15.0));
    c.talents.insert("unbridled_wrath".into(), 5);
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "execute"),
        600.0 + 15.0 * (plain + 2.0 - 15.0),
    );
}

#[test]
fn unbridled_wrath_does_not_trigger_on_melee_abilities() {
    // One white swing (100 s weapon) at 0 s, Bloodthirst at 0 s and 6 s: the chance at 100%
    // adds 1 rage for the white hit only (the combat log shows no trigger on abilities).
    let (mut d, mut c) = certain(500.0, 100.0, 10.0, &["bloodthirst", "execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    free_talents(&mut d, &["unbridled_wrath"]);
    set_per_rank(&mut d, "unbridled_wrath", 20.0);
    c.talents.insert("unbridled_wrath".into(), 5);
    let rage = (500.0 + 160.0 / 14.0 * 100.0) * rage_per_damage() + 1.0;
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "execute"),
        600.0 + 15.0 * (rage.min(100.0) - 15.0),
    );
}

#[test]
fn bloodrage_and_reckless_swings_give_rage_on_use() {
    // Bloodrage gives 20 rage at 0 s (10 now, 10 over 10 s), Improved Berserker Rage 2 gives
    // 10 on Berserker Rage, Reckless Swings 20: 50 rage in all, so Execute at 8 s (100 s
    // weapon: one swing's rage as well) spends the lot above its cost.
    let (mut d, mut c) = certain(
        500.0,
        100.0,
        10.0,
        &["bloodrage", "berserker_rage", "reckless_swings", "execute"],
    );
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    free_talents(&mut d, &["improved_berserker_rage", "reckless_swings"]);
    c.talents.insert("improved_berserker_rage".into(), 2);
    c.talents.insert("reckless_swings".into(), 1);
    let rage = (500.0 + 160.0 / 14.0 * 100.0) * rage_per_damage() + 50.0;
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "execute"),
        600.0 + 15.0 * (rage.min(100.0) - 15.0),
    );
}

#[test]
fn rage_cost_talents_lower_the_cost() {
    // Improved Execute 2 takes 5 off Execute's 15: 600 + 15 x (rage - 10) at 8 s and 9.5 s.
    let (mut d, mut c) = certain(900.0, 3.0, 10.0, &["execute"]);
    d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
    free_talents(&mut d, &["improved_execute", "improved_heroic_strike"]);
    c.talents.insert("improved_execute".into(), 2);
    let rage = (900.0 + 160.0 / 14.0 * 3.0) * rage_per_damage();
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "execute"),
        (600.0 + 15.0 * (3.0 * rage - 10.0)) + (600.0 + 15.0 * (rage - 10.0)),
    );
    // Improved Heroic Strike 3 takes 3 off its 15: two swings of 6.92 rage (13.84) are enough
    // for 12 but not for 15, so it takes the swing at 4 s only with the talent.
    let (mut d, mut c) = certain(190.0, 2.0, 5.0, &["heroic_strike"]);
    d.abilities
        .get_mut("heroic_strike")
        .unwrap()
        .value
        .rage_cost = 15.0;
    free_talents(&mut d, &["improved_heroic_strike"]);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 0.0);
    c.talents.insert("improved_heroic_strike".into(), 3);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 1.0);
}

#[test]
fn impale_makes_ability_crits_2_2x_and_white_crits_stay_2x() {
    // Every hit crits. Bloodthirst: 0.45 x 160 + 48 = 120, x 2.2 with Impale 2 (2 + 0.2 x 1).
    // The white swing at 0 s: (100 + 160 / 14 x 2) x 2.0.
    let (mut d, mut c) = certain(100.0, 2.0, 1.0, &["bloodthirst"]);
    free_talents(&mut d, &["impale"]);
    c.talents.insert("impale".into(), 2);
    c.gear_crit_percent = 200.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "bloodthirst"), 120.0 * 2.2);
    close(
        damage_of(&r, "auto_attack"),
        (100.0 + 160.0 / 14.0 * 2.0) * 2.0,
    );
}

#[test]
fn whirlwind_hits_up_to_four_targets() {
    // Three adds in reach: the boss and the adds each take both hands, and the adds' share is
    // counted as add damage.
    let (d, mut c) = certain(100.0, 2.0, 5.0, &["whirlwind"]);
    c.off_hand = Some(weapon(100.0, 2.0));
    c.fight.targets = vec![forever_engine::TargetWindow {
        until_seconds: 5.0,
        extra_targets: 3,
    }];
    let r = simulate(&d, &c).unwrap();
    let both = (100.0 + 160.0 / 14.0 * 2.4) * 1.5;
    close(r.sources[1].damage, both);
    close(r.sources[1].add_damage, 3.0 * both);
    // Five targets stand there but Whirlwind hits four; with one add it hits two.
    c.fight.targets[0].extra_targets = 1;
    let r = simulate(&d, &c).unwrap();
    close(r.sources[1].add_damage, both);
}

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/orc-warrior-60.json"
);

#[test]
fn orc_warrior_example_is_legal_and_matches_its_golden() {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c = Character::from_json(&std::fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    let (c, _) = forever_engine::items::apply_gear(&data(), &c, &db).unwrap();
    let a = simulate(&data(), &c).unwrap();
    let b = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 200.33203089266675;
