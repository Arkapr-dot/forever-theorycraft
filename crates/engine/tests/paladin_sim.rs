//! Paladin mechanics: Seals, Judgement, Holy Strike, Hammer of Wrath, Consecration, mana.
//! Every case is hand-calculated with a plain character that always hits for a fixed amount.

use forever_engine::stats::Weapon;
use forever_engine::{Character, ClassData, SimResult, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/paladin/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/paladin/talents.json"))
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

/// No miss, dodge, glance, crit or armor, a character without race and gear: attack power
/// 3 x 60 - 20 = 160, 3000 mana that does not regenerate, one two-handed weapon of `damage`
/// and `speed`, so every swing deals damage + 160 / 14 x speed.
fn certain(damage: f64, speed: f64, seconds: f64, rotation: &[&str]) -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
        "spirit_regen_base",
        "spirit_regen_per_spirit",
        "spirit_regen_low_below",
    ] {
        set(&mut d, name, 0.0);
    }
    for a in d.abilities.values_mut() {
        a.value.talent = None;
    }
    let mut c = Character::from_json(r#"{"class": "paladin", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(damage, speed));
    c.two_handed = true;
    c.mana = 3000.0;
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = seconds;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    (d, c)
}

fn damage_of(r: &SimResult, name: &str) -> f64 {
    r.sources.iter().find(|s| s.name == name).unwrap().damage
}

/// Makes a Seal's or Judgement's damage range a single number at every rank.
fn fix_range(d: &mut ClassData, name: &str, damage: f64) {
    let a = &mut d.abilities.get_mut(name).unwrap().value;
    if let Some(r) = a.holy_damage.as_mut() {
        *r = [damage, damage];
    }
    for rank in a.ranks.iter_mut() {
        if rank.holy_damage.is_some() {
            rank.holy_damage = Some([damage, damage]);
        }
    }
}

#[test]
fn seal_of_righteousness_scales_with_weapon_speed() {
    // Rank 8: 23 at a 1.2 s weapon and 76 at a 4.0 s one, linear between: at 3.0 s
    // 23 + 53 x 1.8 / 2.8. The swing at 0 s comes before the Seal, so 3, 6 and 9 s hit.
    let (d, c) = certain(100.0, 3.0, 10.0, &["seal_of_righteousness"]);
    let r = simulate(&d, &c).unwrap();
    let hit = 23.0 + 53.0 * 1.8 / 2.8;
    close(damage_of(&r, "seal_of_righteousness"), 3.0 * hit);
    // White swings are unchanged: 100 + 160 / 14 x 3 at 0, 3, 6 and 9 s.
    close(
        damage_of(&r, "auto_attack"),
        4.0 * (100.0 + 160.0 / 14.0 * 3.0),
    );
    close(r.sources[1].casts, 1.0);
}

#[test]
fn seal_of_command_deals_70_percent_of_weapon_damage_as_holy() {
    // Seven procs a minute at a 3 s weapon is 35%; 60 a minute always procs. A swing's
    // normal weapon damage is 100 + 160 / 14 x 3 (not normalized, no armor).
    let (mut d, c) = certain(100.0, 3.0, 10.0, &["seal_of_command"]);
    let r = simulate(&d, &c).unwrap();
    assert!(damage_of(&r, "seal_of_command") < 3.0 * 0.7 * (100.0 + 160.0 / 14.0 * 3.0));
    d.abilities
        .get_mut("seal_of_command")
        .unwrap()
        .value
        .seal_hit
        .as_mut()
        .unwrap()
        .procs_per_minute = Some(60.0);
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "seal_of_command"),
        3.0 * 0.7 * (100.0 + 160.0 / 14.0 * 3.0),
    );
}

/// Seal hits per swing over many iterations at a 3 s weapon in a 10 s fight: swings at
/// 3, 6 and 9 s come after the Seal at 0 s.
fn seal_rate(ppm: f64) -> f64 {
    let (mut d, mut c) = certain(100.0, 3.0, 10.0, &["seal_of_command"]);
    d.abilities
        .get_mut("seal_of_command")
        .unwrap()
        .value
        .seal_hit
        .as_mut()
        .unwrap()
        .procs_per_minute = Some(ppm);
    c.fight.iterations = 20000;
    let r = simulate(&d, &c).unwrap();
    let row = r
        .sources
        .iter()
        .find(|s| s.name == "seal_of_command")
        .unwrap();
    (row.hits + row.crits) / 3.0
}

#[test]
fn seal_of_command_procs_seven_per_minute_at_a_three_second_weapon() {
    // 7 x 3 / 60 = 35%. 60000 swings give a standard error of 0.002; four of them either way.
    let rate = seal_rate(7.0);
    assert!((rate - 0.35).abs() < 0.008, "{rate}");
    // 19 x 3 / 60 = 95%, 20 x 3 / 60 = 100%: a roll below 100 always procs.
    assert!((seal_rate(19.0) - 0.95).abs() < 0.004);
    close(seal_rate(20.0), 1.0);
}

#[test]
fn seal_damage_ignores_armor() {
    let run = |armor: f64| {
        let (mut d, mut c) = certain(
            100.0,
            3.0,
            10.0,
            &["seal_of_righteousness", "seal_of_command"],
        );
        d.abilities
            .get_mut("seal_of_command")
            .unwrap()
            .value
            .seal_hit
            .as_mut()
            .unwrap()
            .procs_per_minute = Some(60.0);
        c.fight.target_armor = armor;
        let r = simulate(&d, &c).unwrap();
        (
            damage_of(&r, "seal_of_righteousness"),
            damage_of(&r, "seal_of_command"),
            damage_of(&r, "auto_attack"),
        )
    };
    let (sor0, soc0, white0) = run(0.0);
    let (sor, soc, white) = run(6000.0);
    close(sor, sor0);
    close(soc, soc0);
    assert!(white < white0); // the white swings do meet armor
}

#[test]
fn seal_speed_interpolation_stays_in_its_range() {
    // Rank 8 is 23 to 76 between 1.2 s and 4.0 s weapons: a 5 s weapon gets 76, not more.
    let (d, c) = certain(100.0, 5.0, 11.0, &["seal_of_righteousness"]);
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "seal_of_righteousness"), 2.0 * 76.0);
}

#[test]
fn seals_exclude_each_other() {
    // Righteousness at 0 s, Command at 1.5 s ends it, Righteousness again at 3 s ends
    // Command: the two cover the fight of 3.1 s once, not twice.
    let (d, c) = certain(
        100.0,
        3.0,
        3.1,
        &["seal_of_righteousness", "seal_of_command"],
    );
    let r = simulate(&d, &c).unwrap();
    let up = |n: &str| r.buffs.iter().find(|b| b.name == n).unwrap().uptime_percent;
    close(up("seal_of_righteousness") + up("seal_of_command"), 100.0);
    close(up("seal_of_command"), 100.0 * 1.5 / 3.1);
}

#[test]
fn judgement_needs_its_seal_in_the_rotation() {
    let (d, c) = certain(100.0, 3.0, 10.0, &["judgement_of_righteousness"]);
    let e = simulate(&d, &c).unwrap_err();
    assert!(
        e.contains("needs seal_of_righteousness in the rotation"),
        "{e}"
    );
}

#[test]
fn judgement_adds_spell_damage_and_does_not_consume_the_seal() {
    // Holy damage 170 plus 1.5 / 3.5 of 100 spell damage, once in 5 s (10 s cooldown),
    // at 1.5 s, after the Seal's global cooldown.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        5.0,
        &["seal_of_righteousness", "judgement_of_righteousness"],
    );
    fix_range(&mut d, "judgement_of_righteousness", 170.0);
    c.gear_spell_power = 100.0;
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "judgement_of_righteousness"),
        170.0 + 1.5 / 3.5 * 100.0,
    );
    // The Seal is still up for the swing at 3 s.
    assert!(damage_of(&r, "seal_of_righteousness") > 0.0);
    // The log shows the Judgement at 1.5 s.
    let first = r
        .log
        .iter()
        .find(|e| e.source == "judgement_of_righteousness")
        .unwrap();
    close(first.time, 1.5);
}

#[test]
fn judgement_crits_for_spell_damage_with_spell_crit_not_melee_crit() {
    // 100% spell crit from gear, no melee crit: the Judgement crits for the spell
    // multiplier 1.5, the white swings never crit.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        5.0,
        &["seal_of_righteousness", "judgement_of_righteousness"],
    );
    fix_range(&mut d, "judgement_of_righteousness", 170.0);
    c.gear_spell_crit_percent = 100.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "judgement_of_righteousness"), 170.0 * 1.5);
    let j = r
        .sources
        .iter()
        .find(|s| s.name == "judgement_of_righteousness")
        .unwrap();
    close(j.crits, 1.0);
    close(r.sources[0].crits, 0.0);
    // The Seal's hit at 3 s crits for 1.5 too (rank 8 at a 3 s weapon).
    close(
        damage_of(&r, "seal_of_righteousness"),
        (23.0 + 53.0 * 1.8 / 2.8) * 1.5,
    );
}

#[test]
fn holy_strike_adds_holy_damage_that_ignores_armor() {
    // Rank 8: 50% weapon damage, normalized to 3.3 s with a two-hander, plus 93 Holy.
    let (mut d, mut c) = certain(100.0, 3.0, 5.0, &["holy_strike"]);
    fix_range(&mut d, "holy_strike", 93.0);
    let weapon_part = 0.5 * (100.0 + 160.0 / 14.0 * 3.3);
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "holy_strike"), weapon_part + 93.0);
    // Armor 5500 at level 60 is half: only the weapon part is halved.
    c.fight.target_armor = 5500.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "holy_strike"), weapon_part * 0.5 + 93.0);
    // A one-hander normalizes to 2.4 s.
    c.fight.target_armor = 0.0;
    c.two_handed = false;
    c.weapon.as_mut().unwrap().kind = "sword".into();
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "holy_strike"),
        0.5 * (100.0 + 160.0 / 14.0 * 2.4) + 93.0,
    );
}

#[test]
fn holy_strike_can_fire_the_seal() {
    // Holy Strike lands at 1.5 s after the Seal and triggers it like a swing: four hits
    // (1.5, 3, 6, 9 s) of the Seal at a 3 s weapon.
    let (d, c) = certain(100.0, 3.0, 10.0, &["seal_of_righteousness", "holy_strike"]);
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "seal_of_righteousness"),
        4.0 * (23.0 + 53.0 * 1.8 / 2.8),
    );
}

#[test]
fn hammer_of_wrath_waits_for_the_last_fifth_of_the_fight() {
    // 10 s fight: usable from 8 s, a 1 s cast lands at 9 s: 500 plus 1.0 / 3.5 of 70.
    let (mut d, mut c) = certain(100.0, 3.0, 10.0, &["hammer_of_wrath"]);
    fix_range(&mut d, "hammer_of_wrath", 500.0);
    c.gear_spell_power = 70.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "hammer_of_wrath"), 500.0 + 1.0 / 3.5 * 70.0);
    let cast = r
        .log
        .iter()
        .find(|e| e.source == "hammer_of_wrath" && e.event == "cast start")
        .unwrap();
    close(cast.time, 8.0);
}

#[test]
fn consecration_ticks_312_damage_plus_spell_power() {
    // Rank 5: 96 + 216 over 8 ticks, plus 0.336 of 100 spell damage over the same ticks.
    let (d, mut c) = certain(100.0, 3.0, 8.5, &["consecration"]);
    c.gear_spell_power = 100.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "consecration"), 312.0 + 0.336 * 100.0);
    close(r.sources[1].ticks, 8.0);
}

#[test]
fn mana_costs_and_benediction() {
    // Rank 5 Seal of Command costs 210; Judgement rank 5 costs 6% of the level 60 base
    // mana (a character without a race: its mana, 3000 here). Nothing regenerates, so the sample at 5 s shows the costs.
    let (d, c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 210.0 - 0.06 * 3000.0);
    // Benediction rank 5 takes 10% off both.
    let (d, mut c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    c.talents.insert("benediction".into(), 5);
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 0.9 * (210.0 + 0.06 * 3000.0));
}

#[test]
fn holy_conduit_and_benediction_add_up_on_consecration() {
    // Assumption: the discounts add (Benediction rank 5 -10%, Holy Conduit rank 2 -40%),
    // so Consecration (565) costs half, not 0.9 x 0.6.
    let (d, mut c) = certain(100.0, 3.0, 6.0, &["consecration"]);
    let mut d = d;
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        t.tier = 0;
        t.requires = None;
    }
    c.talents.insert("benediction".into(), 5);
    c.talents
        .insert("calc_paladin_retribution_holy_conduit".into(), 2);
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 565.0 * 0.5);
}

#[test]
fn an_ability_without_mana_is_not_cast() {
    let (d, mut c) = certain(100.0, 3.0, 6.0, &["seal_of_righteousness"]);
    c.mana = 100.0; // the Seal costs 200
    let r = simulate(&d, &c).unwrap();
    close(r.sources[1].casts, 0.0);
}

#[test]
fn seal_of_the_crusader_gives_attack_power_and_speed_but_less_damage() {
    // 325 attack power at rank 6, 40% faster swings, 29% less damage. The first swing at
    // 0 s is before the Seal; then swings at 2.0, 2.0 + 2.0 / 1.4 and one more by 5 s.
    let (d, c) = certain(100.0, 2.0, 5.0, &["seal_of_the_crusader"]);
    let r = simulate(&d, &c).unwrap();
    let plain = 100.0 + 160.0 / 14.0 * 2.0;
    let buffed = 0.71 * (100.0 + (160.0 + 325.0) / 14.0 * 2.0);
    close(damage_of(&r, "auto_attack"), plain + 3.0 * buffed);
}

#[test]
fn improved_seals_and_two_handed_specialization_multiply_the_seal() {
    // Improved Seals rank 5: +15%; Two-Handed Weapon Specialization rank 3: +6% with a
    // two-hander. Neither counts one-handed.
    let (mut d, mut c) = certain(100.0, 3.0, 10.0, &["seal_of_righteousness"]);
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        t.tier = 0;
        t.requires = None;
    }
    c.talents.insert("improved_seals".into(), 5);
    c.talents
        .insert("two_handed_weapon_specialization".into(), 3);
    let hit = 3.0 * (23.0 + 53.0 * 1.8 / 2.8);
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "seal_of_righteousness"), hit * 1.15 * 1.06);
    c.two_handed = false;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "seal_of_righteousness"), hit * 1.15);
}

#[test]
fn judgement_cooldown_talent_and_the_group() {
    // Improved Judgement rank 2: 8 s cooldown, so 1.5, 9.5 and 17.5 s in 20 s.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        20.0,
        &["seal_of_righteousness", "judgement_of_righteousness"],
    );
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        t.tier = 0;
        t.requires = None;
    }
    c.talents.insert("improved_judgement".into(), 2);
    let r = simulate(&d, &c).unwrap();
    close(r.sources[2].casts, 3.0);
}

/// Lets every talent be taken without its tree points (the tests give one talent at a time).
fn free_talents(d: &mut ClassData) {
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        t.tier = 0;
        t.requires = None;
    }
}

#[test]
fn judgement_of_the_crusader_adds_spell_damage_and_melee_hits_keep_it_up() {
    // Rank 6: 161 more Holy damage taken for 40 s, counted as spell damage. The Seal is cast
    // at 0 s, the Judgement at 1.5 s (only once: its cooldown is longer than the fight) and
    // Consecration at 3 s and again at 63 s, long after the 40 s ran out unless the swings
    // (every 2.14 s with the Seal's haste) refreshed it. Each Consecration is 8 ticks of
    // 312 plus 0.336 of (100 + 161).
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        72.0,
        &[
            "seal_of_the_crusader",
            "judgement_of_the_crusader",
            "consecration",
        ],
    );
    d.abilities.get_mut("consecration").unwrap().value.cooldown = 60.0;
    d.abilities
        .get_mut("judgement_of_the_crusader")
        .unwrap()
        .value
        .cooldown = 1000.0;
    c.gear_spell_power = 100.0;
    c.mana = 5000.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "consecration"), 2.0 * (312.0 + 0.336 * 261.0));
}

#[test]
fn judgement_of_the_crusader_ends_without_melee_hits() {
    // No weapon swings (the Seal is the only thing that ever hits): without a refresh the
    // debuff of 40 s is over at the second Consecration at 63 s. A Judgement that never
    // lands does nothing either, so only the first Consecration gets the 161.
    let (mut d, mut c) = certain(
        100.0,
        100.0, // one swing every 100 s: none after the Seal
        72.0,
        &[
            "seal_of_the_crusader",
            "judgement_of_the_crusader",
            "consecration",
        ],
    );
    d.abilities.get_mut("consecration").unwrap().value.cooldown = 60.0;
    d.abilities
        .get_mut("judgement_of_the_crusader")
        .unwrap()
        .value
        .cooldown = 1000.0;
    c.gear_spell_power = 100.0;
    c.mana = 5000.0;
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "consecration"),
        (312.0 + 0.336 * 261.0) + (312.0 + 0.336 * 100.0),
    );
}

#[test]
fn sanctified_judgement_returns_part_of_the_seals_cost() {
    // Rank 3: always, 60% of Seal of Command's 210. The Seal costs 210, the Judgement 6% of
    // 3000, nothing regenerates.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    free_talents(&mut d);
    c.talents.insert("sanctified_judgement".into(), 3);
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 210.0 - 0.06 * 3000.0 + 0.6 * 210.0);
}

#[test]
fn sanctified_judgement_uses_the_seal_cost_after_benediction() {
    // Benediction rank 5: the Seal and the Judgement cost 10% less, and so does the return.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    free_talents(&mut d);
    c.talents.insert("sanctified_judgement".into(), 3);
    c.talents.insert("benediction".into(), 5);
    let r = simulate(&d, &c).unwrap();
    close(
        r.mana[1].mana,
        3000.0 - 0.9 * (210.0 + 0.06 * 3000.0) + 0.6 * 0.9 * 210.0,
    );
}

#[test]
fn vengeance_adds_a_stack_per_crit() {
    // Every swing crits. Plain damage is the same without the talent; with rank 3 the swings
    // at 3, 6 and 9 s carry 1, 2 and 3 stacks of 3%, the one at 0 s none.
    let crit = |d: &mut ClassData| set(d, "base_crit_percent", 100.0);
    let (mut d, c) = certain(100.0, 3.0, 10.0, &[]);
    crit(&mut d);
    let plain = damage_of(&simulate(&d, &c).unwrap(), "auto_attack");
    let (mut d, mut c) = certain(100.0, 3.0, 10.0, &[]);
    crit(&mut d);
    free_talents(&mut d);
    c.talents.insert("vengeance".into(), 3);
    let r = simulate(&d, &c).unwrap();
    close(
        damage_of(&r, "auto_attack"),
        plain / 4.0 * (1.0 + 1.03 + 1.06 + 1.09),
    );
}

#[test]
fn vengeance_stops_at_five_stacks_and_runs_out() {
    // Rank 1 (1% a stack), a swing every 1 s that always crits: the seventh swing carries
    // five stacks, not six. Swings at 0 to 9 s: 1, 1.01, ... 1.05, 1.05, 1.05, 1.05, 1.05.
    let (mut d, mut c) = certain(100.0, 1.0, 9.5, &[]);
    set(&mut d, "base_crit_percent", 100.0);
    free_talents(&mut d);
    let plain = damage_of(&simulate(&d, &c).unwrap(), "auto_attack") / 10.0;
    c.talents.insert("vengeance".into(), 1);
    let r = simulate(&d, &c).unwrap();
    let sum: f64 = [0, 1, 2, 3, 4, 5, 5, 5, 5, 5]
        .iter()
        .map(|&n| 1.0 + 0.01 * n as f64)
        .sum();
    close(damage_of(&r, "auto_attack"), plain * sum);
}

#[test]
fn unsealed_wrath_fires_the_stored_seal_under_another_seal() {
    // A 4 s weapon (Righteousness hits 76), Seal of Righteousness at 0 s, Command at 1.5 s,
    // Righteousness again at 3 s, Command at 4.5 s... The swing at 4 s is under
    // Righteousness (stores a copy), the swing at 8 s under Command (7.5 s): the stored copy
    // fires once more at 8 s (100% chance), so Righteousness deals 2 x 76 instead of 76.
    let run = |rank: u32| {
        let (mut d, mut c) = certain(
            100.0,
            4.0,
            10.0,
            &["seal_of_righteousness", "seal_of_command"],
        );
        free_talents(&mut d);
        d.abilities
            .get_mut("seal_of_command")
            .unwrap()
            .value
            .seal_hit
            .as_mut()
            .unwrap()
            .procs_per_minute = Some(60.0);
        if rank > 0 {
            c.talents.insert("unsealed_wrath".into(), rank);
        }
        simulate(&d, &c).unwrap()
    };
    close(damage_of(&run(0), "seal_of_righteousness"), 76.0);
    let r = run(1);
    close(damage_of(&r, "seal_of_righteousness"), 2.0 * 76.0);
    // Command's own hit at 8 s is the same with and without it.
    close(
        damage_of(&r, "seal_of_command"),
        damage_of(&run(0), "seal_of_command"),
    );
}

#[test]
fn divine_precision_lowers_the_spell_miss_chance() {
    // 9% miss; rank 2 takes 8 points off. 20000 Judgements: standard error 0.002 at 9%.
    let rate = |rank: u32| {
        let (mut d, mut c) = certain(
            100.0,
            3.0,
            3.0,
            &["seal_of_righteousness", "judgement_of_righteousness"],
        );
        set(&mut d, "base_miss_percent", 9.0);
        free_talents(&mut d);
        if rank > 0 {
            c.talents.insert("divine_precision".into(), rank);
        }
        c.fight.iterations = 20000;
        let r = simulate(&d, &c).unwrap();
        let j = r
            .sources
            .iter()
            .find(|s| s.name == "judgement_of_righteousness")
            .unwrap();
        j.misses / j.casts
    };
    let plain = rate(0);
    assert!((plain - 0.09).abs() < 0.008, "{plain}");
    let with = rate(2);
    assert!((with - 0.01).abs() < 0.005, "{with}");
}

#[test]
fn consecrated_ground_raises_holy_spells_while_consecration_runs() {
    // Rank 2: +10% from the Consecration at 0 s (8 s long) on the Holy Shock at 1.5 s and on
    // Consecration's own ticks; the Holy Shock at 11.5 s is outside it. Holy Shock hits
    // 340 plus 1.5 / 3.5 of 100.
    let (mut d, mut c) = certain(100.0, 3.0, 13.0, &["consecration", "holy_shock"]);
    free_talents(&mut d);
    fix_range(&mut d, "holy_shock", 340.0);
    d.abilities.get_mut("consecration").unwrap().value.cooldown = 1000.0;
    c.talents.insert("consecrated_ground".into(), 2);
    c.gear_spell_power = 100.0;
    let r = simulate(&d, &c).unwrap();
    let shock = 340.0 + 1.5 / 3.5 * 100.0;
    close(damage_of(&r, "holy_shock"), shock * 1.1 + shock);
    close(damage_of(&r, "consecration"), (312.0 + 33.6) * 1.1);
}

#[test]
fn consecrated_ground_does_not_touch_holy_strike_or_the_seals_of_a_weapon_strike() {
    // Holy Strike is a weapon strike: its Holy part is not a spell, so it keeps its damage.
    let run = |rank: u32| {
        let (mut d, mut c) = certain(100.0, 3.0, 3.0, &["consecration", "holy_strike"]);
        free_talents(&mut d);
        if rank > 0 {
            c.talents.insert("consecrated_ground".into(), rank);
        }
        damage_of(&simulate(&d, &c).unwrap(), "holy_strike")
    };
    close(run(2), run(0));
}

#[test]
fn champion_of_the_light_shortens_the_hammer_of_wrath_cast() {
    // Rank 5: -1.0 s, so the 1 s cast is instant: the hit lands at 8 s, not 9 s.
    let land = |rank: u32| {
        let (mut d, mut c) = certain(100.0, 3.0, 10.0, &["hammer_of_wrath"]);
        free_talents(&mut d);
        if rank > 0 {
            c.talents.insert("champion_of_the_light".into(), rank);
        }
        let r = simulate(&d, &c).unwrap();
        r.log
            .iter()
            .find(|e| e.source == "hammer_of_wrath" && (e.event == "hit" || e.event == "crit"))
            .unwrap()
            .time
    };
    close(land(0), 9.0);
    close(land(5), 8.0);
    close(land(3), 8.4 + 0.0); // 1.0 - 0.6 = 0.4 s cast, started at 8 s
}

#[test]
fn reverence_keeps_part_of_the_regeneration_while_casting() {
    // 10 mana a tick from spirit. The Seal at 0 s spends mana, so the ticks within five
    // seconds give nothing; rank 2 lets 30% through.
    let run = |rank: u32| {
        let (mut d, mut c) = certain(100.0, 3.0, 6.0, &["seal_of_righteousness"]);
        free_talents(&mut d);
        set(&mut d, "spirit_regen_base", 10.0);
        if rank > 0 {
            c.talents.insert("reverence".into(), rank);
        }
        simulate(&d, &c).unwrap().mana[1].mana
    };
    // Ticks every 2 s: at 2 and 4 s the Seal's cost is still within five seconds of the
    // sample at 5 s, so rank 2 gives 2 x 10 x 30%.
    close(run(0), 3000.0 - 200.0);
    close(run(2) - run(0), 2.0 * 10.0 * 0.3);
}

#[test]
fn divine_intellect_adds_intellect_spell_crit_and_mana() {
    let (mut d, mut c) = certain(100.0, 3.0, 5.0, &[]);
    free_talents(&mut d);
    c.intellect = 100.0;
    let base = derive_stats(&d, &c).unwrap();
    c.talents
        .insert("calc_paladin_holy_divine_intellect".into(), 5);
    let more = derive_stats(&d, &c).unwrap();
    close(more.intellect, 110.0);
    close(more.mana - base.mana, 10.0 * 15.0);
    assert!(more.spell_crit_percent > base.spell_crit_percent);
}

#[test]
fn exorcism_needs_an_undead_or_demon_boss_and_purifying_power_shortens_its_cooldown() {
    let (d, c) = certain(100.0, 3.0, 29.9, &["exorcism"]);
    let e = simulate(&d, &c).unwrap_err();
    assert!(e.contains("only hits undead or demon"), "{e}");
    // Rank 2: 15 s less 33% is 10.05 s, so casts at 0, 10.05 and 20.1 s; plain 0 and 15.
    let run = |rank: u32| {
        let (mut d, mut c) = certain(100.0, 3.0, 29.9, &["exorcism"]);
        free_talents(&mut d);
        fix_range(&mut d, "exorcism", 500.0);
        c.fight.creature_type = Some("Undead".into());
        c.gear_spell_power = 70.0;
        if rank > 0 {
            c.talents.insert("purifying_power".into(), rank);
        }
        damage_of(&simulate(&d, &c).unwrap(), "exorcism")
    };
    let hit = 500.0 + 1.5 / 3.5 * 70.0;
    close(run(0), 2.0 * hit);
    close(run(2), 3.0 * hit);
}

#[test]
fn holy_wrath_hits_the_boss_with_a_two_second_cast() {
    let (mut d, mut c) = certain(100.0, 3.0, 10.0, &["holy_wrath"]);
    fix_range(&mut d, "holy_wrath", 500.0);
    c.fight.creature_type = Some("Demon".into());
    c.gear_spell_power = 70.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "holy_wrath"), 500.0 + 2.0 / 3.5 / 2.0 * 70.0);
}

#[test]
fn swift_judgement_is_a_second_judgement_on_its_own_cooldown() {
    // Judgement at 1.5 s and 11.5 s, Swift Judgement at 3 s (60 s cooldown): three hits of
    // 170 in 12 s, and the Seal stays.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        12.0,
        &[
            "seal_of_righteousness",
            "judgement_of_righteousness",
            "swift_judgement_of_righteousness",
        ],
    );
    free_talents(&mut d);
    for n in [
        "judgement_of_righteousness",
        "swift_judgement_of_righteousness",
    ] {
        fix_range(&mut d, n, 170.0);
    }
    c.talents.insert("swift_judgement".into(), 1);
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "judgement_of_righteousness"), 2.0 * 170.0);
    close(damage_of(&r, "swift_judgement_of_righteousness"), 170.0);
}

#[test]
fn seal_of_the_crusader_does_not_cut_spells_or_judgements() {
    // The -29% is on white swings and weapon strikes only. Judgement of the Crusader deals
    // no damage; Holy Shock (340 plus 1.5 / 3.5 of 100, cast at 3 s) is not cut, and Holy
    // Strike (weapon part and Holy part) is.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        4.0,
        &["seal_of_the_crusader", "holy_shock", "holy_strike"],
    );
    fix_range(&mut d, "holy_shock", 340.0);
    fix_range(&mut d, "holy_strike", 50.0);
    c.gear_spell_power = 100.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "holy_shock"), 340.0 + 1.5 / 3.5 * 100.0);
    // Holy Strike at 3 s: 50% of a normalized hit (3.3 s weapon speed) plus 50, times 0.71.
    close(
        damage_of(&r, "holy_strike"),
        0.71 * (0.5 * (100.0 + (160.0 + 325.0) / 14.0 * 3.3) + 50.0),
    );
}

#[test]
fn champion_of_the_light_gives_spell_damage_from_intellect() {
    // 12% of intellect per rank: 100 intellect gives 12 at rank 1 and 60 at rank 5.
    let (mut d, mut c) = certain(100.0, 3.0, 5.0, &[]);
    free_talents(&mut d);
    c.intellect = 100.0;
    close(derive_stats(&d, &c).unwrap().spell_power, 0.0);
    c.talents.insert("champion_of_the_light".into(), 1);
    close(derive_stats(&d, &c).unwrap().spell_power, 12.0);
    c.talents.insert("champion_of_the_light".into(), 5);
    close(derive_stats(&d, &c).unwrap().spell_power, 60.0);
    c.gear_spell_power = 10.0;
    close(derive_stats(&d, &c).unwrap().spell_power, 70.0);
}

#[test]
fn vengeance_stacks_last_30_seconds() {
    // Rank 1, every swing crits. A 35 s weapon: each stack is gone before the next swing, so
    // no swing is raised. A 25 s weapon: swings at 0, 25 and 50 s carry 0, 1 and 2 stacks.
    let run = |speed: f64, secs: f64, rank: u32| {
        let (mut d, mut c) = certain(100.0, speed, secs, &[]);
        set(&mut d, "base_crit_percent", 100.0);
        free_talents(&mut d);
        if rank > 0 {
            c.talents.insert("vengeance".into(), rank);
        }
        damage_of(&simulate(&d, &c).unwrap(), "auto_attack")
    };
    close(run(35.0, 75.0, 1), run(35.0, 75.0, 0));
    close(
        run(25.0, 60.0, 1),
        run(25.0, 60.0, 0) / 3.0 * (1.0 + 1.01 + 1.02),
    );
}

#[test]
fn unsealed_wrath_holds_three_stacks_and_each_rolls_its_chance() {
    // A 0.4 s weapon; Righteousness is up 0 to 1.5 s and 3 to 4.5 s, Command 1.5 to 3 s and
    // from 4.5 s (the Seals alternate every 1.5 s). Swings 0.4, 0.8, 1.2 store Righteousness
    // (3 stacks); 1.6 fires it 3 times. Swings 1.6, 2.0, 2.4, 2.8 store Command, capped at 3,
    // so 3.2 fires it 3 times, not 4. Swings 3.2, 3.6, 4.0, 4.4 store Righteousness, which
    // fires 3 times at 4.8 s. Righteousness: 7 own hits + 6 stored = 13; Command (100%
    // chance): 5 own + 3 stored = 8; without the talent 7 and 5.
    let run = |rank: u32, ppm: f64, iterations: u32| {
        let (mut d, mut c) = certain(
            100.0,
            0.4,
            5.0,
            &["seal_of_righteousness", "seal_of_command"],
        );
        free_talents(&mut d);
        d.abilities
            .get_mut("seal_of_command")
            .unwrap()
            .value
            .seal_hit
            .as_mut()
            .unwrap()
            .procs_per_minute = Some(ppm);
        if rank > 0 {
            c.talents.insert("unsealed_wrath".into(), rank);
        }
        c.fight.iterations = iterations;
        let r = simulate(&d, &c).unwrap();
        let n = |name: &str| {
            let s = r.sources.iter().find(|s| s.name == name).unwrap();
            s.hits + s.crits
        };
        (n("seal_of_righteousness"), n("seal_of_command"))
    };
    let (sor, soc) = run(0, 150.0, 2);
    close(sor, 7.0);
    close(soc, 5.0);
    let (sor, soc) = run(1, 150.0, 2);
    close(sor, 13.0);
    close(soc, 8.0);
    // Command at 50% (75 a minute at 0.4 s): 5 own and 3 stored rolls, 8 x 0.5 on average.
    let (_, soc) = run(1, 75.0, 20000);
    assert!((soc - 4.0).abs() < 0.06, "{soc}");
}

#[test]
fn unsealed_wrath_copies_last_15_seconds() {
    // A 13 s weapon: the swing at 13 s is under Righteousness (cast 12 s), the one at 26 s
    // under Command (25.5 s), 13 s later: the stored copy fires, so 2 Righteousness hits.
    // A 16 s weapon: 16 s under Righteousness (15 s), 32 s under Command (31.5 s), 16 s
    // later: the copy is gone, so 1 hit.
    let run = |speed: f64, secs: f64| {
        let (mut d, mut c) = certain(
            100.0,
            speed,
            secs,
            &["seal_of_righteousness", "seal_of_command"],
        );
        free_talents(&mut d);
        c.talents.insert("unsealed_wrath".into(), 1);
        let r = simulate(&d, &c).unwrap();
        let s = r
            .sources
            .iter()
            .find(|s| s.name == "seal_of_righteousness")
            .unwrap();
        s.hits + s.crits
    };
    close(run(13.0, 35.0), 2.0);
    close(run(16.0, 40.0), 1.0);
}

#[test]
fn sanctified_judgement_chance_by_rank() {
    // Mana for the Seal (210), one Judgement (a fixed 90.72 here) and 60 over; nothing
    // regenerates and the Seal lasts the whole fight. Rank 1: 33% to get 42 back, which makes
    // a second cast (102 >= 90.72) and no third: 1 + 0.33 casts. Rank 2: 66% to get 84 back
    // each time, so each cast brings the next with that chance: about 1 / (1 - 0.66).
    let casts = |rank: u32| {
        let (mut d, mut c) = certain(
            100.0,
            3.0,
            150.0,
            &["seal_of_command", "judgement_of_command"],
        );
        free_talents(&mut d);
        d.abilities
            .get_mut("seal_of_command")
            .unwrap()
            .value
            .buff
            .as_mut()
            .unwrap()
            .duration = 1000.0;
        c.talents.insert("sanctified_judgement".into(), rank);
        // A fixed Judgement cost of 90.72, so the mana left decides the casts.
        let j = &mut d.abilities.get_mut("judgement_of_command").unwrap().value;
        j.mana_cost_base_percent = 0.0;
        j.mana_cost = 90.72;
        c.mana = 210.0 + 90.72 + 60.0;
        c.fight.iterations = 20000;
        let r = simulate(&d, &c).unwrap();
        r.sources
            .iter()
            .find(|s| s.name == "judgement_of_command")
            .unwrap()
            .casts
    };
    let one = casts(1);
    assert!((one - 1.33).abs() < 0.02, "{one}");
    let two = casts(2);
    assert!((two - 1.0 / (1.0 - 0.66)).abs() < 0.1, "{two}");
}

#[test]
fn swift_judgement_costs_six_percent_of_base_mana() {
    // Seal of Righteousness rank 8 (200) and the Swift Judgement at 1.5 s.
    let (mut d, mut c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_righteousness", "swift_judgement_of_righteousness"],
    );
    free_talents(&mut d);
    c.talents.insert("swift_judgement".into(), 1);
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 200.0 - 0.06 * 3000.0);
}

#[test]
fn derived_stats_of_a_two_hander_use_the_longer_normalized_speed() {
    let (d, mut c) = certain(100.0, 3.0, 5.0, &[]);
    let s = derive_stats(&d, &c).unwrap();
    close(s.melee.as_ref().unwrap().normalized_speed, 3.3);
    c.two_handed = false;
    c.weapon.as_mut().unwrap().kind = "sword".into();
    let s = derive_stats(&d, &c).unwrap();
    close(s.melee.as_ref().unwrap().normalized_speed, 2.4);
}

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/human-paladin-60.json"
);

#[test]
fn human_paladin_example_is_legal_and_matches_its_golden() {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c = Character::from_json(&std::fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    let (c, _) = forever_engine::items::apply_gear(&data(), &c, &db).unwrap();
    assert!(c.two_handed);
    let a = simulate(&data(), &c).unwrap();
    let b = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Every damage source of the rotation did something.
    for name in ["seal_of_command", "judgement_of_command", "holy_strike"] {
        assert!(damage_of(&a, name) > 0.0, "{name}");
    }
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 235.0815136951788;

#[test]
fn judgement_costs_six_percent_of_the_races_base_mana() {
    // Level 60 human: 6% of its base mana (before intellect) for the Judgement.
    let (d, mut c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_righteousness", "judgement_of_righteousness"],
    );
    c.race = Some("human".into());
    c.mana = 0.0;
    let start = derive_stats(&d, &c).unwrap().mana;
    let base = d.races["human"].levels[59][6];
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, start - 200.0 - 0.06 * base);
}

#[test]
fn judgement_of_command_rolls_the_melee_table_other_judgements_stay_ranged() {
    // Forever hotfix 13 Nov 2026: Judgement of Command is a melee attack again, so it can
    // be dodged; Judgement of Righteousness keeps the ranged table (no dodge). With every
    // melee attack dodged, the first (the only one in 6 s at 10 s cooldown) dodges.
    let run = |seal: &str, judgement: &str| {
        let (mut d, c) = certain(100.0, 3.0, 6.0, &[seal, judgement]);
        set(&mut d, "dodge_base_percent", 100.0);
        let r = simulate(&d, &c).unwrap();
        let s = r.sources.iter().find(|s| s.name == judgement).unwrap();
        (s.casts, s.dodges, s.hits)
    };
    let (casts, dodges, hits) = run("seal_of_command", "judgement_of_command");
    close(casts, 1.0);
    close(dodges, 1.0);
    close(hits, 0.0);
    let (casts, dodges, hits) = run("seal_of_righteousness", "judgement_of_righteousness");
    close(casts, 1.0);
    close(dodges, 0.0);
    close(hits, 1.0);
}

#[test]
fn judgement_of_command_procs_a_weapon_enchant_and_swift_judgement_uses_the_melee_table() {
    use forever_engine::{OnHitProc, Status};
    let rotation = ["seal_of_command", "judgement_of_command"];
    let enchant_procs = |rot: &[&str]| {
        let (mut d, mut c) = certain(100.0, 100.0, 5.0, rot);
        free_talents(&mut d);
        c.procs = vec![OnHitProc {
            damage_school: None,
            damage_kind: None,
            name: "enchant".into(),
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
            strength: 10.0,
            duration: 15.0,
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
        }];
        let r = simulate(&d, &c).unwrap();
        r.sources
            .iter()
            .find(|s| s.name == "enchant")
            .map_or(0.0, |s| s.casts)
    };
    // The 100 s weapon swings once at 0 s; the Judgement lands at 1.5 s and procs it again.
    close(enchant_procs(&["seal_of_command"]), 1.0);
    close(enchant_procs(&rotation), 2.0);
    // Swift Judgement of Command rolls the melee table: with 100% dodge nothing lands.
    let (mut d, mut c) = certain(
        100.0,
        100.0,
        5.0,
        &["seal_of_command", "swift_judgement_of_command"],
    );
    free_talents(&mut d);
    set(&mut d, "dodge_base_percent", 100.0);
    c.talents.insert("swift_judgement".into(), 1);
    let r = simulate(&d, &c).unwrap();
    let s = r
        .sources
        .iter()
        .find(|s| s.name == "swift_judgement_of_command")
        .unwrap();
    close(s.casts, 1.0);
    close(s.dodges, 1.0);
    close(s.hits + s.crits, 0.0);
}

#[test]
fn judgement_of_command_crits_with_melee_crit_for_the_melee_multiplier() {
    // It rolls the melee table, so melee crit (100% here, no spell crit) makes it crit, and it
    // crits for the melee multiplier 2.0, not the spell multiplier 1.5.
    let (mut d, c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    fix_range(&mut d, "judgement_of_command", 170.0);
    set(&mut d, "base_crit_percent", 100.0);
    set(&mut d, "crit_damage_multiplier", 2.0);
    set(&mut d, "spell_crit_damage_multiplier", 1.5);
    let r = simulate(&d, &c).unwrap();
    let j = r
        .sources
        .iter()
        .find(|s| s.name == "judgement_of_command")
        .unwrap();
    close(j.crits, 1.0);
    close(damage_of(&r, "judgement_of_command"), 170.0 * 2.0);
}
