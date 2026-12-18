//! The Arcane, Fire and Frost talents and spells beyond the basic spell model: Arcane Blast,
//! Arcane Wrath, Arcane Missiles, Clearcasting, Missile Barrage, Heating Up, Frozen targets,
//! Winter's Chill, Presence of Mind, Ice Barrier, Cold Snap, the wand and the intellect and
//! resistance talents. Every case is hand-calculated on a sheet mage with fixed damage.

use forever_engine::{Character, ClassData, SimResult, SourceResult, derive_stats, simulate};

fn real_data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/mage/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/mage/talents.json"))
        .unwrap()
}

/// No base crit, no crit from intellect, no miss floor, and no tier or prerequisite rules,
/// so a hand-calculated fight has no luck in it and any talent can be taken.
fn data() -> ClassData {
    let mut d = real_data();
    for (k, v) in [
        ("base_spell_crit_percent", 0.0),
        ("spell_crit_per_intellect", 1e12),
        ("spell_miss_floor_percent", 0.0),
        ("talent_points_per_tier", 0.0),
        ("talent_prerequisite_full_rank", 0.0),
        ("spirit_regen_base", 0.0),
    ] {
        d.values.get_mut(k).unwrap().value = v;
    }
    d
}

/// A spell with no random damage: min = max, a chosen spell power share, no ranks, no
/// damage over time and a chosen mana cost.
fn fixed(d: &mut ClassData, id: &str, damage: f64, coefficient: f64, mana: f64) {
    let a = &mut d.abilities.get_mut(id).unwrap().value;
    a.ranks.clear();
    a.min_damage = damage;
    a.max_damage = damage;
    a.sp_coefficient = coefficient;
    a.mana_cost = mana;
    a.dot = None;
}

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

fn talents(c: &mut Character, list: &[(&str, u32)]) {
    c.talents = list.iter().map(|(k, v)| (k.to_string(), *v)).collect();
}

fn cond(c: &mut Character, id: &str, json: &str) {
    c.rotation_conditions
        .insert(id.into(), serde_json::from_str(json).unwrap());
}

/// Sets every rank of a talent effect to `amount` (100: it always happens).
fn always(d: &mut ClassData, talent: &str, amount: f64) {
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == talent)
        .unwrap();
    for e in t.effects.as_mut().unwrap().value.iter_mut() {
        if e.per_rank.is_some() {
            e.per_rank = Some(amount);
        }
        if let Some(v) = e.by_rank.as_mut() {
            v.iter_mut().for_each(|x| *x = amount);
        }
    }
}

/// Sets effect `index` of a talent to `amount` at every rank (a chance of 100, a crit of 100).
fn force(d: &mut ClassData, talent: &str, index: usize, amount: f64) {
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == talent)
        .unwrap();
    let e = &mut t.effects.as_mut().unwrap().value[index];
    if e.per_rank.is_some() {
        e.per_rank = Some(amount);
    }
    if let Some(v) = e.by_rank.as_mut() {
        v.iter_mut().for_each(|x| *x = amount);
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} != {b}");
}

fn source<'a>(r: &'a SimResult, name: &str) -> &'a SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn arcane_blast_stacks_raise_spell_power_and_its_own_cost() {
    let mut d = data();
    fixed(&mut d, "arcane_blast", 100.0, 1.0, 100.0);
    let mut c = mage(&["arcane_blast"], 10.0);
    c.intellect = 200.0; // 12% of it, 24, per stack
    talents(&mut c, &[("arcane_blast", 1)]);
    // Casts end at 1.5, 3, 4.5, 6, 7.5 and 9 s with 0, 1, 2, 3, 4 and 4 stacks: the spell
    // power bonus is 0, 24, 48, 72, 96, 96 on a share of 1.0.
    let r = simulate(&d, &c).unwrap();
    close(
        r.dps_mean,
        (600.0 + 24.0 + 48.0 + 72.0 + 96.0 + 96.0) / 10.0,
    );
    // The cost is 100 x (1 + stacks): 100 and 200 are paid, 300 is not there (500 mana).
    c.mana = 500.0;
    c.fight.duration_seconds = 6.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 2.0);
    // Without the talent the spell is not in the rotation.
    talents(&mut c, &[]);
    assert!(simulate(&d, &c).unwrap().sources[1..].is_empty());
}

#[test]
fn arcane_blast_stacks_end_18_seconds_after_the_first() {
    let mut d = data();
    fixed(&mut d, "arcane_blast", 100.0, 1.0, 1.0);
    let mut c = mage(&["arcane_blast"], 21.0);
    c.intellect = 200.0;
    talents(&mut c, &[("arcane_blast", 1)]);
    // The stacks start at 1.5 s and end at 19.5 s without a renewal.
    let r = simulate(&d, &c).unwrap();
    // Casts end at 1.5 k for k = 1..=14; stacks before cast k are min(k - 1, 4) while
    // 1.5 k < 19.5 (k <= 12), then 0 for k = 13 (the stacks end at 19.5) and 1 for k = 14.
    let bonus: f64 = (1..=12)
        .map(|k| 24.0 * ((k - 1).min(4)) as f64)
        .sum::<f64>()
        + 24.0;
    close(r.dps_mean * 21.0, 14.0 * 100.0 + bonus);
}

#[test]
fn arcane_wrath_adds_five_percent_of_the_maximum_mana_as_spell_power() {
    let mut d = data();
    fixed(&mut d, "arcane_wrath", 100.0, 1.0, 100.0);
    d.abilities
        .get_mut("arcane_wrath")
        .unwrap()
        .value
        .max_mana_sp_percent = 5.0;
    let mut c = mage(&["arcane_wrath"], 4.0);
    talents(&mut c, &[("arcane_blast", 1), ("arcane_wrath", 1)]);
    // One cast ends at 3.5 s: 100 + 1.0 x 5% x 10000 mana.
    close(simulate(&d, &c).unwrap().dps_mean, 600.0 / 4.0);
}

#[test]
fn accelerant_shortens_arcane_wrath() {
    let mut d = data();
    fixed(&mut d, "arcane_wrath", 100.0, 0.0, 1.0);
    d.abilities.get_mut("arcane_wrath").unwrap().value.cooldown = 0.0;
    let mut c = mage(&["arcane_wrath"], 7.0);
    talents(&mut c, &[("arcane_blast", 1), ("arcane_wrath", 1)]);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 2.0); // 3.5 and 7.0
    talents(
        &mut c,
        &[("arcane_blast", 1), ("arcane_wrath", 1), ("accelerant", 5)],
    );
    // 3.0 s casts: 3, 6.
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 2.0);
    c.fight.duration_seconds = 9.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 3.0);
}

fn missiles(d: &mut ClassData) {
    let a = &mut d.abilities.get_mut("arcane_missiles").unwrap().value;
    a.ranks.clear();
    a.mana_cost = 400.0;
    let dot = a.dot.as_mut().unwrap();
    dot.total_damage = 1000.0; // 5 ticks of 200
    dot.sp_total_coefficient = 1.0;
}

#[test]
fn arcane_missiles_channels_five_ticks_and_the_caster_waits() {
    let mut d = data();
    missiles(&mut d);
    let mut c = mage(&["arcane_missiles"], 10.0);
    c.gear_spell_power = 100.0;
    // A tick is 200 + 1.0 x 100 / 5 = 220; channels at 0 and 5 s tick at 1 to 10 s.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, 10.0 * 220.0 / 10.0);
    assert_eq!(source(&r, "arcane_missiles").ticks, 10.0);
    // The third channel starts at 10 s: 3 x 400 mana.
    assert_eq!(source(&r, "arcane_missiles").casts, 3.0);
    close(r.mana.last().unwrap().mana, 10000.0 - 3.0 * 400.0);
}

#[test]
fn arcane_impact_and_arcane_mind_change_arcane_crits() {
    let mut d = data();
    fixed(&mut d, "arcane_blast", 100.0, 0.0, 1.0);
    // Arcane Impact made certain (100% a rank) and no crit from anywhere else: with the
    // talent every hit crits for the base 1.5, without it none does.
    force(&mut d, "arcane_impact", 0, 100.0);
    let mut c = mage(&["arcane_blast"], 10.0);
    talents(&mut c, &[("arcane_blast", 1)]);
    close(simulate(&d, &c).unwrap().dps_mean, 6.0 * 100.0 / 10.0);
    talents(&mut c, &[("arcane_blast", 1), ("arcane_impact", 3)]);
    close(simulate(&d, &c).unwrap().dps_mean, 6.0 * 150.0 / 10.0);
    // Arcane Mind: +100% of the crit bonus at rank 5, so 2.0.
    talents(
        &mut c,
        &[
            ("arcane_blast", 1),
            ("arcane_impact", 3),
            ("arcane_mind", 5),
        ],
    );
    close(simulate(&d, &c).unwrap().dps_mean, 6.0 * 200.0 / 10.0);
}

#[test]
fn arcane_missiles_ticks_crit_with_impact_and_arcane_mind() {
    let mut d = data();
    missiles(&mut d);
    force(&mut d, "arcane_impact", 0, 100.0);
    let mut c = mage(&["arcane_missiles"], 10.0);
    // Ten ticks of 200: no crit without Impact, then 1.5x, then 2.0x with Arcane Mind 5.
    close(simulate(&d, &c).unwrap().dps_mean, 200.0);
    talents(&mut c, &[("arcane_impact", 3)]);
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, 300.0);
    close(source(&r, "arcane_missiles").crits, 10.0);
    talents(&mut c, &[("arcane_impact", 3), ("arcane_mind", 5)]);
    close(simulate(&d, &c).unwrap().dps_mean, 400.0);
}

#[test]
fn arcane_mind_raises_intellect_and_the_mana_pool() {
    let d = data();
    let mut c = mage(&[], 10.0);
    c.intellect = 100.0;
    let plain = derive_stats(&d, &c).unwrap();
    talents(&mut c, &[("arcane_mind", 5)]);
    let more = derive_stats(&d, &c).unwrap();
    close(more.intellect, 110.0);
    close(plain.intellect, 100.0);
    // With a race the pool follows: 10 intellect x 15 mana.
    let mut r = Character::from_json(r#"{"class":"mage","race":"human","level":60}"#).unwrap();
    let base = derive_stats(&d, &r).unwrap();
    talents(&mut r, &[("arcane_mind", 5)]);
    let with = derive_stats(&d, &r).unwrap();
    close(with.intellect, base.intellect * 1.1);
    close(with.mana - base.mana, base.intellect * 0.1 * 15.0);
}

#[test]
fn clearcasting_makes_the_next_damage_spell_free() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 100.0);
    always(&mut d, "arcane_concentration", 100.0);
    let mut c = mage(&["frostbolt"], 10.0);
    // Casts end at 3, 6 and 9 s: 300 mana without the talent.
    let plain = simulate(&d, &c).unwrap();
    close(plain.mana.last().unwrap().mana, 10000.0 - 300.0);
    // With it every hit starts Clearcasting: only the first cast is paid.
    talents(&mut c, &[("arcane_concentration", 1)]);
    let r = simulate(&d, &c).unwrap();
    close(r.mana.last().unwrap().mana, 10000.0 - 100.0);
    close(r.dps_mean, plain.dps_mean);
}

#[test]
fn missile_barrage_makes_the_next_missiles_short_free_and_fast() {
    let mut d = data();
    missiles(&mut d);
    fixed(&mut d, "arcane_blast", 100.0, 0.0, 100.0);
    always(&mut d, "missile_barrage", 100.0);
    let mut c = mage(&["arcane_blast", "arcane_missiles"], 5.0);
    talents(&mut c, &[("arcane_blast", 1), ("missile_barrage", 1)]);
    cond(
        &mut c,
        "arcane_blast",
        r#"{"status_down":"missile_barrage"}"#,
    );
    cond(&mut c, "arcane_missiles", r#"{"status":"missile_barrage"}"#);
    // The Blast ends at 1.5 s and starts the Barrage: a 2.5 s channel with ticks every
    // 0.5 s (2.0 to 4.0 s), 5 x 200, and no mana for it; a second Blast starts at 4 s.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (100.0 + 1000.0) / 5.0);
    assert_eq!(source(&r, "arcane_missiles").ticks, 5.0);
    close(r.mana.last().unwrap().mana, 10000.0 - 100.0);
}

#[test]
fn heating_up_shortens_the_next_pyroblast_per_stack() {
    let mut d = data();
    fixed(&mut d, "fireball", 100.0, 0.0, 1.0);
    fixed(&mut d, "pyroblast", 200.0, 0.0, 1.0);
    let mut c = mage(&["pyroblast", "fireball"], 10.2);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("pyroblast", 1), ("heating_up", 1)]);
    cond(&mut c, "pyroblast", r#"{"status":"heating_up:2"}"#);
    // Fireballs crit at 3.5 and 7 s (2 stacks): Pyroblast is 6 x (1 - 0.5) = 3 s and ends at
    // 10 s. Everything crits for 1.5.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (150.0 + 150.0 + 300.0) / 10.2);
    assert_eq!(
        source(&r, "pyroblast").hits + source(&r, "pyroblast").crits,
        1.0
    );
}

#[test]
fn fire_blast_gives_heating_up_a_stack_per_hit_and_one_more_on_a_crit() {
    let mut d = data();
    fixed(&mut d, "fire_blast", 100.0, 0.0, 1.0);
    d.abilities.get_mut("fire_blast").unwrap().value.cooldown = 8.0;
    fixed(&mut d, "pyroblast", 200.0, 0.0, 1.0);
    let mut c = mage(&["pyroblast", "fire_blast"], 6.0);
    talents(&mut c, &[("pyroblast", 1), ("heating_up", 1)]);
    cond(&mut c, "pyroblast", r#"{"status":"heating_up:1"}"#);
    // A hit without a crit: one stack, Pyroblast starts at 1.5 s and takes 4.5 s: ends at 6 s.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (100.0 + 200.0) / 6.0);
    // A crit: two stacks, 3 s, ends at 4.5 s.
    c.gear_crit_percent = 100.0;
    c.fight.duration_seconds = 4.5;
    close(simulate(&d, &c).unwrap().dps_mean, (150.0 + 300.0) / 4.5);
}

#[test]
fn ice_lance_hits_four_times_as_hard_against_a_frozen_target() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    fixed(&mut d, "ice_lance", 50.0, 0.0, 1.0);
    always(&mut d, "frostbite", 100.0);
    let mut c = mage(&["ice_lance", "frostbolt"], 5.0);
    talents(&mut c, &[("ice_lance", 1)]);
    cond(&mut c, "ice_lance", r#"{"status":"frozen"}"#);
    // Nothing freezes the target: no Ice Lance. One Frostbolt (3 s).
    close(simulate(&d, &c).unwrap().dps_mean, 100.0 / 5.0);
    // Frostbite always freezes: Frostbolt at 3 s, then Ice Lance for 50 + 300%.
    talents(&mut c, &[("ice_lance", 1), ("frostbite", 1)]);
    close(simulate(&d, &c).unwrap().dps_mean, (100.0 + 200.0) / 5.0);
}

#[test]
fn fingers_of_frost_and_shatter_make_the_next_spells_crit_against_a_frozen_target() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    always(&mut d, "fingers_of_frost", 100.0);
    d.talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == "fingers_of_frost")
        .unwrap()
        .effects
        .as_mut()
        .unwrap()
        .value[1]
        .by_rank = Some(vec![1.0, 2.0]);
    always(&mut d, "shatter", 100.0);
    let mut c = mage(&["frostbolt"], 10.0);
    // Without Shatter nothing crits: casts at 3, 6 and 9 s.
    talents(&mut c, &[("ice_lance", 1), ("fingers_of_frost", 1)]);
    close(simulate(&d, &c).unwrap().dps_mean, 300.0 / 10.0);
    // With it the casts that find a charge (6 s and 9 s) crit for 1.5: the first has none.
    talents(
        &mut c,
        &[("ice_lance", 1), ("fingers_of_frost", 1), ("shatter", 1)],
    );
    close(
        simulate(&d, &c).unwrap().dps_mean,
        (100.0 + 150.0 + 150.0) / 10.0,
    );
}

#[test]
fn winters_chill_stacks_boost_the_next_cone_of_cold() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    fixed(&mut d, "cone_of_cold", 100.0, 0.0, 1.0);
    always(&mut d, "winter_s_chill", 100.0);
    let mut c = mage(&["cone_of_cold", "frostbolt"], 9.5);
    c.gear_spell_power = 1000.0;
    talents(&mut c, &[("winter_s_chill", 1)]);
    cond(&mut c, "cone_of_cold", r#"{"status":"winters_chill:3"}"#);
    // Frostbolts at 3, 6 and 9 s build 3 stacks; the Cone at 9 s: (100 + (0 + 3 x 0.07) x
    // 1000) x (1 + 3 x 0.2) = 310 x 1.6 = 496. The stacks are used up.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (300.0 + 496.0) / 9.5);
    // Improved Cone of Cold rank 3: +35%.
    talents(
        &mut c,
        &[("winter_s_chill", 1), ("improved_cone_of_cold", 3)],
    );
    close(
        simulate(&d, &c).unwrap().dps_mean,
        (300.0 + 496.0 * 1.35) / 9.5,
    );
}

#[test]
fn presence_of_mind_makes_one_cast_instant() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    let mut c = mage(&["presence_of_mind", "frostbolt"], 8.0);
    talents(&mut c, &[("presence_of_mind", 1)]);
    // The instant Frostbolt at 0, then 1.5 to 4.5 and 4.5 to 7.5: three hits. Without it: 3, 6.
    close(simulate(&d, &c).unwrap().dps_mean, 300.0 / 8.0);
    talents(&mut c, &[]);
    c.rotation = vec!["frostbolt".into()];
    close(simulate(&d, &c).unwrap().dps_mean, 200.0 / 8.0);
}

#[test]
fn ice_barrier_adds_fifteen_percent_frost_damage_only() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    fixed(&mut d, "fireball", 100.0, 0.0, 1.0);
    fixed(&mut d, "frostfire_bolt", 100.0, 0.0, 1.0);
    let mut c = mage(&["ice_barrier", "frostbolt"], 5.0);
    talents(&mut c, &[("cold_snap", 1), ("ice_barrier", 1)]);
    // The barrier at 0, Frostbolt 1.5 to 4.5.
    close(simulate(&d, &c).unwrap().dps_mean, 115.0 / 5.0);
    c.rotation = vec!["ice_barrier".into(), "fireball".into()];
    c.fight.duration_seconds = 5.0;
    // Fireball 1.5 to 5.0.
    close(simulate(&d, &c).unwrap().dps_mean, 100.0 / 5.0);
    // Frostfire Bolt is Frost too (3 s: 1.5 to 4.5).
    c.rotation = vec!["ice_barrier".into(), "frostfire_bolt".into()];
    close(simulate(&d, &c).unwrap().dps_mean, 115.0 / 5.0);
}

#[test]
fn cold_snap_resets_the_frost_cooldowns() {
    let mut d = data();
    fixed(&mut d, "ice_lance", 100.0, 0.0, 1.0);
    let mut c = mage(&["cold_snap", "ice_lance"], 10.0);
    talents(&mut c, &[("cold_snap", 1), ("ice_lance", 1)]);
    // Ice Lance at 0 (8 s cooldown), Cold Snap, Ice Lance at 1.5 and again at 9.5 s.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, 300.0 / 10.0);
    talents(&mut c, &[("ice_lance", 1)]);
    c.rotation = vec!["ice_lance".into()];
    close(simulate(&d, &c).unwrap().dps_mean, 200.0 / 10.0);
}

#[test]
fn the_wand_shoots_weapon_damage_and_wand_specialization_adds_to_it() {
    let d = data();
    let mut c = mage(&["shoot"], 9.5);
    c.weapon =
        Some(serde_json::from_str(r#"{"min_damage":100,"max_damage":100,"speed":2.0}"#).unwrap());
    c.strength = 500.0; // attack power does nothing for a wand
    // A shot every weapon speed: 0, 2, 4, 6 and 8 s.
    near(simulate(&d, &c).unwrap().dps_mean, 500.0 / 9.5);
    talents(&mut c, &[("wand_specialization", 2)]);
    near(simulate(&d, &c).unwrap().dps_mean, 500.0 * 1.25 / 9.5);
}

#[test]
fn arcane_subtlety_ignores_resistance() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    let mut c = mage(&["frostbolt"], 4.0);
    // 60 resistance on a level 60 caster: 0.75 x 60 / 300 = 15% less.
    c.target_spell_resistance = 60.0;
    close(simulate(&d, &c).unwrap().dps_mean, 85.0 / 4.0);
    // Arcane Subtlety rank 2 ignores 15 points: 0.75 x 45 / 300 = 11.25% less.
    talents(&mut c, &[("arcane_subtlety", 2)]);
    close(simulate(&d, &c).unwrap().dps_mean, 88.75 / 4.0);
}

#[test]
fn critical_mass_and_improved_flamestrike_add_crit_to_the_new_fire_spells() {
    let mut d = data();
    fixed(&mut d, "blast_wave", 100.0, 0.0, 1.0);
    fixed(&mut d, "flamestrike", 100.0, 0.0, 1.0);
    // Both talents made certain, with no other crit: the spell crits only with its talent.
    force(&mut d, "critical_mass", 0, 100.0);
    force(&mut d, "improved_flamestrike", 0, 100.0);
    let mut c = mage(&["blast_wave"], 4.0);
    talents(&mut c, &[("blast_wave", 1)]);
    close(simulate(&d, &c).unwrap().dps_mean, 100.0 / 4.0);
    talents(&mut c, &[("blast_wave", 1), ("critical_mass", 3)]);
    close(simulate(&d, &c).unwrap().dps_mean, 150.0 / 4.0);
    // Flamestrike: Improved Flamestrike alone, then Critical Mass alone (a Fire spell).
    c.rotation = vec!["flamestrike".into()];
    c.fight.duration_seconds = 3.0;
    talents(&mut c, &[]);
    close(simulate(&d, &c).unwrap().dps_mean, 100.0 / 3.0);
    talents(&mut c, &[("improved_flamestrike", 3)]);
    close(simulate(&d, &c).unwrap().dps_mean, 150.0 / 3.0);
    talents(&mut c, &[("critical_mass", 3)]);
    close(simulate(&d, &c).unwrap().dps_mean, 150.0 / 3.0);
}

#[test]
fn pyroblast_damage_over_time_ticks_can_crit() {
    let mut d = data();
    {
        let a = &mut d.abilities.get_mut("pyroblast").unwrap().value;
        a.ranks.clear();
        a.min_damage = 100.0;
        a.max_damage = 100.0;
        a.sp_coefficient = 0.0;
        a.mana_cost = 1.0;
        let dot = a.dot.as_mut().unwrap();
        dot.total_damage = 120.0; // 4 ticks of 30
        dot.sp_total_coefficient = 0.0;
    }
    let mut c = mage(&["pyroblast"], 9.5);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("pyroblast", 1)]);
    // The hit at 6 s crits (150); the first tick at 9 s is 30 x 1.5.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (150.0 + 45.0) / 9.5);
}

/// Ice Lance with a fixed hit, no cooldown, usable only in the last `share` percent of the fight.
fn late_lance(d: &mut ClassData, share: f64) {
    fixed(d, "ice_lance", 50.0, 0.0, 1.0);
    let a = &mut d.abilities.get_mut("ice_lance").unwrap().value;
    a.cooldown = 0.0;
    a.below_health_percent = Some(share);
}

/// Frostbolt that can be cast once (a long cooldown).
fn single_frostbolt(d: &mut ClassData) {
    fixed(d, "frostbolt", 100.0, 0.0, 1.0);
    d.abilities.get_mut("frostbolt").unwrap().value.cooldown = 100.0;
}

#[test]
fn shatter_crit_rates_at_each_rank_against_a_frozen_target() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    force(&mut d, "frostbite", 0, 100.0); // the target is always frozen after a hit
    let mut c = mage(&["frostbolt"], 30.0);
    c.fight.iterations = 4000;
    // Casts end at 3, 6, ... 30 s: the first meets an unfrozen target, nine meet a frozen one.
    for (rank, crit) in [(1, 0.17), (2, 0.33), (3, 0.50)] {
        talents(&mut c, &[("frostbite", 1), ("shatter", rank)]);
        let r = simulate(&d, &c).unwrap();
        let crits = source(&r, "frostbolt").crits;
        assert!((crits - 9.0 * crit).abs() < 0.12, "rank {rank}: {crits}");
    }
    talents(&mut c, &[("frostbite", 1)]);
    close(source(&simulate(&d, &c).unwrap(), "frostbolt").crits, 0.0);
}

#[test]
fn winters_chill_chance_follows_the_rank() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    fixed(&mut d, "cone_of_cold", 100.0, 0.0, 1.0);
    let mut c = mage(&["cone_of_cold", "frostbolt"], 9.5);
    c.fight.iterations = 4000;
    cond(&mut c, "cone_of_cold", r#"{"status":"winters_chill:3"}"#);
    // The Cone fires at 9 s only when all three Frostbolts applied a stack: 60% a rank 3
    // gives 0.6^3, and rank 5 (100%) always.
    talents(&mut c, &[("winter_s_chill", 3)]);
    let r = simulate(&d, &c).unwrap();
    assert!((source(&r, "cone_of_cold").casts - 0.216).abs() < 0.03);
    talents(&mut c, &[("winter_s_chill", 5)]);
    close(
        source(&simulate(&d, &c).unwrap(), "cone_of_cold").casts,
        1.0,
    );
}

#[test]
fn winters_chill_stops_at_five_stacks() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    fixed(&mut d, "cone_of_cold", 100.0, 0.0, 1.0);
    let mut c = mage(&["cone_of_cold", "frostbolt"], 20.0);
    talents(&mut c, &[("winter_s_chill", 5)]);
    // Six Frostbolts (3 to 18 s) land: a sixth stack would not be there.
    cond(&mut c, "cone_of_cold", r#"{"status":"winters_chill:6"}"#);
    assert_eq!(
        source(&simulate(&d, &c).unwrap(), "cone_of_cold").casts,
        0.0
    );
    cond(&mut c, "cone_of_cold", r#"{"status":"winters_chill:5"}"#);
    assert_eq!(
        source(&simulate(&d, &c).unwrap(), "cone_of_cold").casts,
        1.0
    );
}

#[test]
fn a_fingers_of_frost_ice_lance_applies_winters_chill() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    fixed(&mut d, "ice_lance", 50.0, 0.0, 1.0);
    d.abilities.get_mut("ice_lance").unwrap().value.cooldown = 0.0;
    fixed(&mut d, "cone_of_cold", 100.0, 0.0, 1.0);
    force(&mut d, "fingers_of_frost", 0, 100.0);
    force(&mut d, "winter_s_chill", 0, 0.0); // Frostbolt applies none
    force(&mut d, "winter_s_chill", 1, 100.0);
    let mut c = mage(&["cone_of_cold", "ice_lance", "frostbolt"], 5.0);
    c.gear_spell_power = 1000.0;
    talents(
        &mut c,
        &[
            ("ice_lance", 1),
            ("fingers_of_frost", 2),
            ("winter_s_chill", 1),
        ],
    );
    cond(&mut c, "cone_of_cold", r#"{"status":"winters_chill"}"#);
    cond(&mut c, "ice_lance", r#"{"status":"frozen"}"#);
    // Frostbolt at 3 s gives 2 charges; the empowered Ice Lance (50 x 4) adds a stack; the
    // Cone at 4.5 s: (100 + 0.07 x 1000) x 1.2 = 204.
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, (100.0 + 200.0 + 204.0) / 5.0);
    // Without the talent's second effect nothing applies the stack: no Cone.
    force(&mut d, "winter_s_chill", 1, 0.0);
    assert_eq!(
        source(&simulate(&d, &c).unwrap(), "cone_of_cold").casts,
        0.0
    );
}

#[test]
fn fingers_of_frost_renews_its_charges_instead_of_adding() {
    let mut d = data();
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    late_lance(&mut d, 40.0);
    force(&mut d, "fingers_of_frost", 0, 100.0);
    let mut c = mage(&["ice_lance", "frostbolt"], 10.0);
    talents(&mut c, &[("ice_lance", 1), ("fingers_of_frost", 2)]);
    cond(&mut c, "ice_lance", r#"{"status":"frozen"}"#);
    // Two Frostbolts (3 and 6 s): the second finds a charge, uses it, and the proc sets two
    // again (adding would leave three). From 6 s two Lances meet a frozen target; the third
    // does not, so Ice Lance is cast twice: 100 + 100 + 2 x 200 (adding would give three).
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "ice_lance").casts, 2.0);
    close(r.dps_mean, (100.0 + 100.0 + 400.0) / 10.0);
}

#[test]
fn fingers_of_frost_charges_end_after_15_seconds() {
    let mut d = data();
    single_frostbolt(&mut d);
    force(&mut d, "fingers_of_frost", 0, 100.0);
    let mut c = mage(&["ice_lance", "frostbolt"], 20.0);
    talents(&mut c, &[("ice_lance", 1), ("fingers_of_frost", 1)]);
    cond(&mut c, "ice_lance", r#"{"status":"frozen"}"#);
    // The charge starts at 3 s and ends at 18 s: a Lance from 17 s uses it, one from 19 s finds none.
    late_lance(&mut d, 15.0);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "ice_lance").casts, 1.0);
    late_lance(&mut d, 5.0);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "ice_lance").casts, 0.0);
}

#[test]
fn frozen_by_frostbite_ends_after_5_seconds() {
    let mut d = data();
    single_frostbolt(&mut d);
    force(&mut d, "frostbite", 0, 100.0);
    let mut c = mage(&["ice_lance", "frostbolt"], 10.0);
    talents(&mut c, &[("ice_lance", 1), ("frostbite", 1)]);
    cond(&mut c, "ice_lance", r#"{"status":"frozen"}"#);
    // Frozen from 3 s to 8 s: a Lance from 7 s fires (once: the target thaws at 8 s), one from 9 s does not.
    late_lance(&mut d, 30.0);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "ice_lance").casts, 1.0);
    late_lance(&mut d, 10.0);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "ice_lance").casts, 0.0);
}

fn heating_fixture(d: &mut ClassData) {
    fixed(d, "fire_blast", 100.0, 0.0, 1.0);
    fixed(d, "pyroblast", 200.0, 0.0, 1.0);
}

#[test]
fn heating_up_stops_at_three_stacks() {
    let mut d = data();
    heating_fixture(&mut d);
    d.abilities.get_mut("fire_blast").unwrap().value.cooldown = 0.0;
    let mut c = mage(&["pyroblast", "fire_blast"], 4.4);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("pyroblast", 1), ("heating_up", 1)]);
    cond(&mut c, "pyroblast", r#"{"status":"heating_up:3"}"#);
    // Fire Blasts crit at 0 and 1.5 s for two stacks each: capped at three, Pyroblast takes
    // 6 x 0.25 = 1.5 s from 3 s and ends at 4.5 s. Four stacks would make it instant at 3 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(
        source(&r, "pyroblast").crits + source(&r, "pyroblast").hits,
        0.0
    );
    c.fight.duration_seconds = 4.6;
    assert_eq!(source(&simulate(&d, &c).unwrap(), "pyroblast").crits, 1.0);
}

#[test]
fn heating_up_stacks_end_after_20_seconds() {
    let mut d = data();
    heating_fixture(&mut d);
    d.abilities.get_mut("fire_blast").unwrap().value.cooldown = 100.0;
    {
        let a = &mut d.abilities.get_mut("pyroblast").unwrap().value;
        a.below_health_percent = Some(40.0);
    }
    let mut c = mage(&["pyroblast", "fire_blast"], 30.0);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("pyroblast", 1), ("heating_up", 1)]);
    cond(&mut c, "pyroblast", r#"{"status":"heating_up:2"}"#);
    // The Fire Blast at 0 gives two stacks until 20 s: a Pyroblast from 18 s finds them
    // (3 s cast, ends at 21 s); one from 21 s does not.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "pyroblast").casts, 1.0);
    d.abilities
        .get_mut("pyroblast")
        .unwrap()
        .value
        .below_health_percent = Some(30.0);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "pyroblast").casts, 0.0);
}

#[test]
fn rotation_conditions_read_arcane_blast_stacks_clearcasting_and_presence_of_mind() {
    let mut d = data();
    fixed(&mut d, "arcane_blast", 100.0, 0.0, 1.0);
    fixed(&mut d, "fireball", 100.0, 0.0, 1.0);
    fixed(&mut d, "frostbolt", 100.0, 0.0, 1.0);
    // arcane_blast:N: Fireball waits for 3 stacks (Blasts end at 1.5, 3, 4.5 s), then
    // casts 4.5 to 8 s; with 4 stacks it would start at 6 s and end after the fight.
    let mut c = mage(&["fireball", "arcane_blast"], 8.5);
    talents(&mut c, &[("arcane_blast", 1)]);
    cond(&mut c, "fireball", r#"{"status":"arcane_blast:3"}"#);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "fireball").hits, 1.0);
    cond(&mut c, "fireball", r#"{"status":"arcane_blast:4"}"#);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "fireball").hits, 0.0);
    // clearcast: a Frostbolt always starts it, and Fireball then goes first (3 to 6.5 s).
    force(&mut d, "arcane_concentration", 0, 100.0);
    let mut c = mage(&["fireball", "frostbolt"], 7.0);
    talents(&mut c, &[("arcane_concentration", 1)]);
    cond(&mut c, "fireball", r#"{"status":"clearcast"}"#);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "fireball").hits, 1.0);
    talents(&mut c, &[]);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "fireball").hits, 0.0);
    // presence_of_mind: the instant Fireball at 0 s only exists while the state holds.
    let mut c = mage(&["presence_of_mind", "fireball"], 1.0);
    talents(&mut c, &[("presence_of_mind", 1)]);
    cond(&mut c, "fireball", r#"{"status":"presence_of_mind"}"#);
    close(simulate(&d, &c).unwrap().dps_mean, 100.0);
    cond(&mut c, "fireball", r#"{"status_down":"presence_of_mind"}"#);
    close(simulate(&d, &c).unwrap().dps_mean, 0.0);
}

#[test]
fn ignite_comes_from_the_pyroblast_hit_not_its_ticks() {
    let mut d = data();
    {
        let a = &mut d.abilities.get_mut("pyroblast").unwrap().value;
        a.ranks.clear();
        a.min_damage = 100.0;
        a.max_damage = 100.0;
        a.sp_coefficient = 0.0;
        a.mana_cost = 1.0;
        let dot = a.dot.as_mut().unwrap();
        dot.total_damage = 120.0;
        dot.sp_total_coefficient = 0.0;
    }
    let mut c = mage(&["pyroblast"], 9.5);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("pyroblast", 1), ("ignite", 5)]);
    // Hit at 6 s (150) burns 40% of it over two ticks of 30: one at 8 s; the Pyroblast tick at
    // 9 s (45) is a crit too and starts no new burn.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "ignite").damage / r.iterations as f64, 30.0);
    close(r.dps_mean, (150.0 + 30.0 + 45.0) / 9.5);
}
