//! Forever Theorycraft simulation engine.
//!
//! The engine holds no UI code. The `forever-sim` CLI and the web app call it
//! the same way. See ROADMAP.md for the milestones that fill it in.

pub mod buffs;
pub mod cache;
pub mod classes;
pub mod data;
pub mod gear_search;
pub mod goal;
pub mod idea;
pub mod items;
pub mod melee;
pub mod optimize;
pub mod request;
pub mod sim;
pub mod stats;
pub mod talents;
pub mod weights;

pub use buffs::{BuffDb, BuffSummary, apply_buffs};
pub use cache::EvalCache;
pub use classes::{ClassRules, rules_for};
pub use data::{AutoAttack, ClassData, Gap, OnHitProc, Status, Tagged};
pub use gear_search::Proficiency;
pub use goal::{GoalResult, optimize_goal};
pub use idea::{IdeaOptions, IdeaResult, optimize_idea};
pub use items::{GearSummary, ItemDb, apply_gear};
pub use optimize::{
    RotationChange, RotationResult, RotationStep, optimize_rotation, optimize_rotation_cached,
    optimize_rotation_with_progress,
};
pub use sim::{
    Access, AddPlan, AddTarget, ArmorStep, BossAttacks, DamageGroup, Fight, Goal, Progress,
    SimResult, SourceResult, TargetWindow, UptimeWindow, simulate, simulate_with_progress,
};
pub use stats::{Character, Stats, derive_stats};
pub use talents::{TalentTree, talent_points};
pub use weights::{
    WeightsResult, stat_weights, stat_weights_cached, stat_weights_with_progress, weights_csv,
};

/// Engine version, shared by the CLI and the web app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
