//! Shaman spells, imbues and talents beyond the melee core. Every case is hand-calculated
//! with a character that always hits and never crits unless the test says so.

use forever_engine::stats::Weapon;
use forever_engine::{Character, ClassData, derive_stats, simulate};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/shaman/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/shaman/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

fn weapon(damage: f64, speed: f64) -> Weapon {
    Weapon {
        min_damage: damage,
        max_damage: damage,
        speed,
        dagger: false,
        kind: String::new(),
    }
}

fn free_talents(d: &mut ClassData, ids: &[&str]) {
    for t in d.talents.as_mut().unwrap().talents.iter_mut() {
        if ids.contains(&t.id.as_str()) {
            t.tier = 0;
            t.requires = None;
        }
    }
}

/// Level 60 shaman: no miss, dodge, glancing or crit, no armor, 100 attack power, a
/// weapon of `damage` and `speed`. Mana costs are kept; abilities need no talent.
fn costed(seconds: f64, rotation: &[&str]) -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dual_wield_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
        "base_crit_percent",
        "spell_miss_percent_diff_0",
    ] {
        set(&mut d, name, 0.0);
    }
    for a in d.abilities.values_mut() {
        a.value.talent = None;
    }
    let mut c = Character::from_json(r#"{"class": "shaman", "level": 60}"#).unwrap();
    c.weapon = Some(weapon(100.0, 2.0));
    c.target_level_diff = 0;
    c.weapon_skill = 300.0;
    c.fight.target_armor = 0.0;
    c.fight.iterations = 2;
    c.fight.duration_seconds = seconds;
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    (d, c)
}

fn certain(seconds: f64, rotation: &[&str]) -> (ClassData, Character) {
    let (mut d, c) = costed(seconds, rotation);
    for a in d.abilities.values_mut() {
        a.value.mana_cost = 0.0;
        for r in a.value.ranks.iter_mut() {
            r.mana_cost = None;
        }
    }
    (d, c)
}

fn take(d: &mut ClassData, c: &mut Character, talent: &str, rank: u32) {
    free_talents(d, &[talent]);
    c.talents.insert(talent.into(), rank);
}

fn source<'a>(
    r: &'a forever_engine::SimResult,
    name: &str,
) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

fn damage(d: &ClassData, c: &Character, name: &str) -> f64 {
    source(&simulate(d, c).unwrap(), name).damage
}

#[test]
fn lightning_bolt_takes_2_5_seconds_and_adds_spell_power_times_coefficient() {
    // Average 361.5; casts start at 0, 2.5, 5, 7.5 and 10 s of an 11 s fight.
    let (d, mut c) = certain(11.0, &["lightning_bolt"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "lightning_bolt").casts, 5.0);
    close(source(&r, "lightning_bolt").damage, 4.0 * 361.5);
    // 200 spell power x 0.714 = 142.8 more per bolt.
    c.gear_spell_power = 200.0;
    close(damage(&d, &c, "lightning_bolt"), 4.0 * (361.5 + 142.8));
}

#[test]
fn casting_a_bolt_holds_back_melee_swings() {
    // 2 s weapon, 5 s fight: swings at 0, 2 and 4 s alone; the first bolt starts at 0 s
    // and its 2.5 s cast takes the swing at 2 s, the next bolt at 2.5 s holds the one at 4 s.
    let (d, c) = certain(4.4, &[]);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "auto_attack").casts, 3.0);
    let (d, c) = certain(4.4, &["lightning_bolt"]);
    assert_eq!(source(&simulate(&d, &c).unwrap(), "auto_attack").casts, 2.0);
}

#[test]
fn chain_lightning_hits_once_with_its_own_cooldown() {
    // 523.5 at rank 4, a 6 s cooldown: casts at 0 and 6 s in a 9 s fight.
    let (d, c) = certain(9.0, &["chain_lightning"]);
    let r = simulate(&d, &c).unwrap();
    assert_eq!(source(&r, "chain_lightning").casts, 2.0);
    close(source(&r, "chain_lightning").damage, 2.0 * 523.5);
}

#[test]
fn concussion_adds_one_percent_per_rank_to_bolts_and_earth_shock() {
    let (mut d, mut c) = certain(3.0, &["lightning_bolt"]);
    close(damage(&d, &c, "lightning_bolt"), 361.5);
    take(&mut d, &mut c, "concussion", 5);
    close(damage(&d, &c, "lightning_bolt"), 361.5 * 1.05);
    c.rotation = vec!["earth_shock".into()];
    close(damage(&d, &c, "earth_shock"), 531.0 * 1.05);
    c.rotation = vec!["flame_shock".into()];
    close(damage(&d, &c, "flame_shock"), 292.0 + 80.0); // not listed
}

#[test]
fn elemental_fury_raises_the_spell_crit_multiplier_to_two() {
    // Every hit crits: 1.5x without the talent, rank 5 (+100% of the 50% bonus) gives 2.0x.
    let (mut d, mut c) = certain(1.0, &["earth_shock"]);
    c.gear_crit_percent = 200.0;
    close(damage(&d, &c, "earth_shock"), 531.0 * 1.5);
    take(&mut d, &mut c, "elemental_fury", 5);
    let with = damage(&d, &c, "earth_shock");
    assert!(with > 531.0 * 1.5, "{with}");
    close(with, 531.0 * 2.0);
}

#[test]
fn elemental_alacrity_shortens_bolts_and_call_of_thunder_adds_crit() {
    // Rank 3: 2.5 - 0.5 = 2.0 s; casts at 0, 2, 4, 6, 8 in a 11 s fight (the last lands at 10).
    let (mut d, mut c) = certain(11.0, &["lightning_bolt"]);
    take(&mut d, &mut c, "elemental_alacrity", 3);
    assert_eq!(
        source(&simulate(&d, &c).unwrap(), "lightning_bolt").casts,
        6.0
    );
    // Call of Thunder: +5% crit on a 0% crit character, all bolts then crit on average 5%.
    let (mut d, mut c) = certain(1.0, &["lightning_bolt"]);
    c.fight.iterations = 4000;
    c.fight.duration_seconds = 3.0;
    take(&mut d, &mut c, "call_of_thunder", 1);
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "lightning_bolt");
    assert!(
        (s.crits / s.hits - 0.05).abs() < 0.02,
        "{}",
        s.crits / s.hits
    );
}

#[test]
fn convection_and_call_of_thunder_cut_the_bolt_cost_together() {
    // Lightning Bolt costs 220. With 100 mana it needs the cost below 100: Convection 5
    // (-10%) alone gives 198, Call of Thunder alone (-50%) 110, both together 220 x 0.4 = 88.
    let (mut d, mut c) = costed(1.0, &["lightning_bolt"]);
    c.mana = 100.0;
    let casts =
        |d: &ClassData, c: &Character| source(&simulate(d, c).unwrap(), "lightning_bolt").casts;
    assert_eq!(casts(&d, &c), 0.0);
    take(&mut d, &mut c, "convection", 5);
    assert_eq!(casts(&d, &c), 0.0);
    c.talents.remove("convection");
    take(&mut d, &mut c, "call_of_thunder", 1);
    assert_eq!(casts(&d, &c), 0.0);
    take(&mut d, &mut c, "convection", 5);
    assert_eq!(casts(&d, &c), 1.0);
}

#[test]
fn convection_cuts_shock_cost_and_combines_with_shamanistic_focus() {
    // Earth Shock costs 450. Shamanistic Focus -45% and Convection -10% add up to
    // 450 x 0.45 = 202.5; with 210 mana one cast fits, with Focus alone (247.5) none does.
    let (mut d, mut c) = costed(1.0, &["earth_shock"]);
    c.mana = 210.0;
    take(&mut d, &mut c, "shamanistic_focus", 1);
    let casts =
        |d: &ClassData, c: &Character| source(&simulate(d, c).unwrap(), "earth_shock").casts;
    assert_eq!(casts(&d, &c), 0.0);
    take(&mut d, &mut c, "convection", 5);
    assert_eq!(casts(&d, &c), 1.0);
}

#[test]
fn ancestral_knowledge_and_toughness_scale_intellect_and_stamina() {
    let (mut d, mut c) = certain(1.0, &[]);
    c.intellect = 100.0;
    c.stamina = 100.0;
    let base = derive_stats(&d, &c).unwrap();
    take(&mut d, &mut c, "ancestral_knowledge", 5);
    take(&mut d, &mut c, "toughness", 5);
    let s = derive_stats(&d, &c).unwrap();
    close(s.intellect, 110.0);
    close(s.stamina, 110.0);
    assert!(s.mana > base.mana);
    assert!(s.health > base.health);
}

#[test]
fn stormstrike_makes_the_next_nature_spell_hit_twenty_percent_harder_once() {
    // Stormstrike at 0 s, then Earth Shock at the next free moment: +20% on one shock only.
    let (mut d, mut c) = certain(9.0, &["stormstrike", "earth_shock"]);
    take(&mut d, &mut c, "stormstrike", 1);
    let r = simulate(&d, &c).unwrap();
    let es = source(&r, "earth_shock");
    assert_eq!(es.casts, 2.0);
    close(es.damage, 531.0 * 1.2 + 531.0);
}

#[test]
fn rockbiter_adds_weapon_attack_power_and_elemental_weapons_scales_it() {
    // 100 attack power + 653 from the imbue on a 2 s weapon: 100 + 753 / 14 x 2 per swing.
    let (mut d, mut c) = certain(1.0, &[]);
    c.weapon_poisons = [Some("rockbiter_weapon".into()), None];
    close(
        damage(&d, &c, "auto_attack"),
        100.0 + (100.0 + 653.0) / 14.0 * 2.0,
    );
    take(&mut d, &mut c, "elemental_weapons", 3);
    close(
        damage(&d, &c, "auto_attack"),
        100.0 + (100.0 + 653.0 * 1.2) / 14.0 * 2.0,
    );
}

#[test]
fn flametongue_hits_fire_damage_scaled_by_weapon_speed() {
    // Rank 6 deals 35 - 112 at speed 3.7 and a linear share down to speed 1.2; a 2 s weapon
    // sits (2 - 1.2) / 2.5 = 0.32 of the way from 35 to 112.
    let (d, mut c) = certain(1.0, &[]);
    c.weapon_poisons = [Some("flametongue_weapon".into()), None];
    let r = simulate(&d, &c).unwrap();
    let ft = source(&r, "flametongue_weapon");
    assert_eq!(ft.hits, 1.0);
    close(ft.damage, 35.0 + 0.32 * (112.0 - 35.0));
    let mut c2 = c.clone();
    c2.weapon = Some(weapon(100.0, 3.6));
    // 3.6 s: (3.6 - 1.2) / 2.5 = 0.96 of the way.
    close(damage(&d, &c2, "flametongue_weapon"), 35.0 + 0.96 * 77.0);
}

#[test]
fn frostbrand_procs_nine_per_minute_for_169_damage() {
    // 2 s weapon, 9 ppm: 9 x 2 / 60 = 30% per hit; 5000 swings cost too long, so the
    // chance is checked over many iterations of a 20 s fight (10 swings each).
    let (d, mut c) = certain(20.0, &[]);
    c.fight.iterations = 1000;
    c.weapon_poisons = [Some("frostbrand_weapon".into()), None];
    let r = simulate(&d, &c).unwrap();
    let swings = source(&r, "auto_attack").casts;
    let fb = source(&r, "frostbrand_weapon");
    assert!(
        (fb.hits / swings - 0.30).abs() < 0.03,
        "{}",
        fb.hits / swings
    );
    close(fb.damage / fb.hits, 169.0);
}

#[test]
fn windfury_weapon_procs_one_hit_in_five() {
    // 20% chance per hit: 20 s, 2 s weapon, 10 swings x 1000 iterations; each proc is two attacks.
    let (d, mut c) = certain(20.0, &[]);
    c.fight.iterations = 1000;
    c.weapon_poisons = [Some("windfury_weapon".into()), None];
    let r = simulate(&d, &c).unwrap();
    let swings = source(&r, "auto_attack").casts;
    let wf = source(&r, "windfury_weapon");
    let procs = wf.hits / 2.0;
    assert!((procs / swings - 0.20).abs() < 0.03, "{}", procs / swings);
}

#[test]
fn a_shock_only_rotation_casts_no_windfury_and_starts_no_flurry() {
    let (mut d, mut c) = certain(13.0, &["earth_shock"]);
    take(&mut d, &mut c, "flurry", 5);
    let r = simulate(&d, &c).unwrap();
    assert!(r.sources.iter().all(|s| s.name != "windfury_weapon"));
    assert!(
        !r.buffs
            .iter()
            .any(|b| b.name.contains("flurry") && b.uptime_percent > 0.0)
    );
    assert_eq!(source(&r, "earth_shock").casts, 3.0);
}

#[test]
fn chain_lightning_is_refused_below_its_first_rank_level() {
    let (d, mut c) = certain(5.0, &["chain_lightning"]);
    c.level = 20;
    let e = simulate(&d, &c).unwrap_err();
    assert!(e.contains("first learned at level 32"), "{e}");
}

#[test]
fn maelstrom_weapon_speeds_the_bolt_after_melee_hits() {
    // Chance per hit is ppm x weapon speed / 60; rank 5 (10 ppm) on a 6 s weapon is certain.
    // Each stack cuts the cast by 20%, so the same time holds more bolts.
    let (mut d, mut c) = certain(14.0, &["lightning_bolt"]);
    c.weapon = Some(weapon(100.0, 6.0));
    let base = source(&simulate(&d, &c).unwrap(), "lightning_bolt").casts;
    take(&mut d, &mut c, "maelstrom_weapon", 5);
    let with = source(&simulate(&d, &c).unwrap(), "lightning_bolt").casts;
    assert!(with > base, "{with} <= {base}");
}

#[test]
fn lightning_overload_adds_a_half_damage_bolt() {
    // Rank 3: 30% per cast; 4 casts x 1000 iterations average 1 + 0.3 x 0.5 = 1.15 bolts' damage.
    let (mut d, mut c) = certain(3.0, &["lightning_bolt"]);
    c.fight.iterations = 4000;
    take(&mut d, &mut c, "lightning_overload", 3);
    let r = simulate(&d, &c).unwrap();
    let s = source(&r, "lightning_bolt");
    let per_cast = s.damage; // one bolt lands per 3 s fight
    assert!((per_cast - 361.5 * 1.15).abs() < 361.5 * 0.05, "{per_cast}");
}
