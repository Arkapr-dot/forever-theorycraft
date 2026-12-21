use forever_engine::{Character, ClassData, derive_stats, simulate, talent_points};
use std::collections::{BTreeMap, BTreeSet};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/druid/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/druid/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn night_elf_level_1_hand_calculated() {
    // Base row: 18 str, 25 agi, 19 sta, 22 int, 22 spi, 33 health, 17 mana.
    let c =
        Character::from_json(r#"{"class":"druid","race":"night_elf","level":1,"weapon_skill":5}"#)
            .unwrap();
    let s = derive_stats(&data(), &c).unwrap();
    // Cat Form: 3 x level + 2 x strength + agility - 20, plus the form's 12.
    close(s.attack_power, 3.0 + 36.0 + 25.0 - 20.0 + 12.0);
    close(s.crit_percent, 25.0 / 20.0);
    close(s.health, 33.0 + 19.0);
    // first 20 intellect give 1 mana each, the other 2 give 15
    close(s.mana, 17.0 + 20.0 + 2.0 * 15.0);
    close(s.miss_percent, 5.0);
    // The cat swings every second for 0.85 to 1.25 x level, whatever weapon it holds.
    close(s.attack_interval, 1.0);
    close(s.weapon.min_damage, 0.85);
    close(s.weapon.max_damage, 1.25);
}

#[test]
fn night_elf_level_60_cat_hand_calculated() {
    // Base row: 62 str, 65 agi, 69 sta, 100 int, 110 spi, 1483 health, 1244 mana.
    let c = example();
    let s = derive_stats(&data(), &c).unwrap();
    // Strength 62 + 100, Heart of the Wild 5 ranks: +10%.
    close(s.strength, 162.0 * 1.1);
    // 3 x 60 + 2 x 178.2 + 195 - 20 + 12 (Cat Form), 120 gear, Predatory Strikes 3 ranks:
    // 1.5 x level: 933.4.
    close(
        s.attack_power,
        180.0 + 356.4 + 195.0 - 20.0 + 12.0 + 120.0 + 90.0,
    );
    close(s.attack_power, 933.4);
    // Agility 195 / 20; gear 4 + Sharpened Claws 6 + Leader of the Pack 3, minus 0.6 x 3
    // for the level gap; everything loses 3.
    close(s.crit_percent, 195.0 / 20.0 + (4.0 + 6.0 + 3.0 - 1.8) - 3.0);
    // Mana comes from intellect 160, plus Heart of the Wild 5 ranks (+10%) = 176: the first
    // 20 give 1 each, then 15 each.
    close(s.intellect, 176.0);
    close(s.mana, 1244.0 + 20.0 + 156.0 * 15.0);
    // +3 target, skill 300: gap 15, miss 5 + 15 x 0.2 = 8, suppression 1; 6 hit counts as 5.
    close(s.hit_cap_percent, 9.0);
    close(s.miss_percent, 3.0);
    // Level 60 cat damage 51 to 75 at 1.0 s; 100 energy, 20 every 2 s.
    close(s.weapon.min_damage, 51.0);
    close(s.weapon.max_damage, 75.0);
    let e = s.energy.as_ref().unwrap();
    close(e.max, 100.0);
    close(e.per_tick, 20.0);
    close(e.tick_seconds, 2.0);
    // the unverified cat sheet is listed
    assert!(s.gaps.iter().any(|g| g.name == "cat_ap_per_strength"));
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/night-elf-druid-60.json")).unwrap()
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

/// A level 60 cat whose attacks always land for a fixed amount: no race, gear, crit,
/// miss, dodge or armor; the cat hits for exactly 60 and every ability costs nothing
/// but the ones a test sets. Attack power 3 x 60 + 2 x 100 + 100 - 20 + 12 = 472.
const AP: f64 = 472.0;

fn certain() -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
    ] {
        set(&mut d, name, 0.0);
    }
    set(&mut d, "agility_per_crit_percent", 1e9);
    set(&mut d, "cat_damage_min_per_level", 1.0);
    set(&mut d, "cat_damage_max_per_level", 1.0);
    for a in d.abilities.values_mut() {
        for r in &mut a.value.ranks {
            if let Some(cd) = r.combo_damage.as_mut() {
                cd.max_one_point = cd.min_one_point;
            }
        }
    }
    let mut c = example();
    c.race = None;
    c.talents.clear();
    c.strength = 100.0;
    c.agility = 100.0;
    c.gear_attack_power = 0.0;
    c.gear_crit_percent = 0.0;
    c.gear_hit_percent = 0.0;
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.energy_tick_phase = Some(2.0); // energy ticks at 2, 4, 6 s
    (d, c)
}

fn source<'a>(
    r: &'a forever_engine::SimResult,
    name: &str,
) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn cat_auto_attack_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation.clear();
    c.fight.duration_seconds = 3.5;
    // Attack power 472 adds 472 / 14 per second of speed; swings at 0, 1, 2 and 3 s.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "melee").damage, 4.0 * (60.0 + AP / 14.0));
}

#[test]
fn shred_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["shred".into()];
    c.fight.duration_seconds = 0.5;
    // 200% of the cat's hit (60 + 472 / 14 x 1.0 s) plus 80 at rank 5.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "shred").damage, 2.0 * (60.0 + AP / 14.0) + 80.0);
    close(source(&r, "shred").casts, 1.0);
}

#[test]
fn claw_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["claw".into()];
    c.fight.duration_seconds = 0.5;
    // 140% of the hit plus 115 at rank 5.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "claw").damage, 1.4 * (60.0 + AP / 14.0) + 115.0);
}

#[test]
fn rake_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["rake".into()];
    c.fight.duration_seconds = 9.5;
    // Rank 4: 76 at once and 126 over 9 s in ticks at 3, 6 and 9 s; the bleed ending at
    // 9 s lets a second Rake hit for 76 (its own ticks come after the fight).
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "rake").casts, 2.0);
    close(source(&r, "rake").damage, 2.0 * 76.0 + 126.0);
    close(source(&r, "rake").ticks, 3.0);
}

#[test]
fn rip_by_combo_points_hand_calculated() {
    // Shreds cost nothing here and build a point a second; Rip waits for n points.
    for (points, total, per_tick_ap) in [
        (1u32, 305.0, 0.01),
        (2, 497.0, 0.02),
        (3, 688.0, 0.03),
        (4, 880.0, 0.04),
        (5, 1071.0, 0.04),
    ] {
        let (mut d, mut c) = certain();
        d.abilities.get_mut("shred").unwrap().value.energy_cost = 0.0;
        c.rotation = vec!["rip".into(), "shred".into()];
        c.min_combo_points.insert("rip".into(), points);
        // Rip at `points` seconds; its six ticks come 2 s apart, the sixth 12 s later,
        // when a second Rip starts that the fight ends 0.5 s after.
        c.fight.duration_seconds = points as f64 + 12.5;
        let r = simulate(&d, &c).unwrap();
        let rip = source(&r, "rip");
        close(rip.casts, 2.0);
        close(rip.ticks, 6.0);
        // 472 attack power x min(0.06 x points, 0.24) / 6 per tick, 12 s in all.
        close(rip.damage, total + 6.0 * per_tick_ap * AP);
    }
}

#[test]
fn ferocious_bite_converts_spare_energy_hand_calculated() {
    let (mut d, mut c) = certain();
    d.abilities.get_mut("shred").unwrap().value.energy_cost = 0.0;
    c.rotation = vec!["ferocious_bite".into(), "shred".into()];
    c.fight.duration_seconds = 11.5;
    // Shreds at 0 to 4 s build five points. Rank 6 at 5 points: 969 plus 0.03 x 472 x 5 attack
    // power. The bite at 5 s costs 35 of the 100 energy, and the 65 left give 3.3 each, which
    // empties the pool. Ticks at 6, 8 and 10 s give 60 energy: the next five points come at
    // 10 s, so the bite at 11 s spends 35 and converts 25.
    let r = simulate(&d, &c).unwrap();
    let bite = source(&r, "ferocious_bite");
    close(bite.casts, 2.0);
    close(
        bite.damage,
        (969.0 + 0.15 * AP + 65.0 * 3.3) + (969.0 + 0.15 * AP + 25.0 * 3.3),
    );
}

#[test]
fn a_bite_with_exactly_its_cost_converts_nothing_hand_calculated() {
    let (mut d, mut c) = certain();
    d.abilities.get_mut("shred").unwrap().value.energy_cost = 0.0;
    set(&mut d, "energy_max", 35.0);
    c.rotation = vec!["ferocious_bite".into(), "shred".into()];
    c.fight.duration_seconds = 5.5;
    // Five points at 5 s with 35 energy, all of it the cost: 969 plus 0.03 x 472 x 5 only.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "ferocious_bite").casts, 1.0);
    close(source(&r, "ferocious_bite").damage, 969.0 + 0.15 * AP);
}

#[test]
fn a_missed_bite_keeps_its_energy_and_points_hand_calculated() {
    let (mut d, mut c) = certain();
    {
        let shred = &mut d.abilities.get_mut("shred").unwrap().value;
        shred.energy_cost = 0.0;
        shred.cannot_miss = true;
    }
    set(&mut d, "base_miss_percent", 100.0);
    c.rotation = vec!["ferocious_bite".into(), "shred".into()];
    c.fight.duration_seconds = 8.5;
    // Points at 4 s; every bite misses, so nothing is emptied and the points stay: bites
    // at 5 s (100 - 35), 6 s (65 + 20 from the tick - 35), 7 s (50 - 35) and 8 s (15 + 20 - 35).
    let r = simulate(&d, &c).unwrap();
    let bite = source(&r, "ferocious_bite");
    close(bite.casts, 4.0);
    close(bite.damage, 0.0);
}

fn rend_bite(rake_seconds: f64) -> f64 {
    let (mut d, mut c) = talented();
    d.abilities.get_mut("shred").unwrap().value.energy_cost = 0.0;
    d.abilities
        .get_mut("rake")
        .unwrap()
        .value
        .dot
        .as_mut()
        .unwrap()
        .duration = rake_seconds;
    c.rotation = vec!["ferocious_bite".into(), "rake".into(), "shred".into()];
    c.rotation_conditions.insert(
        "rake".into(),
        forever_engine::stats::RotationCondition {
            max_combo_points: Some(0),
            ..Default::default()
        },
    );
    c.fight.duration_seconds = 5.5;
    // Rake at 0 s (35 energy), Shreds at 1 to 4 s: five points. The bite at 5 s finds 100
    // energy, spends 35 and converts 65. Attack power 562.
    let r = simulate(&d, &c).unwrap();
    let bite = source(&r, "ferocious_bite");
    close(bite.casts, 1.0);
    bite.damage / (969.0 + 0.03 * 5.0 * (AP + 90.0) + 65.0 * 3.3)
}

#[test]
fn rend_and_tear_applies_to_a_bite_only_while_the_bleed_runs_hand_calculated() {
    // The nine-second bleed is still on the target at 5 s: +15%.
    close(rend_bite(9.0), 1.15);
    // A three-second bleed ended at 3 s.
    close(rend_bite(3.0), 1.0);
}

fn talented() -> (ClassData, Character) {
    let (d, mut c) = certain();
    // Ferocity 5, Savage Fury 2, Shredding Attacks 3, Predatory Strikes 3 and Rend and
    // Tear 5, with the points in the tiers below that they need.
    c.talents = [
        ("ferocity", 5),
        ("feral_swiftness", 2),
        ("feral_instinct", 3),
        ("brutal_impact", 2),
        ("thick_hide", 3),
        ("shredding_attacks", 3),
        ("savage_fury", 2),
        ("feral_charge", 1),
        ("predatory_strikes", 3),
        ("predatory_discipline", 1),
        ("rend_and_tear", 5),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    (d, c)
}

#[test]
fn rend_and_tear_needs_the_characters_own_bleed_hand_calculated() {
    let (d, mut c) = talented();
    // Attack power 472 + 90 (Predatory Strikes: 1.5 x level); Shred costs 60 - 18.
    let hit = 2.0 * (60.0 + (AP + 90.0) / 14.0) + 80.0;
    c.rotation = vec!["shred".into()];
    c.fight.duration_seconds = 0.5;
    let r = simulate(&d, &c).unwrap();
    // Savage Fury 2 ranks: +10%.
    close(source(&r, "shred").damage, hit * 1.1);
    // Rake (cost 40 - 5 from Ferocity) first: its bleed is on the target at 1 s, when the
    // Shred lands, for Rend and Tear's +15% (energy 100 - 35 = 65, Shred needs 42).
    c.rotation = vec!["rake".into(), "shred".into()];
    c.fight.duration_seconds = 1.5;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "shred").damage, hit * 1.1 * 1.15);
    close(source(&r, "shred").casts, 1.0);
}

#[test]
fn crit_damage_of_natural_instinct_hand_calculated() {
    let (d, mut c) = certain();
    c.talents = [
        ("ferocity", 5),
        ("feral_swiftness", 2),
        ("feral_instinct", 3),
        ("brutal_impact", 2),
        ("thick_hide", 3),
        ("shredding_attacks", 3),
        ("savage_fury", 2),
        ("feral_charge", 1),
        ("predatory_strikes", 3),
        ("predatory_discipline", 1),
        ("sharpened_claws", 2),
        ("natural_instinct", 2),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let t = forever_engine::talents::talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    // 2x with +20% of the bonus is 2.2x on abilities, nothing on white hits.
    close(t.crit_damage_percent("shred"), 20.0);
    close(t.crit_damage_percent("melee"), 0.0);
    close(t.crit_percent, 6.0);
}

#[test]
fn blood_frenzy_adds_a_combo_point_on_a_crit_hand_calculated() {
    let (d, mut c) = certain();
    let t = |c: &Character| {
        forever_engine::talents::talent_bonuses(&d, c, &mut Default::default()).unwrap()
    };
    c.talents = [
        ("ferocity", 5),
        ("feral_swiftness", 2),
        ("feral_instinct", 3),
        ("brutal_impact", 2),
        ("thick_hide", 3),
        ("sharpened_claws", 2),
        ("blood_frenzy", 2),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    // The talent needs Sharpened Claws; at 2 ranks it is certain for Claw, Shred and Rake only.
    close(t(&c).combo_on_crit_percent("claw"), 100.0);
    close(t(&c).combo_on_crit_percent("shred"), 100.0);
    close(t(&c).combo_on_crit_percent("rake"), 100.0);
    close(t(&c).combo_on_crit_percent("ferocious_bite"), 0.0);
}

#[test]
fn leader_of_the_pack_is_not_counted_twice() {
    let db =
        forever_engine::buffs::BuffDb::from_json(include_str!("../../../data/buffs.json")).unwrap();
    let mut c = example();
    c.buffs = vec!["leader_of_the_pack".into()];
    let (out, summary) = forever_engine::buffs::apply_buffs(&data(), &c, &db).unwrap();
    close(out.gear_crit_percent, c.gear_crit_percent);
    assert!(summary.applied.is_empty());
    // Without the talent the raid buff counts.
    c.talents.remove("leader_of_the_pack");
    let (out, _) = forever_engine::buffs::apply_buffs(&data(), &c, &db).unwrap();
    close(out.gear_crit_percent, c.gear_crit_percent + 3.0);
}

#[test]
fn druid_golden() {
    let a = simulate(&data(), &example()).unwrap();
    let b = simulate(&data(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 223.27470626334735;

#[test]
fn example_build_is_a_legal_51_point_build() {
    let c = example();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    derive_stats(&data(), &c).unwrap();
}

#[test]
fn talent_tree_is_valid() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 52);
    let ids: BTreeMap<_, _> = tree.talents.iter().map(|t| (t.id.as_str(), t)).collect();
    assert_eq!(ids.len(), 52, "ids are unique");
    let trees: BTreeSet<_> = tree.talents.iter().map(|t| t.tree.as_str()).collect();
    assert_eq!(
        trees,
        BTreeSet::from(["Balance", "Feral Combat", "Restoration"])
    );
    let mut places = BTreeSet::new();
    for t in &tree.talents {
        assert!(t.tier <= 6 && t.col <= 3, "{} is off the grid", t.name);
        assert!(
            places.insert((&t.tree, t.tier, t.col)),
            "{} overlaps",
            t.name
        );
        assert!(t.max_rank >= 1);
        assert_eq!(t.rank_texts.len() as u32, t.max_rank, "{}", t.name);
        if let Some(r) = &t.requires {
            let p = ids
                .get(r.as_str())
                .unwrap_or_else(|| panic!("{} needs {r}", t.name));
            assert_eq!(p.tree, t.tree);
            assert!(
                p.tier < t.tier,
                "{} needs a talent in a higher tier",
                t.name
            );
        }
    }
    let mut used = Default::default();
    assert_eq!(talent_points(&d, 60, &mut used).unwrap(), 51);
}

#[test]
fn spellbook_ranks_have_unique_spell_ids() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/druid/spellbook.json")).unwrap();
    let ids: BTreeSet<_> = v["spells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["spell_id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids.len(), v["spells"].as_array().unwrap().len());
}

fn bear_example() -> Character {
    Character::from_json(include_str!(
        "../../../examples/night-elf-druid-bear-60.json"
    ))
    .unwrap()
}

#[test]
fn dire_bear_sheet_hand_calculated() {
    let s = derive_stats(&data(), &bear_example()).unwrap();
    // Strength 162 (Heart of the Wild does not raise it in a bear). 3 x 60 + 2 x 162 - 20,
    // Dire Bear Form 180, 120 gear, Predatory Strikes 3 ranks: 1.5 x level.
    close(s.strength, 162.0);
    close(s.attack_power, 180.0 + 324.0 - 20.0 + 180.0 + 120.0 + 90.0);
    // No energy; the bear swings every 2.5 s for 0.85 to 1.25 x level x 2.5.
    assert!(s.energy.is_none());
    close(s.attack_interval, 2.5);
    close(s.weapon.min_damage, 127.5);
    close(s.weapon.max_damage, 187.5);
    assert!(s.gaps.iter().any(|g| g.name == "bear_ap_per_strength"));
}

#[test]
fn unknown_form_is_an_error() {
    let mut c = bear_example();
    c.form = Some("moonkin".into());
    assert!(derive_stats(&data(), &c).is_err());
}

/// A level 60 bear whose attacks always land for exactly 150 (60 x 2.5 s); attack power
/// 3 x 60 + 2 x 100 - 20 + 180 = 540, so a swing deals 150 + 540 / 14 x 2.5.
fn certain_bear() -> (ClassData, Character) {
    let (d, mut c) = certain();
    c.form = Some("bear".into());
    c.rotation = vec!["maul".into()];
    c.rotation_conditions.clear();
    c.fight.duration_seconds = 5.5;
    (d, c)
}

#[test]
fn bear_maul_hand_calculated() {
    let (d, c) = certain_bear();
    let swing = 150.0 + 540.0 / 14.0 * 2.5;
    // Swings at 0, 2.5 and 5 s. Each gives damage x 7.5 / 230.6015 rage (level 60:
    // 0.0091107836 x 3600 + 3.225598133 x 60 + 4.2652911), 8.01 for the first. The two
    // swings before 5 s bring 16.03 rage, enough for Maul (15), which takes the
    // 5 s swing: the swing's damage plus 128, rolled on the special-attack table.
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "maul").casts, 1.0);
    close(source(&r, "maul").damage, swing + 128.0);
    close(source(&r, "melee").damage, 2.0 * swing);
}

#[test]
fn bear_without_rage_does_not_maul_and_cat_has_none() {
    let (d, mut c) = certain_bear();
    // One swing at 0 s gives 8 rage: not enough for Maul.
    c.fight.duration_seconds = 1.0;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "maul").casts, 0.0);
    // A cat with the same rotation never has rage: Maul never fires.
    let (d, mut c) = certain();
    c.rotation = vec!["maul".into()];
    c.fight.duration_seconds = 6.0;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "maul").casts, 0.0);
}

#[test]
fn bear_swipe_hand_calculated() {
    let (d, mut c) = certain_bear();
    // Rage is worth waiting for: Swipe (20 rage) waits for 20; the first swing at 0 s
    // gives 8.01 and the second at 2.5 s 16.03, the third at 5 s 24.04: Swipe at 5 s
    // (after that swing) deals its flat 83 at rank 5.
    c.rotation = vec!["swipe".into()];
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "swipe").casts, 1.0);
    close(source(&r, "swipe").damage, 83.0);
}

#[test]
fn bear_maul_on_an_add_counts_as_add_damage() {
    // As in the Maul test (swings at 0, 2.5 and 5 s, Maul on the third), but the boss
    // cannot be hit from 4 s on and an add stands then: the first two swings hit the
    // boss, the Maul swing the add.
    let (d, mut c) = certain_bear();
    let mut away = forever_engine::UptimeWindow::new(5.5, forever_engine::Access::None);
    away.add = Some(forever_engine::AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![
        forever_engine::UptimeWindow::new(4.0, forever_engine::Access::All),
        away,
    ];
    let swing = 150.0 + 540.0 / 14.0 * 2.5;
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "maul").add_damage, swing + 128.0);
    close(source(&r, "melee").add_damage, 0.0);
    close(source(&r, "melee").damage, 2.0 * swing);
}

/// Rage per point of damage at level 60: 7.5 / (0.0091107836 x 3600 + 3.225598133 x 60 + 4.2652911).
const RAGE_PER_DAMAGE: f64 = 7.5 / 230.600_000_04;

/// A bear whose swings always crit (base crit 100) and whose Swipe costs `cost` rage;
/// rotation Swipe only, so the casts show whether the rage reached the cost.
fn crit_bear(cost: f64, crit: bool, talents: &[(&str, u32)]) -> (ClassData, Character) {
    let (mut d, mut c) = certain_bear();
    set(&mut d, "base_crit_percent", if crit { 100.0 } else { 0.0 });
    d.abilities.get_mut("swipe").unwrap().value.rage_cost = cost;
    c.rotation = vec!["swipe".into()];
    c.fight.duration_seconds = 0.5;
    c.talents = talents.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    (d, c)
}

fn swipe_casts(d: &ClassData, c: &Character) -> f64 {
    source(&simulate(d, c).unwrap(), "swipe").casts
}

#[test]
fn bear_crit_gives_twice_the_rage_hand_calculated() {
    // Swing 150 + 540 / 14 x 2.5 = 246.43 gives 8.015 rage; a crit (492.86) gives
    // 492.86 x 7.5 / 230.6 = 16.03 doubled by the bear's +100% crit rage: 32.06.
    let swing = 150.0 + 540.0 / 14.0 * 2.5;
    assert!((swing * RAGE_PER_DAMAGE - 8.0148).abs() < 1e-3);
    let (d, c) = crit_bear(8.0, false, &[]);
    close(swipe_casts(&d, &c), 1.0);
    let (d, c) = crit_bear(8.02, false, &[]);
    close(swipe_casts(&d, &c), 0.0);
    let crit_rage = 2.0 * 2.0 * swing * RAGE_PER_DAMAGE;
    assert!((crit_rage - 32.0592).abs() < 1e-3, "{crit_rage}");
    let (d, c) = crit_bear(crit_rage - 1e-6, true, &[]);
    close(swipe_casts(&d, &c), 1.0);
    let (d, c) = crit_bear(crit_rage + 1e-6, true, &[]);
    close(swipe_casts(&d, &c), 0.0);
}

#[test]
fn blood_frenzy_gives_five_rage_on_a_bear_crit_hand_calculated() {
    let talents = [
        ("ferocity", 5),
        ("feral_swiftness", 2),
        ("feral_instinct", 3),
        ("brutal_impact", 2),
        ("thick_hide", 3),
        ("sharpened_claws", 2),
        ("blood_frenzy", 2),
    ];
    // Rank 2 is certain: 5 more rage on the crit, 37.0592 in all. Ferocity 5 makes Swipe
    // 5 cheaper, so its listed cost is 5 above what the pool must reach.
    let crit_rage = 2.0 * 2.0 * (150.0 + 540.0 / 14.0 * 2.5) * RAGE_PER_DAMAGE + 5.0;
    let (d, c) = crit_bear(crit_rage + 5.0 - 1e-6, true, &talents);
    close(swipe_casts(&d, &c), 1.0);
    let (d, c) = crit_bear(crit_rage + 5.0 + 1e-6, true, &talents);
    close(swipe_casts(&d, &c), 0.0);
}

#[test]
fn ferocity_makes_maul_and_swipe_cheaper_in_rage_hand_calculated() {
    // Two swings by 2.5 s give 16.03 rage at 2.5 s, one non-crit 8.015 at 0 s. Swipe at 20
    // waits for the third swing; with Ferocity 5 (15 rage) it is ready after the second.
    let (d, mut c) = crit_bear(20.0, false, &[]);
    c.fight.duration_seconds = 3.0;
    close(swipe_casts(&d, &c), 0.0);
    c.talents.insert("ferocity".into(), 5);
    close(swipe_casts(&d, &c), 1.0);
    // Maul 15 becomes 10: one swing's 8.015 is not enough, two are.
    let (d, mut c) = certain_bear();
    c.talents.insert("ferocity".into(), 5);
    let t = forever_engine::talents::talent_bonuses(&d, &c, &mut Default::default()).unwrap();
    close(t.rage_cost("maul"), -5.0);
    close(t.rage_cost("swipe"), -5.0);
    close(t.rage_cost("shred"), 0.0);
    close(t.energy_cost("claw"), -5.0);
}

#[test]
fn bear_swipe_waits_for_the_one_and_a_half_second_gcd_hand_calculated() {
    // Crits give 32.06 rage at 0 s; Swipe costs 5, so only the 1.5 s global cooldown spaces
    // the casts: 1 cast in 1.2 s (a 1.0 s GCD would give 2), 2 casts in 1.6 s.
    let (d, mut c) = crit_bear(5.0, true, &[]);
    c.fight.duration_seconds = 1.2;
    close(swipe_casts(&d, &c), 1.0);
    c.fight.duration_seconds = 1.6;
    close(swipe_casts(&d, &c), 2.0);
}

#[test]
fn savage_fury_feral_instinct_and_natural_instinct_raise_swipe_hand_calculated() {
    let talents = [
        ("ferocity", 5),
        ("feral_swiftness", 2),
        ("feral_instinct", 3),
        ("brutal_impact", 2),
        ("thick_hide", 3),
        ("shredding_attacks", 3),
        ("savage_fury", 2),
        ("feral_charge", 1),
        ("predatory_strikes", 3),
        ("predatory_discipline", 1),
        ("sharpened_claws", 2),
        ("natural_instinct", 2),
    ];
    // Swipe rank 5: 83, +10% Savage Fury and +30% Feral Instinct (both on the base).
    let (d, c) = crit_bear(0.0, false, &talents);
    close(
        source(&simulate(&d, &c).unwrap(), "swipe").damage,
        83.0 * 1.1 * 1.3,
    );
    // A crit deals 2.2x with Natural Instinct 2.
    let (d, c) = crit_bear(0.0, true, &talents);
    close(
        source(&simulate(&d, &c).unwrap(), "swipe").damage,
        83.0 * 1.1 * 1.3 * 2.2,
    );
}

#[test]
fn enrage_gives_thirty_rage_once_a_minute_hand_calculated() {
    // 10 rage now and 20 over 10 s count at once: 30. Swipe (20) is castable at 0 s
    // although one swing gives 8.
    let (d, mut c) = crit_bear(20.0, false, &[]);
    c.rotation = vec!["enrage".into(), "swipe".into()];
    let r = simulate(&d, &c).unwrap();
    close(source(&r, "enrage").casts, 1.0);
    close(source(&r, "swipe").casts, 1.0);
    // Its cooldown is 60 s: casts at 0 and 60 s.
    c.rotation = vec!["enrage".into()];
    c.fight.duration_seconds = 61.0;
    close(source(&simulate(&d, &c).unwrap(), "enrage").casts, 2.0);
}

#[test]
fn druid_bear_golden() {
    let a = simulate(&data(), &bear_example()).unwrap();
    let b = simulate(&data(), &bear_example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!(
        (a.dps_mean - GOLDEN_BEAR_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

const GOLDEN_BEAR_DPS: f64 = 115.50314221544986;

/// Talents of a feral build that reaches the 30 points Primal Bite and Shifting Power need.
fn feral_build() -> Vec<(&'static str, u32)> {
    vec![
        ("ferocity", 5),
        ("feral_swiftness", 2),
        ("feral_instinct", 3),
        ("brutal_impact", 2),
        ("thick_hide", 3),
        ("shredding_attacks", 3),
        ("savage_fury", 2),
        ("feral_charge", 1),
        ("sharpened_claws", 2),
        ("blood_frenzy", 2),
        ("natural_instinct", 2),
        ("predatory_discipline", 1),
        ("lacerate", 1),
        ("leader_of_the_pack", 1),
        ("primal_bite", 1),
        ("shifting_power", 1),
    ]
}

fn with_talents(c: &mut Character, talents: &[(&str, u32)]) {
    for (k, v) in talents {
        c.talents.insert(k.to_string(), *v);
    }
}

#[test]
fn naturalist_raises_all_damage_by_ten_percent_hand_calculated() {
    let shred = |naturalist: bool| {
        let (d, mut c) = certain();
        c.rotation = vec!["shred".into()];
        c.fight.duration_seconds = 0.5;
        if naturalist {
            with_talents(&mut c, &[("nature_s_focus", 5), ("naturalist", 5)]);
        }
        source(&simulate(&d, &c).unwrap(), "shred").damage
    };
    let base = 2.0 * (60.0 + AP / 14.0) + 80.0;
    close(shred(false), base);
    // Rank 5: +10% on everything the druid deals.
    close(shred(true), base * 1.1);
}

#[test]
fn natures_majesty_adds_four_crit_hand_calculated() {
    let (d, mut c) = certain();
    let before = derive_stats(&d, &c).unwrap().crit_percent;
    with_talents(&mut c, &[("starlight_wrath", 5), ("nature_s_majesty", 2)]);
    let after = derive_stats(&d, &c).unwrap().crit_percent;
    close(after - before, 4.0);
}

#[test]
fn predatory_discipline_keeps_the_spare_energy_hand_calculated() {
    let bites = |keep: bool| {
        let (d, mut c) = certain();
        let mut d = d;
        d.abilities.get_mut("shred").unwrap().value.energy_cost = 0.0;
        c.rotation = vec!["ferocious_bite".into(), "shred".into()];
        c.fight.duration_seconds = 11.5;
        let mut build = feral_build();
        build.retain(|(k, _)| {
            !["predatory_discipline", "shifting_power", "primal_bite"].contains(k)
        });
        if keep {
            build.push(("predatory_discipline", 1));
        }
        with_talents(&mut c, &build);
        source(&simulate(&d, &c).unwrap(), "ferocious_bite").damage
    };
    // Bites at 5 s and 11 s, 969 plus 0.15 x 472 each (the attack power talents of the
    // build are not in it). The first bite spends 35 of 100 and converts 65 either way.
    // Without the talent the pool is empty: ticks at 6, 8 and 10 s leave 60, the bite at
    // 11 s converts 25. Kept, 65 + 60 is capped at 100: it converts 65.
    let flat = 2.0 * (969.0 + 0.15 * AP);
    close(bites(false), flat + (65.0 + 25.0) * 3.3);
    close(bites(true), flat + (65.0 + 65.0) * 3.3);
}

#[test]
fn furor_gives_rage_before_the_pull_hand_calculated() {
    // Swipe costs 15; one swing at 0 s gives 8.015. Furor 5 (certain) adds 10 at the shift.
    let casts = |furor: bool| {
        let talents: Vec<(&str, u32)> = if furor {
            vec![("calc_druid_restoration_furor", 5)]
        } else {
            vec![]
        };
        let (d, c) = crit_bear(15.0, false, &talents);
        swipe_casts(&d, &c)
    };
    close(casts(false), 0.0);
    close(casts(true), 1.0);
}

fn lacerate_bear(duration: f64, cooldown: f64, tick: f64) -> forever_engine::SimResult {
    let (mut d, mut c) = certain_bear();
    {
        let l = &mut d.abilities.get_mut("lacerate").unwrap().value;
        l.rage_cost = 0.0;
        l.cooldown = cooldown;
        l.dot.as_mut().unwrap().tick_interval = tick;
    }
    set(&mut d, "bear_gcd_seconds", 0.5);
    // Lacerate needs Savage Fury 2 and 15 points below it.
    with_talents(
        &mut c,
        &[
            ("ferocity", 5),
            ("feral_swiftness", 2),
            ("feral_instinct", 3),
            ("brutal_impact", 2),
            ("thick_hide", 3),
            ("shredding_attacks", 3),
            ("savage_fury", 2),
            ("lacerate", 1),
        ],
    );
    c.rotation = vec!["lacerate".into()];
    c.fight.duration_seconds = duration;
    simulate(&d, &c).unwrap()
}

#[test]
fn lacerate_stacks_hand_calculated() {
    // A bear swing: 150 + 540 / 14 x 2.5; the bleed is 75 over 15 s. With 1 s ticks that
    // is 5 per tick per stack. Casts at 0 s and 2.5 s (cooldown): ticks at 1 s and 2 s
    // with one stack, at 3.5 s and 4.5 s with two. The first cast hits for 0 (no stack on
    // the target), the second for 20% of a swing once.
    let hit = 150.0 + 540.0 / 14.0 * 2.5;
    let r = lacerate_bear(4.9, 2.5, 1.0);
    let l = source(&r, "lacerate");
    close(l.casts, 2.0);
    close(l.ticks, 4.0);
    close(l.damage, 0.2 * hit + 5.0 + 5.0 + 10.0 + 10.0);
    // A third cast at 5 s (3 stacks next) hits for 40% of a swing; its first tick is after 5.4 s.
    let r = lacerate_bear(5.4, 2.5, 1.0);
    close(source(&r, "lacerate").damage, (0.2 + 0.4) * hit + 30.0);
}

#[test]
fn primal_bite_hand_calculated() {
    // 100% of a bear swing plus 77 at rank 3, once; Leader of the Pack needs 20 points.
    let (mut d, mut c) = certain_bear();
    d.abilities.get_mut("primal_bite").unwrap().value.rage_cost = 0.0;
    with_talents(&mut c, &feral_build());
    c.rotation = vec!["primal_bite".into()];
    c.fight.duration_seconds = 0.5;
    // Predatory Strikes is not in the build: attack power stays 540 (Ferocity only lowers cost).
    let r = simulate(&d, &c).unwrap();
    let bite = source(&r, "primal_bite");
    close(bite.casts, 1.0);
    // Savage Fury does not cover it.
    close(bite.damage, 150.0 + 540.0 / 14.0 * 2.5 + 77.0);
}

#[test]
fn shifting_power_gives_energy_for_mana_hand_calculated() {
    // Shred costs 80 here: after the first at 0 s, 20 energy are left. Shifting Power at
    // 1 s adds 40, the tick at 2 s 20 more: a second Shred at 2 s. Without it the energy is
    // 40 at 2 s and the second Shred never comes in the fight.
    let run = |extra: &[(&str, u32)], cooldown: f64, seconds: f64| {
        let (mut d, mut c) = certain();
        d.abilities.get_mut("shred").unwrap().value.energy_cost = 80.0;
        d.abilities
            .get_mut("shifting_power")
            .unwrap()
            .value
            .cooldown = cooldown;
        set(&mut d, "spirit_regen_base", 0.0);
        set(&mut d, "spirit_regen_per_spirit", 0.0);
        with_talents(&mut c, &feral_build());
        with_talents(&mut c, extra);
        c.mana = 1000.0;
        c.rotation = vec!["shred".into(), "shifting_power".into()];
        c.fight.duration_seconds = seconds;
        let r = simulate(&d, &c).unwrap();
        (
            source(&r, "shred").casts,
            source(&r, "shifting_power").casts,
        )
    };
    let (shreds, casts) = run(&[], 8.0, 2.5);
    close(casts, 1.0);
    close(shreds, 2.0);
    // The cost is 55% of base mana: 550 of 1000. With a short cooldown a second cast at
    // 3 s needs 550 but 450 are left (no regeneration here): still one cast.
    close(run(&[], 0.5, 3.5).1, 1.0);
    // Natural Shapeshifter 3 takes 30% off: 385, so 615 are left for a second cast.
    close(
        run(
            &[("nature_s_focus", 5), ("natural_shapeshifter", 3)],
            0.5,
            3.5,
        )
        .1,
        2.0,
    );
}

/// A bear on the real data (rage costs, cooldowns and ticks as listed) with Furor 5, which
/// gives 10 rage before the pull; the first swing at 0 s adds 8.015 (no crit): 18.015.
fn real_bear(
    talents: &[(&str, u32)],
    rotation: &[&str],
    seconds: f64,
) -> forever_engine::SimResult {
    let (d, mut c) = certain_bear();
    with_talents(&mut c, talents);
    with_talents(&mut c, &[("calc_druid_restoration_furor", 5)]);
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    c.fight.duration_seconds = seconds;
    simulate(&d, &c).unwrap()
}

#[test]
fn primal_bite_costs_twenty_rage_less_ferocity_hand_calculated() {
    // 20 rage, 15 with Ferocity 5: 18.015 rage pay only the second.
    let plain: Vec<_> = feral_build()
        .into_iter()
        .filter(|(k, _)| *k != "ferocity")
        .collect();
    close(
        source(&real_bear(&plain, &["primal_bite"], 0.5), "primal_bite").casts,
        0.0,
    );
    let r = real_bear(&feral_build(), &["primal_bite"], 0.5);
    close(source(&r, "primal_bite").casts, 1.0);
    // The cooldown is 6 s: with Enrage's 30 rage a second bite comes at 6 s, not before.
    let r = real_bear(&feral_build(), &["enrage", "primal_bite"], 5.9);
    close(source(&r, "primal_bite").casts, 1.0);
    let r = real_bear(&feral_build(), &["enrage", "primal_bite"], 6.5);
    close(source(&r, "primal_bite").casts, 2.0);
}

#[test]
fn lacerate_costs_fifteen_rage_less_shredding_attacks_hand_calculated() {
    let hit = 150.0 + 540.0 / 14.0 * 2.5;
    // Without Shredding Attacks it costs 15: 18.015 rage pay one cast at 0 s (3.015 left),
    // the swing at 2.5 s brings 11.03, short of 15. Its bleed ticks every 3 s: 75 / 5 = 15
    // at 3 s with one stack.
    let plain: Vec<_> = feral_build()
        .into_iter()
        .filter(|(k, _)| *k != "shredding_attacks")
        .collect();
    let r = real_bear(&plain, &["lacerate"], 3.05);
    close(source(&r, "lacerate").casts, 1.0);
    close(source(&r, "lacerate").ticks, 1.0);
    close(source(&r, "lacerate").damage, 15.0);
    // Shredding Attacks 3 lowers it to 12: the swing at 2.5 s pays a second cast, which hits
    // for 20% of a swing on its one stack and renews the bleed, whose tick is then at 5.5 s.
    let r = real_bear(&feral_build(), &["lacerate"], 3.05);
    close(source(&r, "lacerate").casts, 2.0);
    close(source(&r, "lacerate").ticks, 0.0);
    close(source(&r, "lacerate").damage, 0.2 * hit);
}

#[test]
fn shifting_power_costs_a_share_of_the_races_base_mana_hand_calculated() {
    // Night elf level 60: 1244 base mana, intellect 100: 20 + 80 x 15 more: 2464. The
    // cost is 55% of 1244 = 684.2, not of the pool: three casts fit (2052.6), a fourth not.
    let (mut d, mut c) = certain();
    set(&mut d, "spirit_regen_base", 0.0);
    set(&mut d, "spirit_regen_per_spirit", 0.0);
    d.abilities
        .get_mut("shifting_power")
        .unwrap()
        .value
        .cooldown = 0.5;
    c.race = Some("night_elf".into());
    c.strength = 0.0;
    c.agility = 0.0;
    c.intellect = 0.0;
    c.spirit = 0.0;
    with_talents(&mut c, &feral_build());
    c.rotation = vec!["shifting_power".into()];
    c.fight.duration_seconds = 6.0;
    let s = derive_stats(&d, &c).unwrap();
    close(s.mana, 2464.0);
    close(
        source(&simulate(&d, &c).unwrap(), "shifting_power").casts,
        3.0,
    );
}

#[test]
fn heart_of_the_wild_strength_is_for_the_cat_only() {
    let (d, mut c) = certain();
    c.strength = 100.0;
    with_talents(&mut c, &[("calc_druid_feral_combat_heart_of_the_wild", 5)]);
    close(derive_stats(&d, &c).unwrap().strength, 110.0);
    c.form = Some("bear".into());
    close(derive_stats(&d, &c).unwrap().strength, 100.0);
}

/// A cat cannot cast Starfire or Moonfire: the rotation skips them, and the rotation search
/// does not add them.
#[test]
fn a_cat_does_not_cast_balance_spells() {
    let d = data();
    let mut c = example();
    c.fight.iterations = 50;
    let plain = simulate(&d, &c).unwrap();
    c.rotation.insert(0, "starfire".into());
    c.rotation.insert(1, "moonfire".into());
    let with = simulate(&d, &c).unwrap();
    assert_eq!(plain.total_dps_mean, with.total_dps_mean);
    c.rotation = example().rotation;
    let found = forever_engine::optimize_rotation(&d, &c).unwrap();
    for spell in ["starfire", "moonfire", "wrath", "insect_swarm"] {
        assert!(!found.rotation.contains(&spell.to_string()), "{spell}");
    }
}
