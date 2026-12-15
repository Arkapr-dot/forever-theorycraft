use forever_engine::talents::EffectKind;
use forever_engine::talents::talent_bonuses;
use forever_engine::{Character, ClassData, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/rogue/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/rogue/talents.json"))
        .unwrap()
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/human-rogue-60.json")).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

/// Data without chance: no miss, dodge or glancing blow, and a character
/// without race, gear or crit, so every attack lands for a fixed amount.
fn certain() -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
    ] {
        set(&mut d, name, 0.0);
    }
    for a in d.abilities.values_mut() {
        a.value.talent = None; // the tests use Hemorrhage without its talent path
    }
    let mut c = example();
    c.race = None;
    c.talents.clear();
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.rotation.clear();
    (d, c)
}

fn weapon(damage: f64, speed: f64) -> forever_engine::stats::Weapon {
    forever_engine::stats::Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: true,
    }
}

#[test]
fn attack_table_against_a_plus_3_boss_hand_calculated() {
    let mut c = example();
    c.talents.clear();
    let s = derive_stats(&data(), &c).unwrap();
    // Defense 315, skill 300: gap 15. Miss 5 + 15 x 0.2 = 8; hit can remove only 8 of
    // the 9 needed to cap (1 is suppressed).
    close(s.miss_percent, 8.0);
    close(s.hit_cap_percent, 9.0);
    let m = s.melee.as_ref().unwrap();
    close(m.auto_miss_percent, 8.0 + 19.0); // dual wield adds 19
    close(m.dodge_percent, 5.0 + 15.0 * 0.1);
    close(m.glance_percent, 10.0 + 15.0 * 2.0);
    close(m.glance_high, 1.2 - 0.03 * 15.0);
    close(m.glance_low, 1.3 - 0.05 * 15.0);
    // Attack power 2 x 60 + 80 + 130 - 20; crit 130 / 29 agility + 1% Human, minus 3 for the level gap
    // (the 1% racial is lost to the extra 1.8 of suppression).
    close(s.attack_power, 310.0);
    close(s.crit_percent, 130.0 / 29.0 - 3.0);

    let auto = s.outcomes(true).unwrap();
    close(auto.miss, 27.0);
    close(auto.dodge, 6.5);
    close(auto.glance, 40.0);
    close(auto.crit, 130.0 / 29.0 - 3.0);
    close(
        auto.miss + auto.dodge + auto.glance + auto.crit + auto.hit,
        100.0,
    );
    let special = s.outcomes(false).unwrap();
    close(special.miss, 8.0);
    close(special.glance, 0.0);
    // A special attack crits only when it lands: (100 - 8 - 6.5)% of attacks, times the crit chance.
    close(special.dodge, 6.5);
    close(special.crit, 85.5 * (130.0 / 29.0 - 3.0) / 100.0);
    close(
        special.miss + special.dodge + special.crit + special.hit,
        100.0,
    );
    close(special.hit, 85.5 - special.crit);
}

#[test]
fn hit_removes_miss_but_not_the_suppressed_part_or_dodge() {
    let mut c = example();
    c.talents.clear();
    c.gear_hit_percent = 10.0; // 1 is lost to suppression, 9 removes the 8 miss plus 1 of the 19
    let s = derive_stats(&data(), &c).unwrap();
    close(s.miss_percent, 0.0);
    let m = s.melee.as_ref().unwrap();
    close(m.auto_miss_percent, 27.0 - 9.0);
    close(m.dodge_percent, 6.5);
}

#[test]
fn off_hand_swings_for_half_damage_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.fight.duration_seconds = 9.0;
    // Attack power 2 x 60 - 20 = 100 adds 100 / 14 x 2 s to each swing. Swings at 0, 2, 4, 6, 8 s.
    let swing = 100.0 + 100.0 / 14.0 * 2.0;
    let r = simulate(&d, &c).unwrap();
    close(r.sources[0].damage, 5.0 * swing + 5.0 * swing * 0.5);
    assert_eq!(r.sources[0].casts, 10.0);
    assert_eq!(r.sources[0].glances, 0.0);
}

#[test]
fn dual_wield_specialization_raises_the_off_hand_share() {
    let mut c = example();
    let base = derive_stats(&data(), &c).unwrap();
    close(base.melee.unwrap().off_hand_damage_multiplier, 0.5 * 2.0);
    // 2 ranks: the off hand's damage doubles (50% becomes 100%).
    c.talents.remove("dual_wield_specialization");
    let none = derive_stats(&data(), &c).unwrap();
    close(none.melee.unwrap().off_hand_damage_multiplier, 0.5);
}

#[test]
fn energy_gain_over_nine_seconds_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 9.0;
    // 100 energy at the start, +20 at 2, 4, 6 and 8 s; Hemorrhage costs 35.
    // Casts at 0 s (65 left), 1 s (30), 2 s (50, then 15), 4 s (35, then 0) and 8 s (40, then 5).
    let r = simulate(&d, &c).unwrap();
    let h = r.sources.iter().find(|s| s.name == "hemorrhage").unwrap();
    assert_eq!(h.casts, 5.0);
}

#[test]
fn eviscerate_with_five_points_hand_calculated() {
    let (mut d, mut c) = certain();
    // A fixed damage roll: rank 9 for 5 points is 249 + 4 x 189 = 1005.
    let a = &mut d.abilities.get_mut("eviscerate").unwrap().value;
    let cd = a.combo_damage.as_mut().unwrap();
    cd.max_one_point = cd.min_one_point;
    for r in &mut a.ranks {
        if let Some(cd) = r.combo_damage.as_mut() {
            cd.max_one_point = cd.min_one_point;
        }
    }
    c.rotation = vec!["eviscerate".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 13.0;
    // Hemorrhage at 0, 1, 2, 4 and 8 s gives 5 points (it waits at 5); the 12 s energy
    // tick pays for Eviscerate: 1005 + 100 attack power x 0.03 x 5 points.
    let r = simulate(&d, &c).unwrap();
    let e = r.sources.iter().find(|s| s.name == "eviscerate").unwrap();
    assert_eq!(e.casts, 1.0);
    close(e.damage, 1005.0 + 100.0 * 0.03 * 5.0);
    // Energy 5 after the fifth Hemorrhage: 5 + 20 + 20 = 45 at 12 s covers it.
    let hemo = r.sources.iter().find(|s| s.name == "hemorrhage").unwrap();
    assert_eq!(hemo.casts, 5.0);
}

#[test]
fn eviscerate_rank_follows_level() {
    let d = data();
    let a = &d.abilities["eviscerate"].value;
    // Level 56 trains rank 8: 222-328 for one point, +168 per extra point.
    let (lo, hi) = a.at_level(56).combo_damage.unwrap().range(5);
    close(lo, 222.0 + 4.0 * 168.0);
    close(hi, 328.0 + 4.0 * 168.0);
    let (lo, hi) = a.at_level(60).combo_damage.unwrap().range(5);
    close(lo, 1005.0);
    close(hi, 1125.0);
}

#[test]
fn slice_and_dice_lasts_six_plus_three_per_point() {
    let (d, mut c) = certain();
    c.rotation = vec!["slice_and_dice".into(), "hemorrhage".into()];
    c.min_combo_points.insert("slice_and_dice".into(), 2);
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    let buffs: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "slice_and_dice" && e.event == "buff")
        .map(|e| e.time)
        .collect();
    // Hemorrhage at 0 and 1 s gives 2 points, so it is cast at 2 s for 6 + 3 x 2 = 12 s.
    close(buffs[0], 2.0);
    assert!(buffs[1] >= 14.0 - 1e-9, "recast at {}", buffs[1]);
    // It is not recast while it lasts.
    assert!(buffs.iter().all(|t| *t < 2.0 + 1e-9 || *t >= 14.0 - 1e-9));
}

#[test]
fn rogue_golden() {
    let a = simulate(&data(), &example()).unwrap();
    let b = simulate(&data(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 164.044_738_370_617_4;

#[test]
fn example_build_is_a_legal_51_point_build() {
    let c = example();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    derive_stats(&data(), &c).unwrap();
}

#[test]
fn every_effect_matches_its_tooltip() {
    let tree = data().talents.unwrap();
    assert_eq!(tree.talents.len(), 54);
    let n = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
    for t in &tree.talents {
        assert!(t.rank_texts.len() as u32 == t.max_rank, "{}", t.id);
        let Some(e) = &t.effects else {
            assert!(t.sim_note.is_some(), "{} needs effects or a sim_note", t.id);
            continue;
        };
        for effect in &e.value {
            for rank in 1..=t.max_rank {
                let v = effect.amount(rank).unwrap().abs();
                let shown = match effect.kind {
                    EffectKind::MaxEnergy
                    | EffectKind::EnergyCost
                    | EffectKind::EnergyGain
                    | EffectKind::OpenerEnergyDiscount => format!("by {}", n(v)),
                    EffectKind::CooldownSeconds | EffectKind::DurationSeconds => {
                        format!("{} sec", n(v))
                    }
                    _ => format!("{}%", n(v)),
                };
                let text = &t.rank_texts[&rank.to_string()];
                assert!(
                    text.contains(&shown) || text.contains(&shown.replace(" sec", ".0 sec")),
                    "{} rank {rank}: `{shown}` not in {text}",
                    t.id
                );
            }
        }
    }
}

#[test]
fn white_crit_is_capped_by_the_single_roll_table() {
    let mut c = example();
    c.talents.clear();
    // Gear crit that makes the total 30%: 130/29 agility, 1% Human and the gear, minus 3 and the 1.8 gear suppression.
    c.gear_crit_percent = 30.0 - (130.0 / 29.0 - 3.0) + 1.8 - 1.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.crit_percent, 30.0);
    // Miss 27, dodge 6.5 and glance 40 leave 26.5% for crit and hit.
    close(s.outcomes(true).unwrap().crit, 26.5);
    close(s.outcomes(true).unwrap().hit, 0.0);
    // A special attack is not capped: 85.5% of attacks land and 30% of those crit.
    close(s.outcomes(false).unwrap().crit, 85.5 * 0.3);
}

#[test]
fn a_dodged_finisher_keeps_its_combo_points() {
    let (mut d, mut c) = certain();
    set(&mut d, "dodge_base_percent", 50.0);
    c.rotation = vec!["eviscerate".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 120.0;
    let r = simulate(&d, &c).unwrap();
    let events: Vec<_> = r
        .log
        .iter()
        .filter(|e| e.source == "eviscerate" || e.source == "hemorrhage")
        .collect();
    let dodged = events
        .iter()
        .position(|e| e.source == "eviscerate" && e.event == "dodge")
        .expect("a dodged Eviscerate in the first fight");
    // Hemorrhage is skipped at 5 points, so the next Eviscerate follows the dodged one directly.
    let next = &events[dodged + 1];
    assert_eq!(next.source, "eviscerate", "{next:?}");
}

#[test]
fn a_dodged_rupture_keeps_its_combo_points() {
    let (mut d, mut c) = certain();
    set(&mut d, "dodge_base_percent", 50.0);
    c.rotation = vec!["rupture".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 120.0;
    let r = simulate(&d, &c).unwrap();
    let events: Vec<_> = r
        .log
        .iter()
        .filter(|e| (e.source == "rupture" && e.event != "tick") || e.source == "hemorrhage")
        .collect();
    let dodged = events
        .iter()
        .position(|e| e.source == "rupture" && e.event == "dodge")
        .expect("a dodged Rupture in the first fight");
    // Still at 5 points, so Rupture is tried again before any Hemorrhage.
    let next = &events[dodged + 1];
    assert_eq!(next.source, "rupture", "{next:?}");
}

fn picks(c: &mut Character, list: &[(&str, u32)]) {
    c.talents = list.iter().map(|(k, r)| (k.to_string(), *r)).collect();
}

/// 25 Combat points below tier 5 and then Flash of Steel.
const FLASH: &[(&str, u32)] = &[
    ("coup_de_grace", 3),
    ("efficient_strikes", 2),
    ("lightning_reflexes", 5),
    ("puncturing_wounds", 3),
    ("deflection", 3),
    ("improved_sprint", 2),
    ("precision", 3),
    ("endurance", 2),
    ("composure", 2),
    ("flash_of_steel", 5),
];

fn source<'a>(
    r: &'a forever_engine::SimResult,
    name: &str,
) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn shank_hits_the_off_hand_for_a_quarter_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["shank".into()];
    c.fight.duration_seconds = 25.0;
    let r = simulate(&d, &c).unwrap();
    // 10 s cooldown: casts at 0, 10 and 20 s. Off-hand weapon 100 plus 100 attack power / 14 x
    // 1.7 (dagger, normalized), 50% weapon damage, then the off hand's 50% share.
    let s = source(&r, "shank");
    assert_eq!(s.casts, 3.0);
    close(s.damage, 3.0 * (100.0 + 100.0 / 14.0 * 1.7) * 0.5 * 0.5);
    assert_eq!(s.misses + s.dodges, 0.0);
}

#[test]
fn shank_never_misses_even_with_a_50_percent_miss_chance() {
    let (mut d, mut c) = certain();
    set(&mut d, "base_miss_percent", 50.0);
    set(&mut d, "dodge_base_percent", 50.0);
    c.rotation = vec!["shank".into()];
    c.fight.duration_seconds = 95.0;
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "shank");
    assert_eq!(s.casts, 10.0);
    assert_eq!(s.hits + s.crits, 10.0);
}

#[test]
fn shank_energy_buys_an_extra_hemorrhage_hand_calculated() {
    let (d, mut c) = certain();
    c.fight.duration_seconds = 6.5;
    c.rotation = vec!["hemorrhage".into()];
    let plain = simulate(&d, &c).unwrap();
    // 100 energy; Hemorrhage (35) at 0, 1, 2 and 4 s.
    assert_eq!(source(&plain, "hemorrhage").casts, 4.0);
    c.rotation = vec!["hemorrhage".into(), "shank".into()];
    let r = simulate(&d, &c).unwrap();
    // At 3 s only 15 energy is left: Shank costs 5 and gives 25 (rank 2), so 35 at 3 s,
    // and Hemorrhage follows at 4 s (55, 20 left) and at 6 s (40).
    assert_eq!(source(&r, "shank").casts, 1.0);
    assert_eq!(source(&r, "hemorrhage").casts, 5.0);
}

#[test]
fn flash_of_steel_shortens_the_cooldown_by_two_seconds_at_five_ranks() {
    let (d, mut c) = certain();
    c.rotation = vec!["shank".into()];
    c.fight.duration_seconds = 17.0;
    let none = simulate(&d, &c).unwrap();
    assert_eq!(source(&none, "shank").casts, 2.0); // 0 and 10 s
    picks(&mut c, FLASH);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "shank").casts, 3.0); // 0, 8 and 16 s
    let t = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.energy_gain("shank"), 15.0);
    close(t.cooldown_seconds("shank"), -2.0);
    close(t.opener_energy_discount, 10.0); // Composure, 2 ranks
}

#[test]
fn rupture_ticks_by_combo_points_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["rupture".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 26.5;
    let r = simulate(&d, &c).unwrap();
    // Hemorrhage at 0, 1, 2, 4 and 8 s gives 5 points; 5 + 20 = 25 energy at 10 s pays
    // Rupture: 551 over 16 s (8 ticks, the first at 12 s), plus 3% of 100 attack power per tick.
    // Hemorrhage's debuff (up to 40%) is on the target the whole time.
    let rupture = source(&r, "rupture");
    assert_eq!(rupture.casts, 1.0);
    assert_eq!(rupture.ticks, 8.0);
    close(rupture.damage, 8.0 * (551.0 / 8.0 + 3.0) * 1.4);
    let first = r.log.iter().find(|e| e.source == "rupture").unwrap();
    close(first.time, 10.0);
}

#[test]
fn rupture_lasts_two_seconds_longer_per_point_and_blood_splatter_adds_six() {
    let (d, mut c) = certain();
    c.rotation = vec!["rupture".into(), "hemorrhage".into()];
    c.min_combo_points.insert("rupture".into(), 3);
    c.fight.duration_seconds = 16.5;
    let r = simulate(&d, &c).unwrap();
    // Hemorrhage at 0, 1 and 2 s gives three points; 15 energy at 3 s, 35 at 4 s: Rupture
    // for 346 over 12 s (4 to 16 s), 6 ticks of 346 / 6 + 3 attack power, x 1.4.
    let rupture = source(&r, "rupture");
    assert_eq!(rupture.ticks, 6.0);
    close(rupture.damage, 6.0 * (346.0 / 6.0 + 3.0) * 1.4);
    // Blood Splatter: +6 s is 3 more ticks at the same damage per tick.
    picks(
        &mut c,
        &[
            ("improved_gouge", 3),
            ("remorseless_attacks", 2),
            ("ruthlessness", 3),
            ("improved_expose_armor", 2),
            ("blood_splatter", 1),
        ],
    );
    c.fight.duration_seconds = 23.0;
    let r = simulate(&d, &c).unwrap();
    let rupture = source(&r, "rupture");
    assert_eq!(rupture.ticks, 9.0);
    close(rupture.damage, 9.0 * (346.0 / 6.0 + 3.0) * 1.4);
}

#[test]
fn hemorrhage_debuff_raises_bleeds_by_40_percent_and_armor_is_ignored() {
    let (mut d, mut c) = certain();
    c.fight.target_armor = 3731.0;
    c.rotation = vec!["garrote".into()];
    c.fight.duration_seconds = 20.0;
    // Garrote at 0 s: 654 over 18 s in 6 ticks, no armor reduction, no debuff yet.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "garrote").damage, 654.0);
    // With Hemorrhage first the target carries the debuff for every tick.
    c.rotation = vec!["hemorrhage".into(), "garrote".into()];
    let mut c2 = c.clone();
    c2.rotation = vec!["garrote".into(), "hemorrhage".into()];
    let r = simulate(&d, &c2).unwrap();
    // Hemorrhage follows at 1 s; the first tick comes at 3 s, so all six ticks are boosted.
    close(source(&r, "garrote").damage, 654.0 * 1.4);
    // Without the debuff in the data the same fight deals the plain 654.
    d.abilities
        .get_mut("hemorrhage")
        .unwrap()
        .value
        .target_debuff = None;
    let r = simulate(&d, &c2).unwrap();
    close(source(&r, "garrote").damage, 654.0);
}

#[test]
fn the_fight_opens_with_ambush_before_the_first_swing_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["ambush".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 2.5;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.log[0].source, "ambush");
    close(r.log[0].time, 0.0);
    // 250% of (100 + 100 / 14 x 1.7 normalized) plus 290.
    close(r.log[0].damage, (100.0 + 100.0 / 14.0 * 1.7) * 2.5 + 290.0);
    assert_eq!(r.log[1].source, "melee"); // the swings follow at the same instant
    // Ambush is used once: it needs stealth.
    assert_eq!(source(&r, "ambush").casts, 1.0);
    // Poised: 60 - 10 = 50 energy, so Hemorrhage at 1 s (15 left) and again at 2 s (35).
    assert_eq!(source(&r, "hemorrhage").casts, 2.0);
}

#[test]
fn poised_is_one_discount_at_full_energy_and_ambush_needs_a_dagger() {
    let (mut d, mut c) = certain();
    c.rotation = vec!["ambush".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 2.5;
    set(&mut d, "poised_energy_discount", 0.0);
    // Without the discount Ambush leaves 40: Hemorrhage at 1 s only (5 left, 25 at 2 s).
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "hemorrhage").casts, 1.0);
    // A fight that does not start in stealth has no opener.
    set(&mut d, "starts_stealthed", 0.0);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "ambush").casts, 0.0);
    // Ambush needs a dagger in the main hand.
    let (d, mut c) = certain();
    let mut w = weapon(100.0, 2.0);
    w.dagger = false;
    c.weapon = Some(w);
    c.rotation = vec!["ambush".into(), "garrote".into()];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "ambush").casts, 0.0);
    assert_eq!(source(&r, "garrote").casts, 1.0);
    assert_eq!(r.log[0].source, "garrote");
}

#[test]
fn stealth_abilities_are_not_used_after_the_first_ability() {
    let (d, mut c) = certain();
    c.rotation = vec!["hemorrhage".into(), "garrote".into(), "ambush".into()];
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "garrote").casts, 0.0);
    assert_eq!(source(&r, "ambush").casts, 0.0);
}

#[test]
fn garrote_lasts_eighteen_seconds_and_blood_splatter_adds_nine() {
    let (d, mut c) = certain();
    c.rotation = vec!["garrote".into()];
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "garrote").ticks, 6.0);
    close(source(&r, "garrote").damage, 654.0);
    picks(
        &mut c,
        &[
            ("improved_gouge", 3),
            ("remorseless_attacks", 2),
            ("ruthlessness", 3),
            ("improved_expose_armor", 2),
            ("blood_splatter", 1),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "garrote").ticks, 9.0);
    close(source(&r, "garrote").damage, 9.0 * 654.0 / 6.0);
}

/// 51 points down to Death Mark: 31 Subtlety points below tier 6, Preparation and the talent.
const MARK: &[(&str, u32)] = &[
    ("setup", 3),
    ("master_of_deception", 3),
    ("opportunity", 5),
    ("dirty_deeds", 2),
    ("camouflage", 3),
    ("improved_ambush", 3),
    ("dirty_tricks", 2),
    ("initiative", 3),
    ("premeditation", 1),
    ("serrated_blades", 3),
    ("elusiveness", 2),
    ("ghostly_strike", 1),
    ("preparation", 1),
    ("death_mark", 1),
];

#[test]
fn death_mark_pays_back_twelve_percent_per_point_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["death_mark".into(), "hemorrhage".into()];
    c.min_combo_points.insert("death_mark".into(), 1);
    c.fight.duration_seconds = 8.0;
    picks(&mut c, MARK);
    let r = simulate(&d, &c).unwrap();
    // Hemorrhage at 0 s gives 1 point; Death Mark at 1 s marks for 6 s (to 7 s). Inside the
    // window: swings at 2, 4 and 6 s (main hand 100 + 100/14 x 2, off hand half of it) and
    // Hemorrhage at 2 and 4 s (210% of 100 + 100/14 x 1.7).
    let swing = 100.0 + 100.0 / 14.0 * 2.0;
    let hemorrhage = (100.0 + 100.0 / 14.0 * 1.7) * 2.1;
    let stored = 3.0 * (swing + swing * 0.5) + 2.0 * hemorrhage;
    let dm = source(&r, "death_mark");
    assert_eq!(dm.casts, 1.0);
    close(dm.damage, stored * 0.12);
    let payout = r.log.iter().find(|e| e.event == "payout").unwrap();
    close(payout.time, 7.0);
}

#[test]
fn death_mark_stores_bleeds_at_twice_the_rate_and_stops_at_its_cap() {
    let (mut d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["death_mark".into(), "garrote".into(), "hemorrhage".into()];
    c.min_combo_points.insert("death_mark".into(), 1);
    c.fight.duration_seconds = 8.0;
    picks(&mut c, MARK);
    let r = simulate(&d, &c).unwrap();
    // Garrote opens at 0 s (50 - 20 Dirty Deeds - 10 Poised: 80 left) and gives 1 point; Death
    // Mark at 1 s (55 left); Hemorrhage at 2 s (75 - 35), 3 s (5 left) and 6 s (45 - 35). The
    // window is 1 to 7 s: swings at 2, 4 and 6 s, three Hemorrhages, and Garrote ticks at 3 and
    // 6 s of 654 / 6 x 1.2 (Opportunity) x 1.4 (Hemorrhage's debuff), stored at twice the rate.
    let swing = 100.0 + 100.0 / 14.0 * 2.0;
    let hemorrhage = (100.0 + 100.0 / 14.0 * 1.7) * 2.1;
    let tick = 654.0 / 6.0 * 1.2 * 1.4;
    let stored = 3.0 * (swing + swing * 0.5) + 3.0 * hemorrhage + 2.0 * tick * 2.0;
    close(source(&r, "death_mark").damage, stored * 0.12);
    // The cap: 601.5 + 6% of 100 attack power at one point (no crit chance here).
    let a = &mut d.abilities.get_mut("death_mark").unwrap().value;
    a.ranks.clear();
    a.stored_damage.as_mut().unwrap().cap_one_point = 50.0;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "death_mark").damage, 50.0 + 0.06 * 100.0);
}

#[test]
fn death_mark_cap_by_rank_matches_the_tooltip() {
    let d = data();
    let sd = d.abilities["death_mark"]
        .value
        .at_level(60)
        .stored_damage
        .unwrap();
    // 5 points at rank 4: 2071.5 + 30% attack power.
    close(sd.cap_one_point + sd.cap_per_extra_point * 4.0, 2071.5);
    close(sd.cap_ap_per_point * 5.0, 0.30);
    let sd = d.abilities["death_mark"]
        .value
        .at_level(48)
        .stored_damage
        .unwrap();
    close(sd.cap_one_point + sd.cap_per_extra_point * 4.0, 1332.0);
}

#[test]
fn venom_boosts_poison_damage_for_six_seconds_after_shank_hand_calculated() {
    let (mut d, mut c) = certain();
    // A poison that always procs for exactly 100 (rank 6 values replaced).
    let a = &mut d.abilities.get_mut("instant_poison").unwrap().value;
    a.weapon_proc.as_mut().unwrap().chance_percent = 100.0;
    a.weapon_proc.as_mut().unwrap().resist_percent = 0.0;
    for r in &mut a.ranks {
        r.proc_damage = Some([100.0, 100.0]);
    }
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["shank".into(), "instant_poison".into()];
    c.fight.duration_seconds = 15.0;
    picks(
        &mut c,
        &[
            ("improved_gouge", 3),
            ("remorseless_attacks", 2),
            ("ruthlessness", 3),
            ("improved_expose_armor", 2),
            ("improved_slice_and_dice", 3),
            ("vigor", 2),
            ("blood_splatter", 1),
            ("cold_blood", 1),
            ("vile_poisons", 5),
            ("improved_poisons", 5),
            ("venom", 1),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    // Vile Poisons (5 ranks) makes each proc 120. Swings at 0, 2, ..., 14 s with both hands
    // and Shank at 0 and 10 s all proc; Venom (+30%) applies after a Shank lands: swings at
    // 2, 4 (to 6 s) and 12, 14 (to 16 s), 4 swings x 2 hands = 8 procs of 156. The other
    // 8 swing procs and the 2 Shank procs are 120 (a proc is rolled before Venom starts).
    close(
        source(&r, "instant_poison").damage,
        8.0 * 156.0 + 10.0 * 120.0,
    );
}

#[test]
fn the_opener_waits_for_the_pull() {
    // Nothing can be hit for the first 10 s (Onyxia): no swing breaks stealth,
    // and Ambush opens at the pull with the same damage as at time 0.
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["ambush".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 12.5;
    c.fight.uptime = vec![forever_engine::UptimeWindow {
        until_seconds: 10.0,
        damage_factor: 0.0,
    }];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.log[0].source, "ambush");
    close(r.log[0].time, 10.0);
    close(r.log[0].damage, (100.0 + 100.0 / 14.0 * 1.7) * 2.5 + 290.0);
    assert_eq!(r.log[1].source, "melee");
    close(r.log[1].time, 10.0);
}
