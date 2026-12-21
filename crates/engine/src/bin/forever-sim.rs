use forever_engine::{
    Character, ClassData, Status, derive_stats, optimize_rotation, simulate, stat_weights,
    weights_csv,
};
use std::process::ExitCode;

const USAGE: &str = "usage:
  forever-sim stats   <character.json> [--data <class.json>]
  forever-sim sim     <character.json> [--data <class.json>] [--log] [--reaction <seconds>]
  forever-sim weights <character.json> [--data <class.json>] [--csv <out.csv>] [--reaction <seconds>]
  forever-sim rotation <character.json> [--data <class.json>] [--reaction <seconds>]
  forever-sim goal    <character.json> (--preset <id> | --idea <id> | --goal <goal.json>) [--gear] [--data <class.json>]
The goal command prints a JSON result; presets are in data/goals.json. --idea reads data/ideas.json
and also prints the best build without the idea's rules and what the idea costs; --gear lets it
choose the items and enchants too.
The data file defaults to data/<class>/class.json for the character's class.
--reaction sets the fight's reaction time (fight.reaction_seconds).
A character with gear reads data/items.json.";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let [cmd, character_path, rest @ ..] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let mut data_path = None;
    let mut csv_path = None;
    let mut show_log = false;
    let mut reaction = None;
    let mut preset = None;
    let mut goal_path = None;
    let mut idea = None;
    let mut search_gear = false;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--data" => data_path = Some(it.next().ok_or(USAGE)?.clone()),
            "--csv" => csv_path = Some(it.next().ok_or(USAGE)?.clone()),
            "--log" => show_log = true,
            "--gear" => search_gear = true,
            "--preset" => preset = Some(it.next().ok_or(USAGE)?.clone()),
            "--idea" => idea = Some(it.next().ok_or(USAGE)?.clone()),
            "--goal" => goal_path = Some(it.next().ok_or(USAGE)?.clone()),
            "--reaction" => {
                let v = it.next().ok_or(USAGE)?;
                reaction = Some(
                    v.parse::<f64>()
                        .map_err(|_| format!("--reaction: not a number: {v}"))?,
                );
            }
            _ => return Err(USAGE.into()),
        }
    }
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"));
    let mut c = Character::from_json(&read(character_path)?)?;
    if let Some(r) = reaction {
        c.fight.reaction_seconds = r;
    }
    let data_path = data_path.unwrap_or_else(|| format!("data/{}/class.json", c.class));
    let mut data = ClassData::from_json(&read(&data_path)?)?;
    let talents_path = std::path::Path::new(&data_path).with_file_name("talents.json");
    if talents_path.exists() {
        data = data.with_talents_json(&read(&talents_path.to_string_lossy())?)?;
    }
    let quiet = cmd == "goal";
    if !quiet {
        println!("{} (level {} {})", c.name, c.level, data.class);
    }
    if search_gear && idea.is_none() {
        return Err("--gear needs --idea".into());
    }
    if cmd == "goal" && idea.is_some() {
        let id = idea.as_deref().unwrap_or_default();
        let mut all = forever_engine::goal::Goal::presets_from_json(&read("data/ideas.json")?)?;
        let goal = all.remove(id).ok_or_else(|| {
            format!(
                "unknown idea {id}; known: {}",
                all.keys().cloned().collect::<Vec<_>>().join(", ")
            )
        })?;
        let items = if c.gear.is_empty() && c.enchants.is_empty() && !search_gear {
            None
        } else {
            Some(forever_engine::ItemDb::from_json(&read(
                "data/items.json",
            )?)?)
        };
        let buffs = if c.buffs.is_empty() {
            None
        } else {
            Some(forever_engine::BuffDb::from_json(&read(
                "data/buffs.json",
            )?)?)
        };
        let mut options = forever_engine::IdeaOptions {
            rule_costs: true,
            ..Default::default()
        };
        if search_gear {
            let classes = read("data/classes.json")?;
            options.gear = Some(forever_engine::Proficiency::from_classes_json(
                &classes, &c.class,
            )?);
        }
        let mut cache = forever_engine::EvalCache::new(forever_engine::cache::CAPACITY);
        let r = forever_engine::optimize_idea(
            &data,
            &c,
            items.as_ref(),
            buffs.as_ref(),
            &goal,
            &options,
            &mut |_, _| {},
            &mut cache,
        )?;
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let mut gear = None;
    let c = if c.gear.is_empty() && c.enchants.is_empty() {
        c
    } else {
        let db = forever_engine::ItemDb::from_json(&read("data/items.json")?)?;
        let (worn, summary) = forever_engine::apply_gear(&data, &c, &db)?;
        gear = Some(summary);
        worn
    };
    let mut buff_gaps = Vec::new();
    let c = if c.buffs.is_empty() {
        c
    } else {
        let db = forever_engine::BuffDb::from_json(&read("data/buffs.json")?)?;
        let (buffed, summary) = forever_engine::apply_buffs(&data, &c, &db)?;
        if !quiet {
            println!("  Buffs: {}", summary.applied.join(", "));
            for e in &summary.not_simulated {
                println!("  Not simulated: {e}");
            }
            for (k, v) in &summary.other {
                println!("  Not used by this class: {k} {v}");
            }
        }
        buff_gaps = summary.gaps;
        buffed
    };

    if cmd == "goal" {
        let goal: forever_engine::goal::Goal = match (&preset, &goal_path) {
            (Some(id), None) => {
                let mut all =
                    forever_engine::goal::Goal::presets_from_json(&read("data/goals.json")?)?;
                all.remove(id.as_str()).ok_or_else(|| {
                    format!(
                        "unknown preset {id}; known: {}",
                        all.keys().cloned().collect::<Vec<_>>().join(", ")
                    )
                })?
            }
            (None, Some(p)) => serde_json::from_str(&read(p)?).map_err(|e| format!("{p}: {e}"))?,
            _ => return Err(USAGE.into()),
        };
        let mut cache = forever_engine::EvalCache::new(forever_engine::cache::CAPACITY);
        let r = forever_engine::optimize_goal(&data, &c, &goal, &mut cache)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let mut gaps = match cmd.as_str() {
        "stats" => {
            let s = derive_stats(&data, &c)?;
            if let Some(g) = &gear {
                for set in &g.active_sets {
                    println!(
                        "  Set {} ({} pieces, {} bonuses)",
                        set.name, set.pieces, set.bonuses
                    );
                }
                for e in &g.not_simulated {
                    println!("  Not simulated: {e}");
                }
            }
            if c.race.is_some() {
                println!(
                    "  Strength {:.0}  Agility {:.0}  Stamina {:.0}  Intellect {:.0}  Spirit {:.0}",
                    s.strength, s.agility, s.stamina, s.intellect, s.spirit
                );
                println!("  Health {:.0}  Mana {:.0}", s.health, s.mana);
            }
            println!(
                "  Weapon               {:.1}-{:.1}, {:.1} s, ammo {:.1} DPS",
                s.weapon.min_damage, s.weapon.max_damage, s.weapon.speed, s.ammo_dps
            );
            if let Some(m) = &s.melee {
                if let Some(o) = &m.off_hand {
                    println!(
                        "  Off hand             {:.1}-{:.1}, {:.1} s, {:.0}% damage",
                        o.min_damage,
                        o.max_damage,
                        o.speed,
                        m.off_hand_damage_multiplier * 100.0
                    );
                }
                println!(
                    "  Attack table (auto)  miss {:.2}%, dodge {:.2}%, glance {:.2}% (hits for {:.0}-{:.0}%)",
                    m.auto_miss_percent,
                    m.dodge_percent,
                    m.glance_percent,
                    m.glance_low * 100.0,
                    m.glance_high * 100.0
                );
                if let Some(t) = &m.off_hand_table {
                    println!(
                        "  Off-hand table       miss {:.2}%, dodge {:.2}%, glance {:.2}% (hits for {:.0}-{:.0}%), its own weapon skill",
                        t.auto_miss_percent,
                        t.dodge_percent,
                        t.glance_percent,
                        t.glance_low * 100.0,
                        t.glance_high * 100.0
                    );
                }
            }
            if let Some(e) = &s.energy {
                println!(
                    "  Energy               {:.0} max, +{:.0} every {:.0} s",
                    e.max, e.per_tick, e.tick_seconds
                );
            }
            println!("  Attack power         {:.0}", s.attack_power);
            println!("  Crit chance          {:.2}%", s.crit_percent);
            println!(
                "  Miss chance          {:.2}% (target +{} levels)",
                s.miss_percent, c.target_level_diff
            );
            println!("  Auto attack interval {:.3} s", s.attack_interval);
            s.gaps
        }
        "sim" => {
            let r = simulate(&data, &c)?;
            println!(
                "DPS {:.1} ± {:.1} (std dev, {} fights of {} s)",
                r.dps_mean, r.dps_std_dev, r.iterations, r.duration_seconds
            );
            let adds = r.sources.iter().any(|s| s.add_damage > 0.0);
            if adds {
                println!(
                    "  Total DPS with adds {:.1} (boss {:.1})",
                    r.total_dps_mean, r.dps_mean
                );
            }
            if r.active_seconds < r.duration_seconds - 1e-9 && r.active_seconds > 0.0 {
                let counted = match c.fight.goal {
                    forever_engine::Goal::Boss => r.dps_mean,
                    forever_engine::Goal::AllTargets => r.total_dps_mean,
                };
                println!(
                    "  Active DPS {:.1} ({:.0} of {:.0} s with something to hit)",
                    counted * r.duration_seconds / r.active_seconds,
                    r.active_seconds,
                    r.duration_seconds
                );
            }
            println!("  {:.1} actions per minute (rotation abilities)", r.apm);
            for t in &r.talents_not_simulated {
                println!("  Talent not simulated: {t}");
            }
            let extra = |text: String| if adds { text } else { String::new() };
            println!(
                "  {:<14} {:>8} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6}{}",
                "source",
                "dps",
                "share",
                "casts",
                "crits",
                "miss",
                "dodge",
                "glance",
                "ticks",
                extra(format!(" {:>8}", "add dps"))
            );
            for s in &r.sources {
                println!(
                    "  {:<14} {:>8.1} {:>5.1}% {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1}{}",
                    s.name,
                    s.dps,
                    s.share_percent,
                    s.casts,
                    s.crits,
                    s.misses,
                    s.dodges,
                    s.glances,
                    s.ticks,
                    extra(format!(" {:>8.1}", s.add_damage / r.duration_seconds))
                );
            }
            if !r.buffs.is_empty() {
                let b: Vec<String> = r
                    .buffs
                    .iter()
                    .map(|b| format!("{} {:.1}%", b.name, b.uptime_percent))
                    .collect();
                println!("Buff uptime: {}", b.join("  "));
            }
            let m: Vec<String> = r
                .mana
                .iter()
                .step_by(6)
                .map(|p| format!("{:.0}s:{:.0}", p.time, p.mana))
                .collect();
            if r.stats.mana > 0.0 {
                println!("Mana (first fight): {}", m.join("  "));
            }
            if show_log {
                for e in &r.log {
                    println!(
                        "  {:>7.2}s {:<14} {:<10} {:.0}",
                        e.time, e.source, e.event, e.damage
                    );
                }
            }
            r.gaps
        }
        "weights" => {
            let w = stat_weights(&data, &c)?;
            println!(
                "Base DPS {:.1} ({} paired fights per stat)",
                w.base_dps, w.iterations
            );
            for x in &w.weights {
                println!(
                    "  {:<20} {:>7.3} DPS/point ± {:.3}  ({:.2} × agility)",
                    x.stat, x.dps_per_point, x.ci95, x.relative_to_agility
                );
            }
            if let Some(p) = csv_path {
                std::fs::write(&p, weights_csv(&w))
                    .map_err(|e| format!("cannot write {p}: {e}"))?;
                println!("Wrote {p}");
            }
            w.gaps
        }
        "rotation" => {
            let r = optimize_rotation(&data, &c)?;
            println!(
                "Search: {} candidates on {} fights, the most promising on {}; {} fights in all; start {:.1} DPS on the search fights",
                r.evaluations,
                forever_engine::optimize::SCREEN_FIGHTS,
                forever_engine::optimize::SEARCH_FIGHTS,
                r.search_fights,
                r.search_start_dps
            );
            for s in &r.steps {
                println!("  {:<60} {:>8.1}", s.change, s.dps);
            }
            println!("Net changes:");
            for x in &r.changes {
                println!("  {:<60} {:>+8.1}", x.change, x.gain);
            }
            println!("Rotation: {}", r.rotation.join(", "));
            for (id, k) in &r.rotation_conditions {
                println!(
                    "  {id}: {}",
                    serde_json::to_string(k).map_err(|e| e.to_string())?
                );
            }
            for (id, level) in &r.ability_ranks {
                println!("  {id}: the rank learned at level {level}");
            }
            println!(
                "DPS {:.1} -> {:.1} ({} fights)",
                r.dps_before, r.dps_after, r.iterations
            );
            r.gaps
        }
        _ => return Err(USAGE.into()),
    };
    gaps.extend(buff_gaps);
    let names = |want: &[Status]| -> Vec<String> {
        gaps.iter()
            .filter(|g| want.contains(&g.status))
            .map(|g| g.name.clone())
            .collect()
    };
    if gaps.is_empty() {
        println!("All values verified.");
    } else {
        for (title, list) in [
            (
                "Conflicting sources (check in game)",
                names(&[Status::Conflict]),
            ),
            (
                "Placeholders (no source found)",
                names(&[Status::Placeholder]),
            ),
            (
                "Public source, not yet checked in game",
                names(&[Status::Sourced]),
            ),
        ] {
            if !list.is_empty() {
                println!("{title}: {}", list.join(", "));
            }
        }
    }
    Ok(())
}
