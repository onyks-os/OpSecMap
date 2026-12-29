// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Domain model for OpSecMap.

mod advice;
mod evaluation;
mod group;
mod map;
#[cfg(test)]
mod random;
mod recovery;
mod resource;
mod route;
mod scenario;
mod weakness;

pub use advice::{suggestions, Suggestion};
pub use evaluation::{
    AccessEvidence, AccessOrigin, BlockedRoute, Evaluation, EvaluationError, ResourceStatus,
};
pub use group::{Group, GroupError};
pub use map::{DependencyMap, MapError};
pub use recovery::{recovery_plan, RecoveryPlan, RecoveryStep};
pub use resource::{create_resource, DocumentationCoverage, Resource, ResourceError, ResourceId};
pub use route::{Route, RouteError, RouteId};
pub use scenario::{Scenario, ScenarioError};
pub use weakness::{circular_routes, group_losses, losses, lost_with, GroupLoss, Loss};
