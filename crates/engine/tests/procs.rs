//! On-hit procs: Deadly Poison stacks, Windfury Totem and item damage procs.
use forever_engine::{
    Access, Character, ClassData, OnHitProc, Status, UptimeWindow, derive_stats, simulate,
};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/rogue/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn weapon(damage: f64, speed: f64) -> forever_engine::stats::Weapon {
    forever_engine::stats::Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: true,
        kind: String::new(),
    }
}

/// No miss, dodge, glance, armor, race, talents or crit: every swing lands for a fixed
/// amount, with an off hand that swings once. Poisons always proc, are never resisted and do not crit.
fn certain() -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
    ] {
        d.values.get_mut(name).unwrap().value = 0.0;
    }
    for id in ["instant_poison", "deadly_poison"] {
        let p = d
            .abilities
            .get_mut(id)
            .unwrap()
            .value
            .weapon_proc
            .as_mut()
            .unwrap();
        p.chance_percent = 100.0;
        p.resist_percent = 0.0;
        p.crit_multiplier = 1.0;
        p.ap_coefficient = 0.0;
        if let Some(sd) = p.stack_dot.as_mut() {
            sd.ap_per_tick = 0.0;
        }
    }
    let mut c =
        Character::from_json(include_str!("../../../examples/human-rogue-60.json")).unwrap();
    c.race = None;
    c.talents.clear();
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    // The off hand swings only at 0 s.
    c.off_hand = Some(weapon(100.0, 100.0));
    (d, c)
}

fn source<'a>(
    r: &'a forever_engine::SimResult,
    name: &str,
) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

fn proc(name: &str) -> OnHitProc {
    OnHitProc {
        damage_school: None,
        damage_kind: None,
        name: name.into(),
        chance_percent: 100.0,
        min_damage: 0.0,
        max_damage: 0.0,
        crit_multiplier: 1.5,
        procs_per_minute: None,
        extra_attack_power: None,
        main_hand_only: false,
        off_hand_only: false,
        ranged_only: false,
        swings_only: false,
        strength: 0.0,
        duration: 0.0,
        energy: 0.0,
        normalized: false,
        school: None,
        dot_damage: 0.0,
        dot_seconds: 0.0,
        extra_attacks: 0,
        attack_power: 0.0,
        haste_percent: 0.0,
        creature: None,
        creature_attack_power: 0.0,
        auto_shot: false,
        status: Status::Verified,
        source: "test".into(),
    }
}

#[test]
fn deadly_poison_stacks_to_five_hand_calculated() {
    // Rank V: 124 over 12 s in 4 ticks, 31 per stack. Both hands at 0 s and the main
    // hand at 2.2, 4.4, 6.6, 8.8 and 11 s each add a stack (up to 5); the dot ticks at
    // 3, 6, 9 and 12 s with 3, 4, 5 and 5 stacks.
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.2));
    c.rotation = vec!["deadly_poison".into()];
    c.fight.duration_seconds = 12.5;
    let r = simulate(&d, &c).unwrap();
    let dp = source(&r, "deadly_poison");
    assert_eq!(dp.ticks, 4.0);
    assert_eq!(dp.hits, 7.0);
    close(dp.damage, 17.0 * 31.0);
}

#[test]
fn deadly_poison_ticks_once_more_when_it_expires_hand_calculated() {
    // The target can be hit only until 10.5 s: 2 stacks at 0 s and one at 10 s. Two
    // stacks tick at 3, 6 and 9 s; the refresh at 10 s runs to 22 s, so 3 stacks tick at
    // 12, 15, 18 and 21 s and once more at 22 s. Ticks go on while the target is away.
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 10.0));
    c.rotation = vec!["deadly_poison".into()];
    c.fight.duration_seconds = 30.0;
    c.fight.uptime = vec![
        UptimeWindow::new(10.5, Access::All),
        UptimeWindow::new(100.0, Access::None),
    ];
    let r = simulate(&d, &c).unwrap();
    let dp = source(&r, "deadly_poison");
    assert_eq!(dp.hits, 3.0);
    assert_eq!(dp.ticks, 8.0);
    close(dp.damage, 21.0 * 31.0);
    let ticks: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "deadly_poison" && e.event == "tick")
        .map(|e| e.time)
        .collect();
    assert_eq!(ticks.len(), 8);
    close(*ticks.last().unwrap(), 22.0);
}

#[test]
fn deadly_poison_ticks_add_attack_power_hand_calculated() {
    let (mut d, mut c) = certain();
    let p = d
        .abilities
        .get_mut("deadly_poison")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap();
    p.stack_dot.as_mut().unwrap().ap_per_tick = 0.01;
    c.weapon = Some(weapon(100.0, 20.0));
    c.rotation = vec!["deadly_poison".into()];
    c.fight.duration_seconds = 12.5;
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    // Two stacks (both hands at 0 s), 4 ticks of 31 + 1% of attack power each.
    close(source(&r, "deadly_poison").damage, 8.0 * (31.0 + 0.01 * ap));
}

#[test]
fn deadly_poison_rank_crit_and_reach_hand_calculated() {
    let (mut d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 20.0));
    c.rotation = vec!["deadly_poison".into()];
    c.fight.duration_seconds = 12.5;
    // Level 54 trains rank IV: 96 over 4 ticks, 24 per stack; 2 stacks from 0 s.
    c.level = 54;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "deadly_poison").damage, 8.0 * 24.0);
    c.level = 60;
    // Every tick crits for 1.5x.
    d.values.get_mut("base_crit_percent").unwrap().value = 100.0;
    let p = d
        .abilities
        .get_mut("deadly_poison")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap();
    p.crit_multiplier = 1.5;
    let r = simulate(&d, &c).unwrap();
    let dp = source(&r, "deadly_poison");
    assert_eq!(dp.crits, 4.0);
    close(dp.damage, 8.0 * 31.0 * 1.5);
    // Only ranged attacks after 1 s: no swing applies a stack, but the two from
    // the swings at 0 s tick in full until they expire (3, 6, 9 and 12 s).
    d.values.get_mut("base_crit_percent").unwrap().value = 0.0;
    c.fight.uptime = vec![
        UptimeWindow::new(1.0, Access::All),
        UptimeWindow::new(100.0, Access::Ranged),
    ];
    let r = simulate(&d, &c).unwrap();
    let dp = source(&r, "deadly_poison");
    assert_eq!(dp.hits, 2.0);
    close(dp.damage, 8.0 * 31.0);
}

#[test]
fn instant_poison_adds_its_attack_power_coefficient_hand_calculated() {
    let (mut d, mut c) = certain();
    for r in &mut d.abilities.get_mut("instant_poison").unwrap().value.ranks {
        r.proc_damage = Some([100.0, 100.0]);
    }
    d.abilities
        .get_mut("instant_poison")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap()
        .ap_coefficient = 0.01;
    c.weapon = Some(weapon(100.0, 20.0));
    c.off_hand = Some(weapon(100.0, 20.0));
    c.fight.duration_seconds = 12.5;
    c.rotation = vec!["instant_poison".into()];
    c.gear_attack_power = 1000.0;
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    assert!(ap > 1000.0);
    // Both hands swing at 0 s and proc: each deals 100 + 1% of attack power.
    let r = simulate(&d, &c).unwrap();
    close(
        source(&r, "instant_poison").damage,
        2.0 * (100.0 + 0.01 * ap),
    );
}

#[test]
fn two_poisons_coat_one_hand_each_hand_calculated() {
    let (mut d, mut c) = certain();
    for r in &mut d.abilities.get_mut("instant_poison").unwrap().value.ranks {
        r.proc_damage = Some([100.0, 100.0]);
    }
    c.weapon = Some(weapon(100.0, 20.0));
    c.off_hand = Some(weapon(100.0, 20.0));
    c.fight.duration_seconds = 12.5;
    // One poison coats both hands: both swings at 0 s proc it.
    c.rotation = vec!["instant_poison".into()];
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "instant_poison").damage, 200.0);
    // Two poisons: the first on the main hand, the second on the off hand.
    c.rotation = vec!["instant_poison".into(), "deadly_poison".into()];
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "instant_poison").damage, 100.0);
    let dp = source(&r, "deadly_poison");
    assert_eq!(dp.hits, 1.0);
    close(dp.damage, 124.0);
}

#[test]
fn windfury_is_one_main_hand_attack_with_bonus_attack_power_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 1.0;
    c.procs = vec![OnHitProc {
        extra_attack_power: Some(140.0),
        main_hand_only: true,
        ..proc("windfury")
    }];
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    let wf = source(&r, "windfury");
    // Only the main-hand swing at 0 s procs it, and an extra attack does not chain
    // even at 100%.
    assert_eq!(wf.casts, 1.0);
    assert_eq!(wf.glances, 0.0);
    close(wf.damage, 100.0 + (ap + 140.0) / 14.0 * 2.0);
    // Procs are not actions.
    assert_eq!(r.apm, 0.0);
}

#[test]
fn item_damage_proc_ignores_armor_and_shows_its_status_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 1.0;
    c.fight.target_armor = 3000.0;
    c.procs = vec![OnHitProc {
        min_damage: 50.0,
        max_damage: 50.0,
        status: Status::Placeholder,
        ..proc("maelstrom")
    }];
    let r = simulate(&d, &c).unwrap();
    // Both hands at 0 s, 50 each, armor does not matter.
    close(source(&r, "maelstrom").damage, 100.0);
    assert!(r.gaps.iter().any(|g| g.name == "proc:maelstrom"));
}

#[test]
fn procs_golden() {
    // Real chances: Deadly Poison V with Instant Poison and Windfury Totem.
    let d = data();
    let mut c =
        Character::from_json(include_str!("../../../examples/human-rogue-60.json")).unwrap();
    c.weapon_poisons[1] = Some("deadly_poison".into());
    c.buffs = vec!["windfury_totem".into()];
    let db = forever_engine::BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let (c, _) = forever_engine::apply_buffs(&d, &c, &db).unwrap();
    let a = simulate(&d, &c).unwrap();
    let b = simulate(&d, &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!(source(&a, "windfury").casts > 0.0);
    assert!(source(&a, "deadly_poison").ticks > 0.0);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - PROCS_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

// Moved when the first energy tick began to come at a random point of its interval.
const PROCS_DPS: f64 = 219.4039959370186;

#[test]
fn weapon_poisons_coat_the_hand_they_are_put_on_hand_calculated() {
    let (mut d, mut c) = certain();
    for r in &mut d.abilities.get_mut("instant_poison").unwrap().value.ranks {
        r.proc_damage = Some([100.0, 100.0]);
    }
    c.weapon = Some(weapon(100.0, 20.0));
    // The off hand swings at 0, 5 and 10 s, the main hand once: the hands can't be mixed up.
    c.off_hand = Some(weapon(100.0, 5.0));
    c.fight.duration_seconds = 12.5;
    // An older file with both poisons in the rotation, and the same coatings on the weapons.
    c.rotation = vec!["instant_poison".into(), "deadly_poison".into()];
    let old = simulate(&d, &c).unwrap();
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    c.weapon_poisons = [Some("instant_poison".into()), Some("deadly_poison".into())];
    let new = simulate(&d, &c).unwrap();
    assert_eq!(old.dps_mean, new.dps_mean);
    // Instant Poison on the main hand: its one swing at 0 s.
    close(source(&new, "instant_poison").damage, 100.0);
    // Swapped hands: Instant Poison on the off hand procs on its three swings.
    c.weapon_poisons = [Some("deadly_poison".into()), Some("instant_poison".into())];
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "instant_poison").damage, 300.0);
    assert_eq!(source(&r, "deadly_poison").hits, 1.0);
    // Instant Poison on the off hand only.
    c.weapon_poisons = [None, Some("instant_poison".into())];
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "instant_poison").damage, 300.0);
    assert!(r.sources.iter().all(|s| s.name != "deadly_poison"));
    // A poison in the rotation next to coated weapons is an error.
    c.rotation = vec!["instant_poison".into()];
    assert!(simulate(&d, &c).unwrap_err().contains("weapon poison"));
}

#[test]
fn a_strength_proc_raises_attack_power_while_it_lasts_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 2.5;
    // 30 per minute on a 2.0 s main hand is a 100% chance: the swing at 0 s procs it
    // (too late for its own damage), the swing at 2 s hits with the Strength.
    c.procs = vec![OnHitProc {
        procs_per_minute: Some(30.0),
        chance_percent: 0.0,
        strength: 100.0,
        duration: 15.0,
        main_hand_only: true,
        ..proc("crusader")
    }];
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    // A rogue gets 1 attack power per Strength.
    let main: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "melee" && e.time > 1.0)
        .map(|e| e.damage)
        .collect();
    assert_eq!(main.len(), 1);
    close(main[0], 100.0 + (ap + 100.0) / 14.0 * 2.0);
    // Main-hand swings only: the off hand's swing at 0 s does not proc it.
    let p = source(&r, "crusader");
    assert_eq!(p.casts, 2.0);
    assert_eq!(p.damage, 0.0);
    // At 15 per minute the chance is 50%: some swings proc it, some do not.
    c.procs[0].procs_per_minute = Some(15.0);
    c.fight.duration_seconds = 600.0;
    c.fight.iterations = 20;
    let r = simulate(&d, &c).unwrap();
    let share = source(&r, "crusader").casts / source(&r, "melee").casts;
    assert!((share - 0.5).abs() < 0.05, "{share}");
}

#[test]
fn an_off_hand_enchant_procs_only_from_the_off_hand() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 1.5));
    c.fight.duration_seconds = 3.5;
    // 40 per minute on the 1.5 s off hand is 100%; the main hand never procs it.
    c.procs = vec![OnHitProc {
        procs_per_minute: Some(40.0),
        strength: 100.0,
        duration: 15.0,
        off_hand_only: true,
        ..proc("crusader_off_hand")
    }];
    let r = simulate(&d, &c).unwrap();
    // Off-hand swings at 0, 1.5 and 3 s.
    assert_eq!(source(&r, "crusader_off_hand").casts, 3.0);
}

#[test]
fn an_energy_proc_from_white_swings_only_hand_calculated() {
    let (mut d, mut c) = certain();
    d.values.get_mut("energy_per_tick").unwrap().value = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.rotation = vec!["sinister_strike".into()];
    c.fight.duration_seconds = 4.5;
    let casts = |c: &Character| source(&simulate(&d, c).unwrap(), "sinister_strike").casts;
    // 100 Energy and 45 per Sinister Strike: two casts.
    assert_eq!(casts(&c), 2.0);
    // 20 Energy on each swing, none from the strikes. Both hands swing at 0 s,
    // before Sinister Strike, so the cap at 100 cuts that off; then 55 and 10
    // after the strikes at 0 and 1 s, 30 after the swing at 2 s and 50 after the
    // one at 4 s: a third strike at 4 s.
    c.procs = vec![OnHitProc {
        procs_per_minute: Some(30.0),
        energy: 20.0,
        swings_only: true,
        ..proc("darkmantle_energy")
    }];
    assert_eq!(casts(&c), 3.0);
}

#[test]
fn a_weapon_enchant_procs_from_eviscerate_but_a_poison_does_not() {
    use forever_engine::stats::RotationCondition;
    let (mut d, mut c) = certain();
    // Both hands swing only at 0 s; the enchant procs from main-hand hits every time.
    c.weapon = Some(weapon(100.0, 100.0));
    c.rotation = vec!["eviscerate".into(), "sinister_strike".into()];
    c.rotation_conditions.insert(
        "eviscerate".into(),
        RotationCondition {
            min_combo_points: Some(1),
            ..Default::default()
        },
    );
    c.weapon_poisons = [Some("instant_poison".into()), None];
    c.fight.duration_seconds = 1.5;
    c.procs = vec![OnHitProc {
        strength: 100.0,
        duration: 15.0,
        main_hand_only: true,
        ..proc("crusader")
    }];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "sinister_strike").casts, 1.0);
    assert_eq!(source(&r, "eviscerate").casts, 1.0);
    // The main-hand swing, Sinister Strike and Eviscerate.
    assert_eq!(source(&r, "crusader").casts, 3.0);
    // Instant Poison (100% here): the swing and Sinister Strike, not Eviscerate.
    assert_eq!(source(&r, "instant_poison").hits, 2.0);
    // Without the flag Eviscerate follows the poison rule.
    d.abilities
        .get_mut("eviscerate")
        .unwrap()
        .value
        .procs_enchants = None;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "crusader").casts, 2.0);
}

#[test]
fn a_proc_with_no_rate_uses_the_weapon_speed_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 1.0;
    // cmangos: 1.8% per second of main-hand speed, 1.6% per second off hand.
    // The 100 s off hand is over 100%: its one swing always procs it.
    c.procs = vec![OnHitProc {
        chance_percent: 0.0,
        normalized: true,
        min_damage: 10.0,
        max_damage: 10.0,
        off_hand_only: true,
        ..proc("normalized_off_hand")
    }];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "normalized_off_hand").casts, 1.0);
    // A 2.0 s main hand: 3.6% of its swings.
    c.procs[0].off_hand_only = false;
    c.procs[0].main_hand_only = true;
    c.fight.duration_seconds = 600.0;
    c.fight.iterations = 50;
    let r = simulate(&d, &c).unwrap();
    // 301 main-hand swings: at 0, 2, ..., 600 s.
    let share = source(&r, "normalized_off_hand").casts / 301.0;
    assert!((share - 0.036).abs() < 0.004, "{share}");
}

#[test]
fn an_extra_attacks_proc_swings_the_main_hand_that_often_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 1.0;
    c.procs = vec![OnHitProc {
        extra_attacks: 2,
        main_hand_only: true,
        ..proc("thrash_blade")
    }];
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    // The swing at 0 s procs it once: two main-hand white swings, which do not
    // proc it again at 100%.
    assert_eq!(source(&r, "thrash_blade").casts, 1.0);
    let main = 100.0 + ap / 14.0 * 2.0;
    let swings = r
        .log
        .iter()
        .filter(|e| e.source == "melee" && (e.damage - main).abs() < 1e-9)
        .count();
    assert_eq!(swings, 3);
    // They are white swings (cmangos AttackerStateUpdate): they can glance.
    let (mut d, c) = (d, c);
    d.values.get_mut("glance_base_percent").unwrap().value = 100.0;
    let r = simulate(&d, &c).unwrap();
    let melee = source(&r, "melee");
    // The main hand at 0 s, its two extra swings and the off hand at 0 s.
    assert_eq!(melee.casts, 4.0);
    assert_eq!(melee.glances, 4.0);
}

#[test]
fn a_physical_proc_meets_armor_like_the_swing_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 1.0;
    c.fight.target_armor = 3000.0;
    c.procs = vec![OnHitProc {
        min_damage: 50.0,
        max_damage: 50.0,
        school: Some("physical".into()),
        main_hand_only: true,
        ..proc("sword_slash")
    }];
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    let swing = r
        .log
        .iter()
        .find(|e| e.source == "melee" && e.damage > 50.0)
        .unwrap()
        .damage;
    // The same armor factor as the main-hand swing it came from.
    close(
        source(&r, "sword_slash").damage / 50.0,
        swing / (100.0 + ap / 14.0 * 2.0),
    );
    assert!(source(&r, "sword_slash").damage < 50.0);
    // Every hit crits: a physical proc by the melee multiplier (x2), a magic one by 1.5.
    c.gear_crit_percent = 100.0;
    c.fight.target_armor = 0.0;
    close(
        source(&simulate(&d, &c).unwrap(), "sword_slash").damage,
        100.0,
    );
    c.procs[0].school = Some("fire".into());
    close(
        source(&simulate(&d, &c).unwrap(), "sword_slash").damage,
        75.0,
    );
}

#[test]
fn a_damage_over_time_proc_ticks_every_three_seconds_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 100.0));
    c.fight.duration_seconds = 10.0;
    // 90 over 9 s: three ticks of 30, at 3, 6 and 9 s after the swing at 0 s.
    c.procs = vec![OnHitProc {
        dot_damage: 90.0,
        dot_seconds: 9.0,
        main_hand_only: true,
        ..proc("bleed")
    }];
    let r = simulate(&d, &c).unwrap();
    let p = source(&r, "bleed");
    assert_eq!(p.casts, 1.0);
    assert_eq!(p.ticks, 3.0);
    close(p.damage, 90.0);
    let times: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "bleed" && e.damage > 0.0)
        .map(|e| e.time)
        .collect();
    assert_eq!(times, [3.0, 6.0, 9.0]);
}

#[test]
fn gear_haste_shortens_the_swing_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 3.3;
    let swings = |c: &Character| source(&simulate(&d, c).unwrap(), "melee").casts;
    // Main hand at 0 and 2 s, the off hand at 0 s.
    assert_eq!(swings(&c), 3.0);
    // 25% haste: 2.0 / 1.25 = 1.6 s, so 0, 1.6 and 3.2 s.
    c.gear_haste_percent = 25.0;
    assert_eq!(swings(&c), 4.0);
}

#[test]
fn an_on_use_buff_runs_at_the_pull_and_each_cooldown_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 125.0;
    // Earthstrike: 280 attack power for 20 s every 2 minutes.
    c.uses = vec![forever_engine::items::OnUse {
        name: "Earthstrike".into(),
        attack_power: 280.0,
        strength: 0.0,
        agility: 0.0,
        crit_percent: 0.0,
        haste_percent: 0.0,
        duration: 20.0,
        cooldown: 120.0,
        status: Status::Sourced,
        source: "test".into(),
    }];
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    let at = |time: f64| {
        r.log
            .iter()
            .find(|e| e.source == "melee" && (e.time - time).abs() < 1e-9 && e.damage > 100.0)
            .unwrap()
            .damage
    };
    let with = 100.0 + (ap + 280.0) / 14.0 * 2.0;
    let without = 100.0 + ap / 14.0 * 2.0;
    close(at(0.0), with);
    close(at(18.0), with);
    close(at(20.0), without);
    close(at(118.0), without);
    close(at(120.0), with);
    // A sourced use is listed among the values not checked in game.
    assert!(r.gaps.iter().any(|g| g.name.starts_with("use:")));
}

#[test]
fn haste_does_not_change_a_per_minute_proc_chance_per_hit() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 600.0;
    c.fight.iterations = 20;
    // 15 per minute on a 2.0 s main hand is 50% per hit; the chance uses the weapon's own
    // speed, so 100% haste doubles the swings but not the chance.
    c.procs = vec![OnHitProc {
        procs_per_minute: Some(15.0),
        chance_percent: 0.0,
        strength: 100.0,
        duration: 1.0,
        main_hand_only: true,
        ..proc("crusader")
    }];
    let share = |c: &Character| {
        let r = simulate(&d, c).unwrap();
        source(&r, "crusader").casts / source(&r, "melee").casts
    };
    // The off hand swings once at 0 s and never procs a main-hand enchant, so the
    // share of all melee swings is a little under one half.
    let slow = share(&c);
    assert!((slow - 0.5).abs() < 0.03, "{slow}");
    c.gear_haste_percent = 100.0;
    let fast = share(&c);
    assert!((fast - 0.5).abs() < 0.03, "{fast}");
}

#[test]
fn two_crusaders_stack_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 2.5;
    // One on each weapon, each always procs on its hand's swing at 0 s: 100 Strength
    // each for 15 s, and a rogue gets 1 attack power per Strength.
    c.procs = vec![
        OnHitProc {
            strength: 100.0,
            duration: 15.0,
            main_hand_only: true,
            ..proc("crusader")
        },
        OnHitProc {
            strength: 100.0,
            duration: 15.0,
            off_hand_only: true,
            ..proc("crusader_off_hand")
        },
    ];
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    let at_2s: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "melee" && e.time > 1.0)
        .map(|e| e.damage)
        .collect();
    assert_eq!(at_2s.len(), 1);
    close(at_2s[0], 100.0 + (ap + 200.0) / 14.0 * 2.0);
}

#[test]
fn shoot_ignores_attack_power_from_procs_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    let (mut d, mut c) = certain();
    for (name, v) in [
        ("base_crit_percent", 0.0),
        ("agility_per_crit_percent", 1e9),
    ] {
        d.values.get_mut(name).unwrap().value = v;
    }
    c.gear_crit_percent = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.ranged_weapon = Some(forever_engine::stats::Weapon {
        min_damage: 100.0,
        max_damage: 100.0,
        speed: 3.0,
        dagger: false,
        kind: "bow".into(),
    });
    c.ammo_dps = 10.0;
    c.fight.duration_seconds = 20.0;
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::new(15.0, Access::Ranged),
    ];
    // A Strength proc (always on from the swing at 0 s, refreshed every 2 s) is running
    // during every shot, but Shoot counts only its own ranged attack power.
    let shots = |c: &Character| {
        let r = simulate(&d, c).unwrap();
        source(&r, "shoot").damage
    };
    let plain = shots(&c);
    c.procs = vec![OnHitProc {
        strength: 100.0,
        duration: 15.0,
        main_hand_only: true,
        ..proc("crusader")
    }];
    // Shots at 5, 8, 11 and 14 s.
    assert!(plain > 0.0);
    close(shots(&c), plain);
}

#[test]
fn a_ranged_weapon_proc_comes_from_shoot_only_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.ranged_weapon = Some(forever_engine::stats::Weapon {
        min_damage: 100.0,
        max_damage: 100.0,
        speed: 3.0,
        dagger: false,
        kind: "bow".into(),
    });
    c.fight.duration_seconds = 20.0;
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::new(15.0, Access::Ranged),
    ];
    // 20 per minute on the 3.0 s bow is 100%: every shot (5, 8, 11 and 14 s) procs it,
    // no melee swing does.
    c.procs = vec![OnHitProc {
        chance_percent: 0.0,
        procs_per_minute: Some(20.0),
        min_damage: 30.0,
        max_damage: 30.0,
        ranged_only: true,
        ..proc("dark_iron_rifle")
    }];
    let r = simulate(&d, &c).unwrap();
    let p = source(&r, "dark_iron_rifle");
    assert_eq!(p.casts, 4.0);
    close(p.damage, 4.0 * 30.0);
    assert!(
        r.log
            .iter()
            .filter(|e| e.source == "dark_iron_rifle")
            .all(|e| e.time >= 5.0 && e.time < 15.0)
    );
    // At 10 per minute the 3.0 s bow procs it on half the shots.
    c.procs[0].procs_per_minute = Some(10.0);
    c.fight.duration_seconds = 600.0;
    c.fight.uptime = vec![UptimeWindow::new(600.0, Access::Ranged)];
    c.fight.iterations = 20;
    let r = simulate(&d, &c).unwrap();
    let share = source(&r, "dark_iron_rifle").casts / source(&r, "shoot").casts;
    assert!((share - 0.5).abs() < 0.05, "{share}");
}

#[test]
fn an_on_use_agility_or_crit_buff_hand_calculated() {
    let (mut d, mut c) = certain();
    // No crit from Agility or anything else: the buff's crit alone.
    d.values.get_mut("base_crit_percent").unwrap().value = 0.0;
    d.values.get_mut("agility_per_crit_percent").unwrap().value = 1e9;
    c.gear_crit_percent = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 125.0;
    let use_ = |agility: f64, crit_percent: f64| forever_engine::items::OnUse {
        name: "Flamebreak Talisman".into(),
        attack_power: 0.0,
        strength: 0.0,
        agility,
        crit_percent,
        haste_percent: 0.0,
        duration: 30.0,
        cooldown: 300.0,
        status: Status::Sourced,
        source: "test".into(),
    };
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let main = |r: &forever_engine::SimResult, time: f64| {
        r.log
            .iter()
            .find(|e| e.source == "melee" && (e.time - time).abs() < 1e-9 && e.damage > 100.0)
            .unwrap()
            .damage
    };
    // 33 Agility for 30 s: a rogue gets 1 attack power per point.
    c.uses = vec![use_(33.0, 0.0)];
    let r = simulate(&d, &c).unwrap();
    close(main(&r, 28.0), 100.0 + (ap + 33.0) / 14.0 * 2.0);
    close(main(&r, 30.0), 100.0 + ap / 14.0 * 2.0);
    // 100% crit for 30 s: every swing in the window crits for double damage, none after.
    c.uses = vec![use_(0.0, 100.0)];
    let r = simulate(&d, &c).unwrap();
    let hit = 100.0 + ap / 14.0 * 2.0;
    close(main(&r, 28.0), 2.0 * hit);
    close(main(&r, 30.0), hit);
    assert_eq!(source(&r, "melee").crits, 15.0 + 1.0);
}
