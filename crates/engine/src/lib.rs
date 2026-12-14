//! Forever Theorycraft simulation engine.
//!
//! The engine holds no UI code. The `forever-sim` CLI and the web app call it
//! the same way. See ROADMAP.md for the milestones that fill it in.

/// Engine version, shared by the CLI and the web app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::VERSION.is_empty());
    }
}
