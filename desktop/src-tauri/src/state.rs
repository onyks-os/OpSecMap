// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The map held by the app, and every operation the web view may ask for.
//!
//! Each operation validates its input with the library's constructors, as the
//! CLI does, changes the map only if every step succeeds, and answers with a
//! view: a plain copy shaped for the web view, separate from the library's
//! types so that the IPC format can change without touching the library.
//! Nothing here depends on a window, so the tests call it directly.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use opsecmap::{
    check_writable, decrypt, encrypt, from_json, into_text, is_encrypted, layout, read_map_file,
    to_json, write_map_file, DependencyMap, DocumentationCoverage, Evaluation, Node, Resource,
    ResourceId, ResourceStatus, Route, RouteId, Scenario,
};
use serde::Serialize;
use zeroize::Zeroizing;

/// The map being edited, and a file read but not yet opened. Tauri shares
/// them between commands, which may run on different threads, hence the
/// mutexes.
#[derive(Debug, Default)]
pub struct AppState {
    map: Mutex<DependencyMap>,
    picked: Mutex<Option<Picked>>,
}

/// A file the user chose to open, kept in Rust until its password arrives, so
/// that the web view never holds its bytes or its path.
#[derive(Debug)]
struct Picked {
    name: String,
    bytes: Zeroizing<Vec<u8>>,
    encrypted: bool,
}

/// What the web view learns about a chosen file: enough to ask for a password.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PickedFile {
    /// The file name, for messages only; never a path to send back.
    name: String,
    encrypted: bool,
}

/// An error shown to the user, as one line of text.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct UiError {
    message: String,
}

/// Any library error becomes its own message, as the CLI prints it.
impl<E: std::error::Error> From<E> for UiError {
    fn from(error: E) -> Self {
        UiError {
            message: error.to_string(),
        }
    }
}

impl UiError {
    fn new(message: &str) -> Self {
        UiError {
            message: message.to_string(),
        }
    }
}

/// The whole map, with its layout, as the web view draws it.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapView {
    resources: Vec<ResourceView>,
    routes: Vec<RouteView>,
    layout: LayoutView,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ResourceView {
    id: String,
    label: String,
    /// `unknown`, `incomplete` or `complete`.
    coverage: &'static str,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct RouteView {
    id: String,
    label: String,
    target: String,
    prerequisites: Vec<String>,
}

/// The library's layout: integer layers and positions, not pixels.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LayoutView {
    layer_count: usize,
    nodes: Vec<NodeView>,
    edges: Vec<EdgeView>,
}

/// A resource or a route; their IDs are separate, so the kind is part of the key.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct NodeKey {
    /// `resource` or `route`.
    kind: &'static str,
    id: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct NodeView {
    #[serde(flatten)]
    key: NodeKey,
    layer: usize,
    position: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct EdgeView {
    from: NodeKey,
    to: NodeKey,
    /// The edge closes a cycle and is drawn pointing back up.
    reversed: bool,
}

/// The result of one scenario, computed by the library.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct EvaluationView {
    statuses: Vec<StatusView>,
    blocked: Vec<BlockedView>,
}

/// One resource's status, in map order.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct StatusView {
    id: String,
    #[serde(flatten)]
    status: StatusKind,
}

/// [`ResourceStatus`], with the route as text.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum StatusKind {
    Excluded,
    AvailableAtStart,
    AccessibleVia { route: String },
    NotAccessible,
    Undetermined,
}

/// A route whose target stays inaccessible, with what it is missing.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BlockedView {
    route: String,
    target: String,
    missing: Vec<String>,
}

impl From<&DependencyMap> for MapView {
    fn from(map: &DependencyMap) -> Self {
        let resources = map
            .resources()
            .iter()
            .map(|resource| ResourceView {
                id: resource.id().as_str().to_string(),
                label: resource.label().to_string(),
                coverage: coverage_name(resource.coverage()),
            })
            .collect();
        let routes = map
            .routes()
            .iter()
            .map(|route| RouteView {
                id: route.id().as_str().to_string(),
                label: route.label().to_string(),
                target: route.target().as_str().to_string(),
                prerequisites: ids(route.prerequisites()),
            })
            .collect();
        let layout = layout(map);
        MapView {
            resources,
            routes,
            layout: LayoutView {
                layer_count: layout.layer_count(),
                nodes: layout
                    .nodes()
                    .iter()
                    .map(|placed| NodeView {
                        key: node_key(&placed.node),
                        layer: placed.layer,
                        position: placed.position,
                    })
                    .collect(),
                edges: layout
                    .edges()
                    .iter()
                    .map(|edge| EdgeView {
                        from: node_key(&edge.from),
                        to: node_key(&edge.to),
                        reversed: edge.reversed,
                    })
                    .collect(),
            },
        }
    }
}

fn node_key(node: &Node) -> NodeKey {
    match node {
        Node::Resource(id) => NodeKey {
            kind: "resource",
            id: id.as_str().to_string(),
        },
        Node::Route(id) => NodeKey {
            kind: "route",
            id: id.as_str().to_string(),
        },
    }
}

fn ids(ids: &[ResourceId]) -> Vec<String> {
    ids.iter().map(|id| id.as_str().to_string()).collect()
}

/// The words the CLI's `coverage` command accepts.
fn coverage_name(coverage: DocumentationCoverage) -> &'static str {
    match coverage {
        DocumentationCoverage::Unknown => "unknown",
        DocumentationCoverage::Incomplete => "incomplete",
        DocumentationCoverage::Complete => "complete",
    }
}

fn parse_coverage(name: &str) -> Result<DocumentationCoverage, UiError> {
    match name {
        "unknown" => Ok(DocumentationCoverage::Unknown),
        "incomplete" => Ok(DocumentationCoverage::Incomplete),
        "complete" => Ok(DocumentationCoverage::Complete),
        _ => Err(UiError::new(
            "coverage must be unknown, incomplete or complete",
        )),
    }
}

/// The last component of `path`, for messages: the web view is never told
/// where a file is.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "the file".to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Checks a new password as the CLI does: not empty, and typed twice the same.
pub fn new_password(
    password: Zeroizing<String>,
    repeat: &Zeroizing<String>,
) -> Result<Zeroizing<String>, UiError> {
    if password.is_empty() {
        return Err(UiError::new("the password is empty"));
    }
    if password != *repeat {
        return Err(UiError::new("the two passwords do not match"));
    }
    Ok(password)
}

fn resource_ids(ids: Vec<String>) -> Result<Vec<ResourceId>, UiError> {
    Ok(ids
        .into_iter()
        .map(ResourceId::new)
        .collect::<Result<_, _>>()?)
}

impl AppState {
    /// Locks the map. A mutex is poisoned only if a command panicked while
    /// holding it; the map may then be half-changed, so it is refused.
    fn map(&self) -> Result<MutexGuard<'_, DependencyMap>, UiError> {
        self.map
            .lock()
            .map_err(|_| UiError::new("the map is unavailable after an internal error"))
    }

    fn picked(&self) -> Result<MutexGuard<'_, Option<Picked>>, UiError> {
        self.picked
            .lock()
            .map_err(|_| UiError::new("the chosen file is unavailable after an internal error"))
    }

    pub fn get_map(&self) -> Result<MapView, UiError> {
        Ok(MapView::from(&*self.map()?))
    }

    pub fn add_resource(&self, id: String, label: String) -> Result<MapView, UiError> {
        let resource = Resource::new(ResourceId::new(id)?, label)?;
        let mut map = self.map()?;
        map.insert(resource)?;
        Ok(MapView::from(&*map))
    }

    pub fn add_route(
        &self,
        id: String,
        target: String,
        prerequisites: Vec<String>,
        label: String,
    ) -> Result<MapView, UiError> {
        let route = Route::new(
            RouteId::new(id)?,
            label,
            ResourceId::new(target)?,
            resource_ids(prerequisites)?,
        )?;
        let mut map = self.map()?;
        map.insert_route(route)?;
        Ok(MapView::from(&*map))
    }

    pub fn set_coverage(&self, id: String, coverage: &str) -> Result<MapView, UiError> {
        let id = ResourceId::new(id)?;
        let coverage = parse_coverage(coverage)?;
        let mut map = self.map()?;
        map.set_coverage(&id, coverage)?;
        Ok(MapView::from(&*map))
    }

    pub fn remove_resource(&self, id: String) -> Result<MapView, UiError> {
        let id = ResourceId::new(id)?;
        let mut map = self.map()?;
        map.remove_resource(&id)?;
        Ok(MapView::from(&*map))
    }

    pub fn remove_route(&self, id: String) -> Result<MapView, UiError> {
        let id = RouteId::new(id)?;
        let mut map = self.map()?;
        map.remove_route(&id)?;
        Ok(MapView::from(&*map))
    }

    /// Reads the file at `path`, within the library's size limit, and keeps it
    /// until [`AppState::open_picked`]. A later pick replaces it.
    pub fn pick(&self, path: &Path) -> Result<PickedFile, UiError> {
        let bytes = Zeroizing::new(read_map_file(path)?);
        let picked = Picked {
            name: file_name(path),
            encrypted: is_encrypted(&bytes),
            bytes,
        };
        let view = PickedFile {
            name: picked.name.clone(),
            encrypted: picked.encrypted,
        };
        *self.picked()? = Some(picked);
        Ok(view)
    }

    /// Opens the picked file, decrypting it with `password` if it is
    /// encrypted, and replaces the map with it. On failure, the map and the
    /// picked file stay as they were, so a mistyped password can be retried.
    pub fn open_picked(&self, password: Option<&Zeroizing<String>>) -> Result<MapView, UiError> {
        let mut picked = self.picked()?;
        let file = picked
            .as_ref()
            .ok_or_else(|| UiError::new("no file has been chosen"))?;
        let decrypted;
        let plaintext: &[u8] = if file.encrypted {
            let password = password
                .ok_or_else(|| UiError::new("this file is encrypted: enter its password"))?;
            decrypted = decrypt(&file.bytes, password.as_bytes())?;
            &decrypted
        } else {
            &file.bytes
        };
        let opened = from_json(into_text(plaintext)?)?;
        *picked = None;
        let mut map = self.map()?;
        *map = opened;
        Ok(MapView::from(&*map))
    }

    /// Encrypts the map with `password` and writes it to `path`. The
    /// destination is checked before the slow key derivation, as in the CLI.
    pub fn save_to(&self, path: &Path, password: &Zeroizing<String>) -> Result<String, UiError> {
        let map = self.map()?;
        let text = Zeroizing::new(to_json(&map)?);
        check_writable(path)?;
        let ciphertext = encrypt(text.as_bytes(), password.as_bytes())?;
        write_map_file(path, &ciphertext)?;
        Ok(format!(
            "saved {} resources and {} routes to {} (encrypted)",
            map.resources().len(),
            map.routes().len(),
            file_name(path)
        ))
    }

    /// Writes the map to `path` as plain JSON, for reading or version control.
    pub fn export_to(&self, path: &Path) -> Result<String, UiError> {
        let map = self.map()?;
        write_map_file(path, to_json(&map)?.as_bytes())?;
        Ok(format!(
            "exported {} resources and {} routes to {} (plain text, NOT ENCRYPTED)",
            map.resources().len(),
            map.routes().len(),
            file_name(path)
        ))
    }

    /// Evaluates a scenario: every status comes from [`Evaluation::status`],
    /// the same rule the CLI prints, so the two always agree.
    pub fn evaluate(
        &self,
        initial: Vec<String>,
        excluded: Vec<String>,
    ) -> Result<EvaluationView, UiError> {
        let scenario = Scenario::new(resource_ids(initial)?, resource_ids(excluded)?)?;
        let map = self.map()?;
        let evaluation = Evaluation::evaluate(&map, &scenario)?;
        let statuses = map
            .resources()
            .iter()
            .map(|resource| StatusView {
                id: resource.id().as_str().to_string(),
                status: match evaluation.status(&scenario, resource.id()) {
                    ResourceStatus::Excluded => StatusKind::Excluded,
                    ResourceStatus::AvailableAtStart => StatusKind::AvailableAtStart,
                    ResourceStatus::AccessibleVia(route) => StatusKind::AccessibleVia {
                        route: route.as_str().to_string(),
                    },
                    ResourceStatus::NotAccessible => StatusKind::NotAccessible,
                    ResourceStatus::Undetermined => StatusKind::Undetermined,
                },
            })
            .collect();
        let blocked = evaluation
            .blocked_routes()
            .iter()
            .map(|blocked| BlockedView {
                route: blocked.route().as_str().to_string(),
                target: blocked.target().as_str().to_string(),
                missing: ids(blocked.missing()),
            })
            .collect();
        Ok(EvaluationView { statuses, blocked })
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::path::PathBuf;

    use zeroize::Zeroizing;

    use super::{new_password, AppState, StatusKind, StatusView, UiError};

    /// A new, empty folder for one test, removed by the test.
    fn test_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("opsecmap-desktop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).expect("test folder must be created");
        folder
    }

    fn password(text: &str) -> Zeroizing<String> {
        Zeroizing::new(text.to_string())
    }

    fn s(value: &str) -> String {
        value.to_string()
    }

    /// The fictional example of the plan: email by login or recovery sheet,
    /// bank by email and phone.
    fn example() -> AppState {
        let state = AppState::default();
        for id in ["email", "password-store", "phone", "recovery-sheet", "bank"] {
            state
                .add_resource(s(id), format!("Test {id}"))
                .expect("test resource must be added");
        }
        for (id, target, prerequisites) in [
            ("email-login", "email", vec!["password-store", "phone"]),
            ("email-recovery", "email", vec!["recovery-sheet"]),
            ("bank-login", "bank", vec!["email", "phone"]),
        ] {
            state
                .add_route(
                    s(id),
                    s(target),
                    prerequisites.into_iter().map(s).collect(),
                    format!("Test {id}"),
                )
                .expect("test route must be added");
        }
        state
    }

    #[test]
    fn edits_return_the_whole_map_with_its_layout() {
        let state = example();
        let view = state
            .set_coverage(s("email"), "complete")
            .expect("coverage must be set");

        assert_eq!(view, state.get_map().expect("map must be read"));
        assert_eq!(view.resources.len(), 5);
        assert_eq!(view.resources[0].coverage, "complete");
        assert_eq!(view.routes[2].prerequisites, ["email", "phone"]);
        assert_eq!(view.layout.layer_count, 5);
        assert_eq!(view.layout.nodes.len(), 8);
        assert_eq!(view.layout.edges.len(), 8);
    }

    #[test]
    fn a_refused_edit_reports_the_library_error_and_changes_nothing() {
        let state = example();
        let before = state.get_map().expect("map must be read");

        let error = state
            .add_route(s("to-nowhere"), s("missing"), vec![s("phone")], s("Test"))
            .expect_err("a route to a missing resource must be refused");
        assert!(error.message.contains("missing"), "{}", error.message);
        assert!(state.add_resource(s("  "), s("Blank")).is_err());
        assert!(state.set_coverage(s("email"), "maybe").is_err());
        assert!(
            state.remove_resource(s("phone")).is_err(),
            "phone is in use"
        );

        assert_eq!(state.get_map().expect("map must be read"), before);
    }

    #[test]
    fn removals_take_effect() {
        let state = example();
        state.remove_route(s("bank-login")).expect("route must go");
        let view = state.remove_resource(s("bank")).expect("resource must go");

        assert_eq!(view.routes.len(), 2);
        assert!(view.resources.iter().all(|r| r.id != "bank"));
    }

    #[test]
    fn evaluate_gives_the_statuses_and_blocked_routes_of_the_library() {
        let state = example();
        let result = state
            .evaluate(
                vec![s("password-store"), s("recovery-sheet")],
                vec![s("phone")],
            )
            .expect("evaluation must succeed");

        let status = |id: &str| StatusView {
            id: s(id),
            status: match id {
                "email" => StatusKind::AccessibleVia {
                    route: s("email-recovery"),
                },
                "password-store" | "recovery-sheet" => StatusKind::AvailableAtStart,
                "phone" => StatusKind::Excluded,
                _ => StatusKind::Undetermined,
            },
        };
        assert_eq!(
            result.statuses,
            ["email", "password-store", "phone", "recovery-sheet", "bank"].map(status)
        );
        assert_eq!(result.blocked.len(), 1);
        assert_eq!(result.blocked[0].route, "bank-login");
        assert_eq!(result.blocked[0].missing, ["phone"]);
    }

    #[test]
    fn evaluate_refuses_an_unknown_or_repeated_id() {
        let state = example();

        assert!(state.evaluate(vec![s("nowhere")], vec![]).is_err());
        assert!(state.evaluate(vec![s("phone")], vec![s("phone")]).is_err());
    }

    #[test]
    fn views_have_the_json_shape_the_web_view_reads() {
        let state = example();
        let map = serde_json::to_value(state.get_map().expect("map must be read"))
            .expect("view must serialize");
        let result = serde_json::to_value(
            state
                .evaluate(vec![s("recovery-sheet")], vec![])
                .expect("evaluation must succeed"),
        )
        .expect("view must serialize");
        let error = serde_json::to_value(UiError::new("text")).expect("error must serialize");

        assert_eq!(map["layout"]["layerCount"], 5);
        assert_eq!(
            map["layout"]["nodes"][0],
            serde_json::json!({ "kind": "resource", "id": "email", "layer": 2, "position": 0 })
        );
        assert_eq!(map["layout"]["edges"][0]["from"]["kind"], "resource");
        assert_eq!(
            result["statuses"][0],
            serde_json::json!({ "id": "email", "status": "accessibleVia", "route": "email-recovery" })
        );
        assert_eq!(result["statuses"][1]["status"], "undetermined");
        assert_eq!(error, serde_json::json!({ "message": "text" }));
    }

    #[test]
    fn a_saved_map_opens_again_only_with_its_password() {
        let folder = test_folder("save");
        let path = folder.join("test.opsecmap");
        let state = example();
        let message = state
            .save_to(&path, &password("test password"))
            .expect("map must be saved");
        assert_eq!(
            message,
            "saved 5 resources and 3 routes to test.opsecmap (encrypted)"
        );

        let other = AppState::default();
        let picked = other.pick(&path).expect("file must be read");
        assert_eq!(picked.name, "test.opsecmap");
        assert!(picked.encrypted);
        assert!(other.open_picked(None).is_err());
        assert!(other.open_picked(Some(&password("wrong"))).is_err());
        let empty = AppState::default().get_map().expect("map must be read");
        assert_eq!(other.get_map().expect("map must be read"), empty);

        let opened = other
            .open_picked(Some(&password("test password")))
            .expect("the right password must open the file");
        assert_eq!(opened, state.get_map().expect("map must be read"));
        assert!(
            other.open_picked(None).is_err(),
            "the file is used only once"
        );
        std::fs::remove_dir_all(folder).expect("test folder must be removed");
    }

    #[test]
    fn an_exported_map_opens_without_a_password() {
        let folder = test_folder("export");
        let path = folder.join("test.json");
        let state = example();
        let message = state.export_to(&path).expect("map must be exported");
        assert!(message.ends_with("test.json (plain text, NOT ENCRYPTED)"));

        let other = AppState::default();
        assert!(!other.pick(&path).expect("file must be read").encrypted);
        let opened = other.open_picked(None).expect("file must open");
        assert_eq!(opened, state.get_map().expect("map must be read"));
        std::fs::remove_dir_all(folder).expect("test folder must be removed");
    }

    #[test]
    fn a_file_that_is_not_a_map_leaves_the_map_unchanged() {
        let folder = test_folder("invalid");
        let path = folder.join("notes.txt");
        std::fs::write(&path, "not a map").expect("test file must be written");
        let state = example();
        let before = state.get_map().expect("map must be read");

        state.pick(&path).expect("file must be read");
        assert!(state.open_picked(None).is_err());
        assert!(state.pick(&folder.join("missing")).is_err());
        assert!(state
            .save_to(&folder.join("no/such/folder"), &password("p"))
            .is_err());

        assert_eq!(state.get_map().expect("map must be read"), before);
        std::fs::remove_dir_all(folder).expect("test folder must be removed");
    }

    #[test]
    fn a_new_password_must_be_typed_twice_and_not_be_empty() {
        assert!(new_password(password(""), &password("")).is_err());
        assert!(new_password(password("one"), &password("two")).is_err());
        let accepted = new_password(password(" kept as typed "), &password(" kept as typed "))
            .expect("matching passwords must be accepted");
        assert_eq!(accepted.as_str(), " kept as typed ");
    }
}
