//! Combat simulation (M2/M3, in progress).

use serde::{Deserialize, Serialize};

/// Fight settings, read from the character file.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Fight {
    pub duration_seconds: f64,
    pub target_armor: f64,
    pub iterations: u32,
    pub seed: u64,
}

impl Default for Fight {
    fn default() -> Self {
        Self {
            duration_seconds: 180.0,
            target_armor: 0.0,
            iterations: 1000,
            seed: 1,
        }
    }
}
