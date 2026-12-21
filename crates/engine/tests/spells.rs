//! The spell model, with the mage: spell power, the spell table, crit damage, Ignite,
//! Improved Scorch, Combustion, Arcane Power, mana and the fixed-seed golden.

use forever_engine::{BuffDb, Character, ClassData, apply_buffs, derive_stats, simulate};

fn real_data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/mage/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/mage/talents.json"))
        .unwrap()
}

/// The data with no base spell crit and no miss floor, so a hand-calculated fight has no luck in it.
fn data() -> ClassData {
    let mut d = real_data();
    d.values.get_mut("base_spell_crit_percent").unwrap().value = 0.0;
    d.values.get_mut("spell_miss_floor_percent").unwrap().value = 0.0;
    // The hand calculations use round regeneration numbers (15 + spirit / 5 per tick); the
    // tests cover the rules (five-second rule, Evocation, Mage Armor), not the constants.
    d.values.get_mut("spirit_regen_base").unwrap().value = 15.0;
    d.values.get_mut("spirit_regen_per_spirit").unwrap().value = 0.2;
    d.values.get_mut("spirit_regen_low_below").unwrap().value = 0.0;
    d
}

/// A spell with no random damage: min = max, a chosen spell power share and no ranks.
fn fixed(d: &mut ClassData, id: &str, damage: f64, coefficient: f64) {
    let a = &mut d.abilities.get_mut(id).unwrap().value;
    a.ranks.clear();
    a.min_damage = damage;
    a.max_damage = damage;
    a.sp_coefficient = coefficient;
    a.dot = None;
}

/// A level 60 mage without a race (sheet totals): no crit, no miss against a level 60 target,
/// a big mana pool, no talents.
fn mage(rotation: &[&str], seconds: f64) -> Character {
    let mut c = Character::from_json(
        r#"{"class":"mage","level":60,"mana":10000,"fight":{"target_armor":0,"iterations":1}}"#,
    )
    .unwrap();
    c.gear_hit_percent = 4.0;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    c.fight.duration_seconds = seconds;
    c
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn talents(c: &mut Character, list: &[(&str, u32)]) {
    c.talents = list.iter().map(|(k, v)| (k.to_string(), *v)).collect();
}

#[test]
fn spell_damage_is_the_hit_plus_spell_power_times_its_share() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 500.0, 0.8);
    let mut c = mage(&["frostbolt"], 10.0);
    c.gear_spell_power = 300.0;
    // Casts of 3 s finish at 3, 6 and 9 s: three hits of 500 + 0.8 x 300.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].hits, 3.0);
    close(r.dps_mean, 3.0 * 740.0 / 10.0);
    // Curse of the Elements: magic damage taken +10%.
    c.target_magic_damage_percent = 10.0;
    close(simulate(&d, &c).unwrap().dps_mean, 3.0 * 740.0 * 1.1 / 10.0);
}

#[test]
fn rank_values_come_from_the_spellbook_by_level() {
    // Level 60: Frostbolt rank 11, 457 to 493 and 290 mana; the share is 3.0 / 3.5 x 0.95.
    let d = data();
    let a = d.abilities["frostbolt"].value.at_level(60);
    assert_eq!(
        (a.min_damage, a.max_damage, a.mana_cost),
        (457.0, 493.0, 290.0)
    );
    close(a.sp_coefficient, 0.8143);
    // Rank 10 at level 56, chosen at level 60.
    let b = d.abilities["frostbolt"].value.at_rank(60, Some(56));
    assert_eq!(
        (b.min_damage, b.max_damage, b.mana_cost),
        (383.0, 412.0, 260.0)
    );
    let f = d.abilities["fireball"].value.at_level(60);
    assert_eq!(
        (f.min_damage, f.max_damage, f.sp_coefficient),
        (425.0, 541.0, 1.0)
    );
    assert_eq!(f.dot.unwrap().total_damage, 60.0);
}

#[test]
fn spell_miss_against_a_level_63_boss_is_17_percent_less_hit() {
    let mut c = mage(&["frostbolt"], 3.5 * 3.0);
    c.target_level_diff = 3;
    c.gear_hit_percent = 0.0;
    assert_eq!(derive_stats(&real_data(), &c).unwrap().miss_percent, 17.0);
    c.gear_hit_percent = 16.0;
    assert_eq!(derive_stats(&real_data(), &c).unwrap().miss_percent, 1.0);
    // No 1% floor in Forever: 17% hit removes all of it (log study of 20,427 spells).
    c.gear_hit_percent = 17.0;
    assert_eq!(derive_stats(&real_data(), &c).unwrap().miss_percent, 0.0);
    // 17% of 3 casts a fight over many fights; the shared roll is a miss then a crit.
    c.gear_hit_percent = 0.0;
    c.fight.iterations = 4000;
    let r = simulate(&real_data(), &c).unwrap();
    let s = &r.sources[1];
    let rate = s.misses / (s.misses + s.hits + s.crits);
    assert!((rate - 0.17).abs() < 0.015, "miss rate {rate}");
    // Precision: +2% hit per rank, 6% at rank 3.
    talents(&mut c, &[("precision", 3)]);
    close(derive_stats(&real_data(), &c).unwrap().miss_percent, 11.0);
    // Nothing of the miss is irreducible: 18% hit against +3 leaves 0 and the cap is 17%.
    c.gear_hit_percent = 18.0;
    let s = derive_stats(&real_data(), &c).unwrap();
    assert_eq!((s.miss_percent, s.hit_cap_percent), (0.0, 17.0));
}

#[test]
fn a_spell_crit_deals_one_and_a_half_times_and_ice_shards_two() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 1000.0, 0.0);
    let mut c = mage(&["frostbolt"], 10.0);
    // Against a level 60 target: gear gives 100% crit.
    c.gear_crit_percent = 100.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].crits, 3.0);
    close(r.dps_mean, 3.0 * 1500.0 / 10.0);
    // Ice Shards 5/5: the crit bonus doubles, 1.5 + 1.0 x 0.5 = 2.0. Improved Frostbolt
    // 5/5 makes the cast 2.5 s, so 4 casts finish by 10 s (2.5, 5, 7.5, 10).
    talents(&mut c, &[("improved_frostbolt", 5), ("ice_shards", 5)]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].crits, 4.0);
    close(r.dps_mean, 4.0 * 2000.0 / 10.0);
}

#[test]
fn ignite_burns_a_share_of_each_fire_crit_and_stacks() {
    let mut d = data();
    fixed(&mut d, "fireball", 1000.0, 0.0);
    let mut c = mage(&["fireball"], 10.0);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("incineration", 5), ("ignite", 5)]);
    // Crits at 3.5 s and 7.0 s deal 1500 each. Ignite 5/5 burns 40% = 600 over 4 s in two
    // ticks of 2 s: 300 at 5.5 s from the first crit; the second crit at 7.0 s adds a stack,
    // so 600 at 7.5 s and 600 at 9.5 s: 1500 of Ignite and 3000 direct.
    let r = simulate(&d, &c).unwrap();
    let ignite = r.sources.iter().find(|s| s.name == "ignite").unwrap();
    assert_eq!(ignite.ticks, 3.0);
    close(ignite.damage, 1500.0);
    close(r.dps_mean, (3000.0 + 1500.0) / 10.0);
}

#[test]
fn improved_scorch_stacks_to_five_and_adds_three_percent_each() {
    let mut d = data();
    fixed(&mut d, "scorch", 100.0, 0.0);
    d.abilities.get_mut("scorch").unwrap().value.can_crit = false;
    let mut c = mage(&["scorch"], 10.0);
    talents(
        &mut c,
        &[
            ("incineration", 5),
            ("accelerant", 5),
            ("ignite", 5),
            ("improved_scorch", 3),
        ],
    );
    // Hits at 1.5, 3, 4.5, 6 and 7.5 s: each takes the stacks of the earlier ones. At five
    // stacks Scorch is not cast again until the debuff runs low.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].casts, 5.0);
    close(r.dps_mean, 100.0 * (1.0 + 1.03 + 1.06 + 1.09 + 1.12) / 10.0);
    // One rank gives a 33% chance per hit: still never more than five stacks.
    talents(
        &mut c,
        &[
            ("incineration", 5),
            ("accelerant", 5),
            ("ignite", 5),
            ("improved_scorch", 1),
        ],
    );
    assert!(simulate(&d, &c).unwrap().dps_mean < 100.0 * 1.12 * 6.0 / 10.0);
}

#[test]
fn fire_power_counts_the_fire_effects_on_the_target() {
    let mut d = data();
    fixed(&mut d, "scorch", 100.0, 0.0);
    d.abilities.get_mut("scorch").unwrap().value.can_crit = false;
    let mut c = mage(&["scorch"], 3.0);
    // Needs 25 points in Fire before tier 5: take what the tree needs, none of it changes damage.
    talents(
        &mut c,
        &[
            ("incineration", 5),
            ("accelerant", 5),
            ("ignite", 5),
            ("flame_throwing", 2),
            ("impact", 3),
            ("improved_scorch", 3),
            ("improved_fire_ward", 2),
            ("critical_mass", 3),
            ("fire_power", 3),
        ],
    );
    // 3 s: two Scorches finish at 1.5 and 3.0. The first leaves one Fire effect (the
    // Improved Scorch vulnerability, 3% damage taken): the second hit is 100 x 1.03 x
    // (1 + 3% per effect x 1) = 106.09.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (100.0 + 100.0 * 1.03 * 1.03) / 3.0);
}

#[test]
fn combustion_adds_crit_per_hit_until_three_crits() {
    let mut d = data();
    fixed(&mut d, "fire_blast", 100.0, 0.0);
    d.abilities.get_mut("fire_blast").unwrap().value.cooldown = 0.0;
    let comb = &mut d.abilities.get_mut("combustion").unwrap().value;
    comb.talent = None;
    comb.crit_streak.as_mut().unwrap().percent_per_hit = 100.0;
    let mut c = mage(&["combustion", "fire_blast"], 14.0);
    // The first hit has no stacks, the second 100% (crit 1), the third 200% (crit 2),
    // the fourth 300% (crit 3) and the streak ends: 10 Fire Blasts in 14 s, 3 crits.
    let r = simulate(&d, &c).unwrap();
    let s = &r.sources[2];
    assert_eq!((s.casts, s.crits, s.hits), (10.0, 3.0, 7.0));
    close(r.dps_mean, (7.0 * 100.0 + 3.0 * 150.0) / 14.0);
    // Used once: its cooldown is 3 minutes.
    assert_eq!(r.sources[1].casts, 1.0);
    c.rotation = vec!["fire_blast".into()];
    assert_eq!(simulate(&d, &c).unwrap().sources[1].crits, 0.0);
}

#[test]
fn arcane_power_adds_thirty_percent_damage_and_mana_cost() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 500.0, 0.0);
    d.abilities.get_mut("arcane_power").unwrap().value.talent = None;
    let c = mage(&["arcane_power", "frostbolt"], 10.0);
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, 3.0 * 650.0 / 10.0);
    // Frostbolt costs 290 x 1.3 = 377 each: three casts, 10000 - 1131 left (no regeneration
    // within five seconds of a cast, and base regeneration 15 per tick after 9 s + 5 s).
    assert_eq!(r.sources[2].casts, 4.0);
    close(r.mana.last().unwrap().mana, 10000.0 - 3.0 * 377.0);
}

#[test]
fn evocation_gives_sixteen_times_the_spirit_regeneration_for_eight_seconds() {
    let d = data();
    let mut c = mage(&["evocation", "frostbolt"], 30.0);
    c.rotation_conditions.insert(
        "evocation".into(),
        serde_json::from_str(r#"{"max_mana_percent":88}"#).unwrap(),
    );
    // No spirit: 15 mana per 2 s tick, paused for five seconds after each cast. The fifth
    // Frostbolt ends at 15 s with 10000 - 5 x 290 = 8550 mana (85.5%): Evocation starts then
    // and ends at 23 s. Ticks at 20 s and 22 s give 15 each (the rule ended at 20 s), and
    // the channel gives 15 / 2 s x 8 s x 16 = 960 (active and +1500%). A tick at 24 s adds 15 more by 25 s.
    let r = simulate(&d, &c).unwrap();
    close(r.mana[5].mana, 8550.0 + 30.0 + 960.0 + 15.0);
    assert_eq!(r.sources[1].casts, 1.0);
}

#[test]
fn curse_of_the_elements_is_a_magic_damage_debuff_in_the_buff_table() {
    let db = BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let mut c = mage(&["frostbolt"], 10.0);
    c.buffs = vec![
        "curse_of_the_elements".into(),
        "brilliant_wizard_oil".into(),
    ];
    let (c, summary) = apply_buffs(&data(), &c, &db).unwrap();
    close(c.target_magic_damage_percent, 10.0);
    close(c.gear_spell_power, 36.0);
    close(c.gear_crit_percent, 1.0);
    assert!(summary.not_simulated.is_empty());
}

#[test]
fn mana_gives_back_a_share_of_the_base_cost_on_a_fire_or_frost_crit() {
    let d = data();
    let mut c = mage(&["frostbolt"], 10.0);
    c.gear_crit_percent = 100.0;
    // 10 s: casts finish at 3, 6 and 9 s, each a crit; Master of the Elements 3/3 gives back
    // 30% of 290. Frost Channeling 3/3 makes the cost 290 x 0.85 = 246.5.
    talents(
        &mut c,
        &[
            ("frost_warding", 2),
            ("improved_frostbolt", 5),
            ("precision", 3),
            ("frost_channeling", 3),
            ("incineration", 5),
            ("accelerant", 5),
            ("ignite", 5),
            ("improved_scorch", 3),
            ("master_of_elements", 3),
        ],
    );
    // Cast time 2.5 s: casts end at 2.5, 5, 7.5 and 10 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].crits, 4.0);
    close(
        r.mana.last().unwrap().mana,
        10000.0 - 4.0 * (290.0 * 0.85) + 4.0 * 0.3 * 290.0,
    );
}

#[test]
fn every_simulated_effect_matches_its_tooltip() {
    let tree = data().talents.unwrap();
    let n = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
    for t in &tree.talents {
        let Some(e) = &t.effects else { continue };
        for effect in &e.value {
            for rank in 1..=t.max_rank {
                let v = effect.amount(rank).unwrap().abs();
                // A sure start of a state (Heating Up's stacks) is not a number in the text.
                if effect
                    .status
                    .as_deref()
                    .is_some_and(|s| s.starts_with("heating_up"))
                    && v == 100.0
                {
                    continue;
                }
                let text = &t.rank_texts[&rank.to_string()];
                let shown = match v {
                    // Fire Power's "per effect" amount shows as `N%`; cast time as `N sec`.
                    _ if text.contains(&format!("{} sec", n(v))) => true,
                    _ => {
                        text.contains(&format!("{}%", n(v)))
                            || text.contains(&format!(" {} ", n(v)))
                    }
                };
                assert!(shown, "{} rank {rank}: {v} not in `{text}`", t.id);
            }
        }
    }
}

#[test]
fn fire_example_matches_its_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/gnome-mage-60-fire.json")).unwrap();
    c.fight.iterations = 200;
    let (c, _) = apply_buffs(
        &real_data(),
        &c,
        &BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap(),
    )
    .unwrap();
    let a = simulate(&real_data(), &c).unwrap();
    let b = simulate(&real_data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!(
        (a.dps_mean - GOLDEN_FIRE_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

const GOLDEN_FIRE_DPS: f64 = 213.94540439141517;

#[test]
fn arcane_example_matches_its_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/gnome-mage-60-arcane.json")).unwrap();
    c.fight.iterations = 200;
    let (c, _) = apply_buffs(
        &real_data(),
        &c,
        &BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap(),
    )
    .unwrap();
    let a = simulate(&real_data(), &c).unwrap();
    let b = simulate(&real_data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!(
        (a.dps_mean - GOLDEN_ARCANE_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

const GOLDEN_ARCANE_DPS: f64 = 313.6287555120747;

#[test]
fn cost_changes_add_and_damage_changes_multiply() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 1000.0, 0.0);
    d.abilities.get_mut("arcane_power").unwrap().value.talent = None;
    let mut c = mage(&["arcane_power", "frostbolt"], 10.0);
    // Frost Channeling 3/3 (-15%) and Arcane Power (+30%) add: 290 x 1.15 = 333.5. Arcane
    // Instability 3/3 (+3% damage) and Arcane Power (+30%) multiply: 1.03 x 1.3 = 1.339.
    // Arcane Instability needs 25 Arcane points: the tree is skipped, so the 3% is a hand
    // multiplier on Curse of the Elements instead (also a product).
    talents(
        &mut c,
        &[
            ("frost_warding", 2),
            ("improved_frostbolt", 5),
            ("precision", 3),
            ("frost_channeling", 3),
        ],
    );
    c.target_magic_damage_percent = 3.0;
    let r = simulate(&d, &c).unwrap();
    // Cast time 2.5 s: four hits by 10 s.
    close(r.dps_mean, 4.0 * 1000.0 * 1.03 * 1.3 / 10.0);
    close(r.mana.last().unwrap().mana, 10000.0 - 4.0 * 290.0 * 1.15);
}

#[test]
fn fireball_damage_over_time_ticks_with_spell_power_and_curse() {
    let mut d = data();
    {
        let a = &mut d.abilities.get_mut("fireball").unwrap().value;
        a.ranks.clear();
        a.min_damage = 1000.0;
        a.max_damage = 1000.0;
        a.sp_coefficient = 0.0;
        a.dot.as_mut().unwrap().sp_total_coefficient = 0.5;
    }
    let mut c = mage(&["fireball"], 10.0);
    c.gear_spell_power = 200.0;
    // Hits at 3.5 s and 7.0 s. The first DoT (60 + 0.5 x 200 over 4 ticks of 2 s: 40 a tick)
    // ticks at 5.5 s; the second hit at 7.0 s replaces it, ticking at 9.0 s. 2 x 1000 + 2 x 40.
    let r = simulate(&d, &c).unwrap();
    let f = &r.sources[1];
    assert_eq!(f.ticks, 2.0);
    close(r.dps_mean, 2080.0 / 10.0);
    c.target_magic_damage_percent = 10.0;
    close(simulate(&d, &c).unwrap().dps_mean, 2080.0 * 1.1 / 10.0);
}

#[test]
fn ignite_ticks_count_arcane_power_once() {
    let mut d = data();
    fixed(&mut d, "fireball", 1000.0, 0.0);
    d.abilities.get_mut("arcane_power").unwrap().value.talent = None;
    let mut plain = mage(&["fireball"], 10.0);
    plain.gear_crit_percent = 100.0;
    talents(&mut plain, &[("incineration", 5), ("ignite", 5)]);
    let mut boosted = mage(&["arcane_power", "fireball"], 10.0);
    boosted.gear_crit_percent = 100.0;
    talents(&mut boosted, &[("incineration", 5), ("ignite", 5)]);
    let burn = |r: &forever_engine::SimResult| {
        let i = r.sources.iter().find(|s| s.name == "ignite").unwrap();
        let f = r.sources.iter().find(|s| s.name == "fireball").unwrap();
        (i.damage / f.damage, f.damage / f.casts)
    };
    let (share0, hit0) = burn(&simulate(&d, &plain).unwrap());
    let (share1, hit1) = burn(&simulate(&d, &boosted).unwrap());
    // Arcane Power raises each crit by 30%; Ignite follows once, so its share of the direct
    // damage per cast keeps the same ratio.
    close(hit1 / hit0, 1.3);
    assert!((share1 / share0 - 1.0).abs() < 0.05, "{share0} {share1}");
}

#[test]
fn ignite_takes_forty_percent_of_the_crit_with_curse_of_the_elements_included() {
    let mut d = data();
    fixed(&mut d, "fireball", 1000.0, 0.0);
    let mut c = mage(&["fireball"], 10.0);
    c.gear_crit_percent = 100.0;
    c.target_magic_damage_percent = 10.0;
    talents(&mut c, &[("incineration", 5), ("ignite", 5)]);
    // Crits of 1000 x 1.5 x 1.1 = 1650; Ignite burns 660 a stack: 330 + 660 + 660 = 1650.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (3300.0 + 1650.0) / 10.0);
}

#[test]
fn mage_armor_lets_half_of_spirit_regeneration_continue_while_casting() {
    let d = data();
    let mut c = mage(&["mage_armor", "frostbolt"], 5.0);
    c.spirit = 100.0; // 15 + 0.2 x 100 = 35 mana a 2 s tick
    // Armor (490) at 0 s, Frostbolt from 1.5 s to 4.5 s (290). Ticks at 2 s and 4 s fall
    // inside the five-second rule: half of 35 each. The pool starts full.
    let r = simulate(&d, &c).unwrap();
    close(
        r.mana.last().unwrap().mana,
        10000.0 - 490.0 + 2.0 * 17.5 - 290.0,
    );
    c.rotation = vec!["frostbolt".into()];
    let r = simulate(&d, &c).unwrap();
    // No armor: the first cast ends at 3 s, the tick at 4 s is paused; the pool was full at 2 s.
    close(r.mana.last().unwrap().mana, 10000.0 - 290.0);
}

#[test]
fn spell_crit_stats_do_not_reach_a_hunter() {
    let hunter = ClassData::from_json(include_str!("../../../data/hunter/class.json")).unwrap();
    let items =
        forever_engine::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let plain =
        Character::from_json(r#"{"class":"hunter","race":"night_elf","level":60}"#).unwrap();
    let mut worn = plain.clone();
    worn.gear.insert("Trinket 1".into(), 13968); // Eye of the Beast: +1% spell crit
    let (worn, _) = forever_engine::apply_gear(&hunter, &worn, &items).unwrap();
    close(worn.gear_crit_percent, 0.0);
    close(
        derive_stats(&hunter, &worn).unwrap().crit_percent,
        derive_stats(&hunter, &plain).unwrap().crit_percent,
    );
    // The same item gives a mage the crit.
    let mut mage_c = mage(&[], 10.0);
    mage_c.gear.insert("Trinket 1".into(), 13968);
    let (mage_c, _) = forever_engine::apply_gear(&data(), &mage_c, &items).unwrap();
    close(mage_c.gear_crit_percent, 1.0);
}

// Haste (Q1, combat-log study of 61 Forever logs and the 17 Dec 2026 hotfix): it shortens
// cast times and the global cooldown, not cooldowns, and not channels.

#[test]
fn haste_shortens_cast_time() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 500.0, 0.0);
    let mut c = mage(&["frostbolt"], 10.0);
    // No haste: 3 s casts end at 3, 6 and 9 s.
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 3.0);
    // 25% haste: 3 / 1.25 = 2.4 s casts end at 2.4, 4.8, 7.2 and 9.6 s.
    c.gear_haste_percent = 25.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].hits, 4.0);
    close(r.dps_mean, 4.0 * 500.0 / 10.0);
}

#[test]
fn haste_shortens_the_global_cooldown_but_not_a_cooldown() {
    let mut d = data();
    fixed(&mut d, "fire_blast", 100.0, 0.0);
    d.abilities.get_mut("fire_blast").unwrap().value.cooldown = 0.0;
    let mut c = mage(&["fire_blast"], 10.0);
    // 1.5 s global cooldown: casts at 0, 1.5 ... 9.0 s, seven in all.
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 7.0);
    // 25% haste: 1.5 / 1.25 = 1.2 s, casts at 0, 1.2 ... 9.6 s, nine in all.
    c.gear_haste_percent = 25.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 9.0);
    // With the real 8 s cooldown the casts stay at 0 and 8 s, hasted or not.
    let real = data();
    assert_eq!(simulate(&real, &c).unwrap().sources[1].casts, 2.0);
    c.gear_haste_percent = 0.0;
    assert_eq!(simulate(&real, &c).unwrap().sources[1].casts, 2.0);
}

#[test]
fn haste_does_not_shorten_a_channel() {
    let d = data();
    let mut c = mage(&["arcane_missiles"], 10.0);
    let plain = simulate(&d, &c).unwrap();
    // 5 s channels start at 0, 5 and 10 s, with or without haste.
    c.gear_haste_percent = 25.0;
    let hasted = simulate(&d, &c).unwrap();
    assert_eq!(plain.sources[1].casts, 3.0);
    assert_eq!(hasted.sources[1].casts, 3.0);
    close(plain.dps_mean, hasted.dps_mean);
}

#[test]
fn haste_caster_matches_its_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/gnome-mage-60-fire.json")).unwrap();
    c.fight.iterations = 200;
    c.gear_haste_percent = 15.0;
    let (c, _) = apply_buffs(
        &real_data(),
        &c,
        &BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap(),
    )
    .unwrap();
    let a = simulate(&real_data(), &c).unwrap();
    assert_eq!(a.dps_mean, simulate(&real_data(), &c).unwrap().dps_mean);
    assert!(
        (a.dps_mean - HASTE_FIRE_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

// 15% haste on the fire mage above (205.62 without it).
const HASTE_FIRE_DPS: f64 = 217.11375862417935;

#[test]
fn fight_window_haste_shortens_the_global_cooldown() {
    let mut d = data();
    fixed(&mut d, "fire_blast", 100.0, 0.0);
    d.abilities.get_mut("fire_blast").unwrap().value.cooldown = 0.0;
    let mut c = mage(&["fire_blast"], 10.0);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 7.0);
    // A 25% raid haste window over the whole fight: 1.5 / 1.25 = 1.2 s, nine casts.
    let mut w = forever_engine::UptimeWindow::new(10.0, forever_engine::Access::All);
    w.haste_percent = 25.0;
    c.fight.uptime = vec![w];
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 9.0);
}

#[test]
fn total_negative_haste_does_not_divide_by_zero() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 500.0, 0.0);
    let mut c = mage(&["frostbolt"], 10.0);
    c.gear_haste_percent = -100.0;
    let r = simulate(&d, &c).unwrap();
    assert!(r.dps_mean.is_finite() && r.sources[1].casts >= 1.0);
}
