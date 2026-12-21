//! Hunter talents and abilities with their own rules: weaving melee abilities (Raptor Strike,
//! Mongoose Bite, Strider Kick) and the talents that act on them, traps, Summon Hawk and
//! Rapid Killing. Tables without chance, so every landed attack deals a fixed amount.

use forever_engine::{
    Access, AddTarget, Character, ClassData, UptimeWindow, derive_stats, simulate,
};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn set(d: &mut ClassData, name: &str, value: f64) {
    d.values.get_mut(name).unwrap().value = value;
}

/// Takes talents without their tree path.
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

/// Sets every effect number of a talent to `percent` per rank.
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
        }
    }
}

/// No miss, dodge or glancing blow, no crit, no armor, a level-equal target, a 3 s ranged weapon
/// and a 29 s fight with nothing in the rotation.
fn certain() -> (ClassData, Character) {
    let mut d = data();
    for name in [
        "base_miss_percent",
        "dodge_base_percent",
        "glance_base_percent",
    ] {
        set(&mut d, name, 0.0);
    }
    // Round regeneration numbers (15 + spirit / 5 per tick) for the hand calculations: they
    // test the rules, not the constants.
    set(&mut d, "spirit_regen_base", 15.0);
    set(&mut d, "spirit_regen_per_spirit", 0.2);
    let mut c =
        Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap();
    c.agility = 0.0;
    c.gear_crit_percent = 0.0;
    c.gear_hit_percent = 0.0;
    c.gear_attack_power = 0.0;
    c.weapon.as_mut().unwrap().min_damage = 100.0;
    c.weapon.as_mut().unwrap().max_damage = 100.0;
    c.ammo_dps = 0.0;
    c.quiver_haste_percent = 0.0;
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    c.talents.clear();
    c.target_level_diff = 0;
    c.fight.target_armor = 0.0;
    c.fight.duration_seconds = 29.0;
    c.fight.iterations = 3;
    (d, c)
}

/// Weaves a 300 damage, 3.8 s weapon.
fn weave(c: &mut Character) {
    c.weave = Some(
        serde_json::from_value(serde_json::json!({
            "weapon": {"min_damage": 300.0, "max_damage": 300.0, "speed": 3.8}
        }))
        .unwrap(),
    );
}

/// Weapon damage plus attack power of the 3.8 s melee weapon.
fn swing(d: &ClassData, c: &Character) -> f64 {
    let s = derive_stats(d, c).unwrap();
    300.0 + (2.0 * 60.0 + s.strength + s.agility - 20.0) / 14.0 * 3.8
}

fn row<'a>(r: &'a forever_engine::SimResult, name: &str) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn raptor_strike_replaces_the_swing_on_a_trip_hand_calculated() {
    // Swings 1.277857 s after Auto Shots at 0, 4.277857, 8.555714, 12.833571, 17.111428,
    // 21.389285 and 25.667142 s (each swing resets the shot timer): 7 swings at 1.28, 5.56,
    // 9.83, 14.11, 18.39, 22.67 and 26.94 s. Raptor Strike (6 s cooldown) is ready at the 1st,
    // 3rd, 5th and 7th (used 1.28 s, next ready at 7.28 s; 9.83 s; ...): 4 casts, 3 white swings.
    let (d, mut c) = certain();
    weave(&mut c);
    c.rotation = vec!["raptor_strike".into()];
    let base = swing(&d, &c) + 70.0; // rank 8 at level 60
    let r = simulate(&d, &c).unwrap();
    let rs = row(&r, "raptor_strike");
    close(rs.casts, 4.0);
    close(rs.hits, 4.0);
    close(rs.damage, 4.0 * base);
    close(row(&r, "Melee weave").casts, 3.0);
}

#[test]
fn raptor_strike_costs_mana_and_needs_a_weave() {
    let (d, mut c) = certain();
    c.rotation = vec!["raptor_strike".into()];
    assert!(simulate(&d, &c).unwrap_err().contains("melee weave"));
}

#[test]
fn savage_strikes_adds_crit_to_the_melee_abilities_hand_calculated() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    c.rotation = vec!["raptor_strike".into()];
    let base = swing(&d, &c) + 70.0;
    assert_eq!(row(&simulate(&d, &c).unwrap(), "raptor_strike").crits, 0.0);
    // 100 points a rank make every landed Raptor Strike a crit: 2x without Predator's Edge.
    take(&mut d, &mut c, &[("savage_strikes", 2)]);
    force(&mut d, "savage_strikes", 100.0);
    let r = simulate(&d, &c).unwrap();
    let rs = row(&r, "raptor_strike");
    close(rs.crits, 4.0);
    close(rs.damage, 4.0 * base * 2.0);
    // The white swing is not an ability: it does not crit.
    close(row(&r, "Melee weave").crits, 0.0);
}

#[test]
fn savage_strikes_is_four_percent_at_rank_two() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    c.rotation = vec!["raptor_strike".into()];
    c.fight.iterations = 5000;
    take(&mut d, &mut c, &[("savage_strikes", 2)]);
    let r = simulate(&d, &c).unwrap();
    let rs = row(&r, "raptor_strike");
    let share = rs.crits / (rs.hits + rs.crits);
    assert!((share - 0.04).abs() < 0.008, "crit share {share}");
}

#[test]
fn predators_edge_raises_melee_ability_crit_damage_hand_calculated() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    c.rotation = vec!["raptor_strike".into()];
    let base = swing(&d, &c) + 70.0;
    take(
        &mut d,
        &mut c,
        &[("savage_strikes", 2), ("predator_s_edge", 5)],
    );
    force(&mut d, "savage_strikes", 100.0);
    // Crit damage 2.0 + 30% of the 1.0 above 1: 2.3.
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "raptor_strike").damage, 4.0 * base * 2.3);
}

#[test]
fn strider_kick_deals_weapon_damage_and_speeds_the_way_back_hand_calculated() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    take(&mut d, &mut c, &[("strider_kick", 1)]);
    c.rotation = vec!["strider_kick".into()];
    let base = swing(&d, &c); // 100% weapon damage, no flat damage
    let r = simulate(&d, &c).unwrap();
    close(
        row(&r, "strider_kick").damage,
        row(&r, "strider_kick").casts * base,
    );
    close(row(&r, "strider_kick").casts, 4.0);
    // Arcane Shot with no cooldown waits until the hunter is back at range after the first
    // Auto Shot's trip. Swing at 1.277857 s; back 6.67 / (7 x 1.3) + 0.325 = 1.057967 s later
    // with the kick: 2.335824 s.
    d.abilities.get_mut("arcane_shot").unwrap().value.cooldown = 0.0;
    c.rotation = vec!["strider_kick".into(), "arcane_shot".into()];
    c.fight.duration_seconds = 5.0;
    let r = simulate(&d, &c).unwrap();
    let first = r
        .log
        .iter()
        .filter(|e| e.source == "arcane_shot" && e.event != "cast start")
        .next()
        .unwrap();
    close(first.time, 1.277857 + 1.057967);
    // The same weave without the kick in the rotation comes back 1.277857 s after the swing.
    c.rotation = vec!["arcane_shot".into()];
    let r = simulate(&d, &c).unwrap();
    let first = r
        .log
        .iter()
        .filter(|e| e.source == "arcane_shot" && e.event != "cast start")
        .next()
        .unwrap();
    close(first.time, 1.277857 * 2.0);
}

#[test]
fn mongoose_bite_waits_for_expose_prey_and_a_mark_hand_calculated() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    c.rotation = vec!["hunters_mark".into(), "mongoose_bite".into()];
    // Without the talent the bite is never enabled.
    close(row(&simulate(&d, &c).unwrap(), "mongoose_bite").casts, 0.0);
    take(&mut d, &mut c, &[("expose_prey", 2)]);
    force(&mut d, "expose_prey", 100.0);
    // Without Hunter's Mark in the rotation nothing is marked.
    c.rotation = vec!["mongoose_bite".into()];
    close(row(&simulate(&d, &c).unwrap(), "mongoose_bite").casts, 0.0);
    // The mark goes up after the first Auto Shot. The first swing (1.28 s) lands and enables
    // the bite; it is used at the 2nd swing (5.56 s, cooldown 5 s: next at 10.56 s), the 4th
    // (14.11 s; next 19.11 s) and the 6th (22.67 s; next 27.67 s). Each white swing enables
    // it again, and the 7th (26.94 s) is on cooldown: 3 bites of weapon damage plus 57.
    c.rotation = vec!["hunters_mark".into(), "mongoose_bite".into()];
    let base = swing(&d, &c) + 57.0;
    let r = simulate(&d, &c).unwrap();
    let mb = row(&r, "mongoose_bite");
    close(mb.casts, 3.0);
    close(mb.damage, 3.0 * base);
    close(row(&r, "Melee weave").casts, 4.0);
}

#[test]
fn lacerating_strikes_bleeds_forty_percent_of_the_bite_hand_calculated() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    take(
        &mut d,
        &mut c,
        &[("expose_prey", 2), ("lacerating_strikes", 1)],
    );
    force(&mut d, "expose_prey", 100.0);
    c.rotation = vec!["hunters_mark".into(), "mongoose_bite".into()];
    let bite = swing(&d, &c) + 57.0;
    let r = simulate(&d, &c).unwrap();
    let mb = row(&r, "mongoose_bite");
    // Bites at 5.56, 14.11 and 22.67 s. A bleed lasts 21 s in 7 ticks of 40% / 7 of the bite
    // and the next bite replaces it: ticks at 8.56 and 11.56 s, 17.11 and 20.11 s, 25.67 and
    // 28.67 s: 6 ticks.
    close(mb.casts, 3.0);
    close(mb.ticks, 6.0);
    close(mb.damage, 3.0 * bite + 6.0 * bite * 0.4 / 7.0);
}

#[test]
fn clever_traps_raises_trap_damage_hand_calculated() {
    let (mut d, mut c) = certain();
    // Immolation Trap rank 5: 690 over 15 s, no attack power share (it does not scale in
    // Forever combat logs), cast at 0 s; the 30 s cooldown ends after the fight.
    c.rotation = vec!["immolation_trap".into()];
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "immolation_trap").damage, 690.0);
    close(row(&r, "immolation_trap").ticks, 5.0);
    // Explosive Trap rank 3: 236 on average at once and 330 over 20 s in 10 ticks of 2 s.
    c.rotation = vec!["explosive_trap".into()];
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "explosive_trap").damage, 236.0 + 330.0);
    take(&mut d, &mut c, &[("clever_traps", 2)]);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "explosive_trap").damage, (236.0 + 330.0) * 1.3);
    c.rotation = vec!["immolation_trap".into()];
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "immolation_trap").damage, 690.0 * 1.3);
}

#[test]
fn traps_share_one_cooldown_hand_calculated() {
    let (d, mut c) = certain();
    c.rotation = vec!["explosive_trap".into(), "immolation_trap".into()];
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "explosive_trap").casts, 1.0);
    close(row(&r, "immolation_trap").casts, 0.0);
}

#[test]
fn summon_hawk_shares_the_arcane_shot_cooldown_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("summon_hawk", 1)]);
    c.rotation = vec!["summon_hawk".into()];
    // Like Serpent Sting it is not recast over its running damage: casts at 0 s and at 18 s,
    // when the first hawk's last tick (18 s, 6 ticks of 82 / 6) has just ended; 3 more ticks
    // by 27 s: 9 ticks.
    let r = simulate(&d, &c).unwrap();
    let h = row(&r, "summon_hawk");
    close(h.casts, 2.0);
    close(h.ticks, 9.0);
    close(h.damage, 9.0 * 82.0 / 6.0);
    // With Arcane Shot first, the hawk never comes up: one shared 6 s cooldown.
    c.rotation = vec!["arcane_shot".into(), "summon_hawk".into()];
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "arcane_shot").casts, 5.0);
    close(row(&r, "summon_hawk").casts, 0.0);
}

#[test]
fn rapid_killing_boosts_the_next_shot_after_a_kill_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("rapid_killing", 2)]);
    c.rotation = vec!["arcane_shot".into()];
    c.fight.duration_seconds = 10.0;
    // An add the hunter attacks until 3 s dies then. Arcane Shot at 0 s (on the add) is
    // unchanged; the first one after the kill (6 s, cooldown) deals 20% more.
    let mut wave = UptimeWindow::new(3.0, Access::None);
    wave.add = Some(AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![wave, UptimeWindow::new(10.0, Access::All)];
    let hit = 196.0 + 0.1 * derive_stats(&d, &c).unwrap().attack_power;
    let r = simulate(&d, &c).unwrap();
    let shots: Vec<_> = r
        .log
        .iter()
        .filter(|e| e.source == "arcane_shot" && e.event == "hit")
        .collect();
    assert_eq!(shots.len(), 2);
    close(shots[0].damage, hit);
    close(shots[1].damage, hit * 1.2);
    // Without a kill (a lone boss) it changes nothing.
    c.fight.uptime.clear();
    let with = simulate(&d, &c).unwrap();
    c.talents.clear();
    let without = simulate(&d, &c).unwrap();
    close(with.dps_mean, without.dps_mean);
}

fn kill_window(c: &mut Character, until: f64, end: f64) {
    let mut wave = UptimeWindow::new(until, Access::None);
    wave.add = Some(AddTarget {
        level_diff: 0,
        armor: 0.0,
        others: 0,
        boss_in_reach: false,
        health: None,
    });
    c.fight.uptime = vec![wave, UptimeWindow::new(end, Access::All)];
}

#[test]
fn rapid_killing_runs_out_after_twenty_seconds_and_is_used_by_one_shot() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("rapid_killing", 2)]);
    c.rotation = vec!["arcane_shot".into()];
    let hit = 196.0 + 0.1 * derive_stats(&d, &c).unwrap().attack_power;
    // Shots every 6 s, the add dies at 3 s: the shot at 6 s is boosted, those at 12 and 18 s
    // are not (the one boost is used up).
    c.fight.duration_seconds = 20.0;
    kill_window(&mut c, 3.0, 20.0);
    let r = simulate(&d, &c).unwrap();
    let dmg: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "arcane_shot" && e.event == "hit")
        .map(|e| e.damage)
        .collect();
    assert_eq!(dmg.len(), 4);
    close(dmg[1], hit * 1.2);
    close(dmg[2], hit);
    close(dmg[3], hit);
    // A 30 s cooldown: the shot at 30 s is after the 20 s window (3 + 20 = 23 s): no boost.
    d.abilities.get_mut("arcane_shot").unwrap().value.cooldown = 30.0;
    c.fight.duration_seconds = 40.0;
    kill_window(&mut c, 3.0, 40.0);
    let r = simulate(&d, &c).unwrap();
    let dmg: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "arcane_shot" && e.event == "hit")
        .map(|e| e.damage)
        .collect();
    assert_eq!(dmg.len(), 2);
    close(dmg[1], hit);
}

#[test]
fn a_trap_comes_back_after_its_thirty_second_cooldown() {
    let (d, mut c) = certain();
    c.rotation = vec!["immolation_trap".into()];
    c.fight.duration_seconds = 29.9;
    close(
        row(&simulate(&d, &c).unwrap(), "immolation_trap").casts,
        1.0,
    );
    c.fight.duration_seconds = 30.5;
    close(
        row(&simulate(&d, &c).unwrap(), "immolation_trap").casts,
        2.0,
    );
}

#[test]
fn explosive_trap_ticks_ten_times_over_twenty_seconds() {
    let (d, mut c) = certain();
    c.rotation = vec!["explosive_trap".into()];
    // 20 s in 2 s ticks (client spell page) is 10 ticks, each 330 / 10.
    let r = simulate(&d, &c).unwrap();
    let t = row(&r, "explosive_trap");
    close(t.ticks, 10.0);
    close(t.damage, 236.0 + 330.0);
}

#[test]
fn a_mongoose_bite_rolls_expose_prey_again_hand_calculated() {
    let (mut d, mut c) = certain();
    weave(&mut c);
    take(&mut d, &mut c, &[("expose_prey", 2)]);
    force(&mut d, "expose_prey", 100.0);
    d.abilities.get_mut("mongoose_bite").unwrap().value.cooldown = 0.5;
    c.rotation = vec!["hunters_mark".into(), "mongoose_bite".into()];
    // The first swing (white, 1.28 s) enables the bite; every bite lands and enables it
    // again, so swings 2 to 7 are bites. If a bite did not roll, only one would be.
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "mongoose_bite").casts, 6.0);
    close(row(&r, "Melee weave").casts, 1.0);
}

#[test]
fn strider_kick_holds_back_aimed_shot_and_multi_shot_hand_calculated() {
    // The kick at 1.277857 s puts the group on 8 s (hotfix 4 Dec 2026): nothing from the
    // group before 9.277857 s. (The kick takes the next trip at 9.83 s, so no shot follows.)
    for shot in ["multi_shot", "aimed_shot"] {
        let (mut d, mut c) = certain();
        weave(&mut c);
        take(&mut d, &mut c, &[("strider_kick", 1)]);
        c.rotation = vec!["strider_kick".into(), shot.into()];
        let r = simulate(&d, &c).unwrap();
        assert!(
            r.log
                .iter()
                .filter(|e| e.source == shot)
                .all(|e| e.time >= 1.277857 + 8.0 - 1e-6)
        );
    }
}

#[test]
fn a_shot_holds_back_strider_kick_for_the_shots_cooldown_hand_calculated() {
    // The other direction of the group (the kick holding back the shot is pinned above):
    // the kick's own cooldown is cut to 0.5 s and Aimed Shot's raised to 20 s, so the kick
    // takes the first melee window (1.28 s), Aimed Shot the first range window (cast from
    // 2.34 s, lands at 4.34 s) and the next kick must wait out the shot's 20 s group time.
    let (mut d, mut c) = certain();
    weave(&mut c);
    take(&mut d, &mut c, &[("strider_kick", 1)]);
    d.abilities.get_mut("strider_kick").unwrap().value.cooldown = 0.5;
    d.abilities.get_mut("aimed_shot").unwrap().value.cooldown = 20.0;
    c.rotation = vec!["aimed_shot".into(), "strider_kick".into()];
    c.fight.duration_seconds = 45.0;
    let r = simulate(&d, &c).unwrap();
    let times = |name: &str| -> Vec<f64> {
        r.log
            .iter()
            .filter(|e| e.source == name && e.event != "cast start")
            .map(|e| e.time)
            .collect()
    };
    let shot = times("aimed_shot");
    let kicks = times("strider_kick");
    close(kicks[0], 1.277857);
    assert!(!shot.is_empty() && shot[0] < 5.0, "{shot:?}");
    // The kick windows at about 9.8 s and 18.4 s pass while the shot holds the group, and
    // each later shot takes the group again before the kick can: the kick never comes back.
    close(kicks.len() as f64, 1.0);
    assert!(shot[1] >= shot[0] + 20.0 - 1e-6, "{shot:?}");
}

#[test]
fn melee_abilities_meet_armor_dodge_and_miss_hand_calculated() {
    // Armor constant 400 + 85 x 60 = 5500: 5500 armor halves the damage. The constant is a
    // placeholder (Classic's level 60 value is 5882.5), so 5500 is only this data's half.
    let (d, mut c) = certain();
    weave(&mut c);
    c.rotation = vec!["raptor_strike".into()];
    let base = swing(&d, &c) + 70.0;
    c.fight.target_armor = 5500.0;
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "raptor_strike").damage, 4.0 * base * 0.5);
    // Every attack dodged or missed: the casts, cooldown and mana are spent, no damage.
    for name in ["dodge_base_percent", "base_miss_percent"] {
        let (mut d, mut c) = certain();
        weave(&mut c);
        c.rotation = vec!["raptor_strike".into()];
        set(&mut d, name, 100.0);
        let r = simulate(&d, &c).unwrap();
        let rs = row(&r, "raptor_strike");
        close(rs.casts, 4.0);
        close(rs.damage, 0.0);
        close(rs.dodges + rs.misses, 4.0);
    }
}

/// Fixed-seed golden: a weaving Survival hunter with Expose Prey, Lacerating Strikes and
/// the melee abilities against the example fight.
#[test]
fn survival_weave_golden() {
    let mut d = data();
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    c.talents.clear();
    weave(&mut c);
    take(
        &mut d,
        &mut c,
        &[
            ("savage_strikes", 2),
            ("predator_s_edge", 5),
            ("expose_prey", 2),
            ("lacerating_strikes", 1),
            ("strider_kick", 1),
        ],
    );
    c.rotation = vec![
        "hunters_mark".into(),
        "serpent_sting".into(),
        "raptor_strike".into(),
        "mongoose_bite".into(),
        "aimed_shot".into(),
        "arcane_shot".into(),
    ];
    let a = simulate(&d, &c).unwrap();
    assert_eq!(a.dps_mean, simulate(&d, &c).unwrap().dps_mean);
    assert!(row(&a, "mongoose_bite").casts > 0.0);
    assert!(row(&a, "mongoose_bite").ticks > 0.0);
    assert!(
        (a.dps_mean - 94.49192112006139).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

#[test]
fn unleashed_fury_raises_summon_hawk_damage_hand_calculated() {
    let (mut d, mut c) = certain();
    take(&mut d, &mut c, &[("summon_hawk", 1), ("unleashed_fury", 5)]);
    c.rotation = vec!["summon_hawk".into()];
    // 9 ticks of 82 / 6, +15%.
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "summon_hawk").damage, 9.0 * 82.0 / 6.0 * 1.15);
}

/// A happy cat that swings every `swing` seconds and casts the listed abilities, with fixed
/// ability damage (50 for Claw, 90 for Bite), on a table without chance.
fn with_pet(abilities: &[&str], swing: f64) -> (ClassData, Character, f64) {
    let (mut d, mut c) = certain();
    for (k, v) in [
        ("pet_claw_min", 50.0),
        ("pet_claw_max", 50.0),
        ("pet_bite_min", 90.0),
        ("pet_bite_max", 90.0),
    ] {
        set(&mut d, k, v);
    }
    c.pet = Some(
        serde_json::from_value(serde_json::json!({
            "family": "cat", "swing_seconds": swing, "abilities": abilities
        }))
        .unwrap(),
    );
    let m = d.values["pet_family_damage_cat"].value * d.values["pet_happiness_happy"].value;
    (d, c, m)
}

#[test]
fn pet_claw_costs_focus_and_deals_its_rank_damage_hand_calculated() {
    // Swing every 2 s: 15 attack times (0 to 28 s). Claw costs 25 Focus and 20 regenerate
    // between attacks, so 150 Focus never runs out (55 left): 15 Claws of 50 x modifiers.
    let (d, c, m) = with_pet(&["claw"], 2.0);
    let r = simulate(&d, &c).unwrap();
    let claw = row(&r, "Pet claw");
    close(claw.casts, 15.0);
    close(claw.hits, 15.0);
    close(claw.damage, 15.0 * 50.0 * m);
    // The white attack is still there.
    close(row(&r, "Pet").casts, 15.0);
}

#[test]
fn pet_focus_runs_dry_and_bestial_discipline_refills_it_faster_hand_calculated() {
    // Swing every 1 s: 29 attack times. Focus 150, +10 a second, Claw 25: Claws at 0 to 8 s
    // (9, 5 Focus left at 8 s), then whenever 25 has regenerated: 10, 13, 15, 18, 20, 23, 25
    // and 28 s: 17 Claws.
    let (mut d, mut c, m) = with_pet(&["claw"], 1.0);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet claw").casts, 17.0);
    close(row(&r, "Pet claw").damage, 17.0 * 50.0 * m);
    // Bestial Discipline rank 2: 12 Focus a second. Claws at 0 to 9 s (10), then 11, 13, 15,
    // 17, 19, 21, 23, 25 and 28 s (9): 19 Claws.
    take(&mut d, &mut c, &[("bestial_discipline", 2)]);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet claw").casts, 19.0);
    close(row(&r, "Pet claw").damage, 19.0 * 50.0 * m);
}

#[test]
fn pet_bite_has_a_cooldown_and_the_first_listed_ability_goes_first_hand_calculated() {
    // Bite 35 Focus, 10 s cooldown: at 0, 10 and 20 s; Claw at the 12 other attack times
    // (2 to 8, 12 to 18, 22 to 28 s). Focus never runs out (25 left at the end).
    let (d, c, m) = with_pet(&["bite", "claw"], 2.0);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet bite").casts, 3.0);
    close(row(&r, "Pet bite").damage, 3.0 * 90.0 * m);
    close(row(&r, "Pet claw").casts, 12.0);
    close(row(&r, "Pet claw").damage, 12.0 * 50.0 * m);
}

#[test]
fn pet_abilities_meet_armor_hand_calculated() {
    let (d, mut c, m) = with_pet(&["claw"], 2.0);
    c.fight.target_armor = 5500.0;
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet claw").damage, 15.0 * 50.0 * m * 0.5);
}

#[test]
fn pet_abilities_are_off_unless_listed_and_must_exist() {
    let (d, mut c, _) = with_pet(&[], 2.0);
    let r = simulate(&d, &c).unwrap();
    assert!(r.sources.iter().all(|s| !s.name.starts_with("Pet ")));
    c.pet.as_mut().unwrap().abilities = vec!["growl".into()];
    assert!(
        simulate(&d, &c)
            .unwrap_err()
            .contains("unknown pet ability")
    );
    c.pet.as_mut().unwrap().abilities = vec!["claw".into(), "claw".into()];
    assert!(simulate(&d, &c).unwrap_err().contains("twice"));
}

#[test]
fn pet_abilities_take_each_damage_modifier_once_hand_calculated() {
    // Unleashed Fury 5 (+15%), Focused Fire 2 (+2%) and Bestial Wrath (+50% for 18 s, cast at
    // 0 s after the pet's first attack): Claws at 0 and 18 to 28 s (7) at x1, those at 2 to 16 s
    // (8) at x1.5.
    let (mut d, mut c, m) = with_pet(&["claw"], 2.0);
    take(
        &mut d,
        &mut c,
        &[
            ("unleashed_fury", 5),
            ("focused_fire", 2),
            ("bestial_wrath", 1),
        ],
    );
    c.rotation = vec!["bestial_wrath".into()];
    let r = simulate(&d, &c).unwrap();
    let claw = row(&r, "Pet claw");
    close(claw.casts, 15.0);
    close(claw.damage, 50.0 * m * 1.15 * 1.02 * (7.0 + 8.0 * 1.5));
}

#[test]
fn pet_ability_priority_and_short_focus_hand_calculated() {
    // Swing every 2 s, Claw first: Claw takes every attack, Bite never gets Focus to itself.
    let (d, c, _) = with_pet(&["claw", "bite"], 2.0);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet claw").casts, 15.0);
    close(row(&r, "Pet bite").casts, 0.0);
    // Swing every 1 s, Bite first: Bite at 0 s, Claws at 1 to 7 s, Focus short from 8 s.
    // At 10 s Bite is ready but 15 Focus is short for both; at 11 s there are 25: Bite
    // (35) is skipped for Claw. Claws then come at 9, 11, 14, 16, 19, 21, 24, 26 and 29 s:
    // 1 Bite and 7 + 9 = 16 Claws.
    let (d, c, m) = with_pet(&["bite", "claw"], 1.0);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet bite").casts, 1.0);
    close(row(&r, "Pet claw").casts, 16.0);
    close(row(&r, "Pet claw").damage, 16.0 * 50.0 * m);
    close(row(&r, "Pet bite").damage, 90.0 * m);
}

#[test]
fn pet_abilities_roll_the_yellow_table_hand_calculated() {
    // Every attack dodged, then missed: the Focus is spent, nothing lands.
    for name in ["dodge_base_percent", "base_miss_percent"] {
        let (mut d, c, _) = with_pet(&["claw"], 2.0);
        set(&mut d, name, 100.0);
        let r = simulate(&d, &c).unwrap();
        let claw = row(&r, "Pet claw");
        close(claw.casts, 15.0);
        close(claw.damage, 0.0);
        close(claw.dodges + claw.misses, 15.0);
    }
    // Every landed attack crits: the pet's crit damage on 50.
    let (d, mut c, m) = with_pet(&["claw"], 2.0);
    c.gear_crit_percent = 100.0;
    let crit = d.values["pet_crit_damage_multiplier"].value;
    let r = simulate(&d, &c).unwrap();
    let claw = row(&r, "Pet claw");
    close(claw.crits, 15.0);
    close(claw.damage, 15.0 * 50.0 * m * crit);
}

#[test]
fn a_crit_of_a_pet_ability_starts_frenzy_hand_calculated() {
    // All white attacks glance (no crit) and every Claw crits; Focus is never short. Frenzy 5
    // (100% chance, +30% speed): the attacks come 2 / 1.3 s apart, 19 of them (0 to 27.69 s)
    // instead of 15.
    let (mut d, mut c, _) = with_pet(&["claw"], 2.0);
    set(&mut d, "glance_base_percent", 100.0);
    set(&mut d, "pet_focus_regen", 100.0);
    c.gear_crit_percent = 100.0;
    close(row(&simulate(&d, &c).unwrap(), "Pet claw").casts, 15.0);
    take(&mut d, &mut c, &[("frenzy", 5)]);
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet claw").crits, 19.0);
    close(row(&r, "Pet").crits, 0.0);
}

#[test]
fn pet_focus_stops_at_the_cap_hand_calculated() {
    // The pet cannot attack until 20 s in a 40 s fight: it has 150 Focus then, not
    // 150 + 200. Swinging every 1 s from 20 s to 40 s (21 attacks), Claw (25) is cast at
    // offsets 0 to 8, 10, 13, 15, 18 and 20 s: 14 Claws. Without a cap all 21 would be affordable.
    let (d, mut c, _) = with_pet(&["claw"], 1.0);
    c.fight.duration_seconds = 40.0;
    c.fight.uptime = vec![
        UptimeWindow::new(20.0, Access::None),
        UptimeWindow::new(40.0, Access::All),
    ];
    let r = simulate(&d, &c).unwrap();
    close(row(&r, "Pet claw").casts, 14.0);
}

/// Fixed-seed golden: the example hunter with a pet that casts Bite and Claw.
#[test]
fn pet_bite_and_claw_golden() {
    let d = data();
    let mut c = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-60-pet.json"
    ))
    .unwrap();
    c.pet.as_mut().unwrap().abilities = vec!["bite".into(), "claw".into()];
    let a = simulate(&d, &c).unwrap();
    assert_eq!(a.dps_mean, simulate(&d, &c).unwrap().dps_mean);
    // Every attack of every row is one of the outcomes.
    for name in ["Pet", "Pet bite", "Pet claw"] {
        let s = row(&a, name);
        close(s.casts, s.hits + s.crits + s.misses + s.dodges + s.glances);
        assert!(s.casts > 0.0);
    }
    assert!(
        (a.dps_mean - 178.1717860339208).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}
