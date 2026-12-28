use forever_engine::{Character, ClassData, derive_stats};
use std::collections::BTreeSet;

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/warlock/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/warlock/talents.json"))
        .unwrap()
}

fn human(level: u32, diff: u32) -> Character {
    let text = format!(
        r#"{{"class":"warlock","race":"human","level":{level},"target_level_diff":{diff}}}"#
    );
    Character::from_json(&text).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

/// Human warlock level 60 against a level 63 target, by hand from the data:
/// base row [45, 50, 65, 110, 120, 1414, 1373], spirit +10% (Human Spirit).
#[test]
fn level_60_human_stats() {
    let s = derive_stats(&data(), &human(60, 3)).unwrap();
    close(s.strength, 45.0);
    close(s.intellect, 110.0);
    close(s.spirit, 132.0);
    // 1414 + 20 + (65 - 20) * 10
    close(s.health, 1884.0);
    // 1373 + 20 + (110 - 20) * 15
    close(s.mana, 2743.0);
    // strength - 10
    close(s.attack_power, 35.0);
    // 110 / 60.6 + 1% Ruthless
    close(s.crit_percent, 110.0 / 60.6 + 1.0);
    // 4 + 2 * 1 + 1 * 11; no 1% floor in Forever
    close(s.miss_percent, 17.0);
    close(s.hit_cap_percent, 17.0);
    close(s.attack_interval, 1.5);
}

/// Level 1 against a same-level target: row [20, 20, 21, 22, 22, 23, 59].
#[test]
fn level_1_human_stats() {
    let s = derive_stats(&data(), &human(1, 0)).unwrap();
    close(s.stamina, 21.0);
    // 23 + 20 + (21 - 20) * 10
    close(s.health, 53.0);
    // 59 + 20 + (22 - 20) * 15
    close(s.mana, 109.0);
    close(s.spirit, 22.0 * 1.1);
    close(s.attack_power, 10.0);
    close(s.crit_percent, 22.0 / 60.6 + 1.0);
    close(s.miss_percent, 4.0);
}

#[test]
fn hit_reduces_miss_down_to_zero() {
    let mut c = human(60, 3);
    c.gear_hit_percent = 10.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 7.0);
    c.gear_hit_percent = 30.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 0.0);
}

#[test]
fn every_playable_race_has_sixty_levels() {
    let d = data();
    let races: Vec<_> = d.races.keys().cloned().collect();
    assert_eq!(races, ["gnome", "human", "orc", "troll", "undead"]);
    assert!(d.races.values().all(|r| r.levels.len() == 60));
}

#[test]
fn talent_tree_is_valid() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 52);
    let ids: BTreeSet<_> = tree.talents.iter().map(|t| &t.id).collect();
    assert_eq!(ids.len(), tree.talents.len(), "duplicate ids");
    let trees: BTreeSet<_> = tree.talents.iter().map(|t| t.tree.as_str()).collect();
    assert_eq!(
        trees,
        BTreeSet::from(["Affliction", "Demonology", "Destruction"])
    );
    let mut cells = BTreeSet::new();
    for t in &tree.talents {
        assert!(t.tier <= 6 && t.col <= 3, "{} is off the grid", t.id);
        assert!(
            cells.insert((&t.tree, t.tier, t.col)),
            "{} shares a cell",
            t.id
        );
        assert!(
            t.max_rank >= 1 && t.rank_texts.len() as u32 == t.max_rank,
            "{}",
            t.id
        );
        if let Some(req) = &t.requires {
            let r = tree
                .talents
                .iter()
                .find(|x| &x.id == req)
                .expect("prerequisite exists");
            assert_eq!(r.tree, t.tree);
            assert!(r.tier < t.tier, "{} needs {req} from a lower tier", t.id);
        }
    }
}

#[test]
fn talent_build_is_checked() {
    let mut c = human(60, 3);
    c.talents.insert("improved_shadow_bolt".into(), 5);
    c.talents.insert("ruin".into(), 5);
    assert!(
        derive_stats(&data(), &c).is_err(),
        "ruin needs 10 points above it"
    );
    c.talents.remove("ruin");
    assert!(derive_stats(&data(), &c).is_ok());
}

// ---- Spells: hand-calculated cases ----

use forever_engine::{SimResult, simulate};

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

/// A raceless level 60 warlock against a level 60 target: no miss, no crit, no
/// regeneration, a mana pool that never runs dry, and 1000 spell damage. Every number
/// below is the rank 10 / rank 7 value of the spell times its coefficient.
fn certain(rotation: &[&str], seconds: f64) -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "spell_miss_base_percent",
        "spell_miss_floor_percent",
        "spirit_regen_base",
        "spirit_regen_per_spirit",
    ] {
        set(&mut d, name, 0.0);
    }
    // A spell deals the middle of its listed range: the tests below are by hand.
    for a in d.abilities.values_mut() {
        let a = &mut a.value;
        let mid = (a.min_damage + a.max_damage) / 2.0;
        a.min_damage = mid;
        a.max_damage = mid;
        for r in a.ranks.iter_mut() {
            if let (Some(lo), Some(hi)) = (r.min_damage, r.max_damage) {
                r.min_damage = Some((lo + hi) / 2.0);
                r.max_damage = Some((lo + hi) / 2.0);
            }
        }
    }
    let mut c = Character::from_json(r#"{"class": "warlock", "level": 60}"#).unwrap();
    c.target_level_diff = 0;
    c.mana = 100_000.0;
    c.gear_spell_power = 1000.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = seconds;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    (d, c)
}

fn damage(r: &SimResult, source: &str) -> f64 {
    r.sources.iter().find(|s| s.name == source).unwrap().damage
}

fn row<'a>(r: &'a SimResult, source: &str) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == source).unwrap()
}

fn talents(c: &mut Character, list: &[(&str, u32)]) {
    for (k, v) in list {
        c.talents.insert(k.to_string(), *v);
    }
}

#[test]
fn shadow_bolt_adds_its_share_of_spell_damage() {
    let (d, c) = certain(&["shadow_bolt"], 20.0);
    let r = simulate(&d, &c).unwrap();
    // Rank 10: (253 + 283) / 2 = 268, plus 85.7% of 1000. A 3 s cast finishes at 3, 6, ... 18 s.
    close(damage(&r, "shadow_bolt"), 6.0 * (268.0 + 857.0));
    // The wand never fires.
    close(row(&r, "wand").casts, 0.0);
}

#[test]
fn corruption_ticks_carry_spell_damage_read_when_applied() {
    let (d, c) = certain(&["corruption"], 19.0);
    let r = simulate(&d, &c).unwrap();
    // Cast at 2 s, ticks every 3 s: 5, 8, 11, 14, 17. The site's 20% is per tick (the
    // shared reading): six ticks make 120% of spell power, so each is (438 + 1200) / 6.
    close(row(&r, "corruption").ticks, 5.0);
    close(damage(&r, "corruption"), 5.0 * (438.0 + 1200.0) / 6.0);
}

#[test]
fn immolate_deals_its_direct_part_then_its_damage_over_time() {
    let (d, c) = certain(&["immolate"], 18.0);
    let r = simulate(&d, &c).unwrap();
    // Hit at 2 s: 158 + 13% of 1000 = 288. Ticks at 5, 8, 11, 14, 17: five ticks of 13% make
    // 65% of spell power (19 Dec 2026 report): (275 + 650) / 5 = 185.
    close(row(&r, "immolate").ticks, 5.0);
    close(damage(&r, "immolate"), 288.0 + 5.0 * 185.0);
}

#[test]
fn bane_of_agony_is_instant_and_ticks_every_two_seconds() {
    let (d, c) = certain(&["bane_of_agony"], 25.0);
    let r = simulate(&d, &c).unwrap();
    // Ticks at 2, 4, ... 24 s: 12 equal ticks of (552 + 12 x 13.3% of 1000) / 12.
    close(row(&r, "bane_of_agony").ticks, 12.0);
    close(damage(&r, "bane_of_agony"), 552.0 + 1596.0);
}

#[test]
fn ruin_raises_the_spell_crit_bonus() {
    let (d, mut c) = certain(&["shadow_bolt"], 19.0);
    c.gear_crit_percent = 100.0;
    // Bane 5 (bolts land every 2.5 s: 7 in 19 s), Molten Skin 5 to open tier 2, then Ruin 5:
    // crit 1.5 + 5 x 20% of the 0.5 bonus = 2.0.
    talents(&mut c, &[("bane", 5), ("molten_skin", 5), ("ruin", 5)]);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "shadow_bolt").crits, 7.0);
    close(damage(&r, "shadow_bolt"), 7.0 * (268.0 + 857.0) * 2.0);
    // Without talents a crit is 150%, and bolts land every 3 s: 6 in 19 s.
    c.talents.clear();
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "shadow_bolt"), 6.0 * (268.0 + 857.0) * 1.5);
}

#[test]
fn improved_shadow_bolt_boosts_shadow_damage_after_a_crit() {
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &[("improved_shadow_bolt", 5)]);
    let r = simulate(&d, &c).unwrap();
    // Every bolt crits (x1.5). The first lands before the debuff; each crit renews it for
    // 12 s, so the five bolts at 6 ... 18 s all take +20%.
    close(
        damage(&r, "shadow_bolt"),
        (268.0 + 857.0) * 1.5 * (1.0 + 5.0 * 1.2),
    );
}

#[test]
fn bane_and_improved_corruption_shorten_casts() {
    let (d, mut c) = certain(&["shadow_bolt"], 19.0);
    talents(&mut c, &[("bane", 5)]);
    let r = simulate(&d, &c).unwrap();
    // 3 s - 0.5 s: bolts land at 2.5, 5, ... 17.5 s.
    close(row(&r, "shadow_bolt").hits, 7.0);
    // Improved Corruption 5: instant, +10% damage. Cast at 0 s, ticks at 3, 6, ... 18 s.
    let (d, mut c) = certain(&["corruption"], 19.0);
    talents(&mut c, &[("improved_corruption", 5)]);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "corruption").ticks, 6.0);
    close(damage(&r, "corruption"), 6.0 * (438.0 + 1200.0) / 6.0 * 1.1);
}

#[test]
fn life_tap_is_used_when_mana_runs_out_and_its_whole_amount_fits() {
    // 1500 mana, no regeneration: bolts at 3, 6, 9 s leave 360 (380 each, paid on landing).
    let (d, mut c) = certain(&["shadow_bolt", "life_tap"], 12.0);
    c.mana = 1500.0;
    let mana_at_10 = |r: &SimResult| r.mana.iter().find(|p| p.time == 10.0).unwrap().mana;
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "shadow_bolt").hits, 3.0);
    // 160 + 848 would fit the pool at 9 s: one tap, then 360 + 848 = 1208 mana at 10 s.
    close(row(&r, "life_tap").casts, 1.0);
    close(mana_at_10(&r), 360.0 + 848.0);
    // A pool of 1000 cannot take 848 on top of 360, so the warlock stands still.
    c.mana = 1000.0;
    close(row(&simulate(&d, &c).unwrap(), "life_tap").casts, 0.0);
    // Improved Life Tap 2: 848 x 1.2 = 1017.6 mana.
    c.mana = 1500.0;
    talents(&mut c, &[("improved_life_tap", 2)]);
    close(mana_at_10(&simulate(&d, &c).unwrap()), 360.0 + 848.0 * 1.2);
}

#[test]
fn suppression_lowers_spell_miss() {
    let mut c = human(60, 3);
    c.talents.insert("suppression".into(), 5);
    // 4 + 2 * 1 + 1 * 11 = 17, minus 5.
    close(derive_stats(&data(), &c).unwrap().miss_percent, 12.0);
}

#[test]
fn spell_hit_rolls_the_spell_table() {
    // 17% miss against a +3 target: about 17% of 20 000 casts miss.
    let (mut d, mut c) = certain(&["shadow_bolt"], 3000.0);
    set(&mut d, "spell_miss_base_percent", 4.0);
    set(&mut d, "spell_miss_floor_percent", 1.0);
    c.target_level_diff = 3;
    c.fight.iterations = 10;
    let r = simulate(&d, &c).unwrap();
    let s = row(&r, "shadow_bolt");
    let casts = s.hits + s.crits + s.misses;
    assert!(
        (s.misses / casts - 0.17).abs() < 0.015,
        "{}",
        s.misses / casts
    );
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/human-warlock-60.json")).unwrap()
}

#[test]
fn example_build_is_a_legal_51_point_build() {
    let c = example();
    assert_eq!(c.talents.values().sum::<u32>(), 51);
    derive_stats(&data(), &c).unwrap();
}

#[test]
fn warlock_golden() {
    let a = simulate(&data(), &example()).unwrap();
    let b = simulate(&data(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

const GOLDEN_DPS: f64 = 312.7487774632164;

#[test]
fn gear_spell_power_is_read_for_casters_only() {
    use forever_engine::items::{ItemDb, apply_gear};
    let db = ItemDb::from_json(
        r#"{"items": [{"id": 1, "name": "Robe", "slot": "Chest", "type": "Cloth",
             "stats": {"spell_damage": 40, "intellect": 10}}]}"#,
    )
    .unwrap();
    let mut c = human(60, 3);
    c.gear.insert("Chest".into(), 1);
    let (out, summary) = apply_gear(&data(), &c, &db).unwrap();
    close(out.gear_spell_power, 40.0);
    close(out.intellect, 10.0);
    assert!(summary.other.is_empty(), "{:?}", summary.other);
    // A hunter has no spells: the stats stay unread, as before.
    let hunter = ClassData::from_json(include_str!("../../../data/hunter/class.json")).unwrap();
    let mut h =
        Character::from_json(r#"{"class":"hunter","race":"night_elf","level":60}"#).unwrap();
    h.gear.insert("Chest".into(), 1);
    let (out, summary) = apply_gear(&hunter, &h, &db).unwrap();
    close(out.gear_spell_power, 0.0);
    assert!(summary.other.contains_key("spell_damage"));
}

// ---- Talents that change one number each ----

/// Points that open the Affliction tiers and change no number in these cases.
const FILL: [(&str, u32); 5] = [
    ("improved_life_tap", 2),
    ("suppression", 5),
    ("grim_reach", 2),
    ("soul_harvest", 2),
    ("improved_drains", 3),
];

#[test]
fn shadow_mastery_raises_shadow_damage() {
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    // 14 points to tier 2, Fel Concentration 3, Amplify Curse 1, Pandemic 3, Improved Bane
    // of Agony 2 and Nightfall 2 reach the 25 points tier 5 needs; none changes a bolt.
    talents(&mut c, &FILL);
    talents(
        &mut c,
        &[
            ("fel_concentration", 3),
            ("amplify_curse", 1),
            ("pandemic", 3),
            ("improved_bane_of_agony", 2),
            ("nightfall", 2),
            ("shadow_mastery", 5),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "shadow_bolt"), 6.0 * (268.0 + 857.0) * 1.10);
}

#[test]
fn malevolence_adds_crit_to_shadow_spells() {
    let (d, mut c) = certain(&["shadow_bolt"], 3000.0);
    talents(&mut c, &FILL);
    talents(&mut c, &[("fel_concentration", 3), ("malevolence", 5)]);
    c.fight.iterations = 5;
    let r = simulate(&d, &c).unwrap();
    let s = row(&r, "shadow_bolt");
    let share = s.crits / (s.hits + s.crits);
    assert!((share - 0.05).abs() < 0.01, "{share}");
}

#[test]
fn pandemic_raises_the_crit_bonus_of_damage_over_time() {
    let (d, mut c) = certain(&["corruption"], 19.0);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &FILL);
    talents(&mut c, &[("pandemic", 3)]);
    let r = simulate(&d, &c).unwrap();
    // Five ticks of 273, each a crit: ticks crit for 2.0 (dot_crit_damage_multiplier), plus
    // 100% of that 1.0 bonus = 3.0.
    close(damage(&r, "corruption"), 5.0 * (438.0 + 1200.0) / 6.0 * 3.0);
    c.talents.clear();
    close(
        damage(&simulate(&d, &c).unwrap(), "corruption"),
        5.0 * (438.0 + 1200.0) / 6.0 * 2.0,
    );
}

#[test]
fn pandemic_rank_one_scales_the_dot_crit_bonus_from_the_dot_base() {
    // Open conflict: the bonus is added to the dot base 2.0 (the Classic +100% already in it),
    // so rank 1 (+33%) gives 2.0 + 0.33 x 1.0 = 2.33 and rank 3 gives 3.0.
    let (d, mut c) = certain(&["corruption"], 19.0);
    c.gear_crit_percent = 100.0;
    talents(&mut c, &FILL);
    talents(&mut c, &[("pandemic", 1)]);
    let r = simulate(&d, &c).unwrap();
    close(
        damage(&r, "corruption"),
        5.0 * (438.0 + 1200.0) / 6.0 * 2.33,
    );
}

#[test]
fn siphon_life_ticks_never_crit_even_at_full_crit_and_pandemic() {
    // Siphon Life's dot cannot crit (can_crit false), while Corruption's ticks do: 41 per
    // 3 s tick stays 41 with 100% crit and Pandemic 3.
    let (mut d, mut c) = certain(&["siphon_life"], 9.2);
    free(&mut d, "siphon_life");
    c.gear_crit_percent = 100.0;
    talents(&mut c, &FILL);
    talents(&mut c, &[("pandemic", 3)]);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "siphon_life").ticks, 3.0);
    close(damage(&r, "siphon_life"), 3.0 * 41.0);
    close(row(&r, "siphon_life").crits, 0.0);
}

#[test]
fn agonizing_flames_raises_destruction_damage() {
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    // 15 Destruction points first: Destructive Reach 2, Improved Shadow Bolt 5 (no crit, no
    // effect), Molten Skin 5, Cataclysm 3 (mana is not short).
    talents(
        &mut c,
        &[
            ("destructive_reach", 2),
            ("improved_shadow_bolt", 5),
            ("molten_skin", 5),
            ("cataclysm", 3),
            ("agonizing_flames", 3),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "shadow_bolt"), 6.0 * (268.0 + 857.0) * 1.10);
}

#[test]
fn cataclysm_cheapens_destruction_spells() {
    // 700 mana, no regeneration. Bane 5 makes bolts 2.5 s. At 380 mana: one bolt (320 left is
    // too little). At 380 x 0.9 = 342: 700 -> 358 -> 16, two bolts.
    let (d, mut c) = certain(&["shadow_bolt"], 12.0);
    c.mana = 700.0;
    talents(&mut c, &[("bane", 5)]);
    close(row(&simulate(&d, &c).unwrap(), "shadow_bolt").hits, 1.0);
    talents(&mut c, &[("cataclysm", 3)]);
    close(row(&simulate(&d, &c).unwrap(), "shadow_bolt").hits, 2.0);
}

#[test]
fn improved_bane_of_agony_raises_its_damage() {
    let (d, mut c) = certain(&["bane_of_agony"], 25.0);
    talents(&mut c, &FILL);
    talents(&mut c, &[("improved_bane_of_agony", 2)]);
    close(
        damage(&simulate(&d, &c).unwrap(), "bane_of_agony"),
        (552.0 + 1596.0) * 1.10,
    );
}

// ---- Spells and talents added with the full talent audit ----

fn free(d: &mut ClassData, ability: &str) {
    d.abilities.get_mut(ability).unwrap().value.talent = None;
}

/// Inert Demonology points: 12 in the first tier, 10 in the second.
const DEM_FILL: [(&str, u32); 6] = [
    ("improved_health_funnel", 2),
    ("demonic_embrace", 5),
    ("unholy_power", 5),
    ("demonic_aegis", 2),
    ("improved_voidwalker", 3),
    ("demonic_energies", 2),
];

#[test]
fn incinerate_deals_more_against_immolate() {
    let (mut d, c) = certain(&["immolate", "incinerate"], 11.0);
    free(&mut d, "incinerate");
    let r = simulate(&d, &c).unwrap();
    // Rank 3: 217 + 71.4% of 1000 = 931. Bolts land at 4.5, 7 and 9.5 s with Immolate up: +25%.
    close(row(&r, "incinerate").hits, 3.0);
    close(damage(&r, "incinerate"), 3.0 * 931.0 * 1.25);
}

#[test]
fn conflagrate_burns_immolate_unless_shadow_and_flame_spares_it() {
    let (mut d, mut c) = certain(&["immolate", "conflagrate"], 8.0);
    free(&mut d, "conflagrate");
    let r = simulate(&d, &c).unwrap();
    // Immolate lands at 2 s, Conflagrate follows at once for 282 + 42.9% of 1000 = 711 and
    // ends it: no tick before the second Immolate lands at 5.5 s.
    close(damage(&r, "conflagrate"), 711.0);
    close(row(&r, "immolate").ticks, 0.0);
    close(row(&r, "immolate").hits, 2.0);
    // Shadow and Flame 5 (and Bane 5: Immolate lands at 1.5 s) spares it: ticks at 4.5 and 7.5 s.
    talents(
        &mut c,
        &[
            ("destructive_reach", 2),
            ("improved_shadow_bolt", 5),
            ("bane", 5),
            ("molten_skin", 5),
            ("cataclysm", 3),
            ("aftermath", 5),
            ("shadow_and_flame", 5),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "immolate").ticks, 2.0);
    close(row(&r, "immolate").hits, 1.0);
}

#[test]
fn shadowburn_gives_fire_damage_and_aftermath_raises_the_immolate_hit() {
    let (mut d, mut c) = certain(&["shadowburn", "immolate"], 5.5);
    free(&mut d, "shadowburn");
    talents(
        &mut c,
        &[
            ("destructive_reach", 2),
            ("improved_shadow_bolt", 5),
            ("bane", 5),
            ("molten_skin", 5),
            ("cataclysm", 3),
            ("aftermath", 5),
            ("shadow_and_flame", 5),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "shadowburn"), 273.5 + 0.429 * 1000.0);
    // Immolate lands at 3 s (1.5 s after the 1.5 s global cooldown): (158 + 13% of 1000) x 1.5
    // (Aftermath 5) x 1.2 (Shadow and Flame: +20% Fire for 20 s after Shadowburn).
    close(damage(&r, "immolate"), 288.0 * 1.5 * 1.2);
}

#[test]
fn nightfall_makes_the_next_shadow_bolt_instant() {
    let (mut d, mut c) = certain(&["corruption", "shadow_bolt"], 12.0);
    let r = simulate(&d, &c).unwrap();
    // Corruption lands at 2 s; bolts land at 5, 8 and 11 s.
    close(row(&r, "shadow_bolt").hits, 3.0);
    talents(&mut c, &FILL);
    talents(&mut c, &[("fel_concentration", 3), ("nightfall", 2)]);
    // Make the chance 100% (50% per rank) to follow the timeline by hand.
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == "nightfall")
        .unwrap();
    t.effects.as_mut().unwrap().value[0].per_rank = Some(50.0);
    let r = simulate(&d, &c).unwrap();
    // Ticks at 5, 8 and 11 s each give a Trance: the bolt that lands at 5 s is followed by an
    // instant one at 5, the next bolt (6.5 to 9.5 s) by an instant one at 9.5, and the tick at
    // 11 s by an instant one at 11 s.
    close(row(&r, "shadow_bolt").hits, 5.0);
}

#[test]
fn drain_soul_is_a_channel_with_improved_drains_and_soul_siphon() {
    let (d, c) = certain(&["drain_soul"], 16.0);
    let r = simulate(&d, &c).unwrap();
    // Rank 4: 420 over 15 s in five ticks of 3 s, plus 10% of 1000 per tick (the shared
    // reading of the site's figure): 920 in all. The caster is busy for the 15 s.
    close(row(&r, "drain_soul").ticks, 5.0);
    close(damage(&r, "drain_soul"), 920.0);
    // Improved Drains 3 (+20%); Soul Siphon 3 adds 12% per Corruption and Bane of Agony on the target.
    let (d, mut c) = certain(&["corruption", "bane_of_agony", "drain_soul"], 19.0);
    talents(&mut c, &FILL);
    talents(
        &mut c,
        &[
            ("fel_concentration", 3),
            ("amplify_curse", 1),
            ("pandemic", 3),
            ("improved_bane_of_agony", 2),
            ("soul_siphon", 3),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "drain_soul"), 920.0 * 1.2 * 1.24);
}

#[test]
fn wrack_makes_damage_over_time_tick_faster() {
    let (mut d, c) = certain(&["corruption", "wrack"], 8.5);
    free(&mut d, "wrack");
    d.abilities.get_mut("wrack").unwrap().value.cooldown = 60.0;
    let r = simulate(&d, &c).unwrap();
    // Wrack: 6 ticks of 60 at 3 ... 8 s of its 6 s channel (from 2 s). Corruption gets two
    // extra ticks (6 s / 3 s) when the channel starts, then its own ticks at 5 and 8 s:
    // four ticks of 273.
    close(damage(&r, "wrack"), 360.0);
    close(row(&r, "corruption").ticks, 4.0);
    close(damage(&r, "corruption"), 4.0 * (438.0 + 1200.0) / 6.0);
}

#[test]
fn amplify_curse_strengthens_the_next_bane_of_agony() {
    let (mut d, c) = certain(&["amplify_curse", "bane_of_agony"], 25.0);
    free(&mut d, "amplify_curse");
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "bane_of_agony"), (552.0 + 1596.0) * 1.5);
}

#[test]
fn decimation_helps_in_the_last_35_percent_of_the_fight() {
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("decimation", 2)]);
    let r = simulate(&d, &c).unwrap();
    // Bolts land at 3 ... 18 s; the last 35% starts at 13 s: the bolts at 15 and 18 s deal +6%.
    close(damage(&r, "shadow_bolt"), (4.0 + 2.0 * 1.06) * 1125.0);
}

#[test]
fn imp_firebolt_casts_itself_and_demon_talents_raise_it() {
    let (d, mut c) = certain(&["shadow_bolt"], 11.0);
    c.demon = Some("imp".into());
    let r = simulate(&d, &c).unwrap();
    // The Imp's spell damage is 15% of 1000: Firebolt 45.5 (43 to 48) + 57.1% of 150 = 131.15, landing
    // at 2, 4, 6, 8 and 10 s.
    close(row(&r, "imp_firebolt").hits, 5.0);
    close(damage(&r, "imp_firebolt"), 5.0 * 131.15);
    // Improved Imp 3 (+30%) and Unholy Power 5 (+10%).
    talents(&mut c, &[("improved_imp", 3), ("unholy_power", 5)]);
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "imp_firebolt"), 5.0 * 131.15 * 1.3 * 1.1);
}

#[test]
fn demonic_knowledge_master_demonologist_sacrifice_and_soul_link() {
    let base = 6.0 * 1125.0;
    // Demonic Knowledge 3: +100% of the level (60) spell damage with a demon: 268 + 85.7% of 1060.
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    c.demon = Some("voidwalker".into());
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("fel_vitality", 3), ("demonic_knowledge", 3)]);
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "shadow_bolt"), 6.0 * (268.0 + 0.857 * 1060.0));
    // Without a demon it does nothing.
    c.demon = None;
    close(damage(&simulate(&d, &c).unwrap(), "shadow_bolt"), base);
    // A sacrificed Imp: +15% Shadow damage (and the talent that allows it, 12 inert points first).
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("demonic_sacrifice", 1)]);
    c.demon_sacrificed = Some("imp".into());
    close(
        damage(&simulate(&d, &c).unwrap(), "shadow_bolt"),
        base * 1.15,
    );
    // A summoned demon cancels the sacrifice without Demonic Pact.
    c.demon = Some("voidwalker".into());
    assert!(simulate(&d, &c).is_err());
    // Master Demonologist 5 with a Succubus: +10% Shadow damage (27 points in the first tiers).
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    talents(&mut c, &DEM_FILL);
    talents(
        &mut c,
        &[
            ("fel_vitality", 3),
            ("improved_sayaad", 3),
            ("master_summoner", 2),
            ("master_demonologist", 5),
        ],
    );
    c.demon = Some("succubus".into());
    close(
        damage(&simulate(&d, &c).unwrap(), "shadow_bolt"),
        base * 1.10,
    );
    // Soul Link 1: +3% for the master with a demon (needs Demonic Sacrifice 1 first).
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    talents(&mut c, &DEM_FILL);
    talents(
        &mut c,
        &[
            ("fel_vitality", 3),
            ("demonic_sacrifice", 1),
            ("soul_link", 1),
        ],
    );
    c.demon = Some("voidwalker".into());
    close(
        damage(&simulate(&d, &c).unwrap(), "shadow_bolt"),
        base * 1.03,
    );
}

#[test]
fn fel_vitality_raises_the_mana_pool() {
    let mut c = human(60, 3);
    let plain = derive_stats(&data(), &c).unwrap().mana;
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("fel_vitality", 3)]);
    close(derive_stats(&data(), &c).unwrap().mana, plain * 1.15);
}

#[test]
fn searing_pain_soul_fire_and_the_crit_talents() {
    // Searing Pain rank 6 (116.5 + 42.9% of 1000, 1.5 s): lands at 1.5 ... 9 s: six in 10 s.
    let (d, c) = certain(&["searing_pain"], 10.0);
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "searing_pain"), 6.0 * (116.5 + 429.0));
    // Soul Fire rank 2: 438.5 + 171.4% of 1000, a 6 s cast: one in 10 s.
    let (d, c) = certain(&["soul_fire"], 10.0);
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "soul_fire"), 438.5 + 1714.0);
    // Fire and Brimstone 3 (+25% crit on Conflagrate), moved to the first tier for the test:
    // about a quarter of the Conflagrates crit. Immolate runs for 10 s, then burns.
    let (mut d, mut c) = certain(&["immolate", "conflagrate"], 3000.0);
    free(&mut d, "conflagrate");
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        if t.id == "fire_and_brimstone" {
            t.tier = 0;
            t.requires = None;
        }
    }
    talents(&mut c, &[("fire_and_brimstone", 3)]);
    c.fight.iterations = 3;
    let r = simulate(&d, &c).unwrap();
    let s = row(&r, "conflagrate");
    let share = s.crits / (s.hits + s.crits);
    assert!((share - 0.25).abs() < 0.04, "{share}");
}

#[test]
fn wrack_extra_ticks_can_give_a_shadow_trance() {
    let (mut d, mut c) = certain(&["corruption", "wrack", "shadow_bolt"], 9.0);
    free(&mut d, "wrack");
    d.abilities.get_mut("wrack").unwrap().value.cooldown = 60.0;
    // Corruption has one tick, at 6 s after it lands; Wrack's extra tick is that tick, so
    // no ordinary tick can give the Trance.
    let corruption = &mut d.abilities.get_mut("corruption").unwrap().value;
    corruption.cooldown = 60.0;
    corruption.dot.as_mut().unwrap().tick_interval = 6.0;
    for r in corruption.ranks.iter_mut() {
        r.dot_duration = Some(6.0);
    }
    talents(&mut c, &FILL);
    talents(&mut c, &[("fel_concentration", 3), ("nightfall", 2)]);
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == "nightfall")
        .unwrap();
    t.effects.as_mut().unwrap().value[0].per_rank = Some(50.0);
    // Only Corruption ticks count, not Wrack's own.
    t.effects.as_mut().unwrap().value[0].abilities = Some(vec!["corruption".into()]);
    // Corruption lands at 2 s, Wrack channels 2 to 8 s and its extra Corruption tick gives a
    // Trance for a Shadow Bolt that lands at once at 8 s (a normal bolt would land at 11 s).
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "corruption").ticks, 1.0);
    close(row(&r, "shadow_bolt").hits, 1.0);
}

#[test]
fn lash_of_pain_gets_the_demon_talents_and_soul_link() {
    // Succubus spell damage is 15% of 1000 = 150: Lash of Pain 50 + 42.9% of 150 = 114.35.
    let (d, mut c) = certain(&["shadow_bolt"], 20.0);
    c.demon = Some("succubus".into());
    let plain = simulate(&d, &c).unwrap();
    let hits = row(&plain, "lash_of_pain").hits;
    assert!(hits >= 2.0);
    close(damage(&plain, "lash_of_pain"), hits * 114.35);
    // Improved Sayaad 3 (+30%), Unholy Power 5 (+10%), Master Demonologist 5 (+10% Shadow for
    // both) and Soul Link 1 (+3%).
    talents(&mut c, &DEM_FILL);
    talents(
        &mut c,
        &[
            ("fel_vitality", 3),
            ("improved_sayaad", 3),
            ("master_summoner", 2),
            ("master_demonologist", 5),
            ("demonic_sacrifice", 1),
            ("soul_link", 1),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "lash_of_pain").hits, hits);
    close(
        damage(&r, "lash_of_pain"),
        hits * 114.35 * 1.3 * 1.1 * 1.1 * 1.03,
    );
}

#[test]
fn master_demonologist_raises_imp_fire_and_the_sacrificed_succubus_fire() {
    // Imp: Firebolt 131.15 (see the Imp test) x 1.1 (Unholy Power 5) x 1.1 (Master Demonologist 5).
    let (d, mut c) = certain(&["searing_pain"], 11.0);
    c.demon = Some("imp".into());
    talents(&mut c, &DEM_FILL);
    talents(
        &mut c,
        &[
            ("fel_vitality", 3),
            ("improved_sayaad", 3),
            ("master_summoner", 2),
            ("master_demonologist", 5),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    close(
        damage(&r, "imp_firebolt"),
        row(&r, "imp_firebolt").hits * 131.15 * 1.1 * 1.1,
    );
    // The warlock's own Searing Pain gets the Imp's +10% Fire too: 116.5 + 42.9% of 1000.
    close(
        damage(&r, "searing_pain"),
        row(&r, "searing_pain").hits * 545.5 * 1.1,
    );
    // A sacrificed Succubus: +15% Fire for the warlock (no demon, no Unholy Power).
    let (d, mut c) = certain(&["searing_pain"], 10.0);
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("demonic_sacrifice", 1)]);
    c.demon_sacrificed = Some("succubus".into());
    let r = simulate(&d, &c).unwrap();
    close(damage(&r, "searing_pain"), 6.0 * 545.5 * 1.15);
}

#[test]
fn shadow_and_flame_fire_does_not_reach_the_imp() {
    let (mut d, mut c) = certain(&["shadowburn", "immolate"], 10.0);
    free(&mut d, "shadowburn");
    c.demon = Some("imp".into());
    talents(
        &mut c,
        &[
            ("destructive_reach", 2),
            ("improved_shadow_bolt", 5),
            ("bane", 5),
            ("molten_skin", 5),
            ("cataclysm", 3),
            ("aftermath", 5),
            ("shadow_and_flame", 5),
        ],
    );
    let r = simulate(&d, &c).unwrap();
    // Immolate gets +20% Fire (the test above), Firebolt stays 131.15 per hit.
    close(
        damage(&r, "imp_firebolt"),
        row(&r, "imp_firebolt").hits * 131.15,
    );
}

#[test]
fn drain_life_is_a_channel_and_wrack_speeds_up_siphon_life_and_bane_of_agony() {
    // Rank 6: 51 health every second for 5 s, taken as 255 damage in five ticks; a second
    // channel starts at 5 s.
    let (d, c) = certain(&["drain_life"], 10.5);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "drain_life").ticks, 10.0);
    close(damage(&r, "drain_life"), 510.0);
    // Siphon Life (41 per 3 s tick, no spell power) at 0 s, Bane of Agony at 1.5 s, Wrack from
    // 3 to 9 s: Siphon ticks at 3, 6 and 9 s plus 2 extra, Bane ticks at 3.5, 5.5 and 7.5 s
    // plus 3 extra (6 s / 2 s).
    let (mut d, c) = certain(&["siphon_life", "bane_of_agony", "wrack"], 9.2);
    free(&mut d, "siphon_life");
    free(&mut d, "wrack");
    d.abilities.get_mut("wrack").unwrap().value.cooldown = 60.0;
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "siphon_life").ticks, 5.0);
    close(damage(&r, "siphon_life"), 5.0 * 41.0);
    close(row(&r, "bane_of_agony").ticks, 6.0);
    close(damage(&r, "bane_of_agony"), 6.0 * (552.0 + 1596.0) / 12.0);
}

#[test]
fn conflagrate_needs_an_immolate_that_landed() {
    // Without Immolate in the rotation there is nothing to burn.
    let (mut d, c) = certain(&["conflagrate"], 10.0);
    free(&mut d, "conflagrate");
    close(row(&simulate(&d, &c).unwrap(), "conflagrate").casts, 0.0);
    // Every spell misses: the Immolate never lands, so Conflagrate never goes off.
    let (mut d, c) = certain(&["immolate", "conflagrate"], 10.0);
    free(&mut d, "conflagrate");
    set(&mut d, "spell_miss_base_percent", 100.0);
    set(&mut d, "spell_miss_floor_percent", 100.0);
    let r = simulate(&d, &c).unwrap();
    assert!(row(&r, "immolate").misses > 0.0);
    close(row(&r, "conflagrate").casts, 0.0);
}

#[test]
fn decimation_shortens_soul_fire_cooldown_and_cast_time() {
    // Soul Fire (6 s cast, 60 s cooldown) and Decimation 2: cooldown 60 - 54 = 6 s.
    let (d, mut c) = certain(&["soul_fire"], 20.0);
    close(row(&simulate(&d, &c).unwrap(), "soul_fire").hits, 1.0);
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("decimation", 2)]);
    let with = row(&simulate(&d, &c).unwrap(), "soul_fire").hits;
    close(with, 3.0);
    // The cast time: Shadow Bolt every 30 s, Soul Fire otherwise (cooldown effect removed).
    let (mut d, mut c) = certain(&["shadow_bolt", "soul_fire"], 67.0);
    d.abilities.get_mut("shadow_bolt").unwrap().value.cooldown = 30.0;
    talents(&mut c, &DEM_FILL);
    talents(&mut c, &[("decimation", 2)]);
    let t = d
        .talents
        .as_mut()
        .unwrap()
        .talents
        .iter_mut()
        .find(|t| t.id == "decimation")
        .unwrap();
    t.effects.as_mut().unwrap().value[1].by_rank = Some(vec![0.0, 0.0]);
    // Soul Fire at 3 s lands at 9 s; the bolt at 60 s lands at 63 s, in the last 35%
    // (from 43.55 s): the Soul Fire after it casts in 3.6 s and lands at 66.6 s. Without the
    // talent the second lands at 69 s, after the fight.
    close(row(&simulate(&d, &c).unwrap(), "soul_fire").hits, 2.0);
    c.talents.remove("decimation");
    close(row(&simulate(&d, &c).unwrap(), "soul_fire").hits, 1.0);
}

#[test]
fn spirit_regeneration_uses_the_forever_formula() {
    let d = data();
    close(d.values["spirit_regen_base"].value, 12.5);
    close(d.values["spirit_regen_per_spirit"].value, 0.25);
    // Mana comes back in 2 s steps of 12.5 + spirit / 4 (every class, log study of 15 Dec 2026), but not for 5 s after a cast: one Shadow
    // Bolt (380 mana, paid when it lands at 3 s) of a human (spirit 132) in a 2743 pool.
    let (mut d, mut c) = certain(&["shadow_bolt"], 16.0);
    d.abilities.get_mut("shadow_bolt").unwrap().value.cooldown = 60.0;
    set(&mut d, "spirit_regen_base", 12.5);
    set(&mut d, "spirit_regen_per_spirit", 0.25);
    c.race = Some("human".into());
    let spirit = derive_stats(&d, &c).unwrap().spirit;
    close(spirit, 132.0);
    let r = simulate(&d, &c).unwrap();
    let at = |t: f64| r.mana.iter().find(|p| p.time == t).unwrap().mana;
    // 12.5 + 132 / 4 = 45.5 per tick; the first two ticks come by 10 s, four by 15 s.
    close(at(5.0), 2743.0 - 380.0);
    close(at(10.0), 2363.0 + 2.0 * 45.5);
    close(at(15.0), 2363.0 + 4.0 * 45.5);
}

#[test]
fn low_spirit_regeneration_is_half_a_mana_per_spirit_without_base_hand_calculated() {
    // Below 50 spirit a tick of 2 s gives spirit / 2 (AskMrRobot, 15 Dec 2026); the owner's
    // tooltip shows 28 mana per 5 s at 23 spirit (28.75) and 30 at 24.
    let two_ticks = |gear_spirit: f64| {
        // One bolt at 0 s empties some of a 1000 pool; regeneration resumes five seconds
        // after it and ticks every 2 s, so 10 s to 15 s holds two ticks.
        let (mut d, mut c) = certain(&["shadow_bolt"], 16.0);
        d.abilities.get_mut("shadow_bolt").unwrap().value.cooldown = 60.0;
        set(&mut d, "spirit_regen_base", 12.5);
        set(&mut d, "spirit_regen_per_spirit", 0.25);
        c.mana = 1000.0;
        c.spirit = gear_spirit;
        let s = derive_stats(&d, &c).unwrap().spirit;
        let r = simulate(&d, &c).unwrap();
        let at = |t: f64| r.mana.iter().find(|p| p.time == t).unwrap().mana;
        (s, (at(15.0) - at(10.0)) / 2.0)
    };
    let (s0, _) = two_ticks(0.0);
    let (s, tick) = two_ticks(23.0 - s0);
    close(s, 23.0);
    close(tick, 11.5);
    close(tick * 2.5, 28.75);
    let (s, tick) = two_ticks(24.0 - s0);
    close(s, 24.0);
    close(tick, 12.0);
    close(tick * 2.5, 30.0);
}

/// Spell power per tick (19 Dec 2026 report, Q4) times the ticks in the duration.
#[test]
fn warlock_dot_spell_power_is_a_share_per_tick() {
    let d = data();
    let dot = |id: &str| d.abilities[id].value.at_level(60).dot.clone().unwrap();
    // Corruption rank 7: 18 s / 3 s = 6 ticks at 20%.
    let c = dot("corruption");
    close(c.duration / c.tick_interval * 0.20, c.sp_total_coefficient);
    // Immolate rank 8: 15 s / 3 s = 5 ticks at 13%.
    let i = dot("immolate");
    close(i.duration / i.tick_interval * 0.13, i.sp_total_coefficient);
}
