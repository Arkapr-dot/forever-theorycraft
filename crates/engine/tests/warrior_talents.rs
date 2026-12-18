//! Warrior talents and abilities added for "every DPS talent is simulated": Focused Rage,
//! Bastion, Two-Handed Weapon Specialization, Improved Bloodrage, Charge, Improved Charge,
//! Improved Tactical Mastery, Rend, Overpower, Bloodthrill, Slam, Spearing Strike, Revenge,
//! Enrage and Shield Slam. Every case is hand-calculated with a plain character that always
//! hits for a fixed amount: attack power 3 x 60 - 20 = 160, so a swing of weapon speed s deals
//! damage + 160 / 14 x s.

use forever_engine::stats::Weapon;
use forever_engine::{Character, ClassData, simulate};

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

fn weapon(damage: f64, speed: f64, kind: &str) -> Weapon {
    Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: false,
        kind: kind.into(),
    }
}

/// No miss, dodge, glancing blow, crit or armor; abilities need no talent and cost no rage.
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
        a.value.rage_cost = 0.0;
    }
    let mut c = Character::from_json(r#"{"class": "warrior", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(damage, speed, ""));
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = seconds;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    (d, c)
}

fn rage_per_damage() -> f64 {
    7.5 / (0.0091107836 * 3600.0 + 3.225598133 * 60.0 + 4.2652911)
}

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

fn casts_of(r: &forever_engine::SimResult, name: &str) -> f64 {
    r.sources.iter().find(|s| s.name == name).unwrap().casts
}

fn take(d: &mut ClassData, c: &mut Character, id: &str, rank: u32) {
    free_talents(d, &[id]);
    c.talents.insert(id.into(), rank);
}

/// Replaces the first effect's `per_rank` so a chance can be made certain.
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
fn focused_rage_lowers_the_cost_of_offensive_abilities() {
    // 600 + 160 / 14 x 3 = 634.2857 a swing gives 634.2857 x 0.032524 = 20.63 rage at 0 s;
    // the fight ends before the second swing. Bloodthirst costs 22: rank 1 makes it 21 (still
    // too much), rank 2 makes it 20 and it fires: 0.45 x 160 + 48 = 120.
    for (rank, casts) in [(0, 0.0), (1, 0.0), (2, 1.0), (3, 1.0)] {
        let (mut d, mut c) = certain(600.0, 3.0, 2.0, &["bloodthirst"]);
        d.abilities.get_mut("bloodthirst").unwrap().value.rage_cost = 22.0;
        if rank > 0 {
            take(&mut d, &mut c, "focused_rage", rank);
        }
        let r = simulate(&d, &c).unwrap();
        assert_eq!(casts_of(&r, "bloodthirst"), casts, "rank {rank}");
        close(damage_of(&r, "bloodthirst"), casts * 120.0);
    }
    assert!(20.62 < 634.2857 * rage_per_damage() && 634.2857 * rage_per_damage() < 20.64);
}

#[test]
fn bastion_adds_damage_only_with_a_shield() {
    // One swing of 900 + 160 / 14 x 3 = 934.2857 at 0 s; rank 2 is +4%.
    let (mut d, mut c) = certain(900.0, 3.0, 2.0, &[]);
    take(&mut d, &mut c, "bastion", 2);
    let plain = simulate(&d, &c).unwrap();
    close(damage_of(&plain, "auto_attack"), 934.2857142857143);
    c.shield = true;
    let shield = simulate(&d, &c).unwrap();
    close(damage_of(&shield, "auto_attack"), 934.2857142857143 * 1.04);
}

#[test]
fn two_handed_specialization_needs_a_two_handed_main_hand() {
    // Rank 3 is +6% on the same 934.2857 swing, with a two-handed sword and not with a sword.
    for (kind, factor) in [
        ("two_handed_sword", 1.06),
        ("polearm", 1.06),
        ("sword", 1.0),
        ("", 1.0),
    ] {
        let (mut d, mut c) = certain(900.0, 3.0, 2.0, &[]);
        take(&mut d, &mut c, "two_handed_weapon_specialization", 3);
        c.weapon = Some(weapon(900.0, 3.0, kind));
        let r = simulate(&d, &c).unwrap();
        close(damage_of(&r, "auto_attack"), 934.2857142857143 * factor);
    }
}

#[test]
fn improved_bloodrage_adds_a_quarter_of_the_rage_per_rank() {
    // One swing at 0 s (100 s weapon): 500 + 160 / 14 x 100 damage. Bloodrage gives 20 rage
    // (30 with rank 2); Execute opens at 8 s: 600 + 15 x (rage - 15).
    let hit = 500.0 + 160.0 / 14.0 * 100.0;
    let white = hit * rage_per_damage();
    for (rank, extra) in [(0, 0.0), (1, 5.0), (2, 10.0)] {
        let (mut d, mut c) = certain(500.0, 100.0, 10.0, &["bloodrage", "execute"]);
        d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
        if rank > 0 {
            take(&mut d, &mut c, "improved_bloodrage", rank);
        }
        let r = simulate(&d, &c).unwrap();
        let rage = white + 20.0 + extra;
        close(damage_of(&r, "execute"), 600.0 + 15.0 * (rage - 15.0));
    }
}

#[test]
fn charge_improved_charge_and_tactical_mastery_decide_the_rage_kept() {
    // No rage from damage: only Charge's rank 3 (15 rage, +3 per rank of Improved Charge) at
    // the pull. A Berserker warrior changes to Battle Stance for it and back, so the rage
    // is capped at the 10 a stance change keeps, +5 per rank of Improved Tactical Mastery.
    // Execute (cost 15) at 8 s: 600 + 15 x (rage - 15).
    let run = |charge: u32, tm: u32, stance: Option<&str>| {
        let (mut d, mut c) = certain(500.0, 100.0, 10.0, &["charge", "execute"]);
        set(&mut d, "rage_from_damage_dealt", 0.0);
        d.abilities.get_mut("execute").unwrap().value.rage_cost = 15.0;
        if charge > 0 {
            take(&mut d, &mut c, "improved_charge", charge);
        }
        if tm > 0 {
            take(&mut d, &mut c, "improved_tactical_mastery", tm);
        }
        c.stance = stance.map(String::from);
        let r = simulate(&d, &c).unwrap();
        (casts_of(&r, "execute"), damage_of(&r, "execute"))
    };
    // Rage 15 capped at 10: no Execute.
    assert_eq!(run(0, 0, None).0, 0.0);
    // Improved Charge rank 2 is 21 rage, still capped at 10.
    assert_eq!(run(2, 0, None).0, 0.0);
    // Tactical Mastery rank 3 keeps 25: Charge's own 15 stays: 600 + 15 x 0.
    let (casts, damage) = run(0, 3, None);
    assert_eq!(casts, 1.0);
    close(damage, 600.0);
    // Both: 21 rage kept: 600 + 15 x 6.
    close(run(2, 3, None).1, 690.0);
    // Rank 1 keeps 15: exactly the cost.
    close(run(0, 1, None).1, 600.0);
    // A warrior who stays in Battle Stance keeps all 21 rage with no talent.
    close(run(2, 0, Some("battle")).1, 690.0);
    // Charge works once, at the pull: a second Charge never comes in a 40 s fight.
    let (mut d, c) = certain(500.0, 100.0, 40.0, &["charge"]);
    set(&mut d, "rage_from_damage_dealt", 0.0);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "charge"), 1.0);
}

#[test]
fn rend_bleeds_147_over_21_seconds_and_improved_rend_adds_to_it() {
    // Rank 7: 147 over 21 s in 7 ticks of 21; cast at 0 s, ticks at 3, 6 and 9 s in a 10 s
    // fight: 63. Improved Rend rank 3 is +35%: 85.05.
    let (d, c) = certain(900.0, 3.0, 10.0, &["rend"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts_of(&r, "rend"), 1.0);
    close(damage_of(&r, "rend"), 63.0);
    for (rank, factor) in [(1, 1.12), (2, 1.23), (3, 1.35)] {
        let (mut d, mut c) = certain(900.0, 3.0, 10.0, &["rend"]);
        take(&mut d, &mut c, "improved_rend", rank);
        close(damage_of(&simulate(&d, &c).unwrap(), "rend"), 63.0 * factor);
    }
}

#[test]
fn overpower_follows_a_dodge_and_cannot_be_dodged() {
    // The boss dodges every swing. Swings (900, 3 s) at 0, 3, 6 and 9 s each open a 5 s
    // window. Overpower (5 s cooldown) is cast at 0 s and at 5 s (the window of 3 s), and
    // deals 900 + 160 / 14 x 2.4 + 35 = 962.4286 each, though the boss dodges everything.
    let (mut d, c) = certain(900.0, 3.0, 9.5, &["overpower"]);
    set(&mut d, "dodge_base_percent", 100.0);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts_of(&r, "overpower"), 2.0);
    close(
        damage_of(&r, "overpower"),
        2.0 * (900.0 + 160.0 / 14.0 * 2.4 + 35.0),
    );
    // Without a dodge it is never usable.
    let (d, c) = certain(900.0, 3.0, 9.5, &["overpower"]);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "overpower"), 0.0);
}

#[test]
fn improved_overpower_adds_crit_chance() {
    // The same two Overpowers, every one a certain hit without the talent. Rank 2 adds 50
    // crit points: the mean damage per cast grows by 50% of the crit bonus (2.0x - 1).
    let hit = 900.0 + 160.0 / 14.0 * 2.4 + 35.0;
    let run = |rank: u32| {
        let (mut d, mut c) = certain(900.0, 3.0, 9.5, &["overpower"]);
        set(&mut d, "dodge_base_percent", 100.0);
        c.fight.iterations = 4000;
        if rank > 0 {
            take(&mut d, &mut c, "improved_overpower", rank);
        }
        let r = simulate(&d, &c).unwrap();
        damage_of(&r, "overpower") / casts_of(&r, "overpower")
    };
    close(run(0), hit);
    let with = run(2);
    assert!((with / hit - 1.5).abs() < 0.03, "{}", with / hit);
}

#[test]
fn bloodthrill_opens_overpower_on_hits_against_rend() {
    // No dodges at all. Rend goes on at 0 s; the swings at 3, 6 and 9 s hit a target with
    // Rend. Bloodthrill made certain (50% per rank, rank 2) opens the window each time:
    // Overpower at 3 s and again at 8 s (cooldown 5 s), none without the talent.
    let (mut d, mut c) = certain(900.0, 3.0, 10.0, &["rend", "overpower"]);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "overpower"), 0.0);
    take(&mut d, &mut c, "bloodthrill", 2);
    set_per_rank(&mut d, "bloodthrill", 50.0);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts_of(&r, "overpower"), 2.0);
    // Without Rend on the target the chance does nothing.
    c.rotation = vec!["overpower".into()];
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "overpower"), 0.0);
}

#[test]
fn slam_holds_the_swing_back_until_improved_slam() {
    // A 1 s weapon: 900 + 160 / 14 = 911.4286 a swing. Slam (cast 1.5 s) starts at 0 s after
    // the first swing and deals 900 + 11.4286 + 87 = 998.4286 when it lands. The swing due
    // at 1 s waits and the timer restarts at 1.5 s: swings at 0, 2.5 and 3.5 s.
    let (d, c) = certain(900.0, 1.0, 3.9, &["slam"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts_of(&r, "auto_attack"), 3.0);
    close(damage_of(&r, "slam"), 998.4285714285714);
    // Improved Slam rank 2: cast 1.0 s, and the swing goes on: swings at 0, 1, 2 and 3 s.
    let (mut d, mut c) = certain(900.0, 1.0, 3.9, &["slam"]);
    take(&mut d, &mut c, "improved_slam", 2);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts_of(&r, "auto_attack"), 4.0);
    close(damage_of(&r, "slam"), 998.4285714285714);
    // Cooldown 15 s becomes 10 s and the global cooldown 1.0 s: in 12 s, Slam at 0 and 10 s
    // (the second lands at 11 s), against one cast without the talent.
    let (d, c) = certain(900.0, 1.0, 12.0, &["slam"]);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "slam"), 1.0);
    let (mut d, mut c) = certain(900.0, 1.0, 12.0, &["slam"]);
    take(&mut d, &mut c, "improved_slam", 2);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "slam"), 2.0);
    // Rank 1: cooldown 12.5 s, cast 1.25 s: still one cast in 12 s.
    c.talents.insert("improved_slam".into(), 1);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "slam"), 1.0);
}

#[test]
fn spearing_strike_hits_giants_and_dragonkin_harder() {
    // 75% of 900 + 160 / 14 x 2.4 = 927.4286: 695.5714; against a Giant or Dragonkin 150%.
    let base = (900.0 + 160.0 / 14.0 * 2.4) * 0.75;
    for (creature, factor) in [
        (None, 1.0),
        (Some("Giant"), 2.0),
        (Some("dragonkin"), 2.0),
        (Some("Humanoid"), 1.0),
    ] {
        let (d, mut c) = certain(900.0, 3.0, 5.0, &["spearing_strike"]);
        c.fight.creature_type = creature.map(String::from);
        let r = simulate(&d, &c).unwrap();
        assert_eq!(casts_of(&r, "spearing_strike"), 1.0);
        close(damage_of(&r, "spearing_strike"), base * factor);
    }
}

#[test]
fn revenge_follows_an_avoided_attack_and_improved_revenge_adds_damage() {
    // The boss attacks every 2 s and every attack is avoided: windows at 2, 4, 6 and 8 s.
    // Revenge (5 s cooldown) is cast at 2 s and at 7 s (the window of 6 s): 2 x (153 + 0.225
    // x 160) = 2 x 189. Improved Revenge rank 3 is +60%.
    let run = |rank: u32, avoided: f64| {
        let (mut d, mut c) = certain(900.0, 3.0, 9.0, &["revenge"]);
        c.fight.boss_attacks = Some(forever_engine::BossAttacks {
            interval_seconds: 2.0,
            avoided_percent: avoided,
        });
        if rank > 0 {
            take(&mut d, &mut c, "improved_revenge", rank);
        }
        simulate(&d, &c).unwrap()
    };
    let r = run(0, 100.0);
    assert_eq!(casts_of(&r, "revenge"), 2.0);
    close(damage_of(&r, "revenge"), 378.0);
    close(damage_of(&run(3, 100.0), "revenge"), 378.0 * 1.6);
    // Nothing is avoided: Revenge is never usable.
    assert_eq!(casts_of(&run(0, 0.0), "revenge"), 0.0);
}

#[test]
fn enrage_adds_damage_for_twelve_seconds_after_a_hit_taken() {
    // The boss hits every 2 s, the chance made certain. Swings (934.2857) at 0, 3, 6 and 9 s
    // in a 10 s fight: the first hit at 2 s starts +10% (rank 5), up to 14 s: the swings
    // at 3, 6 and 9 s get it.
    let (mut d, mut c) = certain(900.0, 3.0, 10.0, &[]);
    take(&mut d, &mut c, "enrage", 5);
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == "enrage")
        .unwrap();
    t.effects.as_mut().unwrap().value[0].chance_percent = Some(100.0);
    c.fight.boss_attacks = Some(forever_engine::BossAttacks {
        interval_seconds: 2.0,
        avoided_percent: 0.0,
    });
    let swing = 900.0 + 160.0 / 14.0 * 3.0;
    close(
        damage_of(&simulate(&d, &c).unwrap(), "auto_attack"),
        swing * (1.0 + 3.0 * 1.1),
    );
    // Avoided attacks do no damage: no Enrage.
    c.fight.boss_attacks = Some(forever_engine::BossAttacks {
        interval_seconds: 2.0,
        avoided_percent: 100.0,
    });
    close(
        damage_of(&simulate(&d, &c).unwrap(), "auto_attack"),
        swing * 4.0,
    );
    // The boss never attacks: no Enrage.
    c.fight.boss_attacks = None;
    close(
        damage_of(&simulate(&d, &c).unwrap(), "auto_attack"),
        swing * 4.0,
    );
}

#[test]
fn shield_slam_needs_a_shield() {
    // 640 to 670 damage (655 average), 6 s cooldown: casts at 0 and 6 s in a 7 s fight.
    let (d, mut c) = certain(900.0, 3.0, 7.0, &["shield_slam"]);
    assert_eq!(casts_of(&simulate(&d, &c).unwrap(), "shield_slam"), 0.0);
    c.shield = true;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts_of(&r, "shield_slam"), 2.0);
    close(damage_of(&r, "shield_slam"), 1310.0);
}

/// Fixed-seed golden: an Arms warrior in Battle Stance with a two-hander, Rend, Overpower
/// (Bloodthrill, Improved Overpower), Slam, Spearing Strike and Enrage, with the normal
/// miss, dodge and crit tables. A changed number means the model changed.
#[test]
fn arms_rotation_golden() {
    let mut d = data();
    let mut c = Character::from_json(r#"{"class": "warrior", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(300.0, 3.4, "two_handed_sword"));
    c.gear_crit_percent = 10.0;
    c.gear_hit_percent = 6.0;
    c.gear_attack_power = 900.0;
    c.target_level_diff = 3;
    c.stance = Some("battle".into());
    c.fight.target_armor = 3731.0;
    c.fight.iterations = 200;
    c.fight.duration_seconds = 120.0;
    c.fight.boss_attacks = Some(forever_engine::BossAttacks {
        interval_seconds: 2.0,
        avoided_percent: 0.0,
    });
    free_talents(
        &mut d,
        &[
            "bloodthrill",
            "improved_overpower",
            "improved_rend",
            "improved_slam",
            "improved_tactical_mastery",
            "two_handed_weapon_specialization",
            "enrage",
            "spearing_strike",
            "mortal_strike",
            "focused_rage",
        ],
    );
    for (t, r) in [
        ("bloodthrill", 2),
        ("improved_overpower", 2),
        ("improved_rend", 3),
        ("improved_slam", 2),
        ("two_handed_weapon_specialization", 3),
        ("enrage", 5),
        ("spearing_strike", 1),
        ("mortal_strike", 1),
        ("focused_rage", 3),
    ] {
        c.talents.insert(t.into(), r);
    }
    c.rotation = [
        "rend",
        "mortal_strike",
        "overpower",
        "spearing_strike",
        "slam",
        "heroic_strike",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let a = simulate(&d, &c).unwrap();
    let b = simulate(&d, &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!((a.dps_mean - ARMS_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const ARMS_DPS: f64 = 205.12848854278087;
