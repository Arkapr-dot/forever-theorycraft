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
    // 4 + 2 * 1 + 1 * 11
    close(s.miss_percent, 17.0);
    close(s.hit_cap_percent, 16.0);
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
fn hit_reduces_miss_down_to_the_floor() {
    let mut c = human(60, 3);
    c.gear_hit_percent = 10.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 7.0);
    c.gear_hit_percent = 30.0;
    close(derive_stats(&data(), &c).unwrap().miss_percent, 1.0);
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
    let mut c = Character::from_json(r#"{"class": "warlock", "level": 60}"#).unwrap();
    c.target_level_diff = 0;
    c.mana = 100_000.0;
    c.gear_spell_damage = 1000.0;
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
fn school_spell_damage_only_counts_for_its_school() {
    let (d, mut c) = certain(&["immolate", "shadow_bolt"], 10.0);
    c.gear_school_damage.insert("fire".into(), 500.0);
    let r = simulate(&d, &c).unwrap();
    // Immolate (fire, 1500 damage): direct 158 + 13% of 1500 = 353, ticks at 5 and 8 s of
    // (275 + 20% of 1500) / 5 = 115. The fire damage does not reach Shadow Bolt: bolts land
    // at 5 and 8 s for 268 + 85.7% of 1000 each.
    close(damage(&r, "immolate"), 353.0 + 2.0 * 115.0);
    close(damage(&r, "shadow_bolt"), 2.0 * (268.0 + 857.0));
}

#[test]
fn corruption_ticks_carry_spell_damage_read_when_applied() {
    let (d, c) = certain(&["corruption"], 19.0);
    let r = simulate(&d, &c).unwrap();
    // Cast at 2 s, ticks every 3 s: 5, 8, 11, 14, 17. Each is (438 + 20% of 1000) / 6.
    close(row(&r, "corruption").ticks, 5.0);
    close(damage(&r, "corruption"), 5.0 * (438.0 + 200.0) / 6.0);
}

#[test]
fn immolate_deals_its_direct_part_then_its_damage_over_time() {
    let (d, c) = certain(&["immolate"], 18.0);
    let r = simulate(&d, &c).unwrap();
    // Hit at 2 s: 158 + 13% of 1000 = 288. Ticks at 5, 8, 11, 14, 17: (275 + 20% of 1000) / 5 = 95.
    close(row(&r, "immolate").ticks, 5.0);
    close(damage(&r, "immolate"), 288.0 + 5.0 * 95.0);
}

#[test]
fn bane_of_agony_is_instant_and_ticks_every_two_seconds() {
    let (d, c) = certain(&["bane_of_agony"], 25.0);
    let r = simulate(&d, &c).unwrap();
    // Ticks at 2, 4, ... 24 s: 12 equal ticks of (552 + 13.3% of 1000) / 12.
    close(row(&r, "bane_of_agony").ticks, 12.0);
    close(damage(&r, "bane_of_agony"), 552.0 + 133.0);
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
    close(damage(&r, "corruption"), 6.0 * (438.0 + 200.0) / 6.0 * 1.1);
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

const GOLDEN_DPS: f64 = 221.13929449611118;

#[test]
fn gear_spell_damage_is_read_for_casters_only() {
    use forever_engine::items::{ItemDb, apply_gear};
    let db = ItemDb::from_json(
        r#"{"items": [{"id": 1, "name": "Robe", "slot": "Chest", "type": "Cloth",
             "stats": {"spell_damage": 40, "shadow_spell_damage": 15, "intellect": 10}}]}"#,
    )
    .unwrap();
    let mut c = human(60, 3);
    c.gear.insert("Chest".into(), 1);
    let (out, summary) = apply_gear(&data(), &c, &db).unwrap();
    close(out.gear_spell_damage, 40.0);
    close(out.gear_school_damage["shadow"], 15.0);
    close(out.intellect, 10.0);
    assert!(summary.other.is_empty(), "{:?}", summary.other);
    // A hunter has no spells: the stats stay unread, as before.
    let hunter = ClassData::from_json(include_str!("../../../data/hunter/class.json")).unwrap();
    let mut h =
        Character::from_json(r#"{"class":"hunter","race":"night_elf","level":60}"#).unwrap();
    h.gear.insert("Chest".into(), 1);
    let (out, summary) = apply_gear(&hunter, &h, &db).unwrap();
    close(out.gear_spell_damage, 0.0);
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
    // Five ticks of 106.33, each a crit: 1.5 + 100% of the 0.5 bonus = 2.0.
    close(damage(&r, "corruption"), 5.0 * (438.0 + 200.0) / 6.0 * 2.0);
    c.talents.clear();
    close(
        damage(&simulate(&d, &c).unwrap(), "corruption"),
        5.0 * (438.0 + 200.0) / 6.0 * 1.5,
    );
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
        (552.0 + 133.0) * 1.10,
    );
}
