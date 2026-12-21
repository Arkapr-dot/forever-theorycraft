use forever_engine::{Character, ClassData, derive_stats};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/priest/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/priest/talents.json"))
        .unwrap()
}

fn priest(extra: &str) -> Character {
    Character::from_json(&format!(
        r#"{{"class": "priest", "race": "human", {extra}}}"#
    ))
    .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn human_priest_level_1() {
    let s = derive_stats(&data(), &priest(r#""level": 1"#)).unwrap();
    // Classic row: 20 str, 20 agi, 20 sta, 22 int, 24 spi, 31 health, 110 mana.
    close(s.strength, 20.0);
    close(s.spirit, 24.0 * 1.1);
    // 31 + 20 stamina (first 20 count 1 each)
    close(s.health, 51.0);
    // 110 + 20 + (22 - 20) * 15
    close(s.mana, 160.0);
    // 1 * 20 - 10
    close(s.attack_power, 10.0);
    // 22 / 59.5 + 1 (Human Ruthless), equal level
    close(s.crit_percent, 22.0 / 59.5 + 1.0);
    close(s.miss_percent, 4.0);
    close(s.hit_cap_percent, 4.0);
}

#[test]
fn human_priest_level_60_with_gear_against_boss() {
    let c = priest(
        r#""level": 60, "intellect": 100, "gear_crit_percent": 5, "gear_hit_percent": 4, "target_level_diff": 3"#,
    );
    let s = derive_stats(&data(), &c).unwrap();
    // Classic row: 120 int, 131 spirit, 1387 health, 1436 mana; 50 stamina.
    close(s.health, 1387.0 + 20.0 + 30.0 * 10.0);
    // 1436 + 20 + (220 - 20) * 15
    close(s.mana, 1436.0 + 20.0 + 200.0 * 15.0);
    // 220 / 59.5 + (5 gear + 1 Human) - 3 level suppression
    close(s.crit_percent, 220.0 / 59.5 + 6.0 - 3.0);
    // 4 + 2 * 1 + 11 = 17 at +3; 4 hit leaves 13; cap is 17 (no 1% floor in Forever)
    close(s.miss_percent, 13.0);
    close(s.hit_cap_percent, 17.0);
    // wand speed 1.5 s, no haste
    close(s.attack_interval, 1.5);
}

#[test]
fn hit_stops_at_zero_miss() {
    let c = priest(r#""level": 60, "gear_hit_percent": 20, "target_level_diff": 3"#);
    close(derive_stats(&data(), &c).unwrap().miss_percent, 0.0);
}

#[test]
fn every_class_race_has_60_levels() {
    for (id, r) in &data().races {
        assert_eq!(r.levels.len(), 60, "{id}");
    }
}

#[test]
fn talent_tree_loads_with_valid_tiers_and_prerequisites() {
    let d = data();
    let tree = d.talents.as_ref().unwrap();
    assert_eq!(tree.talents.len(), 52);
    for t in &tree.talents {
        assert!(t.tier <= 6, "{} tier {}", t.id, t.tier);
        assert!(t.col <= 3, "{} col {}", t.id, t.col);
        assert!(t.max_rank >= 1);
        assert_eq!(t.rank_texts.len() as u32, t.max_rank, "{}", t.id);
        if let Some(req) = &t.requires {
            let p = tree
                .talents
                .iter()
                .find(|p| &p.id == req)
                .unwrap_or_else(|| panic!("{} requires unknown {req}", t.id));
            assert_eq!(p.tree, t.tree, "{}", t.id);
            // Improved Mind Flay sits beside Mind Flay (same tier), as the site reports.
            assert!(p.tier <= t.tier, "{} needs a lower or equal tier", t.id);
        }
    }
    let mut trees: Vec<_> = tree.talents.iter().map(|t| t.tree.as_str()).collect();
    trees.sort();
    trees.dedup();
    assert_eq!(trees, ["Discipline", "Holy", "Shadow Magic"]);
}

#[test]
fn shadow_talents_can_be_picked() {
    // 10 points in tiers 0 to 1 open Mind Flay's tier (needs 10 points for tier 2).
    let c = priest(
        r#""level": 30, "talents": {"shadow_focus": 5, "improved_mind_blast": 5, "mind_flay": 1}"#,
    );
    derive_stats(&data(), &c).unwrap();
    let bad = priest(r#""level": 30, "talents": {"mind_flay": 1}"#);
    assert!(derive_stats(&data(), &bad).is_err());
}

/// Spell power per tick (19 Dec 2026 report, Q4) times the ticks in the duration is the share
/// the engine spreads over the damage over time.
#[test]
fn priest_dot_spell_power_is_a_share_per_tick() {
    let d = data();
    let dot = |id: &str| d.abilities[id].value.at_level(60).dot.clone().unwrap();
    // Shadow Word: Pain rank 8: 18 s / 3 s = 6 ticks at 20%.
    let swp = dot("shadow_word_pain");
    close(
        swp.duration / swp.tick_interval * 0.20,
        swp.sp_total_coefficient,
    );
    // Devouring Plague: 24 s / 3 s = 8 ticks at 10%.
    let dp = dot("devouring_plague");
    close(dp.duration / dp.tick_interval, 8.0);
    close(dp.sp_total_coefficient, 0.8);
    // Mind Flay rank 6: 3 s / 1 s = 3 ticks at 16.7% (0.501; the site rounds 50%).
    let mf = dot("mind_flay");
    close(
        mf.duration / mf.tick_interval * 0.167,
        mf.sp_total_coefficient,
    );
}
