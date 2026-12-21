//! A bounded in-memory cache of simulated fights, for searches that evaluate the same
//! request again and again (rotation search, stat weights, a future gear or talent search).
//! Per process, never persisted.

use crate::data::ClassData;
use crate::stats::Character;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Entries the process-wide cache keeps before it drops the least recently used one.
pub const CAPACITY: usize = 4096;

/// FNV-1a 64: small, stable across platforms and releases.
fn fnv1a(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in *p {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // Part separator, so ("ab", "c") and ("a", "bc") differ.
        h ^= 0xff;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Canonical JSON: object keys sorted (serde_json's map is a BTreeMap), no whitespace.
fn canonical<T: serde::Serialize>(x: &T) -> String {
    serde_json::to_value(x)
        .and_then(|v| serde_json::to_string(&v))
        .unwrap_or_default()
}

/// Hash of the game data a simulation reads (class rules, abilities, talents, race stats).
pub fn data_fingerprint(data: &ClassData) -> u64 {
    fnv1a(&[canonical(data).as_bytes()])
}

/// Key of the fights `first_fight..first_fight + count` (seed offsets) of one request:
/// the character (gear, talents, rotation, fight settings and seed), whether they are
/// search fights (a different seed range), the data fingerprint and the engine version.
pub fn eval_key(data_fp: u64, c: &Character, search: bool, range: std::ops::Range<u64>) -> u64 {
    fnv1a(&[
        crate::VERSION.as_bytes(),
        &data_fp.to_le_bytes(),
        canonical(c).as_bytes(),
        &[search as u8],
        &range.start.to_le_bytes(),
        &range.end.to_le_bytes(),
    ])
}

/// Maps a request key to the DPS of each of its fights. Least recently used entries go first.
/// A capacity of 0 stores nothing.
pub struct EvalCache {
    capacity: usize,
    tick: u64,
    map: HashMap<u64, (u64, Vec<f64>)>,
    pub hits: u64,
    pub misses: u64,
}

impl EvalCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            tick: 0,
            map: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn get(&mut self, key: u64) -> Option<Vec<f64>> {
        self.tick += 1;
        match self.map.get_mut(&key) {
            Some(e) => {
                e.0 = self.tick;
                self.hits += 1;
                Some(e.1.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn insert(&mut self, key: u64, runs: Vec<f64>) {
        if self.capacity == 0 {
            return;
        }
        self.tick += 1;
        if !self.map.contains_key(&key)
            && self.map.len() >= self.capacity
            && let Some(old) = self.map.iter().min_by_key(|(_, e)| e.0).map(|(k, _)| *k)
        {
            self.map.remove(&old);
        }
        self.map.insert(key, (self.tick, runs));
    }
}

/// The process-wide cache the plain search and weights functions use.
pub fn global() -> &'static Mutex<EvalCache> {
    static G: OnceLock<Mutex<EvalCache>> = OnceLock::new();
    G.get_or_init(|| Mutex::new(EvalCache::new(CAPACITY)))
}
