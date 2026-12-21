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
    c.fight.energy_tick_phase = Some(2.0); // energy ticks at 2, 4, 6 s
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    (d, c)
}

fn weapon(damage: f64, speed: f64) -> forever_engine::stats::Weapon {
    forever_engine::stats::Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: true,
        kind: String::new(),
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
fn gear_that_reduces_dodge_lowers_the_boss_dodge_hand_calculated() {
    let mut c = example();
    c.talents.clear();
    // 6.5 against a +3 boss; 1.5 from gear leaves 5, and more than 6.5 leaves 0.
    c.gear_dodge_reduction_percent = 1.5;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.melee.as_ref().unwrap().dodge_percent, 5.0);
    c.gear_dodge_reduction_percent = 8.0;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.melee.as_ref().unwrap().dodge_percent, 0.0);
    // Weapon Expertise 2 and 1.5 from gear add up: 6.5 - 2 - 1.5.
    let mut c = example();
    assert_eq!(c.talents.get("weapon_expertise"), Some(&2));
    c.gear_dodge_reduction_percent = 1.5;
    let s = derive_stats(&data(), &c).unwrap();
    close(s.melee.as_ref().unwrap().dodge_percent, 3.0);
}

#[test]
fn the_off_hand_uses_its_own_weapon_skill_hand_calculated() {
    let mut c = example();
    c.talents.clear();
    c.gear_hit_percent = 0.0;
    c.off_hand_weapon_skill = Some(305.0);
    let s = derive_stats(&data(), &c).unwrap();
    // Off hand: gap 10, so miss 5 + 10 x 0.1 = 6 with no suppression, dodge 5 + 1,
    // glancing blows for 0.8 to 0.9 of normal damage. Skill above the level's cap
    // (300) does not lower the glancing chance: still 10 + 15 x 2.
    let off = s.outcomes_with_crit(false, true, 0.0).unwrap();
    close(off.miss, 6.0);
    close(off.dodge, 6.0);
    let off_auto = s.outcomes_with_crit(true, true, 0.0).unwrap();
    close(off_auto.miss, 6.0 + 19.0);
    close(off_auto.glance, 40.0);
    let t = s.melee.as_ref().unwrap().off_hand_table.unwrap();
    close(t.glance_low, 1.3 - 0.05 * 10.0);
    close(t.glance_high, 1.2 - 0.03 * 10.0);
    // The main hand keeps skill 300: gap 15.
    let main = s.outcomes(true).unwrap();
    close(main.miss, 27.0);
    close(main.dodge, 6.5);
    close(main.glance, 40.0);

    // The same skill on both hands needs no table of its own.
    c.off_hand_weapon_skill = Some(300.0);
    let s = derive_stats(&data(), &c).unwrap();
    assert!(s.melee.as_ref().unwrap().off_hand_table.is_none());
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

// Moved when the first energy tick began to come at a random point of its interval.
const GOLDEN_DPS: f64 = 174.11270066501498;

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
                    EffectKind::ComboRefund => format!("refunds {} Combo", n(v)),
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
fn a_stealth_opener_opens_the_fight_whatever_its_place() {
    let (d, mut c) = certain();
    c.rotation = vec!["hemorrhage".into(), "garrote".into(), "ambush".into()];
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    // Garrote, the first opener in the list, opens at 0 s although Hemorrhage is above it.
    assert_eq!(source(&r, "garrote").casts, 1.0);
    assert_eq!(r.log[0].source, "garrote");
    close(r.log[0].time, 0.0);
    assert!(times(&r, "hemorrhage")[0] >= 1.0);
    // Stealth is gone after it: Ambush is never used.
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

#[test]
fn bleed_ticks_crit_for_the_crit_multiplier_hand_calculated() {
    // Forever combat log: Garrote and Rupture ticks crit for about 2x.
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", 100.0);
    c.rotation = vec!["garrote".into()];
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    let g = source(&r, "garrote");
    assert_eq!(g.ticks, 6.0);
    assert_eq!(g.crits, 6.0);
    close(g.damage, 654.0 * 2.0);
    // Rupture as in `rupture_ticks_by_combo_points_hand_calculated`, every tick a crit.
    c.rotation = vec!["rupture".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 26.5;
    let r = simulate(&d, &c).unwrap();
    let rupture = source(&r, "rupture");
    assert_eq!(rupture.crits, 8.0);
    close(rupture.damage, 8.0 * (551.0 / 8.0 + 3.0) * 1.4 * 2.0);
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
    ("quick_getaway", 2),
    ("heightened_senses", 1),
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
fn death_mark_stores_only_damage_to_its_own_target_hand_calculated() {
    use forever_engine::{Access, AddTarget, UptimeWindow};
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["death_mark".into(), "hemorrhage".into()];
    c.min_combo_points.insert("death_mark".into(), 1);
    c.fight.duration_seconds = 8.0;
    // The boss is away from 3 s and the rogue fights an add (same level, no armor).
    let mut away = UptimeWindow::new(8.0, Access::None);
    away.add = Some(AddTarget {
        level_diff: c.target_level_diff,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![UptimeWindow::new(3.0, Access::All), away];
    picks(&mut c, MARK);
    let r = simulate(&d, &c).unwrap();
    // As in the case above, but only the swings and Hemorrhage at 2 s land on the marked
    // boss; the hits on the add at 4 and 6 s are not stored, and the payout counts for the boss.
    let swing = 100.0 + 100.0 / 14.0 * 2.0;
    let hemorrhage = (100.0 + 100.0 / 14.0 * 1.7) * 2.1;
    let dm = source(&r, "death_mark");
    close(dm.damage, (swing + swing * 0.5 + hemorrhage) * 0.12);
    assert_eq!(dm.add_damage, 0.0);
}

#[test]
fn death_mark_on_an_add_is_lost_when_the_add_dies() {
    use forever_engine::{Access, AddTarget, UptimeWindow};
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["death_mark".into(), "hemorrhage".into()];
    c.min_combo_points.insert("death_mark".into(), 1);
    c.fight.duration_seconds = 8.0;
    // The boss is away until 3 s: Death Mark goes on the add at 1 s, which is gone at 3 s,
    // before the mark would pay out at 7 s: no payout, and the log says why.
    let mut away = UptimeWindow::new(3.0, Access::None);
    away.add = Some(AddTarget {
        level_diff: c.target_level_diff,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![away];
    picks(&mut c, MARK);
    let r = simulate(&d, &c).unwrap();
    assert!(!r.log.iter().any(|e| e.event == "payout"));
    assert!(
        r.log
            .iter()
            .any(|e| e.event == "mark on add" && e.time < 3.0)
    );
    let lost = r
        .log
        .iter()
        .find(|e| e.event == "marked target died")
        .unwrap();
    close(lost.time, 3.0);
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
    a.weapon_proc.as_mut().unwrap().ap_coefficient = 0.0;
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
fn venom_boosts_deadly_poison_ticks_while_it_runs_hand_calculated() {
    let (mut d, mut c) = certain();
    let p = d
        .abilities
        .get_mut("deadly_poison")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap();
    p.chance_percent = 100.0;
    p.resist_percent = 0.0;
    p.crit_multiplier = 1.0;
    p.stack_dot.as_mut().unwrap().ap_per_tick = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["shank".into(), "deadly_poison".into()];
    c.fight.duration_seconds = 14.0;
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
    // 5 stacks of 31 from the first swings. Vile Poisons gives x1.2, Venom x1.3 on the
    // ticks at 3 s (Shank at 0 s, to 6 s) and 12 s (Shank at 10 s, to 16 s).
    close(
        source(&r, "deadly_poison").damage,
        2.0 * 155.0 * 1.2 * 1.3 + 2.0 * 155.0 * 1.2,
    );
}

#[test]
fn instant_poison_crit_multiplies_the_base_and_the_attack_power_part_hand_calculated() {
    let (mut d, mut c) = certain();
    let a = &mut d.abilities.get_mut("instant_poison").unwrap().value;
    let p = a.weapon_proc.as_mut().unwrap();
    p.chance_percent = 100.0;
    p.resist_percent = 0.0;
    p.crit_multiplier = 1.5;
    p.ap_coefficient = 0.01;
    for r in &mut a.ranks {
        r.proc_damage = Some([100.0, 100.0]);
    }
    set(&mut d, "base_crit_percent", 100.0);
    c.weapon = Some(weapon(100.0, 100.0));
    c.weapon_poisons[0] = Some("instant_poison".into());
    c.fight.duration_seconds = 1.0; // the swing at 0 s only
    let ap = derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    let ip = source(&r, "instant_poison");
    assert_eq!(ip.crits, 1.0);
    close(ip.damage, (100.0 + 0.01 * ap) * 1.5);
}

#[test]
fn a_poison_resist_is_the_larger_of_its_floor_and_the_special_attack_miss() {
    // Poison chance 100%, no floor, 50% miss (hit lowers it): about half the poisons that
    // come up are resisted; with the floor alone they never are.
    let (mut d, mut c) = certain();
    let p = d
        .abilities
        .get_mut("instant_poison")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap();
    p.chance_percent = 100.0;
    p.resist_percent = 0.0;
    set(&mut d, "base_miss_percent", 50.0);
    c.weapon_poisons[0] = Some("instant_poison".into());
    c.fight.duration_seconds = 100.0;
    c.fight.iterations = 20;
    let r = simulate(&d, &c).unwrap();
    let ip = source(&r, "instant_poison");
    let share = ip.misses / (ip.misses + ip.hits + ip.crits);
    assert!((0.4..0.6).contains(&share), "resisted share {share}");
    set(&mut d, "base_miss_percent", 0.0);
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "instant_poison").misses, 0.0);
}

#[test]
fn deadly_poison_starts_again_on_a_new_target_hand_calculated() {
    use forever_engine::{Access, AddTarget, UptimeWindow};
    let (mut d, mut c) = certain();
    let p = d
        .abilities
        .get_mut("deadly_poison")
        .unwrap()
        .value
        .weapon_proc
        .as_mut()
        .unwrap();
    p.chance_percent = 100.0;
    p.resist_percent = 0.0;
    p.crit_multiplier = 1.0;
    p.stack_dot.as_mut().unwrap().ap_per_tick = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["deadly_poison".into()];
    c.fight.duration_seconds = 12.0;
    let mut away = UptimeWindow::new(12.0, Access::None);
    away.add = Some(AddTarget {
        level_diff: c.target_level_diff,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![UptimeWindow::new(5.0, Access::All), away];
    let r = simulate(&d, &c).unwrap();
    // Two hits a swing (0, 2, 4 s) on the boss: 4 stacks of 31 tick at 3 s, then 5 at 6, 9
    // and 12 s; the boss keeps its poison while the rogue fights the add from 5 s. On the
    // add it starts again: 4 stacks after the swings at 6 and 8 s tick at 9 s, 5 at 12 s.
    let dp = source(&r, "deadly_poison");
    close(dp.damage, 124.0 + 3.0 * 155.0);
    close(dp.add_damage, 124.0 + 155.0);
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
    c.fight.uptime = vec![forever_engine::UptimeWindow::new(
        10.0,
        forever_engine::Access::None,
    )];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.log[0].source, "ambush");
    close(r.log[0].time, 10.0);
    close(r.log[0].damage, (100.0 + 100.0 / 14.0 * 1.7) * 2.5 + 290.0);
    assert_eq!(r.log[1].source, "melee");
    close(r.log[1].time, 10.0);
}

// ---- Combat and Seal Fate builds: Sinister Strike, Backstab and their talents ----

/// Makes talents available without their tree points: tier 0, no prerequisite.
fn take(d: &mut ClassData, c: &mut Character, list: &[(&str, u32)]) {
    for (id, rank) in list {
        let t = d
            .talents
            .as_mut()
            .unwrap()
            .talents
            .iter_mut()
            .find(|t| t.id == *id)
            .unwrap();
        t.tier = 0;
        t.requires = None;
        c.talents.insert(id.to_string(), *rank);
    }
}

/// Sets every effect amount of a talent to `percent` at every rank.
fn force(d: &mut ClassData, id: &str, percent: f64) {
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == id)
        .unwrap();
    for e in &mut t.effects.as_mut().unwrap().value {
        if e.per_rank.is_some() {
            e.per_rank = Some(percent);
        } else {
            e.by_rank = Some(vec![percent; 5]);
        }
    }
}

/// Plenty of Energy and every special attack crits: for counting combo points.
fn crits_and_energy(d: &mut ClassData) {
    set(d, "energy_max", 1000.0);
    set(d, "base_crit_percent", 100.0);
}

fn times(r: &forever_engine::SimResult, name: &str) -> Vec<f64> {
    r.log
        .iter()
        .filter(|e| e.source == name && e.event != "cast start")
        .map(|e| e.time)
        .collect()
}

#[test]
fn sinister_strike_adds_its_rank_damage_to_the_weapon_hit_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["sinister_strike".into()];
    c.fight.duration_seconds = 1.5;
    let r = simulate(&d, &c).unwrap();
    // Energy 100: casts at 0 s (45 left) and 1 s (0 left). Weapon 100 and 100 attack power x
    // 1.7 s / 14 (dagger normalized speed), plus 68 at rank 8, 100% weapon damage.
    let hit = 100.0 + 100.0 / 14.0 * 1.7 + 68.0;
    let ss = source(&r, "sinister_strike");
    assert_eq!(ss.casts, 2.0);
    close(ss.damage, 2.0 * hit);
    // Rank 5 (level 30 to 37) adds 22.
    let a = &d.abilities["sinister_strike"].value;
    close(a.at_level(30).flat_damage, 22.0);
    close(a.at_level(60).flat_damage, 68.0);
}

#[test]
fn backstab_needs_a_dagger_and_hits_for_150_percent_plus_225_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["backstab".into()];
    c.fight.duration_seconds = 1.5;
    let r = simulate(&d, &c).unwrap();
    // 60 Energy: one cast at 0 s. 150% of (100 + 100 / 14 x 1.7) plus 225 (rank 9: Forever's 150
    // before the 150%).
    let weapon_hit = 100.0 + 100.0 / 14.0 * 1.7;
    let bs = source(&r, "backstab");
    assert_eq!(bs.casts, 1.0);
    close(bs.damage, weapon_hit * 1.5 + 225.0);
    // Rank 7 (level 52): 110 x 1.5 = 165.
    close(
        d.abilities["backstab"].value.at_level(52).flat_damage,
        165.0,
    );
    // With a sword in the main hand it is never used.
    let mut sword = weapon(100.0, 2.0);
    sword.dagger = false;
    c.weapon = Some(sword);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "backstab").casts, 0.0);
}

#[test]
fn seal_fate_adds_a_combo_point_on_a_crit_hand_calculated() {
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    take(&mut d, &mut c, &[("seal_fate", 3)]);
    c.weapon = Some(weapon(100.0, 2.0));
    c.rotation = vec!["eviscerate".into(), "backstab".into()];
    c.min_combo_points.insert("eviscerate".into(), 4);
    c.fight.duration_seconds = 5.0;
    // Rank 3 is 100%: each Backstab crit gives 2 points, so 4 points are there after the
    // second Backstab (0 and 1 s) and Eviscerate follows at 2 s.
    let r = simulate(&d, &c).unwrap();
    close(times(&r, "eviscerate")[0], 2.0);
    // Without the talent it takes four Backstabs (0 to 3 s).
    c.talents.clear();
    let r = simulate(&d, &c).unwrap();
    close(times(&r, "eviscerate")[0], 4.0);
}

#[test]
fn ruthlessness_adds_a_point_after_a_finisher_hand_calculated() {
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    take(&mut d, &mut c, &[("ruthlessness", 1)]);
    force(&mut d, "ruthlessness", 100.0);
    c.rotation = vec!["eviscerate".into(), "backstab".into()];
    c.min_combo_points.insert("eviscerate".into(), 2);
    c.fight.duration_seconds = 6.0;
    // Backstab at 0 and 1 s, Eviscerate at 2 s leaves 1 point: Backstab at 3 s, Eviscerate at 4 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "eviscerate")[..2], [2.0, 4.0]);
    // Without it: Backstab at 3 and 4 s, Eviscerate at 5 s.
    c.talents.clear();
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "eviscerate")[..2], [2.0, 5.0]);
}

#[test]
fn relentless_strikes_restores_25_energy_per_chance_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("relentless_strikes", 1)]);
    // 100% per combo point (the data has 4%): a finisher always restores 25 Energy.
    force(&mut d, "relentless_strikes", 100.0);
    c.rotation = vec!["eviscerate".into(), "backstab".into()];
    c.min_combo_points.insert("eviscerate".into(), 1);
    c.fight.duration_seconds = 7.0;
    // Backstab at 0 s (40 left), Eviscerate at 1 s (35: 5 left, +25 = 30). Energy is 50 at 2 s
    // and 70 at 4 s: Backstab at 4 s. Without the restore: 25 at 2 s, 45 at 4 s, 65 at 6 s.
    let r = simulate(&d, &c).unwrap();
    close(times(&r, "backstab")[1], 4.0);
    c.talents.clear();
    let r = simulate(&d, &c).unwrap();
    close(times(&r, "backstab")[1], 6.0);
}

#[test]
fn relentless_strikes_chance_grows_with_the_points_spent() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("relentless_strikes", 5)]);
    let b = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    // 5 ranks: 20% per point, 25 Energy each.
    assert_eq!(b.finisher_energy.len(), 1);
    close(b.finisher_energy[0].0, 20.0);
    close(b.finisher_energy[0].1, 25.0);
}

#[test]
fn the_first_energy_tick_comes_at_a_random_point_of_the_interval() {
    let (d, mut c) = certain();
    c.fight.energy_tick_phase = None;
    c.fight.iterations = 1;
    c.fight.duration_seconds = 6.0;
    c.rotation = vec!["sinister_strike".into()];
    // 100 energy: Sinister Strike (45) at 0 and 1 s leaves 10, so the third waits
    // for the second tick: the phase plus 2 s, somewhere in (2, 4] s.
    let third: Vec<f64> = (1..=40)
        .map(|seed| {
            c.fight.seed = seed;
            let r = simulate(&d, &c).unwrap();
            let t: Vec<f64> = r
                .log
                .iter()
                .filter(|e| e.source == "sinister_strike")
                .map(|e| e.time)
                .collect();
            t[2]
        })
        .collect();
    assert!(
        third.iter().all(|&t| t > 2.0 && t <= 4.0 + 1e-9),
        "{third:?}"
    );
    let (lo, hi) = third
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &t| (a.min(t), b.max(t)));
    assert!(
        hi - lo > 1.5,
        "the phase varies between fights: {lo} to {hi}"
    );
    c.fight.energy_tick_phase = Some(2.0);
    c.fight.seed = 1;
    let r = simulate(&d, &c).unwrap();
    let t: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "sinister_strike")
        .map(|e| e.time)
        .collect();
    assert!((t[2] - 4.0).abs() < 1e-9);
}

#[test]
fn the_result_lists_taken_talents_that_are_not_simulated() {
    let (d, mut c) = certain();
    c.talents = [("improved_gouge", 3), ("malice", 5)]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    let r = simulate(&d, &c).unwrap();
    assert_eq!(
        r.talents_not_simulated.len(),
        1,
        "{:?}",
        r.talents_not_simulated
    );
    assert!(r.talents_not_simulated[0].starts_with("Improved Gouge: "));
}

#[test]
fn adrenaline_rush_doubles_the_energy_tick_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["adrenaline_rush".into(), "backstab".into()];
    c.fight.duration_seconds = 9.0;
    // Backstab at 0 s (40 left). Doubled ticks of 40: 80 at 2 s (Backstab, 20 left), 60 at 4 s
    // (Backstab, 0), 40 at 6 s, 80 at 8 s (Backstab).
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "backstab"), [0.0, 2.0, 4.0, 8.0]);
    assert_eq!(source(&r, "adrenaline_rush").casts, 1.0);
    // Without it ticks give 20: Backstab at 0, 2 and 8 s.
    c.rotation = vec!["backstab".into()];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "backstab"), [0.0, 2.0, 8.0]);
}

#[test]
fn thistle_tea_restores_100_energy_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let (d, mut c) = certain();
    c.rotation = vec!["thistle_tea".into(), "backstab".into()];
    c.rotation_conditions.insert(
        "thistle_tea".into(),
        RotationCondition {
            max_energy: Some(40.0),
            ..Default::default()
        },
    );
    c.fight.duration_seconds = 9.0;
    // Backstab at 0 s leaves 40; the tea fills to 100 (capped), so Backstab again
    // after the 1 s global cooldown (40), at 2 s (60 after the tick, 0) and at 8 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "thistle_tea").casts, 1.0);
    assert_eq!(times(&r, "backstab"), [0.0, 1.0, 2.0, 8.0]);
}

#[test]
fn adrenaline_rush_waits_for_low_energy_with_a_condition() {
    use forever_engine::stats::RotationCondition;
    let (d, mut c) = certain();
    c.rotation = vec!["adrenaline_rush".into(), "backstab".into()];
    c.rotation_conditions.insert(
        "adrenaline_rush".into(),
        RotationCondition {
            max_energy: Some(50.0),
            ..Default::default()
        },
    );
    c.fight.duration_seconds = 3.0;
    // Backstab at 0 s leaves 40 Energy: Adrenaline Rush follows in the same instant.
    let r = simulate(&d, &c).unwrap();
    let ar = times(&r, "adrenaline_rush");
    close(ar[0], 0.0);
    assert_eq!(times(&r, "backstab")[0], 0.0);
    assert!(
        r.log.iter().position(|e| e.source == "backstab")
            < r.log.iter().position(|e| e.source == "adrenaline_rush")
    );
}

#[test]
fn blade_flurry_hastes_swings_by_20_percent_hand_calculated() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["blade_flurry".into()];
    c.fight.duration_seconds = 5.4;
    // Swings at 0 s come before the buff; the next at 2 s, then every 2 / 1.2 s: 2, 3.67, 5.33.
    // Four swings per hand against three (0, 2, 4 s) without it.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[0].casts, 8.0);
    close(source(&r, "blade_flurry").damage, 0.0);
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[0].casts, 6.0);
}

#[test]
fn blade_flurry_swings_strike_a_second_target_hand_calculated() {
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", -100.0);
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["blade_flurry".into()];
    c.fight.duration_seconds = 5.4;
    c.fight.targets = vec![forever_engine::TargetWindow {
        until_seconds: 5.4,
        extra_targets: 1,
    }];
    let s = derive_stats(&d, &c).unwrap();
    let hit = 100.0 + s.attack_power / 14.0 * 2.0;
    let off = s.melee.as_ref().unwrap().off_hand_damage_multiplier;
    // Swings at 2, 3.67 and 5.33 s come after the buff: three per hand, each copied
    // to the add at full damage. The swings at 0 s come before it.
    let r = simulate(&d, &c).unwrap();
    close(r.sources[0].add_damage, 3.0 * hit * (1.0 + off));
    close(r.sources[0].damage, 4.0 * hit * (1.0 + off));
    // No add in reach, nothing to copy to.
    c.fight.targets.clear();
    let r = simulate(&d, &c).unwrap();
    close(r.sources[0].add_damage, 0.0);
}

#[test]
fn blade_flurry_copies_ignore_the_window_damage_factor_hand_calculated() {
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", -100.0);
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["blade_flurry".into()];
    c.fight.duration_seconds = 5.4;
    c.fight.targets = vec![forever_engine::TargetWindow {
        until_seconds: 5.4,
        extra_targets: 1,
    }];
    // The boss takes double damage; the copies to the add stay at full damage, as an
    // ability's extra targets do.
    c.fight.uptime = vec![forever_engine::UptimeWindow::factor(5.4, 2.0)];
    let s = derive_stats(&d, &c).unwrap();
    let hit = 100.0 + s.attack_power / 14.0 * 2.0;
    let off = s.melee.as_ref().unwrap().off_hand_damage_multiplier;
    let r = simulate(&d, &c).unwrap();
    close(r.sources[0].add_damage, 3.0 * hit * (1.0 + off));
    close(r.sources[0].damage, 2.0 * 4.0 * hit * (1.0 + off));
}

#[test]
fn remorseless_attacks_crits_the_next_strike_after_a_kill_hand_calculated() {
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", -100.0);
    set(&mut d, "energy_max", 1000.0);
    take(&mut d, &mut c, &[("remorseless_attacks", 2)]);
    force(&mut d, "remorseless_attacks", 100.0);
    c.rotation = vec!["sinister_strike".into()];
    c.fight.duration_seconds = 10.0;
    // An add the character attacks until 3 s: it dies then, and the first Sinister Strike
    // after that crits for sure (0% crit otherwise); the next one does not.
    let mut wave = forever_engine::UptimeWindow::new(3.0, forever_engine::Access::None);
    wave.add = Some(forever_engine::AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![
        wave,
        forever_engine::UptimeWindow::new(10.0, forever_engine::Access::All),
    ];
    let r = simulate(&d, &c).unwrap();
    let strikes: Vec<_> = r
        .log
        .iter()
        .filter(|e| e.source == "sinister_strike" && e.event != "cast start")
        .collect();
    let after: Vec<_> = strikes.iter().filter(|e| e.time >= 3.0).collect();
    assert!(
        strikes
            .iter()
            .filter(|e| e.time < 3.0)
            .all(|e| e.event == "hit")
    );
    assert_eq!(after[0].event, "crit");
    assert!(after[1..].iter().all(|e| e.event == "hit"));
}

#[test]
fn an_add_with_health_dies_to_damage_not_to_its_window_hand_calculated() {
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", -100.0);
    set(&mut d, "energy_max", 1000.0);
    take(&mut d, &mut c, &[("remorseless_attacks", 2)]);
    force(&mut d, "remorseless_attacks", 100.0);
    c.rotation = vec!["sinister_strike".into()];
    c.fight.duration_seconds = 10.0;
    let run = |health: Option<f64>, d: &ClassData, c: &mut Character| {
        let mut wave = forever_engine::UptimeWindow::new(3.0, forever_engine::Access::None);
        wave.add = Some(forever_engine::AddTarget {
            level_diff: 0,
            armor: 0.0,
            others: 0,
            boss_in_reach: false,
            health,
        });
        c.fight.uptime = vec![
            wave,
            forever_engine::UptimeWindow::new(10.0, forever_engine::Access::All),
        ];
        let r = simulate(d, c).unwrap();
        let strikes: Vec<_> = r
            .log
            .iter()
            .filter(|e| e.source == "sinister_strike" && e.event != "cast start")
            .map(|e| (e.time, e.event.clone()))
            .collect();
        strikes
    };
    // 1 health: the first landed hit kills the add long before its window ends at 3 s, and
    // the next Sinister Strike crits (0% crit otherwise) -- one crit, before 3 s.
    let dead = run(Some(1.0), &d, &mut c);
    let crits: Vec<_> = dead.iter().filter(|(_, e)| e == "crit").collect();
    assert_eq!(crits.len(), 1);
    assert!(crits[0].0 < 3.0);
    // Health no hit can take: the add outlives its window (the raid kills it), no kill, no crit.
    let alive = run(Some(1e12), &d, &mut c);
    assert!(alive.iter().all(|(_, e)| e != "crit"));
    // Without health data the old rule holds: the kill is the window's end, 3 s.
    let old = run(None, &d, &mut c);
    assert_eq!(old.iter().filter(|(_, e)| e == "crit").count(), 1);
    assert!(old.iter().find(|(_, e)| e == "crit").unwrap().0 >= 3.0);
}

#[test]
fn adds_with_health_are_killed_one_after_another_hand_calculated() {
    let (_, c) = certain();
    let mut f = c.fight.clone();
    f.duration_seconds = 10.0;
    let mut w = forever_engine::UptimeWindow::new(10.0, forever_engine::Access::None);
    w.add = Some(forever_engine::AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 2,
        boss_in_reach: false,
        health: Some(100.0),
    });
    f.uptime = vec![w];
    f.adds = forever_engine::AddPlan::Focus;
    // Adds with health are not killed at their window's end: damage kills them.
    assert!(f.kill_times().is_empty());
    f.uptime[0].add.as_mut().unwrap().health = None;
    assert!(f.kill_times().is_empty()); // the window runs to the fight's end
    f.duration_seconds = 20.0;
    assert_eq!(f.kill_times(), vec![10.0]);
}

#[test]
fn a_kill_is_the_end_of_the_add_not_of_each_window_hand_calculated() {
    let (_, c) = certain();
    let add = |armor: f64| {
        let mut w = forever_engine::UptimeWindow::new(0.0, forever_engine::Access::None);
        w.add = Some(forever_engine::AddTarget {
            level_diff: 0,
            armor,
            others: 0,
            boss_in_reach: false,
            health: None,
        });
        w
    };
    let at = |mut w: forever_engine::UptimeWindow, until: f64| {
        w.until_seconds = until;
        w
    };
    let mut f = c.fight.clone();
    f.duration_seconds = 10.0;
    // One add from 0 to 3 s, its window split at 1.5 s (a buff starting): one kill, at 3 s.
    let mut buffed = at(add(0.0), 3.0);
    buffed.haste_percent = 30.0;
    f.uptime = vec![
        at(add(0.0), 1.5),
        buffed,
        forever_engine::UptimeWindow::new(10.0, forever_engine::Access::All),
    ];
    assert_eq!(f.kill_times(), vec![3.0]);
    // A different add follows at 1.5 s: two kills.
    f.uptime[1].add.as_mut().unwrap().armor = 500.0;
    assert_eq!(f.kill_times(), vec![1.5, 3.0]);
    // An add alive when the fight ends is not killed.
    f.uptime.pop();
    f.duration_seconds = 3.0;
    assert_eq!(f.kill_times(), vec![1.5]);
}

#[test]
fn weapon_expertise_lowers_the_boss_dodge_hand_calculated() {
    let (mut d, mut c) = certain();
    set(&mut d, "dodge_base_percent", 5.0);
    c.weapon_skill = 300.0;
    c.target_level_diff = 3;
    take(&mut d, &mut c, &[("weapon_expertise", 2)]);
    // Dodge 5 + 15 x 0.1 = 6.5 against a +3 boss; 2 ranks take 2 off.
    let s = derive_stats(&d, &c).unwrap();
    close(s.melee.as_ref().unwrap().dodge_percent, 4.5);
    let o = s.outcomes(false).unwrap();
    close(o.dodge, 4.5);
    // It never goes below 0.
    set(&mut d, "dodge_base_percent", 0.0);
    set(&mut d, "dodge_per_skill_gap", 0.0);
    let s = derive_stats(&d, &c).unwrap();
    close(s.melee.unwrap().dodge_percent, 0.0);
}

#[test]
fn cold_blood_makes_the_next_finisher_a_crit_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("cold_blood", 1)]);
    c.rotation = vec!["cold_blood".into(), "eviscerate".into(), "backstab".into()];
    c.min_combo_points.insert("cold_blood".into(), 1);
    c.min_combo_points.insert("eviscerate".into(), 1);
    c.fight.duration_seconds = 4.0;
    // Backstab at 0 s; at 1 s Cold Blood (no cost, off the global cooldown) and Eviscerate crit.
    let r = simulate(&d, &c).unwrap();
    let e: Vec<_> = r.log.iter().filter(|e| e.source == "eviscerate").collect();
    close(e[0].time, 1.0);
    assert_eq!(e[0].event, "crit");
    assert_eq!(source(&r, "cold_blood").casts, 1.0);
    // The crit is double the plain hit (min 249 + 3% of 100 attack power at one point).
    c.talents.clear();
    c.rotation.remove(0);
    let plain = simulate(&d, &c).unwrap();
    let p = plain.log.iter().find(|e| e.source == "eviscerate").unwrap();
    assert_eq!(p.event, "hit");
    close(e[0].damage, 2.0 * p.damage);
}

#[test]
fn initiative_and_premeditation_add_combo_points_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("initiative", 1)]);
    force(&mut d, "initiative", 100.0);
    c.rotation = vec!["ambush".into(), "eviscerate".into()];
    c.min_combo_points.insert("eviscerate".into(), 2);
    c.fight.duration_seconds = 3.0;
    // Ambush from stealth gives 1 point and Initiative a second: Eviscerate follows at 1 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 1.0);
    c.talents.clear();
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 0.0);
    // Premeditation gives 2 points at once and is not repeated within its 2 min cooldown.
    c.rotation = vec!["premeditation".into(), "eviscerate".into()];
    c.fight.duration_seconds = 10.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "premeditation").casts, 1.0);
    close(times(&r, "eviscerate")[0], 1.0);
}

#[test]
fn ability_crit_talents_apply_to_their_ability_only_hand_calculated() {
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    set(&mut d, "base_crit_percent", 0.0);
    take(&mut d, &mut c, &[("puncturing_wounds", 3)]);
    force(&mut d, "puncturing_wounds", 100.0);
    c.rotation = vec!["backstab".into(), "sinister_strike".into()];
    c.fight.duration_seconds = 2.5;
    let r = simulate(&d, &c).unwrap();
    // Backstab always crits (+100% crit), Sinister Strike never does (no crit chance).
    assert!(
        r.log
            .iter()
            .filter(|e| e.source == "backstab")
            .all(|e| e.event == "crit")
    );
    assert!(
        r.log
            .iter()
            .filter(|e| e.source == "sinister_strike")
            .all(|e| e.event == "hit")
    );
    // The talent reaches the character's own crit chance not at all.
    close(derive_stats(&d, &c).unwrap().crit_percent, 0.0);
}

#[test]
fn hack_and_slash_follows_the_main_hand_weapon_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("hack_and_slash", 5)]);
    // A dagger: +5% crit.
    c.weapon = Some(weapon(100.0, 2.0));
    close(derive_stats(&d, &c).unwrap().crit_percent, 5.0);
    // A mace: 15% of the target's armor ignored, no crit.
    let mut mace = weapon(100.0, 2.0);
    mace.dagger = false;
    mace.kind = "mace".into();
    c.weapon = Some(mace.clone());
    close(derive_stats(&d, &c).unwrap().crit_percent, 0.0);
    let b = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(b.armor_ignore_percent, 15.0);
    close(b.extra_attack_percent, 0.0);
    // Each hand gets the bonus of its own weapon: a sword main hand and a dagger
    // off hand give the main hand 5% extra attacks and the off hand +5% crit.
    let mut sword = mace;
    sword.kind = "sword".into();
    c.weapon = Some(sword.clone());
    c.off_hand = Some(weapon(100.0, 2.0));
    let b = talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    assert_eq!(b.hand_extra_attack_percent, [5.0, 0.0]);
    assert_eq!(b.hand_crit_percent, [0.0, 5.0]);
    close(b.crit_percent, 0.0); // abilities on the main hand: no dagger crit
    // At 100%, only the sword's landed swing adds a main-hand swing.
    force(&mut d, "hack_and_slash", 100.0);
    c.fight.duration_seconds = 1.0;
    let r = simulate(&d, &c).unwrap();
    // Main hand, its extra swing and the off hand; the extra cannot chain.
    assert_eq!(r.sources[0].casts, 3.0);
    // Two swords: both hands' swings add one.
    c.off_hand = Some(sword);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(r.sources[0].casts, 4.0);
}

// ---- Examples with gear: one golden each ----

fn geared(path: &str) -> (ClassData, Character) {
    let db =
        forever_engine::items::ItemDb::from_json(include_str!("../../../data/items.json")).unwrap();
    let c = Character::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (g, _) = forever_engine::items::apply_gear(&data(), &c, &db).unwrap();
    (data(), g)
}

const COMBAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/human-rogue-60-combat.json"
);
const DAGGERS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/human-rogue-60-daggers.json"
);

#[test]
fn combat_example_is_legal_and_matches_its_golden() {
    let (d, c) = geared(COMBAT);
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    let a = simulate(&d, &c).unwrap();
    let b = simulate(&d, &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!((a.dps_mean - COMBAT_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

// Moved when the first energy tick began to come at a random point of its interval.
// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const COMBAT_DPS: f64 = 310.79797809184333;

#[test]
fn dagger_example_is_legal_and_matches_its_golden() {
    let (d, c) = geared(DAGGERS);
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    let a = simulate(&d, &c).unwrap();
    let b = simulate(&d, &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!(
        (a.dps_mean - DAGGERS_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

// Moved when the first energy tick began to come at a random point of its interval.
// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const DAGGERS_DPS: f64 = 298.6169259533298;

fn cond(c: &mut Character, id: &str, k: forever_engine::stats::RotationCondition) {
    c.rotation_conditions.insert(id.into(), k);
}

fn events(r: &forever_engine::SimResult, name: &str, event: &str) -> Vec<f64> {
    r.log
        .iter()
        .filter(|e| e.source == name && e.event == event)
        .map(|e| e.time)
        .collect()
}

#[test]
fn min_energy_pools_until_the_tick_that_reaches_it_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let (d, mut c) = certain();
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 9.0;
    // 100 Energy, 35 per Hemorrhage, 20 per tick every 2 s.
    // Without pooling: 0 (65), 1 (30), 2 (50 -> 15), 4 (35 -> 0), 8 (40).
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "hemorrhage"), [0.0, 1.0, 2.0, 4.0, 8.0]);
    // At least 80: 0 (65), 2 (85 -> 50), 6 (90 -> 55); 8 gives only 75.
    cond(
        &mut c,
        "hemorrhage",
        RotationCondition {
            min_energy: Some(80.0),
            ..Default::default()
        },
    );
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "hemorrhage"), [0.0, 2.0, 6.0]);
}

#[test]
fn combo_point_conditions_hold_builders_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 5.0;
    cond(
        &mut c,
        "hemorrhage",
        RotationCondition {
            max_combo_points: Some(1),
            ..Default::default()
        },
    );
    // A point at 0 s and another at 1 s; with 2 points it stops.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "hemorrhage"), [0.0, 1.0]);

    // Backstab only from 2 points: Hemorrhage at 0 and 1 s first, then Backstab every
    // second up to the end at 5 s.
    c.rotation = vec!["backstab".into(), "hemorrhage".into()];
    c.rotation_conditions.clear();
    cond(
        &mut c,
        "backstab",
        RotationCondition {
            min_combo_points: Some(2),
            ..Default::default()
        },
    );
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "hemorrhage"), [0.0, 1.0]);
    assert_eq!(times(&r, "backstab"), [2.0, 3.0, 4.0, 5.0]);
}

#[test]
fn slice_and_dice_refreshed_with_three_seconds_left_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    c.rotation = vec!["slice_and_dice".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 30.0;
    cond(
        &mut c,
        "slice_and_dice",
        RotationCondition {
            min_combo_points: Some(2),
            refresh_below: Some(3.0),
            ..Default::default()
        },
    );
    // Hemorrhage at 0 and 1 s: 2 points, Slice and Dice at 2 s for 6 + 3 x 2 = 12 s (to 14 s).
    // Hemorrhage from 3 s builds 5 points (the cap), so at 11 s (3 s left) the recast
    // lasts 6 + 3 x 5 = 21 s, to 32 s; it is refreshed once more at 29 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(events(&r, "slice_and_dice", "buff"), [2.0, 11.0, 29.0]);
    let up = r.buffs.iter().find(|b| b.name == "slice_and_dice").unwrap();
    close(up.uptime_percent, 100.0 * 28.0 / 30.0);
}

#[test]
fn a_refreshed_rupture_overwrites_without_double_ticks_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    c.rotation = vec!["rupture".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 12.0;
    cond(
        &mut c,
        "rupture",
        RotationCondition {
            min_combo_points: Some(1),
            refresh_below: Some(2.0),
            ..Default::default()
        },
    );
    // Hemorrhage at 0 s, Rupture at 1 s with 1 point: 8 s, ticks at 3, 5, 7 and 9 s.
    // At 7 s (last tick 2 s away) it is recast after that tick and restarts: 9 and 11 s.
    let r = simulate(&d, &c).unwrap();
    assert_eq!(events(&r, "rupture", "hit"), [1.0, 7.0]);
    assert_eq!(events(&r, "rupture", "tick"), [3.0, 5.0, 7.0, 9.0, 11.0]);
}

#[test]
fn buff_and_cooldown_conditions_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    c.fight.duration_seconds = 12.0;

    // Eviscerate only while Slice and Dice is up: Hemorrhage 0 s, Slice and Dice 1 s
    // (1 point, 9 s), Hemorrhage 2 s, Eviscerate 3 s.
    c.rotation = vec![
        "eviscerate".into(),
        "slice_and_dice".into(),
        "hemorrhage".into(),
    ];
    for id in ["eviscerate", "slice_and_dice"] {
        cond(
            &mut c,
            id,
            RotationCondition {
                min_combo_points: Some(1),
                ..Default::default()
            },
        );
    }
    c.rotation_conditions.get_mut("eviscerate").unwrap().buff_up = Some("slice_and_dice".into());
    let r = simulate(&d, &c).unwrap();
    assert_eq!(events(&r, "slice_and_dice", "buff")[0], 1.0);
    assert_eq!(times(&r, "eviscerate")[0], 3.0);

    // Hemorrhage only while Slice and Dice is down; Backstab fills in meanwhile.
    c.rotation = vec![
        "slice_and_dice".into(),
        "hemorrhage".into(),
        "backstab".into(),
    ];
    c.rotation_conditions.clear();
    cond(
        &mut c,
        "slice_and_dice",
        RotationCondition {
            min_combo_points: Some(1),
            ..Default::default()
        },
    );
    cond(
        &mut c,
        "hemorrhage",
        RotationCondition {
            buff_down: Some("slice_and_dice".into()),
            ..Default::default()
        },
    );
    let r = simulate(&d, &c).unwrap();
    let snd = events(&r, "slice_and_dice", "buff");
    assert_eq!(snd[0], 1.0);
    let until = snd[0] + 9.0;
    assert!(
        times(&r, "hemorrhage")
            .iter()
            .all(|t| *t < 1.0 || *t >= until - 1e-9)
    );
    assert_eq!(times(&r, "backstab")[0], 2.0);

    // Backstab only while Adrenaline Rush is ready (once, at 0 s), or only while it is not.
    c.rotation = vec![
        "backstab".into(),
        "adrenaline_rush".into(),
        "hemorrhage".into(),
    ];
    c.rotation_conditions.clear();
    cond(
        &mut c,
        "backstab",
        RotationCondition {
            ready: Some("adrenaline_rush".into()),
            ..Default::default()
        },
    );
    let r = simulate(&d, &c).unwrap();
    assert_eq!(times(&r, "backstab"), [0.0]);
    cond(
        &mut c,
        "backstab",
        RotationCondition {
            not_ready: Some("adrenaline_rush".into()),
            ..Default::default()
        },
    );
    let r = simulate(&d, &c).unwrap();
    let pos = |n: &str| r.log.iter().position(|e| e.source == n).unwrap();
    assert!(pos("adrenaline_rush") < pos("backstab"));
}

#[test]
fn a_condition_naming_an_ability_outside_the_rotation_is_an_error() {
    use forever_engine::stats::RotationCondition;
    let (d, mut c) = certain();
    c.rotation = vec!["eviscerate".into(), "hemorrhage".into()];
    cond(
        &mut c,
        "eviscerate",
        RotationCondition {
            buff_up: Some("slice_and_dice".into()),
            ..Default::default()
        },
    );
    let e = simulate(&d, &c).unwrap_err();
    assert!(
        e.contains("buff_up of eviscerate: slice_and_dice is not in the rotation"),
        "{e}"
    );
}

#[test]
fn combat_example_with_rotation_conditions_matches_its_golden() {
    use forever_engine::stats::RotationCondition;
    let (d, mut c) = geared(COMBAT);
    c.rotation_conditions.insert(
        "slice_and_dice".into(),
        RotationCondition {
            min_combo_points: Some(2),
            refresh_below: Some(1.0),
            ..Default::default()
        },
    );
    c.rotation_conditions.insert(
        "eviscerate".into(),
        RotationCondition {
            buff_up: Some("slice_and_dice".into()),
            min_energy: Some(35.0),
            ..Default::default()
        },
    );
    let a = simulate(&d, &c).unwrap();
    assert!(
        (a.dps_mean - COMBAT_CONDITIONS_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

// Moved when the first energy tick began to come at a random point of its interval.
// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const COMBAT_CONDITIONS_DPS: f64 = 309.37425307252175;

#[test]
fn sheet_hit_and_crit_hand_calculated() {
    let d = data();
    let mut c = example();
    c.gear_hit_percent = 2.0;
    c.gear_crit_percent = 5.0;
    assert_eq!(c.target_level_diff, 3);
    let s = derive_stats(&d, &c).unwrap();
    // 2% from gear and 3% from three points of Precision; Humans add no hit.
    close(s.hit_percent, 5.0);
    // The sheet skips level suppression: 1% per level on all crit and 0.6% per level
    // more on crit from gear, race and talents, 3 levels each: 3 + 1.8.
    close(s.sheet_crit_percent - s.crit_percent, 4.8);
}

// ---- Ghostly Strike: 125% / 180% weapon damage and a Stealth-free Ambush or Garrote ----

#[test]
fn ghostly_strike_hits_for_125_percent_or_180_with_a_dagger_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["ghostly_strike".into()];
    c.fight.duration_seconds = 25.0;
    // Not normalized: the weapon's own speed (2.0) scales the attack power part. 100 attack power / 14.
    let hit = 100.0 + 100.0 / 14.0 * 2.0;
    c.weapon = Some(weapon(100.0, 2.0)); // a dagger
    let r = simulate(&d, &c).unwrap();
    // 20 s cooldown: casts at 0 and 20 s.
    let s = source(&r, "ghostly_strike");
    assert_eq!(s.casts, 2.0);
    close(s.damage, 2.0 * hit * 1.8);
    let mut w = weapon(100.0, 2.0);
    w.dagger = false;
    c.weapon = Some(w);
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "ghostly_strike").damage, 2.0 * hit * 1.25);
    // It awards one combo point: Eviscerate needs five, so one use of it is never ready.
    c.rotation = vec!["eviscerate".into(), "ghostly_strike".into()];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 0.0);
}

#[test]
fn a_ghostly_strike_crit_takes_lethality_hand_calculated() {
    let (mut d, mut c) = certain();
    crits_and_energy(&mut d);
    take(&mut d, &mut c, &[("lethality", 2)]);
    c.rotation = vec!["ghostly_strike".into()];
    c.fight.duration_seconds = 25.0;
    c.weapon = Some(weapon(100.0, 2.0)); // a dagger
    let r = simulate(&d, &c).unwrap();
    // Lethality 2/2 (Forever) adds 20% to the crit bonus: 2 + 0.2 x (2 - 1) = 2.2 times the 180% hit.
    let hit = (100.0 + 100.0 / 14.0 * 2.0) * 1.8;
    let s = source(&r, "ghostly_strike");
    assert_eq!(s.crits, 2.0);
    close(s.damage, 2.0 * hit * 2.2);
}

#[test]
fn premeditation_keeps_stealth_so_ambush_can_follow() {
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.rotation = vec!["premeditation".into(), "ambush".into(), "hemorrhage".into()];
    c.fight.duration_seconds = 3.0;
    let r = simulate(&d, &c).unwrap();
    // Premeditation at 0 s leaves the Rogue stealthed: Ambush at the next global cooldown.
    assert_eq!(times(&r, "premeditation"), vec![0.0]);
    assert_eq!(times(&r, "ambush"), vec![1.0]);
    // Swings wait for the opener and then start at its time, not back at 0 s.
    let first_swing = r.log.iter().find(|e| e.source == "melee").unwrap();
    close(first_swing.time, 1.0);
    assert!(r.log.windows(2).all(|w| w[0].time <= w[1].time + 1e-9));
}

#[test]
fn swings_stop_waiting_for_an_opener_a_condition_blocks() {
    use forever_engine::stats::RotationCondition;
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.rotation = vec!["premeditation".into(), "garrote".into()];
    // Full Energy at the pull and Garrote only below 40: it never comes.
    c.rotation_conditions.insert(
        "garrote".into(),
        RotationCondition {
            max_energy: Some(40.0),
            ..Default::default()
        },
    );
    c.fight.duration_seconds = 10.0;
    let r = simulate(&d, &c).unwrap();
    // One global cooldown for Premeditation and one for the opener, then the swings start.
    let first_swing = r.log.iter().find(|e| e.source == "melee").unwrap();
    close(first_swing.time, 2.0);
    assert!(source(&r, "melee").damage > 0.0);
}

fn window_fight(seconds: f64, duration: f64) -> forever_engine::SimResult {
    let (mut d, mut c) = certain();
    set(&mut d, "starts_stealthed", 0.0);
    d.abilities
        .get_mut("ghostly_strike")
        .unwrap()
        .value
        .ignores_stealth_for
        .as_mut()
        .unwrap()
        .seconds = seconds;
    c.weapon = Some(weapon(100.0, 2.0));
    c.rotation = vec!["ambush".into(), "garrote".into(), "ghostly_strike".into()];
    c.fight.duration_seconds = duration;
    simulate(&d, &c).unwrap()
}

#[test]
fn ambush_needs_no_stealth_inside_the_ghostly_strike_window_and_uses_it_up() {
    // Not stealthed: Ghostly Strike at 0 s (30 left: Poised does not apply out of stealth,
    // 100 - 40 = 60), then Ambush at the next global cooldown, 1 s, for 60 Energy.
    let r = window_fight(7.0, 25.0);
    assert_eq!(times(&r, "ambush"), vec![1.0, 21.0]);
    assert_eq!(times(&r, "ghostly_strike"), vec![0.0, 20.0]);
    // One cast closes the window: Garrote (50 Energy) never follows it, though 7 s allow it.
    assert_eq!(source(&r, "garrote").casts, 0.0);
    // Ambush: 250% of (100 + 100 / 14 x 1.7) plus 290.
    close(
        source(&r, "ambush").damage,
        2.0 * ((100.0 + 100.0 / 14.0 * 1.7) * 2.5 + 290.0),
    );
}

#[test]
fn the_ghostly_strike_window_ends_after_its_seconds() {
    // A 0.5 s window is over before the next global cooldown ends.
    let r = window_fight(0.5, 25.0);
    assert_eq!(source(&r, "ambush").casts, 0.0);
    assert_eq!(source(&r, "garrote").casts, 0.0);
    // Without Ghostly Strike in the rotation nothing opens a window.
    let (mut d, mut c) = certain();
    set(&mut d, "starts_stealthed", 0.0);
    c.rotation = vec!["ambush".into(), "garrote".into()];
    let r = simulate(&d, &c).unwrap();
    assert_eq!(
        source(&r, "ambush").casts + source(&r, "garrote").casts,
        0.0
    );
}

#[test]
fn the_ghostly_strike_window_closes_at_exactly_its_seconds() {
    // The next global cooldown ends at 1 s: a 1 s window is already closed then, a slightly
    // longer one is not.
    assert_eq!(source(&window_fight(1.0, 5.0), "ambush").casts, 0.0);
    assert_eq!(times(&window_fight(1.01, 5.0), "ambush"), vec![1.0]);
}

#[test]
fn a_missed_ghostly_strike_opens_no_window_and_ambush_still_needs_a_dagger() {
    let (mut d, mut c) = certain();
    set(&mut d, "starts_stealthed", 0.0);
    set(&mut d, "base_miss_percent", 100.0);
    c.weapon = Some(weapon(100.0, 2.0));
    c.rotation = vec!["ambush".into(), "ghostly_strike".into()];
    c.fight.duration_seconds = 10.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "ghostly_strike").casts, 1.0);
    assert_eq!(source(&r, "ghostly_strike").misses, 1.0);
    assert_eq!(source(&r, "ambush").casts, 0.0);
    // A landed hit with a non-dagger weapon: Garrote is used, Ambush is not.
    let (mut d, mut c) = certain();
    set(&mut d, "starts_stealthed", 0.0);
    let mut w = weapon(100.0, 2.0);
    w.dagger = false;
    c.weapon = Some(w);
    c.rotation = vec!["ambush".into(), "garrote".into(), "ghostly_strike".into()];
    c.fight.duration_seconds = 10.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "ambush").casts, 0.0);
    assert_eq!(events(&r, "garrote", "hit"), vec![1.0]);
}

#[test]
fn ghostly_strike_is_skipped_without_its_talent() {
    let (mut d, mut c) = certain();
    d.abilities.get_mut("ghostly_strike").unwrap().value.talent = Some("ghostly_strike".into());
    c.rotation = vec!["ghostly_strike".into(), "hemorrhage".into()];
    let r = simulate(&d, &c).unwrap();
    assert!(r.sources.iter().all(|s| s.name != "ghostly_strike"));
}

#[test]
fn ghostly_strike_rotation_matches_its_golden() {
    let mut c = example();
    c.rotation = [
        "ambush",
        "garrote",
        "slice_and_dice",
        "rupture",
        "eviscerate",
        "ghostly_strike",
        "shank",
        "hemorrhage",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let a = simulate(&data(), &c).unwrap();
    let b = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!(source(&a, "ghostly_strike").casts > 0.0);
    assert!(
        (a.dps_mean - GHOSTLY_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

// Moved when the first energy tick began to come at a random point of its interval.
const GHOSTLY_DPS: f64 = 202.95746714357625;

// ---- Boss phases: only ranged attacks (Shoot) ----

#[test]
fn shoot_replaces_melee_while_only_ranged_attacks_reach_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    let (mut d, mut c) = certain();
    set(&mut d, "base_crit_percent", 0.0);
    set(&mut d, "agility_per_crit_percent", 1e9);
    c.gear_crit_percent = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 100.0));
    c.ranged_weapon = Some(forever_engine::stats::Weapon {
        min_damage: 100.0,
        max_damage: 100.0,
        speed: 3.0,
        dagger: false,
        kind: "bow".into(),
    });
    c.ammo_dps = 10.0;
    // Battle Shout (melee only) does not reach Shoot; ranged attack power does.
    c.gear_attack_power += 100.0;
    c.melee_only_attack_power = 100.0;
    c.ranged_only_attack_power = 140.0;
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 20.0;
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::new(15.0, Access::Ranged),
    ];
    let r = simulate(&d, &c).unwrap();
    // Shots at 5, 8, 11 and 14 s: bow, ammo for 3 s, and ranged attack power
    // (level + agility - 10, plus gear) at the bow's speed.
    let agility = derive_stats(&d, &c).unwrap().agility;
    let rap = c.level as f64 + agility - 10.0 + (c.gear_attack_power - 100.0) + 140.0;
    let shot = 100.0 + 10.0 * 3.0 + rap / 14.0 * 3.0;
    let s = source(&r, "shoot");
    assert_eq!(s.casts, 4.0);
    close(s.damage, 4.0 * shot);
    // No swing or ability while only ranged attacks are possible; the main hand
    // swings again when the boss is back in reach.
    let melee: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "melee")
        .map(|e| e.time)
        .collect();
    assert_eq!(melee, [0.0, 0.0, 2.0, 4.0, 15.0, 17.0, 19.0]);
    assert!(
        r.log
            .iter()
            .filter(|e| e.source == "hemorrhage")
            .all(|e| e.time < 5.0 || e.time >= 15.0)
    );
    // Shoot is listed as not checked.
    assert!(r.gaps.iter().any(|g| g.name == "ability:shoot"));
    // Agility counts at `shoot_rap_per_agility` per point: 50 more agility at 2 per point.
    set(&mut d, "shoot_rap_per_agility", 2.0);
    c.agility += 50.0;
    let agility = derive_stats(&d, &c).unwrap().agility;
    let rap = c.level as f64 + 2.0 * agility - 10.0 + (c.gear_attack_power - 100.0) + 140.0;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "shoot").damage, 4.0 * (130.0 + rap / 14.0 * 3.0));
    // Ranged attack power never goes below 0: bow and ammo only.
    c.ranged_only_attack_power = -10_000.0;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "shoot").damage, 4.0 * 130.0);
    // Without a ranged weapon there is no Shoot, and outside ranged-only windows none either.
    c.ranged_weapon = None;
    let r = simulate(&d, &c).unwrap();
    assert!(r.sources.iter().all(|s| s.name != "shoot"));
}

#[test]
fn shoot_misses_by_the_ranged_weapon_skill_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    let (mut d, mut c) = certain();
    // 1% miss per skill point below the target's defense: bow skill 200 against
    // defense 300 misses every shot, while the melee skill 300 misses none.
    set(&mut d, "miss_per_skill_gap_far", 1.0);
    c.gear_hit_percent = 0.0;
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 100.0));
    c.ranged_weapon = Some(forever_engine::stats::Weapon {
        min_damage: 100.0,
        max_damage: 100.0,
        speed: 3.0,
        dagger: false,
        kind: "bow".into(),
    });
    c.ranged_weapon_skill = Some(200.0);
    c.fight.duration_seconds = 20.0;
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::new(15.0, Access::Ranged),
    ];
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "shoot");
    assert_eq!((s.casts, s.misses, s.damage), (4.0, 4.0, 0.0));
    assert_eq!(source(&r, "melee").misses, 0.0);
}

#[test]
fn shoot_gets_no_crit_from_a_melee_weapon_stone_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    // Crit from a stone (cmangos: a crit aura limited to melee weapons) counts for
    // swings, not for Shoot: with 100% of it, every swing crits and no shot does.
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 100.0));
    c.ranged_weapon = Some(forever_engine::stats::Weapon {
        min_damage: 100.0,
        max_damage: 100.0,
        speed: 3.0,
        dagger: false,
        kind: "bow".into(),
    });
    c.gear_crit_percent = 100.0;
    c.melee_only_crit_percent = 100.0;
    c.fight.duration_seconds = 20.0;
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::new(15.0, Access::Ranged),
    ];
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "shoot");
    assert_eq!((s.casts, s.crits), (4.0, 0.0));
    let m = source(&r, "melee");
    assert!(m.crits > 0.0 && m.hits == 0.0, "{} {}", m.crits, m.hits);
}

#[test]
fn nothing_is_used_while_the_boss_is_out_of_reach() {
    use forever_engine::{Access, UptimeWindow};
    // A fear from 3 to 9 s: no swing and no ability.
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 100.0));
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 12.0;
    c.fight.uptime = vec![
        UptimeWindow::new(3.0, Access::All),
        UptimeWindow::new(9.0, Access::None),
    ];
    let r = simulate(&d, &c).unwrap();
    assert!(
        r.log
            .iter()
            .all(|e| e.time < 3.0 || e.time >= 9.0 || e.event == "tick")
    );
    let melee: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "melee")
        .map(|e| e.time)
        .collect();
    assert_eq!(melee, [0.0, 0.0, 2.0, 9.0, 11.0]);
}

#[test]
fn onyxia_access_phases_golden() {
    // The example rogue on Onyxia's windows (pull, air, landing, fears) with a bow.
    let hunter = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-onyxia.json"
    ))
    .unwrap();
    let mut c = example();
    c.fight.uptime = hunter.fight.uptime.clone();
    c.fight.duration_seconds = hunter.fight.duration_seconds;
    c.fight.target_armor = hunter.fight.target_armor;
    c.fight.iterations = 100;
    c.ranged_weapon = Some(forever_engine::stats::Weapon {
        min_damage: 50.0,
        max_damage: 93.0,
        speed: 2.4,
        dagger: false,
        kind: "bow".into(),
    });
    let r = simulate(&data(), &c).unwrap();
    let shoot = source(&r, "shoot");
    // One shot per 2.4 s through the 249.78 s in the air, from 160.7 s: 105 shots.
    close(shoot.casts.round(), 105.0);
    assert!(
        r.log
            .iter()
            .filter(|e| e.source == "shoot")
            .all(|e| e.time >= 160.7 - 1e-9 && e.time < 410.48)
    );
    assert!(
        (r.dps_mean - ONYXIA_ROGUE_DPS).abs() < 1e-6,
        "dps {}",
        r.dps_mean
    );
}

// Moved when the first energy tick began to come at a random point of its interval.
const ONYXIA_ROGUE_DPS: f64 = 99.39563975472055;

#[test]
fn boot_knife_shank_adds_two_points_and_a_cheaper_finisher_hand_calculated() {
    let (mut d, mut c) = certain();
    set(&mut d, "energy_per_tick", 0.0);
    c.rotation = vec!["eviscerate".into(), "shank".into(), "hemorrhage".into()];
    c.rotation_conditions.insert(
        "eviscerate".into(),
        forever_engine::stats::RotationCondition {
            min_combo_points: Some(1),
            ..Default::default()
        },
    );
    c.fight.duration_seconds = 9.5;
    let casts = |r: &forever_engine::SimResult| {
        [
            source(r, "shank").casts,
            source(r, "eviscerate").casts,
            source(r, "hemorrhage").casts,
        ]
    };
    // Without Boot Knife: Shank at 0 s (100 - 5 + 25, capped at 100), Hemorrhage at 1 s
    // (65, 1 point), Eviscerate at 2 s (30); then nothing costs 35 or less.
    // 25 Subtlety points that change nothing here, then Boot Knife.
    let mut base = vec![
        ("setup", 3),
        ("master_of_deception", 2),
        ("camouflage", 3),
        ("dirty_tricks", 2),
        ("improved_ambush", 3),
        ("initiative", 3),
        ("premeditation", 1),
        ("elusiveness", 2),
        ("ghostly_strike", 1),
        ("quick_getaway", 2),
        ("heightened_senses", 2),
        ("preparation", 1),
    ];
    picks(&mut c, &base);
    let plain = simulate(&d, &c).unwrap();
    assert_eq!(casts(&plain), [1.0, 1.0, 1.0]);
    // 5/5: Shank adds 2 points at 0 s; Eviscerate at 1 s costs 35 - 10 (75), Hemorrhage
    // at 2 s (40, 1 point), Eviscerate at 3 s at full cost (5).
    base.push(("boot_knife", 5));
    picks(&mut c, &base);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(casts(&r), [1.0, 2.0, 1.0]);
    let evis: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "eviscerate")
        .map(|e| e.time)
        .collect();
    assert_eq!(evis, vec![1.0, 3.0]);
    // The discount is used up by the first finisher. With 10 Energy every 2 s:
    // 100 at 0 s, 75 after Eviscerate at 1 s, 85 - 35 = 50 after Hemorrhage at 2 s,
    // 15 after the full-cost Eviscerate at 3 s, so the next Hemorrhage waits for
    // 35 Energy at 6 s. A discount still standing would leave 25 at 3 s and allow it at 4 s.
    set(&mut d, "energy_per_tick", 10.0);
    let r = simulate(&d, &c).unwrap();
    let hemo: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "hemorrhage")
        .map(|e| e.time)
        .collect();
    assert_eq!(hemo, vec![2.0, 6.0]);
}

#[test]
fn combat_example_on_adds_golden() {
    // Three add waves (level 62, 3677 armor, four more adds next to the one attacked),
    // the boss out of reach: Kathris's souls.
    let (d, mut c) = geared(COMBAT);
    let wave = |until: f64| {
        let mut w = forever_engine::UptimeWindow::new(until, forever_engine::Access::None);
        w.add = Some(forever_engine::AddTarget {
            level_diff: 2,
            armor: 3677.0,
            others: 4,
            boss_in_reach: false,
            health: None,
        });
        w
    };
    let up = |until: f64| forever_engine::UptimeWindow::new(until, forever_engine::Access::All);
    c.fight.uptime = vec![
        up(34.0),
        wave(49.0),
        up(79.0),
        wave(100.0),
        up(130.0),
        wave(150.0),
    ];
    c.fight.adds = forever_engine::AddPlan::Focus;
    let a = simulate(&d, &c).unwrap();
    assert!(a.total_dps_mean > a.dps_mean);
    assert!(
        (a.dps_mean - COMBAT_ADDS_BOSS_DPS).abs() < 1e-6,
        "boss {}",
        a.dps_mean
    );
    assert!(
        (a.total_dps_mean - COMBAT_ADDS_TOTAL_DPS).abs() < 1e-6,
        "total {}",
        a.total_dps_mean
    );
    assert_eq!(a.active_seconds, c.fight.duration_seconds);
    // Boss first: the boss cannot be hit in the waves, so the character takes the souls
    // there too, the same fights as with the adds first.
    c.fight.adds = forever_engine::AddPlan::Boss;
    let b = simulate(&d, &c).unwrap();
    assert_eq!(
        (b.dps_mean, b.total_dps_mean),
        (a.dps_mean, a.total_dps_mean)
    );
    // Ignoring adds: the same fights, and active time is the boss's 56 s less.
    c.fight.goal = forever_engine::Goal::Boss;
    let i = simulate(&d, &c).unwrap();
    assert_eq!(i.dps_mean, a.dps_mean);
    assert!((i.active_seconds - (c.fight.duration_seconds - 56.0)).abs() < 1e-9);
}

// Moved when Blackhand's Breadth's on-use crit (in the example gear) was simulated.
const COMBAT_ADDS_BOSS_DPS: f64 = 219.76194551441188;
const COMBAT_ADDS_TOTAL_DPS: f64 = 332.553498876805;
#[test]
fn combat_example_on_adds_with_health_golden() {
    // Kathris's souls as above, with 3000 health each (a rogue alone does not kill
    // the real 27219 in a 15 s wave) and Remorseless Attacks rank 2: kills come from damage.
    let (mut d, mut c) = geared(COMBAT);
    // Two points from Improved Poisons buy Remorseless Attacks.
    c.talents.insert("improved_poisons".into(), 2);
    take(&mut d, &mut c, &[("remorseless_attacks", 2)]);
    let wave = |until: f64| {
        let mut w = forever_engine::UptimeWindow::new(until, forever_engine::Access::None);
        w.add = Some(forever_engine::AddTarget {
            level_diff: 2,
            armor: 3677.0,
            others: 4,
            boss_in_reach: false,
            health: Some(3000.0),
        });
        w
    };
    let up = |until: f64| forever_engine::UptimeWindow::new(until, forever_engine::Access::All);
    c.fight.uptime = vec![
        up(34.0),
        wave(49.0),
        up(79.0),
        wave(100.0),
        up(130.0),
        wave(150.0),
    ];
    c.fight.adds = forever_engine::AddPlan::Focus;
    let r = simulate(&d, &c).unwrap();
    assert!(
        (r.dps_mean - COMBAT_HEALTH_BOSS_DPS).abs() < 1e-6,
        "boss {}",
        r.dps_mean
    );
    assert!(
        (r.total_dps_mean - COMBAT_HEALTH_TOTAL_DPS).abs() < 1e-6,
        "total {}",
        r.total_dps_mean
    );
}

const COMBAT_HEALTH_BOSS_DPS: f64 = 216.00703121773822;
const COMBAT_HEALTH_TOTAL_DPS: f64 = 329.0466997508184;

#[test]
fn a_set_bonus_that_lowers_an_energy_cost_hand_calculated() {
    // 79 Energy, no regeneration: Sinister Strike (45) leaves 34, one short of Eviscerate's
    // 35. Madcap's 5-piece and Grimstitch's 5-piece take 5 off: Eviscerate (30) is cast.
    let (mut d, mut c) = certain();
    set(&mut d, "energy_max", 79.0);
    set(&mut d, "energy_per_tick", 0.0);
    set(&mut d, "starts_stealthed", 0.0);
    c.rotation = vec!["eviscerate".into(), "sinister_strike".into()];
    c.min_combo_points.insert("eviscerate".into(), 1);
    c.fight.duration_seconds = 10.0;
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 0.0);
    c.gear_energy_cost.insert("eviscerate".into(), -5.0);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 1.0);
    // The cost never goes below 0, and another ability's bonus does not apply to it.
    c.gear_energy_cost.clear();
    c.gear_energy_cost.insert("rupture".into(), -5.0);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 0.0);
    // A cut larger than the cost leaves it at 0, not below.
    c.gear_energy_cost.clear();
    c.gear_energy_cost.insert("eviscerate".into(), -100.0);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "eviscerate").casts, 1.0);
}

#[test]
fn a_mark_payout_does_not_count_the_gear_damage_bonus_twice() {
    // The same fight as above with an Undead Slayer set (+2% damage): every stored hit is
    // 1.02 times as large and the payout is 12% of it, not 1.02 squared.
    let (d, mut c) = certain();
    c.weapon = Some(weapon(100.0, 2.0));
    c.off_hand = Some(weapon(100.0, 2.0));
    c.rotation = vec!["death_mark".into(), "hemorrhage".into()];
    c.min_combo_points.insert("death_mark".into(), 1);
    c.fight.duration_seconds = 8.0;
    c.gear_damage_percent = 2.0;
    picks(&mut c, MARK);
    let r = simulate(&d, &c).unwrap();
    let swing = 100.0 + 100.0 / 14.0 * 2.0;
    let hemorrhage = (100.0 + 100.0 / 14.0 * 1.7) * 2.1;
    let stored = 3.0 * (swing + swing * 0.5) + 2.0 * hemorrhage;
    close(source(&r, "death_mark").damage, stored * 1.02 * 0.12);
}

#[test]
fn damage_from_gear_scales_every_hit_hand_calculated() {
    // Undead Slayer's 3-piece: +2% damage against undead. The same fight and seed roll the
    // same hits, so each source's damage is 1.02 times as large.
    let (mut d, mut c) = certain();
    set(&mut d, "energy_max", 1000.0);
    set(&mut d, "base_crit_percent", -100.0);
    c.rotation = vec!["sinister_strike".into()];
    c.fight.duration_seconds = 10.0;
    let base = simulate(&d, &c).unwrap();
    c.gear_damage_percent = 2.0;
    let more = simulate(&d, &c).unwrap();
    assert!(base.dps_mean > 0.0);
    close(more.dps_mean, base.dps_mean * 1.02);
    close(
        source(&more, "sinister_strike").damage,
        source(&base, "sinister_strike").damage * 1.02,
    );
}

#[test]
fn combat_example_with_set_bonuses_golden() {
    // Grimstitch's 5-piece (Eviscerate and Death Mark 5 Energy cheaper) and an Undead
    // Slayer 3-piece (+2% damage) on the Combat example, fixed seed.
    let (d, mut c) = geared(COMBAT);
    c.gear_energy_cost.insert("eviscerate".into(), -5.0);
    c.gear_damage_percent = 2.0;
    let r = simulate(&d, &c).unwrap();
    assert!(
        (r.dps_mean - COMBAT_SET_DPS).abs() < 1e-6,
        "dps {}",
        r.dps_mean
    );
}

const COMBAT_SET_DPS: f64 = 318.80303487364944;

#[test]
fn gear_haste_shortens_the_rogue_global_cooldown_hand_calculated() {
    let (mut d, mut c) = certain();
    let a = &mut d.abilities.get_mut("hemorrhage").unwrap().value;
    a.energy_cost = 0.0;
    a.cooldown = 0.0;
    c.rotation = vec!["hemorrhage".into()];
    c.fight.duration_seconds = 9.5;
    // 1 s global cooldown: casts at 0, 1 ... 9 s, ten in all.
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 10.0);
    // 25% haste: 1 / 1.25 = 0.8 s, casts at 0, 0.8 ... 8.8 s, twelve in all (no source says
    // a rogue goes below 1 s; see data/SOURCES.md).
    c.gear_haste_percent = 25.0;
    assert_eq!(simulate(&d, &c).unwrap().sources[1].casts, 12.0);
}
