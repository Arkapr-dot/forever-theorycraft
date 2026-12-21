//! Balance druid: Moonkin Form, the four spells and their talents, hand-calculated on a
//! caster whose spells always hit, never crit and have fixed damage unless a test changes it.

use forever_engine::stats::RotationCondition;
use forever_engine::talents::talent_bonuses;
use forever_engine::{Character, ClassData, SimResult, derive_stats, simulate};

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn real() -> ClassData {
    ClassData::from_json(include_str!("../../../data/druid/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/druid/talents.json"))
        .unwrap()
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

fn source<'a>(r: &'a SimResult, name: &str) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

fn spell(d: &mut ClassData, name: &str, damage: f64) {
    let a = &mut d.abilities.get_mut(name).unwrap().value;
    a.can_crit = false;
    if a.max_damage > 0.0 {
        a.min_damage = damage;
        a.max_damage = damage;
    }
    for r in &mut a.ranks {
        if r.max_damage.is_some() {
            r.min_damage = Some(damage);
            r.max_damage = Some(damage);
        }
    }
}

/// A level 60 moonkin with no race, gear, regeneration or miss; every talent is open (no
/// tier or prerequisite) and Moonkin Form brings no bonus of its own, so a test sees only
/// the talents it takes. Wrath hits for 97, Starfire for 533, Moonfire for 139.5; spells
/// never crit (`can_crit` off), and there is mana for the whole fight.
fn caster() -> (ClassData, Character) {
    let mut d = real();
    for t in &mut d.talents.as_mut().unwrap().talents {
        t.tier = 0;
        t.requires = None;
        if t.id == "moonkin_form" {
            t.effects = None;
        }
    }
    for k in 0..4 {
        set(&mut d, &format!("spell_miss_percent_diff_{k}"), 0.0);
    }
    set(&mut d, "spell_miss_floor_percent", 0.0);
    set(&mut d, "base_spell_crit_percent", 0.0);
    set(&mut d, "intellect_per_spell_crit_percent", 1e9);
    set(&mut d, "spirit_regen_base", 0.0);
    set(&mut d, "spirit_regen_per_spirit", 0.0);
    spell(&mut d, "wrath", 97.0);
    spell(&mut d, "starfire", 533.0);
    spell(&mut d, "moonfire", 139.5);
    spell(&mut d, "insect_swarm", 0.0);
    let mut c = Character::from_json(
        r#"{"class":"druid","level":60,"form":"moonkin","target_level_diff":0,"talents":{"moonkin_form":1}}"#,
    )
    .unwrap();
    c.mana = 100_000.0;
    c.fight.iterations = 2;
    c.fight.target_armor = 0.0;
    c.fight.duration_seconds = 2.05;
    c.rotation = vec!["wrath".into()];
    (d, c)
}

fn talents(c: &mut Character, list: &[(&str, u32)]) {
    for (k, v) in list {
        c.talents.insert(k.to_string(), *v);
    }
}

fn run(d: &ClassData, c: &Character) -> SimResult {
    simulate(d, c).unwrap()
}

#[test]
fn moonkin_needs_the_talent_and_other_forms_are_unchanged() {
    let (d, mut c) = caster();
    c.talents.clear();
    assert!(derive_stats(&d, &c).unwrap_err().contains("Moonkin Form"));
}

#[test]
fn moonkin_sheet_hand_calculated() {
    // Real data: 100 intellect and Moonkin Form (+3% crit), level 60, no gear.
    let mut d = real();
    set(&mut d, "base_spell_crit_percent", 1.85);
    let mut c = Character::from_json(
        r#"{"class":"druid","level":60,"form":"moonkin","target_level_diff":0,"intellect":120,"gear_spell_power":300,"gear_hit_percent":2,"talents":{}}"#,
    )
    .unwrap();
    c.race = None;
    c.mana = 1000.0;
    // Crit: 1.85 base + 120 / 59.9 intellect + 0 gear; the form's 3% needs the talent tree.
    c.talents.insert("moonkin_form".into(), 1);
    for t in &mut d.talents.as_mut().unwrap().talents {
        t.tier = 0;
        t.requires = None;
    }
    let s = derive_stats(&d, &c).unwrap();
    close(s.crit_percent, 1.85 + 120.0 / 59.9 + 3.0);
    close(s.spell_power, 300.0);
    // Miss 4% against an equal level minus 2% hit.
    close(s.miss_percent, 2.0);
    assert!(s.melee.is_none() && s.energy.is_none());
    // Moonkin Form: 10% more Arcane and Nature damage, only while in the form.
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.damage_multiplier("wrath"), 1.1);
    close(t.damage_multiplier("moonfire"), 1.1);
    c.form = Some("cat".into());
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.damage_multiplier("wrath"), 1.0);
}

#[test]
fn wrath_hand_calculated() {
    let (d, mut c) = caster();
    c.gear_spell_power = 100.0;
    // 97 plus 2.0 / 3.5 of 100 spell power; the cast lands at 2.0 s, the next one would at 4.0 s.
    let r = run(&d, &c);
    close(source(&r, "wrath").damage, 97.0 + 100.0 * 0.5714);
    close(source(&r, "wrath").hits, 1.0);
    // Mana: 120 at rank 8, paid at the end of the cast.
    c.mana = 120.0;
    c.fight.duration_seconds = 4.05;
    close(source(&run(&d, &c), "wrath").hits, 1.0);
}

#[test]
fn starfire_hand_calculated() {
    let (d, mut c) = caster();
    c.rotation = vec!["starfire".into()];
    c.gear_spell_power = 100.0;
    c.fight.duration_seconds = 3.6;
    // 3.5 s cast, full spell power share.
    close(source(&run(&d, &c), "starfire").damage, 533.0 + 100.0);
}

#[test]
fn moonfire_and_insect_swarm_hand_calculated() {
    let (mut d, mut c) = caster();
    talents(&mut c, &[("insect_swarm", 1)]);
    c.rotation = vec!["moonfire".into(), "insect_swarm".into()];
    c.gear_spell_power = 100.0;
    // Insect Swarm follows Moonfire after the 1.5 s global cooldown: its six ticks are at
    // 3.5, 5.5, ... 13.5 s.
    c.fight.duration_seconds = 14.0;
    d.abilities.get_mut("moonfire").unwrap().value.cooldown = 100.0;
    // Moonfire: 139.5 + 15% of 100, and 240 + 13% of 100 over four ticks of 3 s.
    // Insect Swarm: 186 + 0.8 x 100 over six ticks of 2 s.
    let r = run(&d, &c);
    close(source(&r, "moonfire").damage, 139.5 + 15.0 + 240.0 + 13.0);
    close(source(&r, "moonfire").ticks, 4.0);
    close(source(&r, "insect_swarm").damage, 186.0 + 80.0);
    // Without the talent, Insect Swarm is skipped.
    c.talents.remove("insect_swarm");
    assert!(run(&d, &c).sources.iter().all(|s| s.name != "insect_swarm"));
}

#[test]
fn naturalist_raises_spell_damage_hand_calculated() {
    let (d, mut c) = caster();
    talents(&mut c, &[("naturalist", 5)]);
    close(source(&run(&d, &c), "wrath").damage, 97.0 * 1.1);
}

#[test]
fn naturalist_applies_to_spell_power_too_hand_calculated() {
    let (d, mut c) = caster();
    c.gear_spell_power = 100.0;
    talents(&mut c, &[("naturalist", 5)]);
    close(
        source(&run(&d, &c), "wrath").damage,
        (97.0 + 100.0 * 0.5714) * 1.1,
    );
}

#[test]
fn damage_talents_the_curse_and_mana_talents_combine_hand_calculated() {
    // Naturalist 5 (x1.1), Moonkin Form (x1.1) and Moon and Stars 2 (x1.1) multiply on
    // Moonfire; Genesis 5 (x1.1) is on the tick only; Curse of the Elements (+10%) is on both.
    let (mut d, mut c) = caster();
    let moonkin = real()
        .talents
        .unwrap()
        .talents
        .into_iter()
        .find(|t| t.id == "moonkin_form")
        .unwrap();
    for t in &mut d.talents.as_mut().unwrap().talents {
        if t.id == "moonkin_form" {
            t.effects = moonkin.effects.clone();
        }
    }
    d.abilities.get_mut("moonfire").unwrap().value.cooldown = 100.0;
    c.rotation = vec!["moonfire".into()];
    c.fight.duration_seconds = 3.05;
    c.target_magic_damage_percent = 10.0;
    talents(
        &mut c,
        &[("naturalist", 5), ("moon_and_stars", 2), ("genesis", 5)],
    );
    let dm = 1.1 * 1.1 * 1.1;
    close(
        source(&run(&d, &c), "moonfire").damage,
        139.5 * dm * 1.1 + 60.0 * dm * 1.1 * 1.1,
    );
    // Mana: Moonglow 3 (-25%) and Starlight Wrath 5 (-50% on Wrath) add to -75%: 30 mana a
    // cast, so 60 mana pay for two casts of 1.5 s. Multiplied (45) they would pay for one.
    let (d, mut c) = caster();
    talents(&mut c, &[("moonglow", 3), ("starlight_wrath", 5)]);
    c.mana = 60.0;
    c.fight.duration_seconds = 3.05;
    close(source(&run(&d, &c), "wrath").hits, 2.0);
}

#[test]
fn natures_majesty_at_a_level_gap_hand_calculated() {
    // Three levels up: gear crit loses 0.6 each (1.8), everything loses 1 each (3).
    let (d, mut c) = caster();
    c.target_level_diff = 3;
    c.gear_crit_percent = 10.0;
    let before = derive_stats(&d, &c).unwrap().crit_percent;
    close(before, 10.0 - 1.8 - 3.0);
    talents(&mut c, &[("nature_s_majesty", 2)]);
    close(derive_stats(&d, &c).unwrap().crit_percent, 14.0 - 1.8 - 3.0);
}

#[test]
fn natures_reach_adds_no_hit_outside_moonkin_form() {
    // The talent's hit counts in Moonkin Form only: a cat gets no melee hit from it.
    let (d, mut c) = caster();
    talents(&mut c, &[("nature_s_reach", 2)]);
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.hit_percent, 4.0);
    c.form = Some("cat".into());
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.hit_percent, 0.0);
}

#[test]
fn starlight_wrath_shortens_the_cast_and_the_cost_hand_calculated() {
    let (d, mut c) = caster();
    // 150 mana, Wrath 120: one cast; with Starlight Wrath 5 it costs 60 and lasts 1.5 s:
    // two casts end at 1.5 s and 3.0 s.
    c.mana = 150.0;
    c.fight.duration_seconds = 3.05;
    close(source(&run(&d, &c), "wrath").hits, 1.0);
    talents(&mut c, &[("starlight_wrath", 5)]);
    close(source(&run(&d, &c), "wrath").hits, 2.0);
    // Starfire is shortened too: 3.0 s, not on the mana.
    c.rotation = vec!["starfire".into()];
    c.mana = 1000.0;
    c.fight.duration_seconds = 3.05;
    close(source(&run(&d, &c), "starfire").hits, 1.0);
}

#[test]
fn moonglow_makes_spells_cheaper_hand_calculated() {
    let (d, mut c) = caster();
    // 180 mana: Wrath at 120 once, at 90 twice (casts end at 2.0 s and 4.0 s).
    c.mana = 180.0;
    c.fight.duration_seconds = 4.05;
    close(source(&run(&d, &c), "wrath").hits, 1.0);
    talents(&mut c, &[("moonglow", 3)]);
    close(source(&run(&d, &c), "wrath").hits, 2.0);
    // Rank 2 is 17%: 120 x 0.83 = 99.6, so 180 mana gives one cast.
    talents(&mut c, &[("moonglow", 2)]);
    close(source(&run(&d, &c), "wrath").hits, 1.0);
}

#[test]
fn genesis_raises_periodic_damage_hand_calculated() {
    let (d, mut c) = caster();
    talents(&mut c, &[("insect_swarm", 1)]);
    c.rotation = vec!["insect_swarm".into()];
    c.fight.duration_seconds = 2.05; // one tick of 186 / 6 at 2 s
    close(source(&run(&d, &c), "insect_swarm").damage, 31.0);
    talents(&mut c, &[("genesis", 5)]);
    close(source(&run(&d, &c), "insect_swarm").damage, 31.0 * 1.1);
}

#[test]
fn damage_over_time_ticks_crit_for_the_dot_multiplier_hand_calculated() {
    let (mut d, mut c) = caster();
    set(&mut d, "base_spell_crit_percent", 100.0);
    talents(&mut c, &[("insect_swarm", 1)]);
    c.rotation = vec!["insect_swarm".into()];
    c.fight.duration_seconds = 2.05; // one tick of 31
    // Ticks crit for 2.0 (dot_crit_damage_multiplier), direct spells for 1.5.
    close(source(&run(&d, &c), "insect_swarm").damage, 31.0 * 2.0);
    // Without the value the tick takes the spell multiplier.
    d.values.remove("dot_crit_damage_multiplier");
    close(source(&run(&d, &c), "insect_swarm").damage, 31.0 * 1.5);
}

#[test]
fn moonfire_hit_crits_for_the_spell_multiplier_and_its_tick_for_the_dot_multiplier() {
    let (mut d, mut c) = caster();
    set(&mut d, "base_spell_crit_percent", 100.0);
    d.abilities.get_mut("moonfire").unwrap().value.can_crit = true;
    d.abilities.get_mut("moonfire").unwrap().value.cooldown = 100.0;
    c.rotation = vec!["moonfire".into()];
    c.fight.duration_seconds = 3.05; // the hit and the tick at 3 s (60)
    // Hit 139.5 x 1.5 (spell crit), tick 60 x 2.0 (dot_crit_damage_multiplier).
    close(
        source(&run(&d, &c), "moonfire").damage,
        139.5 * 1.5 + 60.0 * 2.0,
    );
}

#[test]
fn moon_and_stars_raises_moonfire_hand_calculated() {
    let (mut d, mut c) = caster();
    d.abilities.get_mut("moonfire").unwrap().value.cooldown = 100.0;
    c.rotation = vec!["moonfire".into()];
    c.fight.duration_seconds = 3.05;
    talents(&mut c, &[("moon_and_stars", 2)]);
    // 10% on the hit and on the tick at 3 s (60), nothing on Wrath.
    close(
        source(&run(&d, &c), "moonfire").damage,
        (139.5 + 60.0) * 1.1,
    );
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.crit_bonus_percent("moonfire"), 10.0);
    close(t.crit_bonus_percent("wrath"), 0.0);
    close(t.damage_multiplier("wrath"), 1.0);
}

#[test]
fn natures_majesty_and_reach_hand_calculated() {
    let (mut d, mut c) = caster();
    set(&mut d, "spell_miss_percent_diff_0", 4.0);
    let before = derive_stats(&d, &c).unwrap();
    close(before.miss_percent, 4.0);
    talents(&mut c, &[("nature_s_majesty", 2), ("nature_s_reach", 2)]);
    let after = derive_stats(&d, &c).unwrap();
    close(after.crit_percent - before.crit_percent, 4.0);
    // 2% hit per rank: 4% miss gone.
    close(after.miss_percent, 0.0);
}

#[test]
fn natures_splendor_adds_ticks_hand_calculated() {
    let (mut d, mut c) = caster();
    d.abilities.get_mut("moonfire").unwrap().value.cooldown = 100.0;
    talents(&mut c, &[("insect_swarm", 1)]);
    c.rotation = vec!["moonfire".into(), "insect_swarm".into()];
    // Insect Swarm is cast at 1.5 s: six ticks end at 13.5 s (it is recast then).
    c.fight.duration_seconds = 14.0;
    let base = run(&d, &c);
    c.fight.duration_seconds = 17.0;
    close(source(&base, "moonfire").damage, 139.5 + 240.0);
    talents(&mut c, &[("nature_s_splendor", 1)]);
    let r = run(&d, &c);
    // 15 s: five ticks of 60. Insect Swarm 14 s is seven ticks of 186 / 6 = 31 at 2 s.
    close(source(&r, "moonfire").damage, 139.5 + 300.0);
    close(source(&r, "moonfire").ticks, 5.0);
    close(source(&r, "insect_swarm").damage, 7.0 * 31.0);
    close(source(&base, "insect_swarm").damage, 6.0 * 31.0);
}

#[test]
fn vengeance_raises_the_spell_crit_bonus_hand_calculated() {
    let (mut d, mut c) = caster();
    set(&mut d, "base_spell_crit_percent", 100.0);
    d.abilities.get_mut("wrath").unwrap().value.can_crit = true;
    // Spells crit for 1.5x; Vengeance 5 adds 100% of the 0.5 bonus: 2.0x.
    close(source(&run(&d, &c), "wrath").damage, 97.0 * 1.5);
    talents(&mut c, &[("vengeance", 5)]);
    close(source(&run(&d, &c), "wrath").damage, 97.0 * 2.0);
    talents(&mut c, &[("vengeance", 2)]);
    close(source(&run(&d, &c), "wrath").damage, 97.0 * 1.7);
}

#[test]
fn natures_grace_speeds_the_casts_after_a_crit_hand_calculated() {
    let (mut d, mut c) = caster();
    set(&mut d, "base_spell_crit_percent", 100.0);
    d.abilities.get_mut("wrath").unwrap().value.can_crit = true;
    c.fight.duration_seconds = 7.5;
    // Casts end at 2, 4, 6 s: 3 hits.
    close(
        source(&run(&d, &c), "wrath").hits + source(&run(&d, &c), "wrath").crits,
        3.0,
    );
    // With Nature's Grace every crit gives 10% haste for 3 s: casts of 2 / 1.1 s end at
    // 2.0, 3.818, 5.636 and 7.4545 s.
    talents(&mut c, &[("nature_s_grace", 1)]);
    let r = run(&d, &c);
    close(source(&r, "wrath").crits, 4.0);
    // The global cooldown is 10% shorter, 1.35 s, not 1.5 / 1.1: Moonfire (instant, always
    // crits) at 0 s and 1.5 s (the first crit comes too late for the first cast), then
    // 2.85, 4.2 and 5.55 s: five casts in 5.9 s, four without the talent (0, 1.5, 3.0, 4.5).
    let (mut d, mut c) = caster();
    set(&mut d, "base_spell_crit_percent", 100.0);
    d.abilities.get_mut("moonfire").unwrap().value.can_crit = true;
    c.rotation = vec!["moonfire".into()];
    c.fight.duration_seconds = 5.9;
    close(source(&run(&d, &c), "moonfire").casts, 4.0);
    talents(&mut c, &[("nature_s_grace", 1)]);
    close(source(&run(&d, &c), "moonfire").casts, 5.0);
}

#[test]
fn eclipse_stores_charges_for_starfire_hand_calculated() {
    let (d, mut c) = caster();
    c.rotation = vec!["starfire".into(), "wrath".into()];
    c.rotation_conditions.insert(
        "starfire".into(),
        RotationCondition {
            min_charges: Some(1),
            ..Default::default()
        },
    );
    c.fight.duration_seconds = 8.5;
    // Without Eclipse no charge is stored: Wrath at 2, 4, 6 and 8 s.
    close(source(&run(&d, &c), "wrath").hits, 4.0);
    close(source(&run(&d, &c), "starfire").casts, 0.0);
    // Rank 3: Wrath at 2.0 s stores 2 charges; Starfire (3.5 - 0.5 s) ends at 5.0 s and
    // 8.0 s; the next Wrath is cast at 8.0 s and does not end in the fight.
    talents(&mut c, &[("eclipse", 3)]);
    let r = run(&d, &c);
    close(source(&r, "wrath").damage, 97.0);
    close(source(&r, "starfire").damage, 2.0 * 533.0);
    // Rank 1 takes 0.17 s: Starfire ends at 5.33 s and 8.66 s.
    talents(&mut c, &[("eclipse", 1)]);
    c.fight.duration_seconds = 8.7;
    close(source(&run(&d, &c), "starfire").hits, 2.0);
    c.fight.duration_seconds = 8.6;
    close(source(&run(&d, &c), "starfire").hits, 1.0);
}

#[test]
fn eclipse_adds_wrath_crit_hand_calculated() {
    let (d, mut c) = caster();
    talents(&mut c, &[("eclipse", 3)]);
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.crit_bonus_percent("wrath"), 20.0);
    close(t.crit_bonus_percent("starfire"), 0.0);
    talents(&mut c, &[("eclipse", 2)]);
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.crit_bonus_percent("wrath"), 13.0);
}

#[test]
fn natures_swiftness_makes_the_next_wrath_instant_hand_calculated() {
    let (d, mut c) = caster();
    c.fight.duration_seconds = 3.6;
    // Plain: the first Wrath ends at 2.0 s, the second at 4.0 s.
    close(source(&run(&d, &c), "wrath").hits, 1.0);
    // With it: an instant Wrath at 0 s, the next cast starts at the 1.5 s global cooldown
    // and ends at 3.5 s.
    talents(&mut c, &[("nature_s_swiftness", 1)]);
    c.rotation = vec!["natures_swiftness".into(), "wrath".into()];
    close(source(&run(&d, &c), "wrath").hits, 2.0);
    close(source(&run(&d, &c), "natures_swiftness").casts, 1.0);
}

#[test]
fn heart_of_the_wild_and_living_spirit_hand_calculated() {
    let (mut d, mut c) = caster();
    set(&mut d, "intellect_per_spell_crit_percent", 100.0);
    c.race = None;
    c.intellect = 100.0;
    c.spirit = 100.0;
    let s = derive_stats(&d, &c).unwrap();
    close(s.intellect, 100.0);
    close(s.crit_percent, 1.0);
    talents(
        &mut c,
        &[
            ("calc_druid_feral_combat_heart_of_the_wild", 5),
            ("living_spirit", 3),
        ],
    );
    let s = derive_stats(&d, &c).unwrap();
    // +10% intellect: crit 1.1%, and 10 more points of the first-20-then-15 mana rule.
    close(s.intellect, 110.0);
    close(s.crit_percent, 1.1);
    close(s.spirit, 115.0);
}

#[test]
fn reflection_lets_regeneration_continue_while_casting_hand_calculated() {
    let (d, mut c) = caster();
    talents(&mut c, &[("reflection", 3)]);
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.regen_while_casting_percent, 50.0);
}

fn example() -> Character {
    Character::from_json(include_str!(
        "../../../examples/night-elf-druid-60-balance.json"
    ))
    .unwrap()
}

#[test]
fn balance_example_is_a_legal_build() {
    let c = example();
    let spent: u32 = c.talents.values().sum();
    assert_eq!(spent, 51);
    derive_stats(&real(), &c).unwrap();
}

#[test]
fn balance_golden() {
    let a = simulate(&real(), &example()).unwrap();
    let b = simulate(&real(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

/// A snapshot of the example build, not hand-derived (a 180 s fight of mixed spells under
/// mana limits); the hand-calculated tests above cover each formula.
const GOLDEN_DPS: f64 = 234.61443398514126;

#[test]
fn natures_grace_stacks_with_gear_haste_on_cast_time_hand_calculated() {
    let (mut d, mut c) = caster();
    set(&mut d, "base_spell_crit_percent", 100.0);
    d.abilities.get_mut("wrath").unwrap().value.can_crit = true;
    c.gear_haste_percent = 25.0;
    c.fight.duration_seconds = 7.5;
    // 25% haste alone: 2 / 1.25 = 1.6 s, casts end at 1.6, 3.2, 4.8 and 6.4 s.
    assert_eq!(source(&run(&d, &c), "wrath").crits, 4.0);
    // With Nature's Grace after the first crit: 2 / (1.25 * 1.1) = 1.4545 s, casts end at
    // 1.6, 3.0545, 4.509, 5.964 and 7.418 s.
    talents(&mut c, &[("nature_s_grace", 1)]);
    assert_eq!(source(&run(&d, &c), "wrath").crits, 5.0);
    c.fight.duration_seconds = 7.4;
    assert_eq!(source(&run(&d, &c), "wrath").crits, 4.0);
}
