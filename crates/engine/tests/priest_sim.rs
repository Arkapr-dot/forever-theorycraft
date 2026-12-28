//! The shadow priest on the shared spell model: Mind Blast, Shadow Word: Pain, Devouring
//! Plague, the Mind Flay channel, Shadowform, Shadow Weaving and the fixed-seed golden.

use forever_engine::{BuffDb, Character, ClassData, apply_buffs, derive_stats, simulate};

fn real_data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/priest/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/priest/talents.json"))
        .unwrap()
}

/// No base crit and no miss floor, so a hand-calculated fight has no luck in it.
fn data() -> ClassData {
    let mut d = real_data();
    d.values.get_mut("base_spell_crit_percent").unwrap().value = 0.0;
    d.values.get_mut("spell_min_miss_percent").unwrap().value = 0.0;
    d
}

/// A spell with a fixed hit, a chosen spell power share and no cooldown or ranks.
fn fixed(d: &mut ClassData, id: &str, damage: f64, coefficient: f64) {
    let a = &mut d.abilities.get_mut(id).unwrap().value;
    a.ranks.clear();
    a.min_damage = damage;
    a.max_damage = damage;
    a.sp_coefficient = coefficient;
    a.cooldown = 0.0;
}

/// A damage over time with a chosen total, spell power share, no crit and no ranks.
fn dot(d: &mut ClassData, id: &str, total: f64, sp: f64) {
    let a = &mut d.abilities.get_mut(id).unwrap().value;
    a.ranks.clear();
    let x = a.dot.as_mut().unwrap();
    x.total_damage = total;
    x.sp_total_coefficient = sp;
}

/// A level 60 priest without a race (sheet totals): no crit, no miss against a level 60
/// target, a big mana pool, no talents.
fn priest(rotation: &[&str], seconds: f64) -> Character {
    let mut c = Character::from_json(
        r#"{"class":"priest","level":60,"mana":10000,"fight":{"target_armor":0,"iterations":1}}"#,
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

/// 30 points in Shadow Magic that open Shadowform: 5 + 5 + 5 + 2 + 1 + 2 + 1 + 3 + 2 + 5.
const SHADOW_30: &[(&str, u32)] = &[
    ("shadow_focus", 5),
    ("spirit_tap", 5),
    ("improved_mind_blast", 5),
    ("improved_shadow_word_pain", 2),
    ("mind_flay", 1),
    ("improved_mind_flay", 2),
    ("vampiric_embrace", 1),
    ("shadow_weaving", 3),
    ("devouring_contagion", 2),
    ("darkness", 5),
    ("shadowform", 1),
];

fn shadow(without: &[&str]) -> Vec<(&'static str, u32)> {
    SHADOW_30
        .iter()
        .filter(|(k, _)| !without.contains(k))
        .copied()
        .collect()
}

/// Shadowform without Darkness: Blackout stands in for its five points.
fn shadowform_only() -> Vec<(&'static str, u32)> {
    SHADOW_30
        .iter()
        .map(|&(k, v)| {
            if k == "darkness" {
                ("blackout", v)
            } else {
                (k, v)
            }
        })
        .collect()
}

/// Fifteen points that open Mind Flay, Shadow Weaving and the third tier, with no effect of
/// their own on these fights.
const OPENER: &[(&str, u32)] = &[
    ("blackout", 5),
    ("spirit_tap", 5),
    ("improved_mind_blast", 5),
];

fn opened(more: &[(&'static str, u32)]) -> Vec<(&'static str, u32)> {
    OPENER.iter().chain(more).copied().collect()
}

#[test]
fn mind_blast_is_the_hit_plus_spell_power_times_its_share_and_its_cooldown_shortens() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.4286);
    d.abilities.get_mut("mind_blast").unwrap().value.cooldown = 8.0;
    let mut c = priest(&["mind_blast"], 20.0);
    c.gear_spell_power = 300.0;
    // 1.5 s cast, 8 s cooldown: hits at 1.5, 9.5 and 17.5 s, each 1000 + 0.4286 x 300.
    let hit = 1000.0 + 0.4286 * 300.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].hits, 3.0);
    close(r.dps_mean, 3.0 * hit / 20.0);
    // Improved Mind Blast 5 (-2.5 s): hits at 1.5, 7, 12.5 and 18 s.
    talents(&mut c, &[("blackout", 5), ("improved_mind_blast", 5)]);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 4.0);
}

#[test]
fn the_rank_at_level_60_is_the_spellbook_top_rank() {
    let d = real_data();
    let a = d.abilities["mind_blast"].value.at_level(60);
    assert_eq!(
        (a.min_damage, a.max_damage, a.mana_cost),
        (477.0, 503.0, 350.0)
    );
    let p = d.abilities["shadow_word_pain"].value.at_level(60);
    assert_eq!(
        (p.dot.as_ref().unwrap().total_damage, p.mana_cost),
        (762.0, 470.0)
    );
    let f = d.abilities["mind_flay"].value.at_level(60);
    assert_eq!(
        (f.dot.as_ref().unwrap().total_damage, f.mana_cost),
        (390.0, 205.0)
    );
    let s = d.abilities["smite"].value.at_level(60);
    assert_eq!(
        (s.min_damage, s.max_damage, s.mana_cost),
        (167.0, 186.0, 280.0)
    );
}

#[test]
fn shadow_word_pain_ticks_every_three_seconds_with_spell_power_and_lasts_longer_with_the_talent() {
    let mut d = data();
    dot(&mut d, "shadow_word_pain", 762.0, 0.2);
    let mut c = priest(&["shadow_word_pain"], 20.0);
    c.gear_spell_power = 300.0;
    // 762 / 6 = 127 a tick plus 0.2 x 300 / 6 = 10: six ticks at 3 ... 18 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].ticks, 6.0);
    close(r.dps_mean, 6.0 * 137.0 / 20.0);
    // Improved Shadow Word: Pain 2: 24 s, eight ticks of the same size.
    talents(&mut c, &opened(&[("improved_shadow_word_pain", 2)]));
    c.fight.duration_seconds = 25.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].ticks, 8.0);
    close(r.dps_mean, 8.0 * 137.0 / 25.0);
}

#[test]
fn mind_flay_is_a_three_second_channel_of_three_ticks_and_improved_mind_flay_grows_them() {
    let mut d = data();
    dot(&mut d, "mind_flay", 300.0, 0.0);
    let mut c = priest(&["mind_flay"], 9.5);
    talents(&mut c, &opened(&[("mind_flay", 1)]));
    // Casts at 0, 3, 6 and 9 s; ticks of 100 at every second from 1 to 9 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].casts, 4.0);
    assert_eq!(r.sources[1].ticks, 9.0);
    close(r.dps_mean, 900.0 / 9.5);
    // Rank 2: each tick 35% above the one before: 100 + 135 + 182.25 a channel, three channels.
    talents(
        &mut c,
        &opened(&[("mind_flay", 1), ("improved_mind_flay", 2)]),
    );
    close(simulate(&d, &c).unwrap().dps_mean, 3.0 * 417.25 / 9.5);
    // Rank 1: 18%.
    talents(
        &mut c,
        &opened(&[("mind_flay", 1), ("improved_mind_flay", 1)]),
    );
    close(simulate(&d, &c).unwrap().dps_mean, 3.0 * 357.24 / 9.5);
}

#[test]
fn a_resisted_channel_still_holds_the_caster_for_its_length() {
    let mut d = data();
    dot(&mut d, "mind_flay", 300.0, 0.0);
    let mut c = priest(&["mind_flay"], 9.5);
    talents(&mut c, &opened(&[("mind_flay", 1)]));
    c.gear_hit_percent = 0.0;
    d.values.get_mut("spell_base_miss_percent").unwrap().value = 100.0;
    // Every cast misses (no hit from talents): no ticks, but the caster is busy 3 s a press
    // (the engine rule for channels): presses at 0, 3, 6 and 9 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].ticks, 0.0);
    assert_eq!(r.sources[1].casts, 4.0);
    close(r.dps_mean, 0.0);
}

#[test]
fn shadow_weaving_adds_three_percent_per_stack_up_to_five_and_is_shared_by_the_spells() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.0);
    d.abilities.get_mut("mind_blast").unwrap().value.can_crit = false;
    let mut c = priest(&["mind_blast"], 10.0);
    talents(&mut c, &opened(&[("shadow_weaving", 3)]));
    // Hits at 1.5, 3, ... 9 s take the stacks of the earlier ones, at most five.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].hits, 6.0);
    close(
        r.dps_mean,
        1000.0 * (1.0 + 1.03 + 1.06 + 1.09 + 1.12 + 1.15) / 10.0,
    );
    // Shadow Word: Pain applies a stack on its cast, and Mind Blast's hit at 3 s takes it.
    dot(&mut d, "shadow_word_pain", 0.0, 0.0);
    let mut c = priest(&["shadow_word_pain", "mind_blast"], 3.5);
    talents(&mut c, &opened(&[("shadow_weaving", 3)]));
    let r = simulate(&d, &c).unwrap();
    close(r.dps_mean, 1000.0 * 1.03 / 3.5);
}

#[test]
fn shadowform_adds_ten_percent_and_halves_the_cost_and_doubles_the_crit_bonus_of_shadow_spells() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.0);
    fixed(&mut d, "smite", 1000.0, 0.0);
    let mut c = priest(&["mind_blast"], 1.6);
    c.gear_crit_percent = 100.0;
    // A crit deals 1.5x; Shadowform raises the bonus by 100%: 2.0x, and 10% more damage.
    close(simulate(&d, &c).unwrap().dps_mean, 1500.0 / 1.6);
    talents(&mut c, &shadowform_only());
    close(simulate(&d, &c).unwrap().dps_mean, 1000.0 * 1.1 * 2.0 / 1.6);
    // Smite is Holy: neither the damage nor the crit bonus.
    let mut s = priest(&["smite"], 2.6);
    s.gear_crit_percent = 100.0;
    talents(&mut s, &shadowform_only());
    close(simulate(&d, &s).unwrap().dps_mean, 1500.0 / 2.6);
    // Darkness 5 multiplies: +10% on top of Shadowform's.
    talents(&mut c, SHADOW_30);
    close(
        simulate(&d, &c).unwrap().dps_mean,
        1000.0 * 1.1 * 1.1 * 2.0 / 1.6,
    );
}

#[test]
fn shadowform_halves_the_mana_cost_of_shadow_spells() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 100.0, 0.0);
    d.abilities.get_mut("mind_blast").unwrap().value.can_crit = false;
    // 350 mana pays one Mind Blast (350), or two with Shadowform (175 each). No regeneration
    // inside five seconds of a cast.
    let mut c = priest(&["mind_blast"], 4.9);
    c.mana = 350.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 1.0);
    talents(&mut c, SHADOW_30);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].hits, 2.0);
}

#[test]
fn devouring_plague_ticks_can_crit_and_its_cost_falls_with_devouring_contagion() {
    let mut d = data();
    dot(&mut d, "devouring_plague", 240.0, 0.0);
    let mut c = priest(&["devouring_plague"], 25.0);
    c.gear_crit_percent = 100.0;
    // Eight ticks of 30 at 3 ... 24 s, each a 1.5x crit.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].ticks, 8.0);
    close(r.dps_mean, 8.0 * 30.0 * 1.5 / 25.0);
    // 985 mana: the rank 2 talent makes it 492.5; 1000 mana pays once, then not twice.
    let mut t = priest(&["devouring_plague"], 60.0);
    t.mana = 1000.0;
    t.fight.duration_seconds = 30.0;
    assert_eq!(simulate(&d, &t).unwrap().sources[1].casts, 1.0);
    talents(&mut t, &shadow(&["shadowform", "darkness"]));
    assert_eq!(simulate(&d, &t).unwrap().sources[1].casts, 2.0);
}

#[test]
fn mental_strength_raises_intellect_and_the_mana_it_brings() {
    let mut c = Character::from_json(
        r#"{"class":"priest","level":60,"intellect":100,"mana":10000,"fight":{"target_armor":0,"iterations":1}}"#,
    )
    .unwrap();
    let base = derive_stats(&real_data(), &c).unwrap();
    talents(&mut c, &[("twin_disciplines", 5), ("mental_strength", 5)]);
    let s = derive_stats(&real_data(), &c).unwrap();
    close(s.intellect, base.intellect * 1.1);
    // 10 more intellect, 15 mana each.
    close(s.mana, base.mana + 150.0);
    close(s.crit_percent - base.crit_percent, 10.0 / 59.5);
}

/// Sixteen Holy points that open Divine Fury, Searing Light and the tier below Spiritual Guidance.
const HOLY_16: &[(&str, u32)] = &[
    ("twilight_focus", 3),
    ("improved_renew", 3),
    ("spell_warding", 5),
    ("divine_fury", 5),
];

/// 33 Discipline points that open Power Infusion (tier 6) through Penance (tier 4).
const DISC_33: &[(&str, u32)] = &[
    ("twin_disciplines", 5),
    ("mental_strength", 5),
    ("silent_resolve", 3),
    ("holy_precision", 3),
    ("mental_agility", 3),
    ("meditation", 3),
    ("improved_power_word_shield", 3),
    ("inner_focus", 1),
    ("improved_inner_fire", 3),
    ("improved_mana_burn", 2),
    ("penance", 1),
    ("power_infusion", 1),
];

fn plus(base: &[(&'static str, u32)], more: &[(&'static str, u32)]) -> Vec<(&'static str, u32)> {
    base.iter().chain(more).copied().collect()
}

/// A spell that cannot crit, so the number has no luck in it.
fn no_crit(d: &mut ClassData, id: &str) {
    let a = &mut d.abilities.get_mut(id).unwrap().value;
    a.can_crit = false;
    if let Some(x) = a.dot.as_mut() {
        x.can_crit = false;
    }
}

#[test]
fn shadow_focus_and_holy_precision_hit_only_their_school() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 100.0, 0.0);
    fixed(&mut d, "smite", 100.0, 0.0);
    d.values.get_mut("spell_base_miss_percent").unwrap().value = 20.0;
    let rate = |id: &str, t: &[(&str, u32)]| {
        let mut c = priest(&[id], 40.0);
        c.gear_hit_percent = 0.0;
        c.fight.iterations = 400;
        talents(&mut c, t);
        let r = simulate(&d, &c).unwrap();
        let s = &r.sources[1];
        s.misses / (s.misses + s.hits + s.crits)
    };
    // Shadow Focus 5: 20% miss becomes 15% on Mind Blast, stays 20% on Smite.
    let sf = [("shadow_focus", 5)];
    assert!((rate("mind_blast", &sf) - 0.15).abs() < 0.03);
    assert!((rate("smite", &sf) - 0.20).abs() < 0.03);
    // Holy Precision 3: 18% on Smite, nothing on Mind Blast.
    let hp = plus(&[("twin_disciplines", 5)], &[("holy_precision", 3)]);
    assert!((rate("smite", &hp) - 0.02).abs() < 0.03);
    assert!((rate("mind_blast", &hp) - 0.20).abs() < 0.03);
}

#[test]
fn holy_specialization_adds_crit_and_searing_light_damage_and_divine_fury_speed() {
    let mut d = data();
    fixed(&mut d, "smite", 1000.0, 0.0);
    let mut c = priest(&["smite"], 2.1);
    c.gear_crit_percent = 95.0;
    c.fight.iterations = 2000;
    // Smite 2.5 s: no hit lands in 2.1 s. Divine Fury 5 (-0.5 s) makes it 2.0 s.
    close(simulate(&d, &c).unwrap().dps_mean, 0.0);
    let base = HOLY_16.to_vec();
    talents(&mut c, &base);
    let r = simulate(&d, &c).unwrap();
    let s = &r.sources[1];
    close(s.hits + s.crits, 1.0);
    // Holy Specialization 5 on top: 95 + 5 = 100% crit, 1.5x; Searing Light 2 (+5%).
    let all = plus(&base, &[("holy_specialization", 5), ("searing_light", 2)]);
    talents(&mut c, &all);
    close(
        simulate(&d, &c).unwrap().dps_mean,
        1000.0 * 1.5 * 1.05 / 2.1,
    );
    // Without Holy Specialization the 95% chance is a little lower on average.
    let part = plus(&base, &[("searing_light", 2)]);
    talents(&mut c, &part);
    let lower = simulate(&d, &c).unwrap().dps_mean;
    assert!(lower < 1000.0 * 1.5 * 1.05 / 2.1 - 3.0, "{lower}");
}

#[test]
fn power_in_light_adds_damage_to_smite_while_shadow_word_pain_runs() {
    let mut d = data();
    fixed(&mut d, "smite", 1000.0, 0.0);
    no_crit(&mut d, "smite");
    dot(&mut d, "shadow_word_pain", 0.0, 0.0);
    // SWP at 0 s, Smite cast at 1.5 s lands at 4.0 s: +10% at rank 5.
    let mut c = priest(&["shadow_word_pain", "smite"], 4.1);
    close(simulate(&d, &c).unwrap().dps_mean, 1000.0 / 4.1);
    talents(&mut c, &[("power_in_light", 5)]);
    close(simulate(&d, &c).unwrap().dps_mean, 1100.0 / 4.1);
    // Without the damage over time on the target there is no bonus.
    c.rotation = vec!["smite".into()];
    c.fight.duration_seconds = 2.6;
    close(simulate(&d, &c).unwrap().dps_mean, 1000.0 / 2.6);
}

#[test]
fn spiritual_guidance_turns_spirit_into_spell_power() {
    let mut c = Character::from_json(
        r#"{"class":"priest","level":60,"spirit":100,"mana":10000,"fight":{"target_armor":0,"iterations":1}}"#,
    )
    .unwrap();
    close(derive_stats(&real_data(), &c).unwrap().spell_power, 0.0);
    talents(
        &mut c,
        &plus(
            HOLY_16,
            &[("holy_specialization", 5), ("spiritual_guidance", 5)],
        ),
    );
    // 8% of 100 spirit.
    close(derive_stats(&real_data(), &c).unwrap().spell_power, 8.0);
}

#[test]
fn inner_focus_makes_the_next_spell_free_and_adds_crit_to_a_direct_hit() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.0);
    let t = plus(
        &[("twin_disciplines", 5), ("mental_strength", 5)],
        &[("inner_focus", 1)],
    );
    // 350 mana pays one Mind Blast; the free one makes two.
    let mut c = priest(&["inner_focus", "mind_blast"], 4.9);
    c.mana = 350.0;
    talents(&mut c, &t);
    assert_eq!(simulate(&d, &c).unwrap().sources[2].hits, 2.0);
    // +25% crit: 75 + 25 = 100% on its spell only; the second Mind Blast uses 75%.
    let mut c = priest(&["inner_focus", "mind_blast"], 1.6);
    c.gear_crit_percent = 75.0;
    talents(&mut c, &t);
    close(simulate(&d, &c).unwrap().dps_mean, 1500.0 / 1.6);
}

#[test]
fn power_infusion_adds_twenty_percent_for_fifteen_seconds() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.0);
    no_crit(&mut d, "mind_blast");
    // Power Infusion at 0 s (global cooldown), Mind Blast lands at 3.0 s inside its 15 s.
    let mut c = priest(&["power_infusion", "mind_blast"], 3.1);
    talents(&mut c, DISC_33);
    close(simulate(&d, &c).unwrap().dps_mean, 1200.0 / 3.1);
}

#[test]
fn penance_is_three_volleys_over_two_seconds_with_a_share_of_spell_power_each() {
    let mut d = data();
    {
        let a = &mut d.abilities.get_mut("penance").unwrap().value;
        a.ranks.clear();
        a.min_damage = 100.0;
        a.max_damage = 100.0;
        a.can_crit = false;
        let x = a.dot.as_mut().unwrap();
        x.total_damage = 200.0;
        x.can_crit = false;
    }
    let mut c = priest(&["penance"], 4.0);
    c.gear_spell_power = 100.0;
    talents(&mut c, DISC_33);
    // Volley now, at 1 s and at 2 s: each 100 + 0.19 x 100; one cast in 4 s (12 s cooldown).
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].casts, 1.0);
    assert_eq!(r.sources[1].ticks, 2.0);
    // Twin Disciplines 5 (in the build) adds 5%.
    close(r.dps_mean, 3.0 * 119.0 * 1.05 / 4.0);
}

#[test]
fn holy_fire_hits_then_burns_and_is_recast_over_its_burning() {
    let mut d = data();
    {
        let a = &mut d.abilities.get_mut("holy_fire").unwrap().value;
        a.ranks.clear();
        a.min_damage = 1000.0;
        a.max_damage = 1000.0;
        a.sp_coefficient = 0.0;
        a.can_crit = false;
        a.dot.as_mut().unwrap().total_damage = 100.0;
    }
    let c = priest(&["holy_fire"], 8.0);
    // Hits at 3.5 s and 7.0 s; the first burning ticks 20 at 5.5 s and is replaced at 7.0 s.
    close(simulate(&d, &c).unwrap().dps_mean, 2020.0 / 8.0);
}

#[test]
fn shadow_word_death_with_early_demise_crits_more_in_the_last_fifth() {
    let mut d = data();
    fixed(&mut d, "shadow_word_death", 1000.0, 0.0);
    d.abilities
        .get_mut("shadow_word_death")
        .unwrap()
        .value
        .below_health_percent = Some(20.0);
    // Usable from 8.0 s: hits at 8.0 and 9.5 s. 70% crit gear, +30% at rank 2 in that window.
    let early = [
        ("blackout", 5),
        ("spirit_tap", 5),
        ("improved_mind_blast", 5),
        ("improved_shadow_word_pain", 2),
        ("mind_flay", 1),
        ("improved_mind_flay", 2),
        ("dark_inspiration", 5),
    ];
    let mut c = priest(&["shadow_word_death"], 10.0);
    c.gear_crit_percent = 70.0;
    c.fight.iterations = 2000;
    talents(&mut c, &plus(&early, &[("early_demise", 2)]));
    close(simulate(&d, &c).unwrap().dps_mean, 2.0 * 1500.0 / 10.0);
    talents(&mut c, &early);
    let without = simulate(&d, &c).unwrap().dps_mean;
    assert!(without < 3000.0 / 10.0 - 10.0, "{without}");
}

#[test]
fn dark_inspiration_and_spirit_tap_raise_spirit_regeneration() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 100.0, 0.0);
    d.abilities.get_mut("mind_blast").unwrap().value.cooldown = 100.0;
    no_crit(&mut d, "mind_blast");
    // 100 spirit: 12.5 + 0.25 x 100 = 37.5 mana a tick, of which 25 follow spirit. One Mind
    // Blast (350) lands at 1.5 s; ticks at 2, 4 and 6 s are inside the five-second rule (no
    // regeneration), the ticks at 8 and 10 s give 37.5 each.
    let mut c = priest(&["mind_blast"], 10.5);
    c.spirit = 100.0;
    let last = |c: &Character| simulate(&d, c).unwrap().mana.last().unwrap().mana;
    close(last(&c), 10000.0 - 350.0 + 75.0);
    // Dark Inspiration 5: +15% spirit for 10 s from the hit: 25 x 0.15 more.
    talents(
        &mut c,
        &[
            ("blackout", 5),
            ("spirit_tap", 5),
            ("improved_mind_blast", 5),
            ("dark_inspiration", 5),
        ],
    );
    close(last(&c), 10000.0 - 350.0 + 2.0 * 41.25);
    // Spirit Tap 5 after an add dies at 3 s: ticks at 4 and 6 s give half of 62.5 (50% while
    // casting, spirit doubled), the ticks at 8 and 10 s give 62.5.
    let mut c = priest(&["mind_blast"], 10.5);
    c.spirit = 100.0;
    let mut w = forever_engine::UptimeWindow::new(3.0, forever_engine::Access::None);
    w.add = Some(forever_engine::AddTarget {
        level_diff: 3,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![w];
    c.fight.adds = forever_engine::AddPlan::Focus;
    talents(&mut c, &[("blackout", 5), ("spirit_tap", 5)]);
    close(last(&c), 10000.0 - 350.0 + 2.0 * 31.25 + 2.0 * 62.5);
}

#[test]
fn inner_focus_adds_crit_to_the_direct_hit_of_holy_fire_and_any_spell_spends_it() {
    let mut d = data();
    {
        let a = &mut d.abilities.get_mut("holy_fire").unwrap().value;
        a.ranks.clear();
        a.min_damage = 1000.0;
        a.max_damage = 1000.0;
        a.sp_coefficient = 0.0;
        a.dot.as_mut().unwrap().total_damage = 0.0;
    }
    let t = plus(
        &[("twin_disciplines", 5), ("mental_strength", 5)],
        &[("inner_focus", 1)],
    );
    // 75% crit gear + 25%: the direct hit of a spell with a damage over time always crits.
    let mut c = priest(&["inner_focus", "holy_fire"], 3.6);
    c.gear_crit_percent = 75.0;
    talents(&mut c, &t);
    close(simulate(&d, &c).unwrap().dps_mean, 1500.0 / 3.6);
    // A damage over time spell spends it: 350 mana pays Shadow Word: Pain (470) only for
    // free, then one Mind Blast; a buff left over would make a second one free.
    dot(&mut d, "shadow_word_pain", 0.0, 0.0);
    fixed(&mut d, "mind_blast", 100.0, 0.0);
    let mut c = priest(&["inner_focus", "shadow_word_pain", "mind_blast"], 4.9);
    c.mana = 350.0;
    talents(&mut c, &t);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[3].hits + r.sources[3].crits, 1.0);
    assert_eq!(r.sources[2].casts, 1.0);
}

#[test]
fn shadowform_and_mental_agility_add_their_cost_cuts() {
    let mut d = data();
    dot(&mut d, "shadow_word_pain", 0.0, 0.0);
    let t = plus(
        &shadowform_only(),
        &[
            ("twin_disciplines", 5),
            ("mental_strength", 5),
            ("mental_agility", 3),
        ],
    );
    // 470 x (1 - 0.5 - 0.10) = 188 (added; multiplied it would be 211.5).
    let mut c = priest(&["shadow_word_pain"], 5.0);
    talents(&mut c, &t);
    c.mana = 188.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 1.0);
    c.mana = 187.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 0.0);
}

#[test]
fn devouring_contagion_with_shadowform_makes_devouring_plague_free() {
    let d = data();
    // -50% and -50% leave nothing to pay: one mana is enough; rank 1 (-75%) still costs 246.
    let mut c = priest(&["devouring_plague"], 5.0);
    c.mana = 1.0;
    talents(&mut c, &shadowform_only());
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 1.0);
    let mut one: Vec<_> = shadowform_only()
        .into_iter()
        .filter(|(k, _)| *k != "devouring_contagion")
        .collect();
    one.push(("devouring_contagion", 1));
    talents(&mut c, &one);
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 0.0);
}

#[test]
fn shadow_weaving_chance_by_rank_and_the_debuff_ends_after_fifteen_seconds() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.0);
    no_crit(&mut d, "mind_blast");
    // Rank 1 and 2: 33% and 67% chance per hit; six hits take (0 + 1 + ... + 5) x p x 3% more.
    let mean = |rank: u32| {
        let mut c = priest(&["mind_blast"], 10.0);
        c.fight.iterations = 20000;
        talents(&mut c, &opened(&[("shadow_weaving", rank)]));
        simulate(&d, &c).unwrap().dps_mean
    };
    let want = |p: f64| 1000.0 * (6.0 + 0.45 * p) / 10.0;
    assert!((mean(1) - want(0.33)).abs() < 0.5, "{}", mean(1));
    assert!((mean(2) - want(0.67)).abs() < 0.5, "{}", mean(2));
    // A 16.5 s wait between hits (cooldown 19 s less Improved Mind Blast's 2.5): the stack
    // from the hit at 1.5 s ended at 16.5 s, so the hit at 18 s has none.
    d.abilities.get_mut("mind_blast").unwrap().value.cooldown = 19.0;
    let mut c = priest(&["mind_blast"], 19.0);
    talents(&mut c, &opened(&[("shadow_weaving", 3)]));
    close(simulate(&d, &c).unwrap().dps_mean, 2000.0 / 19.0);
    // 14 s apart (cooldown 16.5 less 2.5): hits at 1.5 and 16.0 s are 14.5 s apart, still inside 15 s.
    d.abilities.get_mut("mind_blast").unwrap().value.cooldown = 16.5;
    c.fight.duration_seconds = 17.0;
    close(simulate(&d, &c).unwrap().dps_mean, (1000.0 + 1030.0) / 17.0);
}

#[test]
fn shadow_word_pain_ticks_do_not_apply_shadow_weaving() {
    let mut d = data();
    fixed(&mut d, "mind_blast", 1000.0, 0.0);
    no_crit(&mut d, "mind_blast");
    d.abilities.get_mut("mind_blast").unwrap().value.cooldown = 6.5;
    dot(&mut d, "shadow_word_pain", 600.0, 0.0);
    // Mind Blast lands at 1.5 s (one stack), Shadow Word: Pain is cast at 1.5 s (a second),
    // its first tick at 4.5 s and the second Mind Blast (cooldown 6.5 - 2.5 = 4 s) lands at
    // 5.5 s. With two stacks: the tick 100 x 1.06 and the hit 1000 x 1.06. A tick that added
    // a stack would make the hit 1.09.
    let mut c = priest(&["mind_blast", "shadow_word_pain"], 6.0);
    talents(&mut c, &opened(&[("shadow_weaving", 3)]));
    close(
        simulate(&d, &c).unwrap().dps_mean,
        (1000.0 + 106.0 + 1060.0) / 6.0,
    );
}

#[test]
fn a_resisted_channel_still_costs_mana() {
    let mut d = data();
    dot(&mut d, "mind_flay", 300.0, 0.0);
    d.values.get_mut("spell_base_miss_percent").unwrap().value = 100.0;
    let mut c = priest(&["mind_flay"], 3.2);
    c.gear_hit_percent = 0.0;
    c.mana = 205.0;
    talents(&mut c, &opened(&[("mind_flay", 1)]));
    // One press pays 205; a second would need mana the five-second rule keeps from returning.
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 1.0);
}

#[test]
fn improved_mind_flay_grows_the_whole_tick_including_spell_power() {
    let mut d = data();
    dot(&mut d, "mind_flay", 300.0, 0.3);
    let mut c = priest(&["mind_flay"], 9.5);
    c.gear_spell_power = 100.0;
    talents(
        &mut c,
        &opened(&[("mind_flay", 1), ("improved_mind_flay", 2)]),
    );
    // A tick is 100 + 0.3 x 100 / 3 = 110; 110 x (1 + 1.35 + 1.8225) a channel, three channels.
    close(
        simulate(&d, &c).unwrap().dps_mean,
        3.0 * 110.0 * 4.1725 / 9.5,
    );
}

#[test]
fn power_in_light_ends_with_the_holy_fire_burning() {
    let mut d = data();
    fixed(&mut d, "smite", 1000.0, 0.0);
    no_crit(&mut d, "smite");
    {
        let a = &mut d.abilities.get_mut("holy_fire").unwrap().value;
        a.ranks.clear();
        a.min_damage = 1000.0;
        a.max_damage = 1000.0;
        a.sp_coefficient = 0.0;
        a.can_crit = false;
        a.cooldown = 20.0;
        let x = a.dot.as_mut().unwrap();
        x.total_damage = 40.0;
        x.duration = 4.0;
    }
    // Holy Fire lands at 3.5 s and burns until 7.5 s (ticks of 20 at 5.5 and 7.5 s). Smite
    // lands at 6.0 s (+10%) and 8.5 s (no bonus).
    let mut c = priest(&["holy_fire", "smite"], 9.0);
    talents(&mut c, &[("power_in_light", 5)]);
    close(
        simulate(&d, &c).unwrap().dps_mean,
        (1000.0 + 40.0 + 1100.0 + 1000.0) / 9.0,
    );
}

#[test]
fn every_simulated_effect_matches_its_tooltip() {
    let tree = real_data().talents.unwrap();
    let n = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
    for t in &tree.talents {
        let Some(e) = &t.effects else { continue };
        for effect in &e.value {
            for rank in 1..=t.max_rank {
                let v = effect.amount(rank).unwrap().abs();
                let text = &t.rank_texts[&rank.to_string()];
                let shown = text.contains(&format!("{} sec", n(v)))
                    || text.contains(&format!("{}%", n(v)))
                    || text.contains(&format!(" {} ", n(v)));
                assert!(shown, "{} rank {rank}: {v} not in `{text}`", t.id);
            }
        }
    }
}

#[test]
fn shadow_example_matches_its_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-priest-60.json")).unwrap();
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
        (a.dps_mean - GOLDEN_SHADOW_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

const GOLDEN_SHADOW_DPS: f64 = 468.4258310881519;

/// The best potion of the level: Major from 49 (1350 to 2250 mana), Superior from 41 (900 to
/// 1500), Mana Potion from 22 (455 to 585). Each gives the middle of its range.
#[test]
fn a_mana_potion_gives_the_amount_of_the_level() {
    let d = real_data();
    for class in [
        "priest", "mage", "warlock", "shaman", "paladin", "druid", "hunter",
    ] {
        let d = ClassData::from_json(
            &std::fs::read_to_string(format!("../../data/{class}/class.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(d.abilities["demonic_rune"].value.mana_gain, 1200.0);
        assert_eq!(
            d.abilities["major_mana_potion"]
                .value
                .at_level(60)
                .mana_gain,
            1800.0
        );
    }
    let p = &d.abilities["major_mana_potion"].value;
    assert_eq!(p.at_level(48).mana_gain, 1200.0);
    assert_eq!(p.at_level(22).mana_gain, 520.0);
}

/// The wand fills in when no mana is left, and Wand Specialization raises it by 25%.
#[test]
fn a_priest_without_mana_shoots_the_wand() {
    let d = data();
    let mut c = priest(&["mind_blast", "shoot"], 9.5);
    c.mana = 1.0;
    c.strength = 500.0; // attack power does nothing for a wand
    c.weapon =
        Some(serde_json::from_str(r#"{"min_damage":100,"max_damage":100,"speed":2.0}"#).unwrap());
    // A shot every 2 s: 0, 2, 4, 6 and 8 s.
    assert!((simulate(&d, &c).unwrap().dps_mean - 500.0 / 9.5).abs() < 1e-2);
    c.talents.insert("wand_specialization".into(), 2);
    assert!((simulate(&d, &c).unwrap().dps_mean - 625.0 / 9.5).abs() < 1e-2);
}

/// The wand uses the global cooldown: it does not shoot while an instant spell's runs.
#[test]
fn the_wand_does_not_shoot_between_instant_spells() {
    let mut d = data();
    fixed(&mut d, "shadow_word_death", 100.0, 0.0);
    let c = priest(&["shadow_word_death", "shoot"], 8.9);
    let r = simulate(&d, &c).unwrap();
    let casts = |n: &str| r.sources.iter().find(|s| s.name == n).unwrap().casts;
    assert_eq!(casts("shadow_word_death"), 6.0); // every 1.5 s
    assert_eq!(casts("shoot"), 0.0);
}
