//! Enhancement shaman mechanics: Mental Dexterity, Stormstrike, Windfury Weapon, shocks, Flurry.
//! Every case is hand-calculated with a plain character that always hits for a fixed amount.

use forever_engine::stats::Weapon;
use forever_engine::{Character, ClassData, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/shaman/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/shaman/talents.json"))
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

/// Lets a test take a talent without its tree's earlier points.
fn free_talents(d: &mut ClassData, ids: &[&str]) {
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        if ids.contains(&t.id.as_str()) {
            t.tier = 0;
            t.requires = None;
        }
    }
}

/// No miss, dodge, glancing blow, crit or armor, a character without race and gear:
/// attack power 2 x 60 - 20 = 100, one weapon of `damage` and `speed`, so every swing
/// deals damage + 100 / 14 x speed. Costs are zero and abilities need no talent.
fn certain(damage: f64, speed: f64, seconds: f64, rotation: &[&str]) -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
        "base_crit_percent",
        "spell_miss_percent_diff_0",
    ] {
        set(&mut d, name, 0.0);
    }
    for a in d.abilities.values_mut() {
        a.value.talent = None;
        a.value.mana_cost = 0.0;
        for r in a.value.ranks.iter_mut() {
            r.mana_cost = None;
        }
    }
    let mut c = Character::from_json(r#"{"class": "shaman", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(damage, speed));
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = seconds;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    (d, c)
}

fn source<'a>(
    r: &'a forever_engine::SimResult,
    name: &str,
) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn mental_dexterity_turns_intellect_into_attack_power() {
    // Level 60, no race: 2 x 60 + 2 x 0 - 20 = 100 attack power, 100 intellect.
    let mut d = data();
    free_talents(&mut d, &["mental_dexterity"]);
    let mut c = Character::from_json(r#"{"class": "shaman", "level": 60}"#).unwrap();
    c.intellect = 100.0;
    close(derive_stats(&d, &c).unwrap().attack_power, 100.0);
    c.talents.insert("mental_dexterity".into(), 1);
    close(derive_stats(&d, &c).unwrap().attack_power, 100.0 + 33.0);
    c.talents.insert("mental_dexterity".into(), 2);
    close(derive_stats(&d, &c).unwrap().attack_power, 100.0 + 66.0);
    c.talents.insert("mental_dexterity".into(), 3);
    close(derive_stats(&d, &c).unwrap().attack_power, 100.0 + 100.0);
}

#[test]
fn thundering_strikes_adds_one_crit_per_rank() {
    // Orc level 60 against an equal-level target: 52 agility / 19.7 per 1% = 2.6396%, plus 5%.
    let mut d = data();
    free_talents(&mut d, &["thundering_strikes"]);
    let mut c = Character::from_json(r#"{"class": "shaman", "race": "orc", "level": 60}"#).unwrap();
    close(derive_stats(&d, &c).unwrap().crit_percent, 52.0 / 19.7);
    c.talents.insert("thundering_strikes".into(), 5);
    close(
        derive_stats(&d, &c).unwrap().crit_percent,
        52.0 / 19.7 + 5.0,
    );
}

#[test]
fn stormstrike_is_normalized_weapon_damage_every_eight_seconds() {
    // Swings at 0, 2, 4, 6 and 8 s: 100 + 100 / 14 x 2 = 114.2857. Stormstrike at 0 and
    // 8 s (cooldown 8 s): 100 + 100 / 14 x 2.4 = 117.1429 (normalized speed).
    let (d, c) = certain(100.0, 2.0, 9.0, &["stormstrike"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "stormstrike").casts, 2.0);
    close(
        source(&r, "stormstrike").damage,
        2.0 * (100.0 + 100.0 / 14.0 * 2.4),
    );
    close(
        source(&r, "auto_attack").damage,
        5.0 * (100.0 + 100.0 / 14.0 * 2.0),
    );
}

/// Windfury Weapon always procs, so every hit gives its two extra attacks.
fn always_windfury(d: &mut ClassData) {
    d.abilities
        .get_mut("windfury_weapon")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap()
        .chance_percent = 100.0;
}

#[test]
fn windfury_weapon_gives_two_extra_attacks_with_bonus_attack_power() {
    let (mut d, mut c) = certain(100.0, 2.0, 1.0, &[]);
    always_windfury(&mut d);
    c.weapon_poisons = [Some("windfury_weapon".into()), None];
    let r = simulate(&d, &c).unwrap();
    // One swing at 0 s: 100 + 100 / 14 x 2. Its proc: two attacks of 100 + (100 + 333) / 14 x 2,
    // which cannot proc more (extra attacks do not chain).
    close(source(&r, "auto_attack").damage, 100.0 + 100.0 / 14.0 * 2.0);
    let wf = source(&r, "windfury_weapon");
    assert_eq!(wf.casts, 2.0);
    close(wf.damage, 2.0 * (100.0 + 433.0 / 14.0 * 2.0));
    assert_eq!(r.apm, 0.0); // an imbue is not an action
}

#[test]
fn windfury_weapon_on_the_off_hand_procs_from_off_hand_hits_only() {
    let (mut d, mut c) = certain(100.0, 2.0, 1.0, &[]);
    always_windfury(&mut d);
    c.off_hand = Some(weapon(100.0, 2.0));
    c.weapon_poisons = [None, Some("windfury_weapon".into())];
    let r = simulate(&d, &c).unwrap();
    // Both hands swing at 0 s; only the off-hand hit procs, giving main-hand attacks.
    assert_eq!(source(&r, "windfury_weapon").casts, 2.0);
    c.weapon_poisons = [
        Some("windfury_weapon".into()),
        Some("windfury_weapon".into()),
    ];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "windfury_weapon").casts, 4.0);
}

#[test]
fn windfury_weapon_rank_and_elemental_weapons_scale_the_extra_attack_power() {
    // Level 40 (rank 2, 221 attack power): 2 x 40 - 20 = 60 attack power.
    let (mut d, mut c) = certain(100.0, 2.0, 1.0, &[]);
    always_windfury(&mut d);
    c.level = 40;
    c.weapon_skill = 200.0;
    c.weapon_poisons = [Some("windfury_weapon".into()), None];
    let r = simulate(&d, &c).unwrap();
    close(
        source(&r, "windfury_weapon").damage,
        2.0 * (100.0 + (60.0 + 221.0) / 14.0 * 2.0),
    );
    // Elemental Weapons rank 3 raises the 221 by 40%.
    free_talents(&mut d, &["elemental_weapons"]);
    c.talents.insert("elemental_weapons".into(), 3);
    let r = simulate(&d, &c).unwrap();
    close(
        source(&r, "windfury_weapon").damage,
        2.0 * (100.0 + (60.0 + 221.0 * 1.4) / 14.0 * 2.0),
    );
}

#[test]
fn stormstrike_can_proc_windfury_weapon() {
    let (mut d, mut c) = certain(100.0, 2.0, 1.0, &["stormstrike"]);
    always_windfury(&mut d);
    c.weapon_poisons = [Some("windfury_weapon".into()), None];
    let r = simulate(&d, &c).unwrap();
    // The swing and Stormstrike both land at 0 s, two extra attacks each.
    assert_eq!(source(&r, "windfury_weapon").casts, 4.0);
}

#[test]
fn earth_shock_is_unarmored_spell_damage_on_a_shared_cooldown() {
    // Rank 7 averages 531; casts at 0 and 6 s in 7 s; armor does not apply.
    let (d, mut c) = certain(100.0, 2.0, 7.0, &["earth_shock"]);
    c.fight.target_armor = 5000.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "earth_shock").casts, 2.0);
    close(source(&r, "earth_shock").damage, 2.0 * 531.0);
}

#[test]
fn shocks_share_one_cooldown() {
    // Earth Shock at 0 s, then the 6 s cooldown holds Flame Shock back as well: the
    // next shock (Earth Shock again, first in the rotation) comes at 6 s.
    let (d, c) = certain(100.0, 2.0, 7.0, &["earth_shock", "flame_shock"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "earth_shock").casts, 2.0);
    assert_eq!(source(&r, "flame_shock").casts, 0.0);
}

#[test]
fn flame_shock_deals_its_direct_damage_then_ticks_every_three_seconds() {
    // 292 at once and 320 over 12 s in four ticks of 80; a 5 s fight sees the tick at 3 s.
    let (d, c) = certain(100.0, 2.0, 5.0, &["flame_shock"]);
    let r = simulate(&d, &c).unwrap();
    let fs = source(&r, "flame_shock");
    assert_eq!(fs.casts, 1.0);
    close(fs.damage, 292.0 + 80.0);
}

#[test]
fn a_shock_crits_for_one_and_a_half_and_a_hit_cap_of_17_removes_all_spell_miss() {
    let (mut d, mut c) = certain(100.0, 2.0, 1.0, &["earth_shock"]);
    c.gear_crit_percent = 200.0; // every hit crits
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "earth_shock").damage, 531.0 * 1.5);
    // Against a +3 boss 17% of shocks miss; 17% hit removes all of it, Forever has no 1%
    // floor (log study, 15 Dec 2026; the melee miss chance is 8% there and is covered too).
    c.gear_crit_percent = 0.0;
    c.target_level_diff = 3;
    c.fight.iterations = 2000;
    c.fight.seed = 7;
    set(&mut d, "spell_miss_percent_diff_3", 17.0);
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "earth_shock");
    assert!(
        (s.misses / s.casts - 0.17).abs() < 0.03,
        "{}",
        s.misses / s.casts
    );
    c.gear_hit_percent = 17.0;
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "earth_shock");
    assert_eq!(s.misses, 0.0);
    // The floor mechanism itself still works when a value sets one (Classic: 1%).
    set(&mut d, "spell_miss_floor_percent", 1.0);
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "earth_shock");
    assert!(s.misses > 0.0 && s.misses / s.casts < 0.03);
}

#[test]
fn shamanistic_focus_cuts_shock_mana_cost_by_45_percent() {
    // Earth Shock costs 450 at rank 7; 300 mana buys none without the talent and one with
    // it (247.5).
    let mut d = data();
    for n in [
        "base_miss_percent",
        "dodge_base_percent",
        "spell_miss_percent_diff_0",
    ] {
        set(&mut d, n, 0.0);
    }
    free_talents(&mut d, &["shamanistic_focus"]);
    d.abilities.get_mut("earth_shock").unwrap().value.talent = None;
    let mut c = Character::from_json(r#"{"class": "shaman", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(100.0, 2.0));
    c.mana = 300.0;
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = 5.0;
    c.rotation = vec!["earth_shock".into()];
    assert_eq!(source(&simulate(&d, &c).unwrap(), "earth_shock").casts, 0.0);
    c.talents.insert("shamanistic_focus".into(), 1);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "earth_shock").casts, 1.0);
}

#[test]
fn flurry_speeds_up_swings_after_a_crit() {
    // 2 s weapon, every swing crits: Flurry rank 5 (+30%) makes the interval 2 / 1.3 s, so
    // 9 s holds six swings (0, 1.54, ..., 7.69) instead of five.
    let (mut d, mut c) = certain(100.0, 2.0, 9.0, &[]);
    c.gear_crit_percent = 200.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 5.0);
    free_talents(&mut d, &["flurry"]);
    c.talents.insert("flurry".into(), 5);
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 6.0);
}

#[test]
fn rage_of_the_farseer_speeds_swings_by_thirty_percent_for_25_seconds() {
    // 2 s weapon, 10 s fight: swings 0, 2, ..., 10 without it. With +30% from 0 s the interval
    // is 1.5385 s: swings at 0, 1.54, 3.08, 4.62, 6.15, 7.69, 9.23 = 7.
    let (d, c) = certain(100.0, 2.0, 10.0, &[]);
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 6.0);
    let (d, c) = certain(100.0, 2.0, 10.0, &["rage_of_the_farseer"]);
    assert_eq!(simulate(&d, &c).unwrap().sources[0].casts, 7.0);
}

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/orc-shaman-60.json"
);

#[test]
fn orc_shaman_example_is_legal_and_matches_its_golden() {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c = Character::from_json(&std::fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    let bdb = forever_engine::BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let (c, _) = forever_engine::items::apply_gear(&data(), &c, &db).unwrap();
    let (c, _) = forever_engine::apply_buffs(&data(), &c, &bdb).unwrap();
    let a = simulate(&data(), &c).unwrap();
    let b = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!(source(&a, "windfury_weapon").casts > 0.0);
    assert!(source(&a, "stormstrike").casts > 0.0);
    assert!(source(&a, "earth_shock").casts > 0.0);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 293.4594137799988;

#[test]
fn a_debuff_that_a_spell_uses_up_stops_counting_toward_its_uptime() {
    // Stormstrike at 0 s starts a 12 s debuff; Earth Shock at 1.5 s (after the global
    // cooldown) uses it up. In a 4 s fight it was up for 1.5 s: 37.5%, not the 100% of
    // its full 12 s.
    let (mut d, mut c) = certain(100.0, 2.0, 4.0, &["stormstrike", "earth_shock"]);
    free_talents(&mut d, &["stormstrike"]);
    c.talents.insert("stormstrike".into(), 1);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "earth_shock").casts, 1.0);
    let up = r.buffs.iter().find(|b| b.name == "Stormstrike").unwrap();
    close(up.uptime_percent, 37.5);
}

/// Lightning Bolt is Nature: Nature spell damage raises it as general spell damage does.
#[test]
fn nature_spell_damage_raises_lightning_bolt() {
    let dps = |general: f64, school: &str| {
        let mut c =
            Character::from_json(include_str!("../../../examples/orc-shaman-60.json")).unwrap();
        c.gear.clear();
        c.enchants.clear();
        c.buffs.clear();
        c.rotation = vec!["lightning_bolt".into()];
        c.gear_spell_power += general;
        c.gear_school_spell_power.insert(school.into(), 200.0);
        c.fight.iterations = 50;
        simulate(&data(), &c).unwrap().dps_mean
    };
    assert!(dps(0.0, "nature") > dps(0.0, "fire"));
    close(dps(0.0, "nature"), dps(200.0, "fire"));
}
