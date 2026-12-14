//! Forever Theorycraft simulation engine.
//!
//! The engine holds no UI code. The `forever-sim` CLI and the web app call it
//! the same way. See ROADMAP.md for the milestones that fill it in.

pub mod data;
pub mod sim;
pub mod stats;

pub use data::{HunterData, Status, Tagged};
pub use stats::{Character, HunterStats, derive_hunter_stats};

/// Engine version, shared by the CLI and the web app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
