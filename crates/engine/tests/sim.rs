use forever_engine::{
    ArmorStep, Character, ClassData, Goal, TargetWindow, derive_stats, simulate, stat_weights,
    weights_csv,
};

fn data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/hunter/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/hunter/talents.json"))
        .unwrap()
}

fn example() -> Character {
    Character::from_json(include_str!("../../../examples/lone-wolf-hunter.json")).unwrap()
}

/// Auto Shot only, no randomness: no miss, no crit, fixed weapon damage.
fn plain() -> Character {
    let mut c = example();
    c.agility = 0.0;
    c.gear_crit_percent = 0.0;
    c.gear_hit_percent = 9.0; // caps a +3 target (8% miss + 1% suppression)
    c.gear_attack_power = 0.0;
    c.weapon.as_mut().unwrap().min_damage = 100.0;
    c.weapon.as_mut().unwrap().max_damage = 100.0;
    c.ammo_dps = 0.0;
    c.quiver_haste_percent = 0.0;
    c.rotation.clear();
    c.weapon_poisons = Default::default();
    // The shortest path to Lone Wolf (10 Marksmanship points first). Hawk Eye
    // and Improved Concussive Shot add no damage; 2% talent crit is fully
    // suppressed against a +3 target, so only Lone Wolf's 15% counts here.
    c.talents = [
        ("hawk_eye", 3),
        ("improved_concussive_shot", 5),
        ("lethal_attacks", 2),
        ("lone_wolf", 1),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    c.fight.target_armor = 0.0;
    c.fight.duration_seconds = 29.0;
    c.fight.iterations = 3;
    c
}

#[test]
fn auto_shot_hand_calculated() {
    let r = simulate(&data(), &plain()).unwrap();
    // RAP = 2*60 - 20 = 100. Shot = (100 + 110/14 * 3) * 1.15 (Lone Wolf).
    // Shots at 0, 3, ..., 27 s: 10 shots in 29 s.
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    assert!((r.dps_mean - 10.0 * shot / 29.0).abs() < 1e-9);
    assert_eq!(r.sources[0].casts, 10.0);
    assert!(r.dps_std_dev < 1e-9);
}

#[test]
fn armor_reduces_physical_damage() {
    let mut c = plain();
    c.fight.target_armor = 5500.0; // equals 400 + 85 * 60, so 50% reduction
    let r = simulate(&data(), &c).unwrap();
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15 * 0.5;
    assert!((r.dps_mean - 10.0 * shot / 29.0).abs() < 1e-9);
}

#[test]
fn armor_counts_at_the_time_of_each_hit_while_debuffs_build_up() {
    let mut c = plain();
    // 5500 armor (50% reduction) until 7 s, then none: the shots at 0, 3 and
    // 6 s deal half damage, the seven from 9 s on full damage.
    c.fight.armor_ramp = vec![ArmorStep {
        until_seconds: 7.0,
        armor: 5500.0,
    }];
    let r = simulate(&data(), &c).unwrap();
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    assert!((r.dps_mean - (3.0 * 0.5 + 7.0) * shot / 29.0).abs() < 1e-9);
}

#[test]
fn same_seed_same_result_golden() {
    let a = simulate(&data(), &example()).unwrap();
    let b = simulate(&data(), &example()).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    // Golden value: update deliberately when the model or data changes.
    assert!((a.dps_mean - GOLDEN_DPS).abs() < 1e-6, "dps {}", a.dps_mean);
}

// Moved when shots began to crit only after they land (two rolls).
const GOLDEN_DPS: f64 = 208.77188471075553;

#[test]
fn no_mana_means_no_abilities_with_cost() {
    let mut c = example();
    c.mana = 0.0;
    c.mp5 = 0.0;
    let r = simulate(&data(), &c).unwrap();
    assert!(r.sources[1..].iter().all(|s| s.casts == 0.0));
    assert!(r.sources[0].casts > 0.0);
}

/// One ability alone, no randomness: no miss, no crit, fixed weapon damage.
fn solo(ability: &str, seconds: f64) -> Character {
    let mut c = plain();
    c.mana = 100_000.0;
    c.rotation = vec![ability.into()];
    c.fight.duration_seconds = seconds;
    c
}

fn source<'a>(
    r: &'a forever_engine::SimResult,
    name: &str,
) -> &'a forever_engine::sim::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn aimed_shot_uses_normalized_speed_hand_calculated() {
    // Weapon speed is 3.0, but attack power scales with 2.8 for Aimed Shot.
    // (100 weapon + 100 / 14 * 2.8 + 350 bonus) * 1.15 Lone Wolf, cast at 0, lands at 2.0.
    let r = simulate(&data(), &solo("aimed_shot", 2.5)).unwrap();
    let expected = (100.0 + 100.0 / 14.0 * 2.8 + 350.0) * 1.15;
    assert!((source(&r, "aimed_shot").damage - expected).abs() < 1e-9);
}

#[test]
fn auto_shot_keeps_firing_during_an_aimed_shot_cast() {
    let mut c = solo("aimed_shot", 8.0);
    c.weapon.as_mut().unwrap().speed = 1.0; // shots at 0, 1, 2 s: one must land inside the first cast
    let r = simulate(&data(), &c).unwrap();
    let cast_start = r
        .log
        .iter()
        .find(|e| e.source == "aimed_shot" && e.event == "cast start")
        .unwrap()
        .time;
    // The shot due 1 s into the cast must fire on time, not when the cast or GCD ends.
    assert!(
        r.log
            .iter()
            .any(|e| e.source == "auto_shot" && (e.time - (cast_start + 1.0)).abs() < 1e-9),
        "Auto Shot inside the 2 s cast was late or missing"
    );
}

#[test]
fn aimed_and_multi_share_one_cooldown() {
    let mut c = solo("aimed_shot", 12.0);
    c.rotation = vec!["aimed_shot".into(), "multi_shot".into()];
    let r = simulate(&data(), &c).unwrap();
    let starts: Vec<f64> = r
        .log
        .iter()
        .filter(|e| {
            (e.source == "aimed_shot" || e.source == "multi_shot") && e.event == "cast start"
        })
        .map(|e| e.time)
        .collect();
    // Aimed Shot at 0, then the next shot only after the shared 6 s cooldown.
    assert!(starts[0].abs() < 1e-9);
    assert!(starts[1] >= 6.0 - 1e-9, "second shot at {}", starts[1]);
}

#[test]
fn serpent_sting_scales_with_attack_power_hand_calculated() {
    // 5 ticks of (675 / 5 + 0.15 / 5 * 100 RAP) * 1.15 Lone Wolf; no armor, no crit.
    let r = simulate(&data(), &solo("serpent_sting", 16.0)).unwrap();
    let expected = 5.0 * (675.0 / 5.0 + 0.15 / 5.0 * 100.0) * 1.15;
    assert!((source(&r, "serpent_sting").damage - expected).abs() < 1e-9);
    assert_eq!(source(&r, "serpent_sting").ticks, 5.0);
}

#[test]
fn arcane_shot_adds_ten_percent_attack_power() {
    let r = simulate(&data(), &solo("arcane_shot", 1.0)).unwrap();
    let expected = (196.0 + 0.10 * 100.0) * 1.15;
    assert!((source(&r, "arcane_shot").damage - expected).abs() < 1e-9);
}

#[test]
fn weights_are_positive_and_hit_is_zero_when_capped() {
    let mut c = example();
    c.fight.iterations = 300;
    let w = stat_weights(&data(), &c).unwrap();
    let get = |n: &str| {
        w.weights
            .iter()
            .find(|x| x.stat == n)
            .unwrap()
            .dps_per_point
    };
    assert!(get("agility") > 0.0);
    assert!(get("ranged_attack_power") > 0.0);
    assert!(get("crit_percent") > 0.0);
    assert!(weights_csv(&w).starts_with("stat,step,"));

    let mut capped = plain();
    capped.gear_hit_percent = 20.0;
    let w = stat_weights(&data(), &capped).unwrap();
    assert_eq!(w.weights[3].dps_per_point, 0.0);
}

#[test]
fn a_shot_crits_only_after_it_lands() {
    // Two rolls (Forever hunter wiki, "Two-Roll System"): the crit share of all
    // shots is crit x (1 - miss), not crit.
    let mut c = plain();
    c.gear_hit_percent = 0.0;
    c.gear_crit_percent = 21.8; // 20 after the 1.8 suppression of gear crit
    c.fight.iterations = 10_000;
    let st = derive_stats(&data(), &c).unwrap();
    assert!(st.miss_percent > 5.0 && st.crit_percent > 10.0);
    let r = simulate(&data(), &c).unwrap();
    let auto = &r.sources[0];
    let shots = auto.hits + auto.crits + auto.misses;
    let expected = st.crit_percent / 100.0 * (1.0 - st.miss_percent / 100.0);
    assert!(
        (auto.crits / shots - expected).abs() < 0.004,
        "crit share {} expected {expected}",
        auto.crits / shots
    );
    assert!((auto.misses / shots - st.miss_percent / 100.0).abs() < 0.005);
}

#[test]
fn ep_measures_the_fight_goal() {
    let mut c = example();
    c.fight.iterations = 100;
    c.fight.targets = vec![TargetWindow {
        until_seconds: c.fight.duration_seconds,
        extra_targets: 2,
    }];
    let r = simulate(&data(), &c).unwrap();
    assert!(r.total_dps_mean > r.dps_mean, "Multi-Shot hits the adds");
    let all = stat_weights(&data(), &c).unwrap();
    assert!((all.base_dps - r.total_dps_mean).abs() < 1e-9);
    c.fight.goal = Goal::Boss;
    let boss = stat_weights(&data(), &c).unwrap();
    assert!((boss.base_dps - r.dps_mean).abs() < 1e-9);
}

#[test]
fn night_elf_hunter_60_golden() {
    let c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    let a = simulate(&data(), &c).unwrap();
    let b = simulate(&data(), &c).unwrap();
    assert_eq!(a.dps_mean, b.dps_mean);
    assert!(
        (a.dps_mean - NIGHT_ELF_DPS).abs() < 1e-6,
        "dps {}",
        a.dps_mean
    );
}

// Moved when shots began to crit only after they land (two rolls).
const NIGHT_ELF_DPS: f64 = 120.23637716291296;

#[test]
fn night_elf_hunter_onyxia_golden() {
    let c = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-onyxia.json"
    ))
    .unwrap();
    assert_eq!(c.boss.as_deref(), Some("onyxia"));
    let r = simulate(&data(), &c).unwrap();
    // In the air 160.7 to 410.48 s only ranged attacks; nothing for 10 s at the pull,
    // 6 s of landing and 7 fears of 3 s in phase 3: 37 s.
    assert!(
        (r.ranged_only_percent - 100.0 * 249.78 / 607.0).abs() < 1e-9,
        "ranged {}",
        r.ranged_only_percent
    );
    assert!(
        (r.uptime_percent - 100.0 * (607.0 - 249.78 - 37.0) / 607.0).abs() < 1e-9,
        "uptime {}",
        r.uptime_percent
    );
    assert!((r.dps_mean - ONYXIA_DPS).abs() < 1e-6, "dps {}", r.dps_mean);
}

// Moved when shots began to crit only after they land (two rolls).
const ONYXIA_DPS: f64 = 89.99378458718644;

#[test]
fn a_cast_fails_when_the_target_leaves_reach_before_it_lands() {
    use forever_engine::{Access, UptimeWindow};
    let mut c = plain();
    c.rotation = vec!["aimed_shot".into()];
    c.fight.precast_percent = 0.0;
    c.fight.duration_seconds = 6.0;
    c.fight.iterations = 1;
    // The 2 s Aimed Shot starts at 0 s; the target is gone from 1 to 3 s, so it
    // fails at 2 s, costs nothing and is cast again at 3 s, landing at 5 s.
    c.fight.uptime = vec![
        UptimeWindow::new(1.0, Access::All),
        UptimeWindow::new(3.0, Access::None),
    ];
    let r = simulate(&data(), &c).unwrap();
    let aimed: Vec<_> = r.log.iter().filter(|e| e.source == "aimed_shot").collect();
    let events: Vec<(f64, &str)> = aimed.iter().map(|e| (e.time, e.event.as_str())).collect();
    assert_eq!(events[0], (0.0, "cast start"));
    assert_eq!(events[1], (2.0, "cast failed"));
    assert_eq!(events[2], (3.0, "cast start"));
    assert_eq!(events[3].0, 5.0);
    assert!(aimed[3].damage > 0.0);
    let s = r.sources.iter().find(|s| s.name == "aimed_shot").unwrap();
    assert_eq!(s.casts, 1.0);
}

#[test]
fn access_windows_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    let mut c = plain();
    c.fight.uptime = vec![
        UptimeWindow::new(10.0, Access::None),
        UptimeWindow::new(20.0, Access::Ranged),
    ];
    let r = simulate(&data(), &c).unwrap();
    // Nothing can be hit before 10 s, so Auto Shot starts there; a hunter shoots
    // in full while only ranged attacks are possible: 10, 13, ..., 28 s.
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    assert!((r.dps_mean - 7.0 * shot / 29.0).abs() < 1e-9);
    assert!((r.uptime_percent - 100.0 * 9.0 / 29.0).abs() < 1e-9);
    assert!((r.ranged_only_percent - 100.0 * 10.0 / 29.0).abs() < 1e-9);
    // No access from 4 to 8 s: the shot due at 6 s waits until 8 s, then 11, 14, ...
    c.fight.uptime = vec![
        UptimeWindow::new(4.0, Access::All),
        UptimeWindow::new(8.0, Access::None),
    ];
    let r = simulate(&data(), &c).unwrap();
    let times: Vec<f64> = r.log.iter().map(|e| e.time).collect();
    assert_eq!(
        times,
        [0.0, 3.0, 8.0, 11.0, 14.0, 17.0, 20.0, 23.0, 26.0, 29.0]
    );
    // A window that runs to the fight's end (29 s) holds at the end too: the shot
    // held since 20 s does not fire at 29 s.
    c.fight.uptime = vec![
        UptimeWindow::new(20.0, Access::All),
        UptimeWindow::new(29.0, Access::None),
    ];
    let r = simulate(&data(), &c).unwrap();
    let times: Vec<f64> = r.log.iter().map(|e| e.time).collect();
    assert_eq!(times, [0.0, 3.0, 6.0, 9.0, 12.0, 15.0, 18.0]);
    // An older file's window with factor 0 means no access.
    c.fight.uptime = vec![UptimeWindow::factor(10.0, 0.0)];
    assert_eq!(c.fight.access(5.0), Access::None);
    assert_eq!(c.fight.damage_factor(5.0), 1.0);
}

#[test]
fn double_damage_window_hand_calculated() {
    let mut c = plain();
    c.fight.uptime = vec![forever_engine::UptimeWindow::factor(10.0, 2.0)];
    let r = simulate(&data(), &c).unwrap();
    // Shots at 0, 3, 6, 9 s deal double; 12 to 27 s (6 shots) normal: 14 shot-equivalents.
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    assert!((r.dps_mean - 14.0 * shot / 29.0).abs() < 1e-9);
    assert!((r.uptime_percent - 100.0).abs() < 1e-9);
}

#[test]
fn progress_reaches_the_total_and_keeps_the_result() {
    use forever_engine::{simulate_with_progress, stat_weights_with_progress};
    let c = example();
    let mut seen = Vec::new();
    let r = simulate_with_progress(&data(), &c, &mut |d, t| seen.push((d, t))).unwrap();
    let n = c.fight.iterations as u64;
    assert_eq!(seen.last(), Some(&(n, n)));
    assert!(seen.len() <= 101 && seen.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(r.dps_mean, simulate(&data(), &c).unwrap().dps_mean);

    let mut last = (0, 0);
    let w = stat_weights_with_progress(&data(), &c, &mut |d, t| last = (d, t)).unwrap();
    // The base fights plus one copy per weighted stat.
    let total = n * (w.weights.len() as u64 + 1);
    assert_eq!(last, (total, total));
    assert_eq!(w.base_dps, stat_weights(&data(), &c).unwrap().base_dps);
}

#[test]
fn dps_timeline_adds_up_to_the_mean_damage() {
    // 607 s against Onyxia: 121 full 5 s buckets and a 2 s one.
    let c = Character::from_json(include_str!(
        "../../../examples/night-elf-hunter-onyxia.json"
    ))
    .unwrap();
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(r.dps_timeline.len(), 122);
    let d = c.fight.duration_seconds;
    let damage: f64 = r
        .dps_timeline
        .iter()
        .enumerate()
        .map(|(i, x)| x * (d - 5.0 * i as f64).min(5.0))
        .sum();
    let mean: f64 = r.sources.iter().map(|s| s.damage).sum();
    assert!((damage - mean).abs() < 1e-6 * mean, "{damage} vs {mean}");
    // Nobody attacks during the 10 s pull delay; damage starts after it.
    assert_eq!(r.dps_timeline[0], 0.0);
    assert_eq!(r.dps_timeline[1], 0.0);
    assert!(r.dps_timeline[2] > 0.0);
}

#[test]
fn precast_lands_the_first_cast_early_hand_calculated() {
    // Aimed Shot: 2 s cast, 6 s cooldown. Half of it is cast before the pull,
    // so it lands at 1 s and its cooldown (from the start at -1 s) ends at 5 s.
    let mut c = solo("aimed_shot", 12.0);
    c.fight.precast_percent = 50.0;
    let r = simulate(&data(), &c).unwrap();
    let aimed: Vec<_> = r.log.iter().filter(|e| e.source == "aimed_shot").collect();
    assert_eq!(aimed[0].event, "cast start (precast)");
    assert!(aimed[0].time.abs() < 1e-9);
    assert!(
        (aimed[1].time - 1.0).abs() < 1e-9,
        "landed at {}",
        aimed[1].time
    );
    let starts: Vec<f64> = aimed
        .iter()
        .filter(|e| e.event == "cast start")
        .map(|e| e.time)
        .collect();
    assert!(
        (starts[0] - 5.0).abs() < 1e-9,
        "second cast at {}",
        starts[0]
    );
    assert!(
        (starts[1] - 11.0).abs() < 1e-9,
        "third cast at {}",
        starts[1]
    );
    // Casts at -1 (precast), 5 and 11 s.
    assert!((source(&r, "aimed_shot").casts - 3.0).abs() < 1e-9);
}

#[test]
fn no_precast_without_cast_time_abilities_and_bad_values_fail() {
    let mut c = solo("arcane_shot", 10.0);
    let base = simulate(&data(), &c).unwrap().dps_mean;
    c.fight.precast_percent = 50.0;
    assert_eq!(simulate(&data(), &c).unwrap().dps_mean, base);
    for bad in [-1.0, 101.0] {
        c.fight.precast_percent = bad;
        let e = simulate(&data(), &c).unwrap_err();
        assert!(
            e.contains("precast_percent must be between 0 and 100"),
            "{e}"
        );
    }
}

#[test]
fn night_elf_hunter_60_precast_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    c.fight.precast_percent = 50.0;
    let r = simulate(&data(), &c).unwrap();
    assert!(
        r.dps_mean > NIGHT_ELF_DPS,
        "precast should help: {}",
        r.dps_mean
    );
    assert!(
        (r.dps_mean - NIGHT_ELF_PRECAST_DPS).abs() < 1e-6,
        "dps {}",
        r.dps_mean
    );
}

// Moved when shots began to crit only after they land (two rolls).
const NIGHT_ELF_PRECAST_DPS: f64 = 121.04099243414245;

#[test]
fn precast_waits_for_a_no_damage_opening() {
    // No damage for the first 10 s (Onyxia's opening): the precast Aimed Shot
    // lands at 10 + 1 s, and nothing else is cast before it.
    let mut c = solo("aimed_shot", 20.0);
    c.rotation = vec!["arcane_shot".into(), "aimed_shot".into()];
    c.fight.precast_percent = 50.0;
    c.fight.uptime = vec![forever_engine::UptimeWindow::new(
        10.0,
        forever_engine::Access::None,
    )];
    let r = simulate(&data(), &c).unwrap();
    let first = r
        .log
        .iter()
        .find(|e| e.source != "auto_shot" && !e.event.starts_with("cast start"))
        .unwrap();
    assert_eq!(first.source, "aimed_shot");
    assert!((first.time - 11.0).abs() < 1e-9, "landed at {}", first.time);
}

fn adds(until: f64, extra: u32) -> Vec<forever_engine::TargetWindow> {
    vec![forever_engine::TargetWindow {
        until_seconds: until,
        extra_targets: extra,
    }]
}

#[test]
fn multi_shot_hits_adds_hand_calculated() {
    // No miss, no crit (plain), fixed weapon damage. Multi-Shot at 0 s with two adds in
    // reach: the boss and each add take (100 + 100 / 14 * 2.8 + 150) * 1.15.
    let mut c = solo("multi_shot", 1.0);
    c.fight.targets = adds(10.0, 2);
    let r = simulate(&data(), &c).unwrap();
    let hit = (100.0 + 100.0 / 14.0 * 2.8 + 150.0) * 1.15;
    let m = source(&r, "multi_shot");
    assert!((m.damage - hit).abs() < 1e-9, "boss {}", m.damage);
    assert!(
        (m.add_damage - 2.0 * hit).abs() < 1e-9,
        "adds {}",
        m.add_damage
    );
    // Total DPS counts adds, boss DPS does not.
    assert!((r.total_dps_mean - r.dps_mean - 2.0 * hit / 1.0).abs() < 1e-9);
}

#[test]
fn single_target_abilities_ignore_adds_and_no_adds_changes_nothing() {
    let mut c = solo("aimed_shot", 2.5);
    c.fight.targets = adds(10.0, 2);
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(source(&r, "aimed_shot").add_damage, 0.0);
    assert_eq!(r.total_dps_mean, r.dps_mean);
    // Three adds but Multi-Shot reaches only two of them.
    let mut c = solo("multi_shot", 1.0);
    c.fight.targets = adds(10.0, 3);
    let three = simulate(&data(), &c).unwrap();
    c.fight.targets = adds(10.0, 2);
    let two = simulate(&data(), &c).unwrap();
    assert_eq!(three.total_dps_mean, two.total_dps_mean);
}

#[test]
fn rotation_conditions_follow_the_target_count() {
    use forever_engine::stats::RotationCondition;
    // Adds from 0 to 10 s. Multi-Shot only with 2+ targets, Arcane Shot only alone.
    let mut c = solo("multi_shot", 20.0);
    c.rotation = vec!["multi_shot".into(), "arcane_shot".into()];
    c.fight.targets = adds(10.0, 1);
    c.rotation_conditions.insert(
        "multi_shot".into(),
        RotationCondition {
            min_targets: Some(2),
            max_targets: None,
            ..Default::default()
        },
    );
    c.rotation_conditions.insert(
        "arcane_shot".into(),
        RotationCondition {
            min_targets: None,
            max_targets: Some(1),
            ..Default::default()
        },
    );
    let r = simulate(&data(), &c).unwrap();
    let casts = |name: &str| -> Vec<f64> {
        r.log
            .iter()
            .filter(|e| e.source == name && (e.event == "cast start" || e.event == "hit"))
            .map(|e| e.time)
            .collect()
    };
    assert!(
        casts("multi_shot").iter().all(|&t| t < 10.0),
        "{:?}",
        casts("multi_shot")
    );
    assert!(!casts("multi_shot").is_empty());
    assert!(
        casts("arcane_shot").iter().all(|&t| t >= 10.0 - 1e-9),
        "{:?}",
        casts("arcane_shot")
    );
    assert!(!casts("arcane_shot").is_empty());
}

#[test]
fn night_elf_hunter_60_adds_golden() {
    // Two adds for the first 30 s (Multi-Shot is cast at about 22 s; later the mana is spent on
    // Arcane Shot, which is cheaper), then two adds from 80 to 100 s and from 140 to 160 s.
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    c.fight.targets = vec![
        forever_engine::TargetWindow {
            until_seconds: 30.0,
            extra_targets: 2,
        },
        forever_engine::TargetWindow {
            until_seconds: 80.0,
            extra_targets: 0,
        },
        forever_engine::TargetWindow {
            until_seconds: 100.0,
            extra_targets: 2,
        },
        forever_engine::TargetWindow {
            until_seconds: 140.0,
            extra_targets: 0,
        },
        forever_engine::TargetWindow {
            until_seconds: 160.0,
            extra_targets: 2,
        },
        forever_engine::TargetWindow {
            until_seconds: 180.0,
            extra_targets: 0,
        },
    ];
    let r = simulate(&data(), &c).unwrap();
    assert!(r.total_dps_mean > r.dps_mean);
    // Rolls against adds draw extra random numbers, so boss DPS moves a little.
    assert!(
        (r.dps_mean - NIGHT_ELF_ADDS_BOSS_DPS).abs() < 1e-6,
        "boss {}",
        r.dps_mean
    );
    assert!(
        (r.total_dps_mean - NIGHT_ELF_ADDS_TOTAL_DPS).abs() < 1e-6,
        "total {}",
        r.total_dps_mean
    );
}

// Moved when shots began to crit only after they land (two rolls).
const NIGHT_ELF_ADDS_BOSS_DPS: f64 = 120.10974142904536;
const NIGHT_ELF_ADDS_TOTAL_DPS: f64 = 123.69030696305894;

#[test]
fn adds_are_counted_when_the_cast_starts() {
    // Multi-Shot is instant: cast at 0 s with two adds in reach until 0.25 s, it hits them.
    let mut c = solo("multi_shot", 1.0);
    c.fight.targets = adds(0.25, 2);
    let r = simulate(&data(), &c).unwrap();
    let hit = (100.0 + 100.0 / 14.0 * 2.8 + 150.0) * 1.15;
    assert!((source(&r, "multi_shot").add_damage - 2.0 * hit).abs() < 1e-9);
}

#[test]
fn timeline_adds_up_to_total_dps_with_adds() {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    c.fight.targets = adds(60.0, 2);
    let r = simulate(&data(), &c).unwrap();
    let d = c.fight.duration_seconds;
    let damage: f64 = r
        .dps_timeline
        .iter()
        .enumerate()
        .map(|(i, x)| x * (d - i as f64 * 5.0).min(5.0))
        .sum();
    assert!(
        (damage / d - r.total_dps_mean).abs() < 1e-6,
        "{} vs {}",
        damage / d,
        r.total_dps_mean
    );
}

fn buff_uptime(r: &forever_engine::SimResult, name: &str) -> f64 {
    r.buffs
        .iter()
        .find(|b| b.name == name)
        .unwrap()
        .uptime_percent
}

#[test]
fn buff_uptime_hand_calculated() {
    // Rapid Fire lasts 15 s on a 300 s cooldown: cast at 0 in a 60 s fight, 15 / 60.
    let r = simulate(&data(), &solo("rapid_fire", 60.0)).unwrap();
    assert!((buff_uptime(&r, "rapid_fire") - 25.0).abs() < 1e-9);
    // Hunter's Mark lasts 120 s: it is recast the moment it ends, so it never drops.
    let r = simulate(&data(), &solo("hunters_mark", 200.0)).unwrap();
    assert!((buff_uptime(&r, "hunters_mark") - 100.0).abs() < 1e-9);
    // Only time inside the fight counts: 120 s of mark in a 60 s fight is 100%.
    let r = simulate(&data(), &solo("hunters_mark", 60.0)).unwrap();
    assert!((buff_uptime(&r, "hunters_mark") - 100.0).abs() < 1e-9);
    // Abilities without a buff are not listed.
    assert!(r.buffs.iter().all(|b| b.name != "auto_shot"));
}

#[test]
fn aimed_shot_rank_follows_level_hand_calculated() {
    // Plain hunter, no miss, no crit: damage = (100 weapon + 100 / 14 * 2.8 + rank bonus) * 1.15.
    // Rank bonus by level: 40 (20), 70 (28), 115 (36), 185 (44), 260 (52), 350 (60).
    let mut c = solo("aimed_shot", 2.5);
    c.target_level_diff = 0;
    c.gear_hit_percent = 5.0; // no misses against an equal-level target
    c.gear_crit_percent = -50.0; // no crits
    for (level, bonus) in [
        (20, 40.0),
        (27, 40.0),
        (28, 70.0),
        (36, 115.0),
        (44, 185.0),
        (52, 260.0),
        (59, 260.0),
        (60, 350.0),
    ] {
        c.level = level;
        let r = simulate(&data(), &c).unwrap();
        let rap = forever_engine::derive_stats(&data(), &c)
            .unwrap()
            .attack_power;
        let expected = (100.0 + rap / 14.0 * 2.8 + bonus) * 1.15;
        assert!(
            (source(&r, "aimed_shot").damage - expected).abs() < 1e-9,
            "level {level}: {} vs {expected}",
            source(&r, "aimed_shot").damage
        );
    }
}

#[test]
fn buff_uptime_skips_unhittable_time_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    // Rapid Fire is cast at 0 and lasts 15 s in a 60 s fight.
    // Nothing can hit the target for the first 10 s: the cast waits until 10 s, 15 of 50 count.
    let mut c = solo("rapid_fire", 60.0);
    c.fight.uptime = vec![UptimeWindow::new(10.0, Access::None)];
    let r = simulate(&data(), &c).unwrap();
    assert!((buff_uptime(&r, "rapid_fire") - 100.0 * 15.0 / 50.0).abs() < 1e-9);
    // Ranged-only time counts like any other: 15 / 60.
    c.fight.uptime = vec![UptimeWindow::new(10.0, Access::Ranged)];
    let r = simulate(&data(), &c).unwrap();
    assert!((buff_uptime(&r, "rapid_fire") - 25.0).abs() < 1e-9);
    // Double damage counts as an ordinary second: 15 / 60.
    c.fight.uptime = vec![UptimeWindow::factor(10.0, 2.0)];
    let r = simulate(&data(), &c).unwrap();
    assert!((buff_uptime(&r, "rapid_fire") - 25.0).abs() < 1e-9);
}

#[test]
fn hittable_seconds_hand_calculated() {
    use forever_engine::{Access, Fight, UptimeWindow};
    let f = Fight {
        uptime: vec![
            UptimeWindow::new(10.0, Access::None),
            UptimeWindow::new(30.0, Access::Ranged),
        ],
        ..Fight::default()
    };
    // 0-10 s count nothing; ranged-only time and the rest count in full.
    assert!((f.hittable_seconds(0.0, 60.0) - 50.0).abs() < 1e-9);
    assert!((f.hittable_seconds(5.0, 15.0) - 5.0).abs() < 1e-9);
    assert!((f.hittable_seconds(35.0, 40.0) - 5.0).abs() < 1e-9);
    assert!(f.hittable_seconds(40.0, 35.0).abs() < 1e-9);
    assert!((f.pull_seconds() - 10.0).abs() < 1e-9);
    assert!((f.first_time_with(5.0, |a| a == Access::All) - 30.0).abs() < 1e-9);
    assert!((f.first_time_with(5.0, |a| a != Access::None) - 10.0).abs() < 1e-9);
    assert!((f.first_time_with(12.0, |a| a != Access::None) - 12.0).abs() < 1e-9);
}

#[test]
fn a_dot_ticks_in_full_while_the_target_is_out_of_reach_hand_calculated() {
    use forever_engine::{Access, UptimeWindow};
    // Serpent Sting at 0 ticks at 3, 6, 9, 12, 15 s. Nothing can reach the
    // target after 5 s, but the sting stays on it and ticks in full.
    let mut c = solo("serpent_sting", 16.0);
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::new(16.0, Access::None),
    ];
    let r = simulate(&data(), &c).unwrap();
    let full = 5.0 * (675.0 / 5.0 + 0.15 / 5.0 * 100.0) * 1.15;
    assert!((source(&r, "serpent_sting").damage - full).abs() < 1e-9);
    // Extra damage the target takes counts at each tick: double after 5 s.
    c.fight.uptime = vec![
        UptimeWindow::new(5.0, Access::All),
        UptimeWindow::factor(16.0, 2.0),
    ];
    let r = simulate(&data(), &c).unwrap();
    // The tick at 3 s is normal, the four after 5 s double: 9 of 5 tick shares.
    assert!((source(&r, "serpent_sting").damage - 9.0 / 5.0 * full).abs() < 1e-9);
}

#[test]
fn min_mana_percent_holds_a_shot_below_the_share_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    let mut c = solo("arcane_shot", 1.0);
    // Full mana is 100% of the maximum: the shot goes at 0 s.
    let at = |c: &Character, pct: f64| {
        let mut c = c.clone();
        c.rotation_conditions.insert(
            "arcane_shot".into(),
            RotationCondition {
                min_mana_percent: Some(pct),
                ..Default::default()
            },
        );
        source(&simulate(&data(), &c).unwrap(), "arcane_shot").casts
    };
    assert_eq!(at(&c, 100.0), 1.0);
    assert_eq!(at(&c, 100.5), 0.0);
    c.rotation_conditions.clear();
    assert_eq!(
        source(&simulate(&data(), &c).unwrap(), "arcane_shot").casts,
        1.0
    );
}

#[test]
fn a_chosen_lower_serpent_sting_rank_hand_calculated() {
    // Rank 6 (learned at 42): 290 damage over 15 s for 150 mana, with the same 15% RAP share.
    let mut c = solo("serpent_sting", 16.0);
    c.ability_ranks.insert("serpent_sting".into(), 42);
    let r = simulate(&data(), &c).unwrap();
    let expected = 5.0 * (290.0 / 5.0 + 0.15 / 5.0 * 100.0) * 1.15;
    assert!((source(&r, "serpent_sting").damage - expected).abs() < 1e-9);
    // 300 mana and no regen: rank 9 (250 mana) is cast once, rank 6 (150) at 0 and 15 s.
    let mut c = solo("serpent_sting", 29.0);
    c.mana = 300.0;
    c.mp5 = 0.0;
    c.spirit = 0.0;
    let top = simulate(&data(), &c).unwrap();
    assert_eq!(source(&top, "serpent_sting").casts, 1.0);
    c.ability_ranks.insert("serpent_sting".into(), 42);
    let low = simulate(&data(), &c).unwrap();
    assert_eq!(source(&low, "serpent_sting").casts, 2.0);
}

#[test]
fn a_rank_the_character_has_not_learned_is_an_error() {
    let mut c = solo("serpent_sting", 16.0);
    c.ability_ranks.insert("serpent_sting".into(), 43);
    assert!(
        simulate(&data(), &c)
            .unwrap_err()
            .contains("no rank learned at level 43")
    );
    c.level = 50;
    c.ability_ranks.insert("serpent_sting".into(), 58);
    assert!(simulate(&data(), &c).is_err());
}

#[test]
fn fights_too_long_or_too_many_are_an_error() {
    let mut c = example();
    c.fight.iterations = 100_001;
    assert!(simulate(&data(), &c).unwrap_err().contains("iterations"));
    let mut c = example();
    c.fight.duration_seconds = 3600.5;
    assert!(simulate(&data(), &c).unwrap_err().contains("duration"));
}

/// A window until `until` in which the raid fights an add (access `none` for the boss).
fn add_window(until: f64, add: forever_engine::AddTarget) -> Vec<forever_engine::UptimeWindow> {
    let mut w = forever_engine::UptimeWindow::new(until, forever_engine::Access::None);
    w.add = Some(add);
    vec![w]
}

fn add(level_diff: u32, armor: f64) -> forever_engine::AddTarget {
    forever_engine::AddTarget {
        level_diff,
        armor,
        others: 0,
        boss_in_reach: false,
        health: None,
    }
}

#[test]
fn an_add_window_moves_main_target_damage_to_adds_hand_calculated() {
    use forever_engine::AddPlan;
    // Auto Shot at 0, 3, ..., 27 s; the add is up until 10 s (shots at 0, 3, 6, 9).
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    let mut c = plain();
    c.fight.uptime = add_window(10.0, add(3, 0.0));
    c.fight.adds = AddPlan::Focus;
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(r.sources[0].casts, 10.0);
    assert!((r.sources[0].add_damage - 4.0 * shot).abs() < 1e-9);
    assert!((r.sources[0].damage - 6.0 * shot).abs() < 1e-9);
    assert!((r.dps_mean - 6.0 * shot / 29.0).abs() < 1e-9);
    assert!((r.total_dps_mean - 10.0 * shot / 29.0).abs() < 1e-9);
    // Against the add's armor (5500 halves damage at level 60); the boss has none.
    c.fight.uptime = add_window(10.0, add(3, 5500.0));
    let r = simulate(&data(), &c).unwrap();
    assert!((r.sources[0].add_damage - 2.0 * shot).abs() < 1e-9);
    assert!((r.sources[0].damage - 6.0 * shot).abs() < 1e-9);
    // Staying on the boss: it cannot be hit in the window, so the character takes the add
    // anyway instead of standing idle, the same shots as with the add first.
    c.fight.adds = AddPlan::Boss;
    let r = simulate(&data(), &c).unwrap();
    assert!((r.sources[0].add_damage - 2.0 * shot).abs() < 1e-9);
    assert!((r.sources[0].damage - 6.0 * shot).abs() < 1e-9);
    assert_eq!(r.active_seconds, 29.0);
    // Counting the boss alone, its active time is the 19 s it can be hit.
    c.fight.goal = forever_engine::Goal::Boss;
    let r = simulate(&data(), &c).unwrap();
    assert!((r.dps_mean - 6.0 * shot / 29.0).abs() < 1e-9);
    assert_eq!(r.active_seconds, 19.0);
}

#[test]
fn active_time_leaves_out_windows_with_nothing_to_hit_hand_calculated() {
    // No access and no add for the first 10 s: shots at 10, 13, ..., 28, and both goals
    // count 19 active seconds of the 29.
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    let mut c = plain();
    c.fight.uptime = vec![forever_engine::UptimeWindow::new(
        10.0,
        forever_engine::Access::None,
    )];
    let r = simulate(&data(), &c).unwrap();
    assert!((r.dps_mean - 7.0 * shot / 29.0).abs() < 1e-9);
    assert_eq!(r.active_seconds, 19.0);
    c.fight.goal = forever_engine::Goal::Boss;
    assert_eq!(simulate(&data(), &c).unwrap().active_seconds, 19.0);
    // Without windows the whole fight is active.
    assert_eq!(simulate(&data(), &plain()).unwrap().active_seconds, 29.0);
}

#[test]
fn a_dot_on_the_boss_stays_boss_damage_after_a_switch_to_an_add_hand_calculated() {
    use forever_engine::{Access, AddPlan, UptimeWindow};
    // Serpent Sting on the boss at 0 ticks at 3, 6, 9, 12, 15 s. From 2 s the boss
    // cannot be hit and the character moves to an add, but the ticks stay on the boss.
    // A second sting on the add at 2 s ticks at 5, 8, 11, 14 s.
    let mut c = solo("serpent_sting", 16.0);
    let mut w = UptimeWindow::new(16.0, Access::None);
    w.add = Some(add(3, 0.0));
    c.fight.uptime = vec![UptimeWindow::new(2.0, Access::All), w];
    c.fight.adds = AddPlan::Boss;
    let r = simulate(&data(), &c).unwrap();
    let full = 5.0 * (675.0 / 5.0 + 0.15 / 5.0 * 100.0) * 1.15;
    let s = source(&r, "serpent_sting");
    assert_eq!(s.casts, 2.0);
    assert!((s.damage - full).abs() < 1e-9);
    assert!((s.add_damage - 4.0 / 5.0 * full).abs() < 1e-9);
}

#[test]
fn a_dot_on_an_add_does_not_hold_back_the_boss_hand_calculated() {
    use forever_engine::{Access, AddPlan, UptimeWindow};
    // Serpent Sting goes on the add at 0 (the boss is away until 2 s). The add is gone at
    // 2 s and its sting with it; a new sting on the boss ticks at 5, 8, 11, 14 s.
    let mut c = solo("serpent_sting", 16.0);
    let mut w = UptimeWindow::new(2.0, Access::None);
    w.add = Some(add(3, 0.0));
    c.fight.uptime = vec![w];
    c.fight.adds = AddPlan::Boss;
    let r = simulate(&data(), &c).unwrap();
    let full = 5.0 * (675.0 / 5.0 + 0.15 / 5.0 * 100.0) * 1.15;
    let s = source(&r, "serpent_sting");
    assert_eq!(s.casts, 2.0);
    assert!((s.damage - 4.0 / 5.0 * full).abs() < 1e-9);
    assert_eq!(s.add_damage, 0.0);
}

#[test]
fn rolls_against_an_add_use_its_level_hand_calculated() {
    use forever_engine::AddPlan;
    // 5% hit: no misses against a level-60 add, some against the +3 boss.
    let mut c = plain();
    c.gear_hit_percent = 5.0;
    let mut same = c.clone();
    same.target_level_diff = 0;
    assert_eq!(derive_stats(&data(), &same).unwrap().miss_percent, 0.0);
    assert!(derive_stats(&data(), &c).unwrap().miss_percent > 0.0);
    c.fight.uptime = add_window(29.0, add(0, 0.0));
    c.fight.adds = AddPlan::Focus;
    c.fight.iterations = 50;
    let r = simulate(&data(), &c).unwrap();
    let shot = (100.0 + 100.0 / 14.0 * 3.0) * 1.15;
    // Every shot lands, and Lethal Shots' crit is no longer suppressed by the level gap.
    let s = &r.sources[0];
    assert_eq!(s.misses, 0.0);
    assert!((s.hits + s.crits - 10.0).abs() < 1e-9);
    assert!(s.crits > 0.0);
    assert!(s.add_damage >= 10.0 * shot - 1e-9);
    assert_eq!(r.dps_mean, 0.0);
}

#[test]
fn multi_shot_on_an_add_hits_the_boss_in_reach_hand_calculated() {
    use forever_engine::AddPlan;
    // Multi-Shot at 0 s on an add (5500 armor halves it) with the boss (no armor) and
    // one more add in reach.
    let mut c = solo("multi_shot", 1.0);
    c.fight.uptime = add_window(
        10.0,
        forever_engine::AddTarget {
            level_diff: 3,
            armor: 5500.0,
            others: 1,
            boss_in_reach: true,
            health: None,
        },
    );
    c.fight.adds = AddPlan::Focus;
    let r = simulate(&data(), &c).unwrap();
    let hit = (100.0 + 100.0 / 14.0 * 2.8 + 150.0) * 1.15;
    let m = source(&r, "multi_shot");
    assert!((m.damage - hit).abs() < 1e-9, "boss {}", m.damage);
    assert!((m.add_damage - hit).abs() < 1e-9, "adds {}", m.add_damage);
    // Without the boss in reach Multi-Shot hits the two adds only.
    c.fight.uptime[0].add.as_mut().unwrap().boss_in_reach = false;
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(source(&r, "multi_shot").damage, 0.0);
}

#[test]
fn a_haste_window_shortens_the_swing_timer_hand_calculated() {
    // 15% haste for the whole fight: Auto Shot every 3 / 1.15 s, 12 shots in 29 s.
    let mut c = plain();
    let mut w = forever_engine::UptimeWindow::new(29.0, forever_engine::Access::All);
    w.haste_percent = 15.0;
    c.fight.uptime = vec![w];
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(r.sources[0].casts, 12.0);
}

#[test]
fn a_mana_regen_window_multiplies_regeneration_hand_calculated() {
    use forever_engine::stats::RotationCondition;
    // One Arcane Shot at 0 s (held afterwards below full mana), then regeneration
    // that does not refill its cost in 10 s, even doubled (1000% would be 11 times).
    // The window multiplies spirit regeneration only: mp5 adds the same with or without it.
    let gain = |regen: f64, mp5: f64| {
        let mut c = solo("arcane_shot", 10.0);
        c.mp5 = mp5;
        c.rotation_conditions.insert(
            "arcane_shot".into(),
            RotationCondition {
                min_mana_percent: Some(100.0),
                ..Default::default()
            },
        );
        let mut w = forever_engine::UptimeWindow::new(10.0, forever_engine::Access::All);
        w.mana_regen_percent = regen;
        c.fight.uptime = vec![w];
        // The plain character has no spirit: the below-50 rule would leave nothing to multiply.
        let mut d = data();
        d.values.get_mut("spirit_regen_low_below").unwrap().value = 0.0;
        let r = simulate(&d, &c).unwrap();
        assert_eq!(source(&r, "arcane_shot").casts, 1.0);
        let lowest = r.mana.iter().map(|p| p.mana).fold(f64::INFINITY, f64::min);
        r.mana.last().unwrap().mana - lowest
    };
    let base = gain(0.0, 0.0);
    assert!(base > 0.0);
    assert!((gain(100.0, 0.0) - 2.0 * base).abs() < 1e-6);
    let mp5 = gain(0.0, 5.0) - base;
    assert!(mp5 > 0.0);
    assert!((gain(100.0, 5.0) - (2.0 * base + mp5)).abs() < 1e-6);
}

#[test]
fn a_haste_window_speeds_casts_hand_calculated() {
    // Aimed Shot (2 s cast) at 0 s lands at 2 / 1.5 = 1.33 s with 50% haste.
    let mut c = solo("aimed_shot", 1.5);
    let mut w = forever_engine::UptimeWindow::new(1.5, forever_engine::Access::All);
    w.haste_percent = 50.0;
    c.fight.uptime = vec![w];
    let r = simulate(&data(), &c).unwrap();
    assert!(source(&r, "aimed_shot").damage > 0.0);
    c.fight.uptime.clear();
    let r = simulate(&data(), &c).unwrap();
    assert_eq!(source(&r, "aimed_shot").damage, 0.0);
}

#[test]
fn night_elf_hunter_60_buff_window_golden() {
    // A raid buff from 60 to 90 s: 15% haste and 1000% mana regeneration.
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    let mut w = forever_engine::UptimeWindow::new(90.0, forever_engine::Access::All);
    w.haste_percent = 15.0;
    w.mana_regen_percent = 1000.0;
    c.fight.uptime = vec![
        forever_engine::UptimeWindow::new(60.0, forever_engine::Access::All),
        w,
    ];
    let r = simulate(&data(), &c).unwrap();
    let plain = simulate(
        &data(),
        &Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap(),
    )
    .unwrap();
    assert!(r.dps_mean > plain.dps_mean);
    assert!(
        (r.dps_mean - NIGHT_ELF_BUFF_DPS).abs() < 1e-6,
        "dps {}",
        r.dps_mean
    );
}

const NIGHT_ELF_BUFF_DPS: f64 = 139.14548891353408;

#[test]
fn auto_shot_triggers_the_ranged_weapon_proc_only_hand_calculated() {
    use forever_engine::{OnHitProc, Status};
    let mut c = plain();
    let fire = |name: &str, ranged_only: bool| OnHitProc {
        damage_school: None,
        damage_kind: None,
        name: name.into(),
        chance_percent: 100.0,
        procs_per_minute: None,
        min_damage: 40.0,
        max_damage: 40.0,
        crit_multiplier: 1.5,
        extra_attack_power: None,
        main_hand_only: false,
        off_hand_only: false,
        ranged_only,
        auto_shot: false,
        swings_only: false,
        strength: 0.0,
        duration: 0.0,
        energy: 0.0,
        normalized: false,
        school: Some("fire".into()),
        dot_damage: 0.0,
        dot_seconds: 0.0,
        extra_attacks: 0,
        attack_power: 0.0,
        haste_percent: 0.0,
        creature: None,
        creature_attack_power: 0.0,
        status: Status::Verified,
        source: "test".into(),
    };
    // A melee weapon's proc does nothing for a hunter; the bow's fires on each of the
    // 10 shots for 40 fire damage (no crit, no armor).
    c.procs = vec![fire("sword", false), fire("bow", true)];
    let r = simulate(&data(), &c).unwrap();
    assert!(r.sources.iter().all(|s| s.name != "sword"));
    let bow = source(&r, "bow");
    assert_eq!(bow.casts, 10.0);
    assert!((bow.damage - 400.0).abs() < 1e-9);
}

#[test]
fn reaction_time_delays_each_press_hand_calculated() {
    // Aimed Shot (6 s cooldown from the cast start) with 0.5 s reaction: usable at 0,
    // pressed at 0.5; usable again at 6.5, pressed at 7.
    let mut c = solo("aimed_shot", 12.0);
    c.fight.reaction_seconds = 0.5;
    let r = simulate(&data(), &c).unwrap();
    let starts: Vec<f64> = r
        .log
        .iter()
        .filter(|e| e.source == "aimed_shot" && e.event == "cast start")
        .map(|e| e.time)
        .collect();
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!((starts[0] - 0.5).abs() < 1e-9, "{starts:?}");
    assert!((starts[1] - 7.0).abs() < 1e-9, "{starts:?}");
    for bad in [-0.1, 2.5] {
        c.fight.reaction_seconds = bad;
        let e = simulate(&data(), &c).unwrap_err();
        assert!(
            e.contains("reaction_seconds must be between 0 and 2"),
            "{e}"
        );
    }
}

#[test]
fn night_elf_hunter_60_reaction_golden() {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-hunter-60.json")).unwrap();
    c.fight.reaction_seconds = 0.25;
    let r = simulate(&data(), &c).unwrap();
    assert!(
        r.dps_mean < NIGHT_ELF_DPS,
        "reaction should cost: {}",
        r.dps_mean
    );
    assert!(
        (r.dps_mean - NIGHT_ELF_REACTION_DPS).abs() < 1e-6,
        "dps {}",
        r.dps_mean
    );
}

const NIGHT_ELF_REACTION_DPS: f64 = 118.64295416402067;
