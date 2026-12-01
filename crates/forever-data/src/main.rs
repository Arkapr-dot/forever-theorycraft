use forever_data::{versions::ingest_versions, *};
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
};

fn read(path: &str) -> Result<Vec<u8>> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut input = Vec::new();
    f.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut input)
        .map_err(|e| e.to_string())?;
    if input.len() > MAX_BYTES {
        return Err("file exceeds size limit".into());
    }
    Ok(input)
}
fn publish(path: &str, pack: Pack) -> Result<()> {
    let bytes = bytes(&pack)?;
    if Path::new(path).exists() {
        return if read(path)? == bytes {
            Ok(())
        } else {
            Err("output already exists with different bytes".into())
        };
    }
    // Link a completely flushed sibling into place without replacing another writer's output.
    let parent = Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist_noclobber(path).map_err(|e| e.to_string())?;
    Ok(())
}
fn run(a: &[String]) -> Result<()> {
    match a {
        [cmd, raw, out] if cmd == "ingest" => publish(out, ingest(&read(raw)?)?),
        [cmd, recipe, raw, out] if cmd == "ingest-versions" => {
            let recipe = decode(&read(recipe)?)?;
            publish(out, ingest_versions(recipe, &read(raw)?)?)
        }
        [cmd, recipe, sheets, ranks, trainers, out] if cmd == "ingest-observations" => {
            let recipe = decode(&read(recipe)?)?;
            let pack = observations::ingest_observations(
                recipe,
                &read(sheets)?,
                &read(ranks)?,
                &read(trainers)?,
            )?;
            publish(out, pack)
        }
        [cmd, path] if cmd == "validate" => {
            let pack = load(&read(path)?)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&inspect(&pack)).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        [cmd, a, b] if cmd == "diff" => {
            let diff = compare(&load(&read(a)?)?, &load(&read(b)?)?)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&diff).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        _ => Err(concat!(
            "Usage: forever-data ingest STAGING.json PACK.json | ",
            "ingest-versions RECIPE VERSIONS PACK.json | ",
            "ingest-observations RECIPE SHEETS RANKS TRAINERS PACK.json | ",
            "validate PACK.json | diff OLD.json NEW.json"
        )
        .into()),
    }
}
fn main() {
    if let Err(msg) = run(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{msg}");
        std::process::exit(1)
    }
}
