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
fn a_resisted_channel_never_starts() {
    let mut d = data();
    dot(&mut d, "mind_flay", 300.0, 0.0);
    let mut c = priest(&["mind_flay"], 9.5);
    talents(&mut c, &opened(&[("mind_flay", 1)]));
    c.gear_hit_percent = 0.0;
    d.values.get_mut("spell_base_miss_percent").unwrap().value = 100.0;
    // Every cast misses (no hit from talents): a press every global cooldown (1.5 s), no ticks.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[1].ticks, 0.0);
    assert_eq!(r.sources[1].casts, 7.0);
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

const GOLDEN_SHADOW_DPS: f64 = 396.5984279581807;
