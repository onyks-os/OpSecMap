// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! OpSecMap
//!
//! In-memory model and evaluator for account access dependencies. The library
//! records reachable resources, their access origins, and missing prerequisites
//! for blocked routes. It also encrypts maps and reads and writes map files, so
//! every frontend shares the same rules. The binary reads map commands from
//! standard input.
//!
//! The public API is still evolving during early development.

/// The crate version, taken from `Cargo.toml` at compile time.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

mod crypto;
mod layout;
mod model;
mod persistence;
mod storage;

pub use crypto::{decrypt, encrypt, is_encrypted, CryptoError};
pub use layout::{layout, Edge, Layout, Node, PlacedNode, Waypoint};
pub use model::{
    circular_routes, create_resource, group_losses, losses, lost_with, recovery_plan, suggestions,
    AccessEvidence, AccessOrigin, BlockedRoute, DependencyMap, DocumentationCoverage, Evaluation,
    EvaluationError, Group, GroupError, GroupLoss, Loss, MapError, RecoveryPlan, RecoveryStep,
    Resource, ResourceError, ResourceId, ResourceStatus, Route, RouteError, RouteId, Scenario,
    ScenarioError, Suggestion,
};
pub use persistence::{
    from_json, from_json_with_scenario, to_json, to_json_with_scenario, MapFileError,
};
pub use storage::{
    check_writable, into_text, read_map_file, write_map_file, StorageError, MAX_FILE_BYTES,
};

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_is_not_empty() {
        assert_ne!(VERSION, "");
    }
}
