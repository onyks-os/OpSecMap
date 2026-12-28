// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Resources that one event takes away together.

use super::resource::ResourceId;
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

/// Resources kept together, such as the phone and the ID document in one bag:
/// a theft or a fire takes them all. A resource can be in several groups.
///
/// A group says nothing about access: it never opens or closes a route by
/// itself. It is a loss to ask about, as in [`group_losses`](crate::group_losses).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The name, unique in a map.
    name: Arc<str>,
    /// The resources kept together, at least one.
    members: Arc<[ResourceId]>,
}

impl Group {
    /// Creates a group from its name and its members.
    ///
    /// # Errors
    ///
    /// Returns [`GroupError::EmptyName`] for a blank name,
    /// [`GroupError::NoMembers`] when there are no members, or
    /// [`GroupError::DuplicateMember`] when one appears twice.
    pub fn new(name: String, members: Vec<ResourceId>) -> Result<Self, GroupError> {
        if name.trim().is_empty() {
            return Err(GroupError::EmptyName);
        }
        if members.is_empty() {
            return Err(GroupError::NoMembers);
        }
        let mut seen = HashSet::new();
        if let Some(twice) = members.iter().find(|member| !seen.insert(*member)) {
            return Err(GroupError::DuplicateMember(twice.clone()));
        }
        Ok(Self {
            name: name.into(),
            members: members.into(),
        })
    }

    /// Returns the group's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the resources kept together, in their declared order.
    #[must_use]
    pub fn members(&self) -> &[ResourceId] {
        &self.members
    }

    /// The group without `id`, or `None` if nothing is left in it.
    pub(super) fn without(&self, id: &ResourceId) -> Option<Self> {
        let members: Vec<ResourceId> = self.members.iter().filter(|m| *m != id).cloned().collect();
        (!members.is_empty()).then(|| Self {
            name: self.name.clone(),
            members: members.into(),
        })
    }
}

/// Invalid data found while creating a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupError {
    /// The name is empty or contains only whitespace.
    EmptyName,
    /// The group has no members.
    NoMembers,
    /// The same resource appears more than once.
    DuplicateMember(ResourceId),
}

impl fmt::Display for GroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => f.write_str("group name is empty or blank"),
            Self::NoMembers => f.write_str("a group needs at least one resource"),
            Self::DuplicateMember(id) => {
                write!(f, "resource \"{}\" is in the group twice", id.as_str())
            }
        }
    }
}

impl std::error::Error for GroupError {}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{Group, GroupError};
    use crate::model::{create_resource, DependencyMap, MapError, ResourceId};

    fn id(value: &str) -> ResourceId {
        ResourceId::new(value.to_string()).expect("test ID must be valid")
    }

    fn bag(members: &[&str]) -> Result<Group, GroupError> {
        Group::new("Bag".to_string(), members.iter().map(|m| id(m)).collect())
    }

    fn map() -> DependencyMap {
        let mut map = DependencyMap::new();
        for name in ["phone", "card"] {
            let resource = create_resource(name.to_string(), "Test".to_string());
            map.insert(resource.expect("valid")).expect("distinct");
        }
        map
    }

    #[test]
    fn a_group_has_a_name_and_distinct_members() {
        assert_eq!(bag(&[]), Err(GroupError::NoMembers));
        assert_eq!(
            bag(&["phone", "card", "phone"]),
            Err(GroupError::DuplicateMember(id("phone")))
        );
        assert_eq!(
            Group::new(" ".to_string(), vec![id("phone")]),
            Err(GroupError::EmptyName)
        );
        assert!(bag(&["phone", "card"]).is_ok());
    }

    #[test]
    fn a_map_refuses_a_second_group_of_the_same_name_and_unknown_members() {
        let mut map = map();
        assert_eq!(
            map.insert_group(bag(&["phone", "keys"]).expect("valid")),
            Err(MapError::UnknownGroupMember(id("keys")))
        );
        assert_eq!(map.insert_group(bag(&["phone"]).expect("valid")), Ok(()));
        assert_eq!(
            map.insert_group(bag(&["card"]).expect("valid")),
            Err(MapError::DuplicateGroup("Bag".to_string()))
        );
        assert_eq!(map.groups().len(), 1);
        assert!(map.remove_group("Bag").is_ok());
        assert_eq!(
            map.remove_group("Bag"),
            Err(MapError::GroupNotFound("Bag".to_string()))
        );
    }

    #[test]
    fn a_removed_resource_leaves_its_groups_and_an_empty_group_goes() {
        let mut map = map();
        map.insert_group(bag(&["phone", "card"]).expect("valid"))
            .expect("fits");
        map.remove_resource(&id("phone")).expect("unused");
        assert_eq!(map.groups()[0].members(), [id("card")]);
        map.remove_resource(&id("card")).expect("unused");
        assert_eq!(map.groups(), []);
    }
}
