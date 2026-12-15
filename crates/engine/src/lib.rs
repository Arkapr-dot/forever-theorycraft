//! Forever Theorycraft simulation engine.
//!
//! The engine holds no UI code. The `forever-sim` CLI and the web app call it
//! the same way. See ROADMAP.md for the milestones that fill it in.

pub mod data;
pub mod sim;
pub mod stats;
pub mod weights;

pub use data::{Gap, HunterData, Status, Tagged};
pub use sim::{Fight, SimResult, simulate};
pub use stats::{Character, HunterStats, derive_hunter_stats};
pub use weights::{WeightsResult, stat_weights, weights_csv};

/// Engine version, shared by the CLI and the web app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
