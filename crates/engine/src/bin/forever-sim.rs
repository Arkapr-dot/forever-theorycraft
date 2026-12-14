use forever_engine::{Character, HunterData, derive_hunter_stats};
use std::process::ExitCode;

const USAGE: &str = "usage: forever-sim stats <character.json> [--data <hunter.json>]";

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
    let (character_path, data_path) = match args.as_slice() {
        [cmd, character] if cmd == "stats" => (character.as_str(), "data/hunter.json"),
        [cmd, character, flag, data] if cmd == "stats" && flag == "--data" => {
            (character.as_str(), data.as_str())
        }
        _ => return Err(USAGE.into()),
    };
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"));
    let data = HunterData::from_json(&read(data_path)?)?;
    let character = Character::from_json(&read(character_path)?)?;
    let s = derive_hunter_stats(&data, &character)?;

    println!(
        "{} (level {} {})",
        character.name, character.level, data.class
    );
    println!("  Ranged attack power  {:.0}", s.ranged_attack_power);
    println!("  Crit chance          {:.2}%", s.crit_percent);
    println!(
        "  Miss chance          {:.2}% (target +{} levels)",
        s.miss_percent, character.target_level_diff
    );
    println!("  Auto Shot interval   {:.3} s", s.attack_interval);
    if s.placeholders.is_empty() {
        println!("All values verified.");
    } else {
        println!("Placeholders used: {}", s.placeholders.join(", "));
    }
    Ok(())
}
