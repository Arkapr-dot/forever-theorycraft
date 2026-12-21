//! Every damage source carries a school and a kind from the data tables, and the result adds
//! them up by school and by kind.

use forever_engine::{Character, ClassData, SimResult, simulate};
use serde_json::Value;

const SCHOOLS: [&str; 7] = [
    "physical", "holy", "fire", "frost", "shadow", "nature", "arcane",
];
const KINDS: [&str; 11] = [
    "direct",
    "dot",
    "bleed",
    "channel",
    "auto_attack",
    "weapon_proc",
    "item_proc",
    "pet",
    "totem",
    "trap",
    "other",
];
const CLASSES: [&str; 9] = [
    "druid", "hunter", "mage", "paladin", "priest", "rogue", "shaman", "warlock", "warrior",
];

fn labeled(v: &Value, what: &str) {
    let s = v["damage_school"].as_str();
    let k = v["damage_kind"].as_str();
    assert!(
        s.is_some_and(|s| SCHOOLS.contains(&s)),
        "{what}: school {s:?}"
    );
    assert!(k.is_some_and(|k| KINDS.contains(&k)), "{what}: kind {k:?}");
}

/// Every object under a "proc" key, wherever it sits in the file.
fn procs<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == "proc" && x.is_object() {
                    out.push(x);
                }
                procs(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| procs(x, out)),
        _ => {}
    }
}

#[test]
fn every_ability_proc_and_attack_has_a_school_and_a_kind() {
    for class in CLASSES {
        let text = std::fs::read_to_string(format!("../../data/{class}/class.json")).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        for (id, a) in v["abilities"].as_object().unwrap() {
            labeled(&a["value"], &format!("{class} ability {id}"));
        }
        for key in ["auto_attack", "shoot"] {
            if v.get(key).is_some() {
                labeled(&v[key], &format!("{class} {key}"));
            }
        }
        for (name, l) in v
            .get("damage_sources")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            labeled(l, &format!("{class} source {name}"));
        }
    }
    let mut n = 0;
    for file in ["items.json", "buffs.json"] {
        let text = std::fs::read_to_string(format!("../../data/{file}")).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let mut found = Vec::new();
        procs(&v, &mut found);
        for p in &found {
            labeled(p, &format!("{file} proc {}", p["name"]));
        }
        n += found.len();
    }
    assert!(n > 100, "{n} procs found");
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn row<'a>(r: &'a SimResult, name: &str) -> &'a forever_engine::SourceResult {
    r.sources.iter().find(|s| s.name == name).unwrap()
}

fn group<'a>(g: &'a [forever_engine::DamageGroup], name: &str) -> &'a forever_engine::DamageGroup {
    g.iter().find(|x| x.name == name).unwrap()
}

/// Both aggregates cover all damage once: the damage, the per-second figure and the shares.
fn aggregates_add_up(r: &SimResult) {
    let total: f64 = r.sources.iter().map(|s| s.damage).sum();
    for g in [&r.by_school, &r.by_kind] {
        close(g.iter().map(|x| x.damage).sum::<f64>(), total);
        close(g.iter().map(|x| x.share_percent).sum::<f64>(), 100.0);
        for x in g {
            close(x.dps, x.damage / r.duration_seconds);
        }
    }
    assert!(
        r.sources
            .iter()
            .all(|s| s.school.is_some() && s.kind.is_some())
    );
}

fn real(class: &str) -> ClassData {
    let read = |f: &str| std::fs::read_to_string(format!("../../data/{class}/{f}")).unwrap();
    ClassData::from_json(&read("class.json"))
        .unwrap()
        .with_talents_json(&read("talents.json"))
        .unwrap()
}

fn example(file: &str, rotation: &[&str], seconds: f64) -> Character {
    // Without gear and raid buffs, which need the item database.
    let text = std::fs::read_to_string(format!("../../examples/{file}")).unwrap();
    let mut v: Value = serde_json::from_str(&text).unwrap();
    for key in ["gear", "buffs"] {
        v.as_object_mut().unwrap().remove(key);
    }
    let mut c = Character::from_json(&v.to_string()).unwrap();
    c.rotation = rotation.iter().map(|s| s.to_string()).collect();
    c.fight.duration_seconds = seconds;
    c.fight.iterations = 20;
    c
}

#[test]
fn paladin_holy_and_physical_damage_are_told_apart_hand_summed() {
    let mut c = example(
        "human-paladin-60.json",
        &[
            "seal_of_righteousness",
            "judgement_of_righteousness",
            "holy_strike",
        ],
        60.0,
    );
    c.talents.clear();
    let r = simulate(&real("paladin"), &c).unwrap();
    aggregates_add_up(&r);
    let (seal, judge, strike) = (
        row(&r, "seal_of_righteousness"),
        row(&r, "judgement_of_righteousness"),
        row(&r, "holy_strike"),
    );
    assert!(seal.damage > 0.0 && judge.damage > 0.0 && strike.damage > 0.0);
    assert_eq!(seal.kind.as_deref(), Some("weapon_proc"));
    assert_eq!(judge.kind.as_deref(), Some("direct"));
    // Holy is the seal, the judgement and Holy Strike; the swings are the only physical damage.
    close(
        group(&r.by_school, "holy").damage,
        seal.damage + judge.damage + strike.damage,
    );
    close(group(&r.by_school, "physical").damage, r.sources[0].damage);
    assert_eq!(r.sources[0].kind.as_deref(), Some("auto_attack"));
    close(
        group(&r.by_kind, "direct").damage,
        judge.damage + strike.damage,
    );
}

#[test]
fn priest_holy_and_shadow_are_separate_hand_summed() {
    let mut d = real("priest");
    d.values.get_mut("base_spell_crit_percent").unwrap().value = 0.0;
    d.values.get_mut("spell_min_miss_percent").unwrap().value = 0.0;
    for (id, damage) in [("smite", 100.0), ("holy_fire", 50.0)] {
        let a = &mut d.abilities.get_mut(id).unwrap().value;
        a.ranks.clear();
        a.min_damage = damage;
        a.max_damage = damage;
        a.sp_coefficient = 0.0;
        a.cooldown = if id == "holy_fire" { 10.0 } else { 0.0 };
    }
    for (id, total) in [("holy_fire", 60.0), ("shadow_word_pain", 90.0)] {
        let a = &mut d.abilities.get_mut(id).unwrap().value;
        a.ranks.clear();
        let x = a.dot.as_mut().unwrap();
        x.total_damage = total;
        x.sp_total_coefficient = 0.0;
    }
    let mut c = Character::from_json(
        r#"{"class":"priest","level":60,"mana":10000,"fight":{"target_armor":0,"iterations":1}}"#,
    )
    .unwrap();
    c.gear_hit_percent = 4.0;
    c.rotation = ["shadow_word_pain", "holy_fire", "smite"]
        .map(String::from)
        .to_vec();
    c.fight.duration_seconds = 30.0;
    let r = simulate(&d, &c).unwrap();
    aggregates_add_up(&r);
    let (smite, fire, pain) = (
        row(&r, "smite"),
        row(&r, "holy_fire"),
        row(&r, "shadow_word_pain"),
    );
    // Smite: 100 a hit, no crit and no miss. Holy Fire: 50 a hit and 60 over 5 ticks of 2 s.
    // Shadow Word: Pain: 90 over 6 ticks of 3 s.
    assert!(smite.hits >= 1.0 && fire.hits >= 1.0 && pain.ticks >= 1.0);
    close(smite.damage, 100.0 * smite.hits);
    close(fire.damage, 50.0 * fire.hits + 12.0 * fire.ticks);
    close(pain.damage, 15.0 * pain.ticks);
    close(
        group(&r.by_school, "holy").damage,
        smite.damage + fire.damage,
    );
    close(group(&r.by_school, "shadow").damage, pain.damage);
    assert!(
        r.by_school
            .iter()
            .all(|g| g.name != "fire" && g.name != "arcane")
    );
    assert_eq!(pain.kind.as_deref(), Some("dot"));
    close(group(&r.by_kind, "dot").damage, pain.damage);
    close(
        group(&r.by_kind, "direct").damage,
        smite.damage + fire.damage,
    );
    close(
        group(&r.by_school, "shadow").share_percent,
        100.0 * pain.damage / (smite.damage + fire.damage + pain.damage),
    );
}

#[test]
fn a_bleed_is_physical_and_a_curse_is_a_magical_dot_hand_summed() {
    let rogue = example(
        "human-rogue-60.json",
        &[
            "ambush",
            "garrote",
            "slice_and_dice",
            "rupture",
            "eviscerate",
            "sinister_strike",
        ],
        60.0,
    );
    let r = simulate(&real("rogue"), &rogue).unwrap();
    aggregates_add_up(&r);
    let rupture = row(&r, "rupture");
    assert!(rupture.damage > 0.0);
    assert_eq!(rupture.kind.as_deref(), Some("bleed"));
    assert_eq!(rupture.school.as_deref(), Some("physical"));
    close(group(&r.by_kind, "bleed").damage, rupture.damage);
    assert!(r.by_school.iter().all(|g| g.name != "shadow"));

    let lock = example(
        "human-warlock-60.json",
        &["corruption", "bane_of_agony", "life_tap"],
        60.0,
    );
    let r = simulate(&real("warlock"), &lock).unwrap();
    aggregates_add_up(&r);
    let (corruption, agony) = (row(&r, "corruption"), row(&r, "bane_of_agony"));
    assert!(corruption.damage > 0.0 && agony.damage > 0.0);
    assert_eq!(corruption.school.as_deref(), Some("shadow"));
    close(
        group(&r.by_kind, "dot").damage,
        corruption.damage + agony.damage,
    );
    assert!(r.by_kind.iter().all(|g| g.name != "bleed"));
}

#[test]
fn pet_damage_has_the_pet_kind_hand_summed() {
    let c = example("night-elf-hunter-60-pet.json", &["arcane_shot"], 60.0);
    let r = simulate(&real("hunter"), &c).unwrap();
    aggregates_add_up(&r);
    let pet = row(&r, "Pet");
    assert!(pet.damage > 0.0);
    assert_eq!(pet.kind.as_deref(), Some("pet"));
    assert_eq!(pet.school.as_deref(), Some("physical"));
    let pets: f64 = r
        .sources
        .iter()
        .filter(|s| s.name.starts_with("Pet"))
        .map(|s| s.damage)
        .sum();
    close(group(&r.by_kind, "pet").damage, pets);
    assert_eq!(row(&r, "arcane_shot").school.as_deref(), Some("arcane"));
    close(
        group(&r.by_school, "arcane").damage,
        row(&r, "arcane_shot").damage,
    );
}

#[test]
fn every_source_of_every_example_character_is_labeled() {
    let mut n = 0;
    for f in std::fs::read_dir("../../examples").unwrap() {
        let file = f.unwrap().file_name().into_string().unwrap();
        let text = std::fs::read_to_string(format!("../../examples/{file}")).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let Some(class) = v["class"].as_str() else {
            continue;
        };
        let rotation: Vec<&str> = v["rotation"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        let mut c = example(&file, &rotation, 60.0);
        c.fight.iterations = 3;
        let Ok(r) = simulate(&real(class), &c) else {
            continue;
        };
        for s in &r.sources {
            assert!(
                s.school.is_some() && s.kind.is_some(),
                "{file}: {} has no label",
                s.name
            );
        }
        n += 1;
    }
    assert!(n >= 8, "{n} examples simulated");
}
