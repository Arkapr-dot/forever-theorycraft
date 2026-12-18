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
    c.gear_spell_damage = 100.0;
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
    c.gear_spell_damage = 70.0;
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
    c.gear_spell_damage = 100.0;
    let r = simulate(&d, &c).unwrap();
    close(damage_of(&r, "consecration"), 312.0 + 0.336 * 100.0);
    close(r.sources[1].ticks, 8.0);
}

#[test]
fn mana_costs_and_benediction() {
    // Rank 5 Seal of Command costs 210; Judgement rank 5 costs 6% of the level 60 base
    // mana 1512. Nothing regenerates, so the sample at 5 s shows the costs.
    let (d, c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 210.0 - 0.06 * 1512.0);
    // Benediction rank 5 takes 10% off both.
    let (d, mut c) = certain(
        100.0,
        3.0,
        6.0,
        &["seal_of_command", "judgement_of_command"],
    );
    c.talents.insert("benediction".into(), 5);
    let r = simulate(&d, &c).unwrap();
    close(r.mana[1].mana, 3000.0 - 0.9 * (210.0 + 0.06 * 1512.0));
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

const GOLDEN_DPS: f64 = 191.63162373194726;
