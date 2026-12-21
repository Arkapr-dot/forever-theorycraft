use forever_engine::cache::{data_fingerprint, eval_key};
use forever_engine::{
    Character, ClassData, EvalCache, optimize_rotation_cached, stat_weights_cached,
};
use std::time::Instant;

fn load(class: &str) -> ClassData {
    let c = std::fs::read_to_string(format!("../../data/{class}/class.json")).unwrap();
    let t = std::fs::read_to_string(format!("../../data/{class}/talents.json")).unwrap();
    ClassData::from_json(&c)
        .unwrap()
        .with_talents_json(&t)
        .unwrap()
}

fn character(file: &str) -> Character {
    Character::from_json(&std::fs::read_to_string(format!("../../examples/{file}")).unwrap())
        .unwrap()
}

fn json<T: serde::Serialize>(x: &T) -> String {
    serde_json::to_string(x).unwrap()
}

#[test]
fn the_key_follows_every_input() {
    let d = load("rogue");
    let c = character("human-rogue-60.json");
    let fp = data_fingerprint(&d);
    let key = |c: &Character| eval_key(fp, c, false, 0..10);
    assert_eq!(key(&c), key(&c.clone()));
    let mut seed = c.clone();
    seed.fight.seed += 1;
    assert_ne!(key(&c), key(&seed));
    let mut rot = c.clone();
    rot.rotation.pop();
    assert_ne!(key(&c), key(&rot));
    assert_ne!(key(&c), eval_key(fp, &c, true, 0..10));
    assert_ne!(key(&c), eval_key(fp, &c, false, 0..11));
    // A changed data value is a different key.
    let mut d2 = d.clone();
    d2.values.values_mut().next().unwrap().value += 1.0;
    assert_ne!(fp, data_fingerprint(&d2));
    assert_eq!(fp, data_fingerprint(&d.clone()));
}

#[test]
fn the_cache_is_bounded_and_drops_the_oldest() {
    let mut cache = EvalCache::new(2);
    cache.insert(1, vec![1.0]);
    cache.insert(2, vec![2.0]);
    assert!(cache.get(1).is_some()); // 2 is now the least recently used
    cache.insert(3, vec![3.0]);
    assert_eq!(cache.len(), 2);
    assert!(cache.get(2).is_none());
    assert!(cache.get(1).is_some() && cache.get(3).is_some());
    let mut off = EvalCache::new(0);
    off.insert(1, vec![1.0]);
    assert!(off.is_empty());
}

#[test]
fn weights_repeat_is_a_hit_and_identical() {
    let (d, c) = (load("hunter"), character("night-elf-hunter-60.json"));
    let mut cache = EvalCache::new(100);
    let a = stat_weights_cached(&d, &c, &mut |_, _| {}, &mut cache).unwrap();
    let (hits, misses) = (cache.hits, cache.misses);
    assert_eq!(hits, 0);
    let b = stat_weights_cached(&d, &c, &mut |_, _| {}, &mut cache).unwrap();
    assert_eq!(cache.misses, misses, "the second run must not miss");
    assert_eq!(cache.hits, misses);
    let off = stat_weights_cached(&d, &c, &mut |_, _| {}, &mut EvalCache::new(0)).unwrap();
    assert_eq!(json(&a), json(&b));
    assert_eq!(json(&a), json(&off));
    // A changed data value misses.
    let mut d2 = d.clone();
    d2.values.values_mut().next().unwrap().value += 1.0;
    let before = cache.misses;
    stat_weights_cached(&d2, &c, &mut |_, _| {}, &mut cache).unwrap();
    assert!(cache.misses > before);
}

/// Prints evaluation counts and times: `cargo test --release -p forever-engine --test cache -- --nocapture`.
#[test]
fn the_search_is_identical_with_and_without_the_cache() {
    for (class, file) in [
        ("rogue", "human-rogue-60.json"),
        ("hunter", "night-elf-hunter-60.json"),
    ] {
        let (d, c) = (load(class), character(file));
        let t = Instant::now();
        let off = optimize_rotation_cached(&d, &c, &mut |_, _| {}, &mut EvalCache::new(0)).unwrap();
        let t_off = t.elapsed();
        let mut cache = EvalCache::new(4096);
        let t = Instant::now();
        let on = optimize_rotation_cached(&d, &c, &mut |_, _| {}, &mut cache).unwrap();
        let t_on = t.elapsed();
        assert_eq!(json(&off), json(&on));
        let (h, m) = (cache.hits, cache.misses);
        let t = Instant::now();
        let again = optimize_rotation_cached(&d, &c, &mut |_, _| {}, &mut cache).unwrap();
        let t_again = t.elapsed();
        assert_eq!(json(&off), json(&again));
        // Only rotations that cannot run miss again: they are never stored.
        assert!(cache.misses - m < m / 4, "a repeated search must hit");
        println!(
            "{class}: evaluations {}, fights simulated {} ({} lookups), cache hits {h} misses {m}; \
             without cache {t_off:?}, with cache {t_on:?}, repeated search {t_again:?}",
            on.evaluations,
            on.search_fights,
            h + m
        );
    }
}
