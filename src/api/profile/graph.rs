use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::api::error::{ApiErrorCode, api_error, validation_error};
use crate::api::response::api_success;
use crate::auth::CurrentUser;
use crate::storage::database::{GraphRepository, NewPosition, NewPositionConnection, NewPositionStatus, PositionStatus};

const MAX_POSITIONS: usize = 500;
const MAX_CONNECTIONS: usize = 5_000;
const MAX_STATUS_INFORMATION_SIZE: usize = 10_000;
const MAX_LOCATION_VERTICES: usize = 256;
const MIN_LOCATION_VIEW_ZOOM: f64 = 1.5;
const MAX_LOCATION_VIEW_ZOOM: f64 = 22.0;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum GraphValidationError {
    InvalidGraph,
    InvalidLocation,
    InvalidLocationView,
    LocationNotAllowed,
    StatusInformationTooLarge,
}

#[derive(Debug, Deserialize)]
pub(super) struct GraphUpdateRequest {
    pub(super) positions: Vec<PositionInput>,
    pub(super) connections: Vec<ConnectionInput>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PositionInput {
    pub(super) id: Option<Uuid>,
    pub(super) client_id: String,
    pub(super) title: String,
    pub(super) description: String,
    pub(super) current_status: String,
    pub(super) statuses: Vec<PositionStatusInput>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PositionStatusInput {
    pub(super) status: String,
    pub(super) information: Value,
}

#[derive(Debug, Deserialize)]
pub(super) struct ConnectionInput {
    pub(super) from: String,
    pub(super) to: String,
}

fn validate_status_information(status: PositionStatus, information: &Value) -> Result<(), GraphValidationError> {
    let Some(object) = information.as_object() else {
        return Err(GraphValidationError::InvalidGraph);
    };
    let serialized_size = serde_json::to_vec(information).map_err(|_| GraphValidationError::InvalidGraph)?.len();
    if serialized_size > MAX_STATUS_INFORMATION_SIZE {
        return Err(GraphValidationError::StatusInformationTooLarge);
    }

    let location = object.get("location");
    let location_view = object.get("locationView");
    if status != PositionStatus::Open && (location.is_some() || location_view.is_some()) {
        return Err(GraphValidationError::LocationNotAllowed);
    }
    if let Some(location) = location {
        validate_location(location)?;
    }
    if let Some(view) = location_view {
        if location.is_none() {
            return Err(GraphValidationError::InvalidLocationView);
        }
        validate_location_view(view)?;
    }
    Ok(())
}

fn validate_location_view(view: &Value) -> Result<(), GraphValidationError> {
    let invalid = || GraphValidationError::InvalidLocationView;
    let Some(object) = view.as_object() else {
        return Err(invalid());
    };
    if object.len() != 2 {
        return Err(invalid());
    }
    let Some(center) = object.get("center").and_then(Value::as_array) else {
        return Err(invalid());
    };
    if center.len() != 2 {
        return Err(invalid());
    }
    let Some(longitude) = center[0].as_f64() else {
        return Err(invalid());
    };
    let Some(latitude) = center[1].as_f64() else {
        return Err(invalid());
    };
    let Some(zoom) = object.get("zoom").and_then(Value::as_f64) else {
        return Err(invalid());
    };
    if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude)
        || !latitude.is_finite() || !(-90.0..=90.0).contains(&latitude)
        || !zoom.is_finite() || !(MIN_LOCATION_VIEW_ZOOM..=MAX_LOCATION_VIEW_ZOOM).contains(&zoom)
    {
        return Err(invalid());
    }
    Ok(())
}

fn validate_location(location: &Value) -> Result<(), GraphValidationError> {
    let invalid = || GraphValidationError::InvalidLocation;
    let Some(object) = location.as_object() else {
        return Err(invalid());
    };
    if object.len() != 2 || object.get("type").and_then(Value::as_str) != Some("Polygon") {
        return Err(invalid());
    }
    let Some(rings) = object.get("coordinates").and_then(Value::as_array) else {
        return Err(invalid());
    };
    if rings.len() != 1 {
        return Err(invalid());
    }
    let Some(ring) = rings[0].as_array() else {
        return Err(invalid());
    };
    if ring.len() < 4 || ring.len() > MAX_LOCATION_VERTICES + 1 {
        return Err(invalid());
    }

    let mut coordinates = Vec::with_capacity(ring.len());
    for coordinate in ring {
        let Some(pair) = coordinate.as_array() else {
            return Err(invalid());
        };
        if pair.len() != 2 {
            return Err(invalid());
        }
        let Some(longitude) = pair[0].as_f64() else {
            return Err(invalid());
        };
        let Some(latitude) = pair[1].as_f64() else {
            return Err(invalid());
        };
        if !longitude.is_finite() || !latitude.is_finite() || !(-180.0..=180.0).contains(&longitude) || !(-90.0..=90.0).contains(&latitude) {
            return Err(invalid());
        }
        coordinates.push((longitude, latitude));
    }

    if coordinates.first() != coordinates.last() {
        return Err(invalid());
    }
    let vertices = &coordinates[..coordinates.len() - 1];
    let mut distinct_vertices = Vec::with_capacity(vertices.len());
    for coordinate in vertices {
        if !distinct_vertices.contains(coordinate) {
            distinct_vertices.push(*coordinate);
        }
    }
    if distinct_vertices.len() < 3 {
        return Err(invalid());
    }
    if vertices.iter().enumerate().any(|(index, point)| (point.0 - vertices[(index + 1) % vertices.len()].0).abs() > 180.0) {
        return Err(invalid());
    }

    let double_area = vertices.iter().enumerate().fold(0.0, |area, (index, current)| {
        let next = vertices[(index + 1) % vertices.len()];
        area + current.0 * next.1 - next.0 * current.1
    });
    if double_area.abs() <= 1e-12 || has_self_intersections(vertices) {
        return Err(invalid());
    }

    Ok(())
}

fn has_self_intersections(ring: &[(f64, f64)]) -> bool {
    for first in 0..ring.len() {
        let first_end = (first + 1) % ring.len();
        for second in first + 1..ring.len() {
            let second_end = (second + 1) % ring.len();
            if first_end == second || second_end == first {
                continue;
            }
            if segments_intersect(ring[first], ring[first_end], ring[second], ring[second_end]) {
                return true;
            }
        }
    }
    false
}

fn segments_intersect(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    const EPSILON: f64 = 1e-10;
    let ab_c = orientation(a, b, c);
    let ab_d = orientation(a, b, d);
    let cd_a = orientation(c, d, a);
    let cd_b = orientation(c, d, b);

    if ((ab_c > EPSILON && ab_d < -EPSILON) || (ab_c < -EPSILON && ab_d > EPSILON)) && ((cd_a > EPSILON && cd_b < -EPSILON) || (cd_a < -EPSILON && cd_b > EPSILON)) {
        return true;
    }
    (ab_c.abs() <= EPSILON && lies_on_segment(c, a, b)) || (ab_d.abs() <= EPSILON && lies_on_segment(d, a, b)) || (cd_a.abs() <= EPSILON && lies_on_segment(a, c, d)) || (cd_b.abs() <= EPSILON && lies_on_segment(b, c, d))
}

fn orientation(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn lies_on_segment(point: (f64, f64), start: (f64, f64), end: (f64, f64)) -> bool {
    const EPSILON: f64 = 1e-10;
    point.0 >= start.0.min(end.0) - EPSILON && point.0 <= start.0.max(end.0) + EPSILON && point.1 >= start.1.min(end.1) - EPSILON && point.1 <= start.1.max(end.1) + EPSILON
}

impl GraphUpdateRequest {
    pub(super) fn validate(self) -> Result<(Vec<NewPosition>, Vec<NewPositionConnection>), GraphValidationError> {
        if self.positions.len() > MAX_POSITIONS || self.connections.len() > MAX_CONNECTIONS {
            return Err(GraphValidationError::InvalidGraph);
        }

        let mut client_ids = HashSet::with_capacity(self.positions.len());
        let mut database_ids = HashSet::with_capacity(self.positions.len());
        let mut positions = Vec::with_capacity(self.positions.len());

        for position in self.positions {
            if position.client_id.trim().is_empty()
                || position.client_id.len() > 128
                || !client_ids.insert(position.client_id.clone())
                || position.title.trim().is_empty()
                || position.title.chars().count() > 120
                || position.title.contains('\0')
                || position.description.chars().count() > 5_000
                || position.description.contains('\0')
                || position.statuses.is_empty()
                || position.statuses.len() > 4
                || position.id.is_some_and(|id| !database_ids.insert(id))
            {
                return Err(GraphValidationError::InvalidGraph);
            }

            let current_status = PositionStatus::from_str(&position.current_status).ok_or(GraphValidationError::InvalidGraph)?;
            let mut statuses = Vec::with_capacity(position.statuses.len());
            let mut status_names = HashSet::with_capacity(position.statuses.len());

            for status in position.statuses {
                let status_name = PositionStatus::from_str(&status.status).ok_or(GraphValidationError::InvalidGraph)?;
                if !status_names.insert(status_name) {
                    return Err(GraphValidationError::InvalidGraph);
                }
                validate_status_information(status_name, &status.information)?;

                statuses.push(NewPositionStatus { status: status_name, information: status.information });
            }

            if !status_names.contains(&current_status) {
                return Err(GraphValidationError::InvalidGraph);
            }

            positions.push(NewPosition { id: position.id, client_id: position.client_id, title: position.title, description: position.description, current_status, statuses });
        }

        let mut indegree = client_ids.iter().map(|client_id| (client_id.clone(), 0usize)).collect::<HashMap<_, _>>();
        let mut children = HashMap::<String, Vec<String>>::new();
        let mut undirected_connections = HashSet::with_capacity(self.connections.len());
        let mut connections = Vec::with_capacity(self.connections.len());

        for connection in self.connections {
            if connection.from == connection.to || !client_ids.contains(&connection.from) || !client_ids.contains(&connection.to) {
                return Err(GraphValidationError::InvalidGraph);
            }

            let pair = if connection.from < connection.to { (connection.from.clone(), connection.to.clone()) } else { (connection.to.clone(), connection.from.clone()) };
            if !undirected_connections.insert(pair) {
                return Err(GraphValidationError::InvalidGraph);
            }

            *indegree.get_mut(&connection.to).ok_or(GraphValidationError::InvalidGraph)? += 1;
            children.entry(connection.from.clone()).or_default().push(connection.to.clone());
            connections.push(NewPositionConnection { from: connection.from, to: connection.to });
        }

        let mut ready = indegree.iter().filter_map(|(client_id, count)| (*count == 0).then_some(client_id.clone())).collect::<VecDeque<_>>();
        let mut visited = 0;
        while let Some(client_id) = ready.pop_front() {
            visited += 1;
            for child in children.get(&client_id).into_iter().flatten() {
                let child_indegree = indegree.get_mut(child).ok_or(GraphValidationError::InvalidGraph)?;
                *child_indegree -= 1;
                if *child_indegree == 0 {
                    ready.push_back(child.clone());
                }
            }
        }

        if visited != client_ids.len() {
            return Err(GraphValidationError::InvalidGraph);
        }

        Ok((positions, connections))
    }
}

pub async fn update(State(graph): State<Arc<dyn GraphRepository>>, CurrentUser(user): CurrentUser, Json(input): Json<GraphUpdateRequest>) -> impl IntoResponse {
    if !user.role.can_edit_profiles() {
        return api_error(StatusCode::FORBIDDEN, ApiErrorCode::Forbidden, "Your organization role cannot edit profiles.");
    }

    let (positions_input, connections) = match input.validate() {
        Ok(graph) => graph,
        Err(error) => {
            let message = match error {
                GraphValidationError::InvalidGraph => "The organization graph contains invalid or unsupported data.",
                GraphValidationError::InvalidLocation => "An open-position location must be a valid closed GeoJSON Polygon with at most 256 vertices and coordinates in longitude and latitude ranges.",
                GraphValidationError::InvalidLocationView => "An open-position location view must have a valid center and zoom and be saved with its location.",
                GraphValidationError::LocationNotAllowed => "Location data is only allowed on open positions.",
                GraphValidationError::StatusInformationTooLarge => "Each status information value, including its location and map view, must be 10,000 bytes or less.",
            };
            let field_message = match error {
                GraphValidationError::InvalidGraph => "Check the positions and connections.",
                GraphValidationError::InvalidLocation => "Check the open-position location.",
                GraphValidationError::InvalidLocationView => "Check the open-position map view.",
                GraphValidationError::LocationNotAllowed => "Remove location data from non-open positions.",
                GraphValidationError::StatusInformationTooLarge => "Reduce the position status information.",
            };
            return validation_error(message, &[("positions", field_message)]);
        }
    };
    match graph.replace_graph_by_organization_id(user.organization.id, positions_input, connections).await {
        Ok(()) => api_success(StatusCode::OK, serde_json::json!({})),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to update organization graph");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "The organization graph could not be saved. Please try again.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn position(client_id: &str, status: &str) -> PositionInput {
        PositionInput { id: None, client_id: client_id.to_owned(), title: format!("{client_id} title"), description: String::new(), current_status: status.to_owned(), statuses: vec![PositionStatusInput { status: status.to_owned(), information: json!({"information": ""}) }] }
    }

    fn request(positions: Vec<PositionInput>, connections: Vec<ConnectionInput>) -> GraphUpdateRequest {
        GraphUpdateRequest { positions, connections }
    }

    fn location_status(status: &str, location: Value) -> PositionInput {
        let mut input = position("manager", status);
        input.statuses[0].information = json!({
            "information": "Position details",
            "location": location
        });
        input
    }

    fn valid_polygon() -> Value {
        json!({
            "type": "Polygon",
            "coordinates": [[[10.0, 10.0], [14.0, 10.0], [12.0, 13.0], [10.0, 10.0]]]
        })
    }

    #[test]
    fn accepts_a_valid_graph_with_connections() {
        let result = request(vec![position("manager", "open"), position("report", "FILLED")], vec![ConnectionInput { from: "manager".to_owned(), to: "report".to_owned() }]).validate();

        let (positions, connections) = result.expect("graph should be valid");
        assert_eq!(positions.len(), 2);
        assert_eq!(connections.len(), 1);
    }

    #[test]
    fn rejects_connections_to_unknown_positions() {
        let result = request(vec![position("manager", "open")], vec![ConnectionInput { from: "manager".to_owned(), to: "missing".to_owned() }]);

        assert!(result.validate().is_err());
    }

    #[test]
    fn rejects_cycles_and_duplicate_reverse_connections() {
        let cycle = request(
            vec![position("one", "open"), position("two", "open"), position("three", "open")],
            vec![ConnectionInput { from: "one".to_owned(), to: "two".to_owned() }, ConnectionInput { from: "two".to_owned(), to: "three".to_owned() }, ConnectionInput { from: "three".to_owned(), to: "one".to_owned() }],
        );
        assert!(cycle.validate().is_err());

        let reverse = request(vec![position("one", "open"), position("two", "open")], vec![ConnectionInput { from: "one".to_owned(), to: "two".to_owned() }, ConnectionInput { from: "two".to_owned(), to: "one".to_owned() }]);
        assert!(reverse.validate().is_err());
    }

    #[test]
    fn rejects_graphs_without_the_current_status_record() {
        let mut input = position("manager", "open");
        input.current_status = "closed".to_owned();

        assert!(request(vec![input], Vec::new()).validate().is_err());
    }

    #[test]
    fn accepts_valid_open_location_and_legacy_information_without_location() {
        let legacy = request(vec![position("legacy", "open")], Vec::new()).validate().expect("legacy information should remain valid");
        assert_eq!(legacy.0[0].statuses[0].information, json!({"information": ""}));

        let location = valid_polygon();
        let input = location_status("open", location.clone());
        let (positions, _) = request(vec![input], Vec::new()).validate().expect("valid location should be accepted");
        assert_eq!(positions[0].statuses[0].information["location"], location);
    }

    #[test]
    fn accepts_a_valid_saved_open_location_view() {
        let mut input = location_status("open", valid_polygon());
        input.statuses[0].information["locationView"] = json!({
            "center": [18.06, 59.33],
            "zoom": 5.25
        });

        let (positions, _) = request(vec![input], Vec::new()).validate().expect("valid view should be accepted");

        assert_eq!(positions[0].statuses[0].information["locationView"], json!({
            "center": [18.06, 59.33],
            "zoom": 5.25
        }));
    }

    #[test]
    fn rejects_invalid_or_unattached_location_views() {
        let invalid_views = [
            json!({"center": [181.0, 0.0], "zoom": 5.0}),
            json!({"center": [0.0, 91.0], "zoom": 5.0}),
            json!({"center": [0.0, 0.0], "zoom": 99.0}),
            json!({"center": [0.0], "zoom": 5.0}),
            json!({"center": [0.0, 0.0], "zoom": "5"}),
        ];

        for view in invalid_views {
            let mut input = location_status("open", valid_polygon());
            input.statuses[0].information["locationView"] = view;
            assert_eq!(request(vec![input], Vec::new()).validate().unwrap_err(), GraphValidationError::InvalidLocationView);
        }

        let mut input = position("manager", "open");
        input.statuses[0].information["locationView"] = json!({"center": [0.0, 0.0], "zoom": 5.0});
        assert_eq!(request(vec![input], Vec::new()).validate().unwrap_err(), GraphValidationError::InvalidLocationView);
    }

    #[test]
    fn rejects_location_on_non_open_statuses() {
        let error = request(vec![location_status("closed", valid_polygon())], Vec::new()).validate().unwrap_err();

        assert_eq!(error, GraphValidationError::LocationNotAllowed);
    }

    #[test]
    fn rejects_malformed_open_location_polygons() {
        let malformed = [
            json!({"type": "MultiPolygon", "coordinates": []}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [0, 1]]]}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [0, 0], [0, 0]]]}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [2, 0], [0, 0]]]}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [181, 0], [1, 1], [0, 0]]]}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [4, 4], [0, 4], [3, 0], [0, 0]]]}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [0, 1], [0, 0]], [[2, 2], [3, 2], [2, 3], [2, 2]]]}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [0, 1], [0, 0]]], "properties": {}}),
            json!({"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [null, 1], [0, 0]]]}),
        ];

        for geometry in malformed {
            let error = request(vec![location_status("open", geometry)], Vec::new()).validate().unwrap_err();
            assert_eq!(error, GraphValidationError::InvalidLocation);
        }

        let mut ring = (0..=MAX_LOCATION_VERTICES)
            .map(|index| {
                let angle = index as f64 * std::f64::consts::TAU / (MAX_LOCATION_VERTICES + 1) as f64;
                json!([(angle.cos() * 1_000.0).round() / 1_000.0, (angle.sin() * 1_000.0).round() / 1_000.0])
            })
            .collect::<Vec<_>>();
        ring.push(ring[0].clone());
        let too_many_vertices = json!({"type": "Polygon", "coordinates": [ring]});
        let error = request(vec![location_status("open", too_many_vertices)], Vec::new()).validate().unwrap_err();
        assert_eq!(error, GraphValidationError::InvalidLocation);
    }

    #[test]
    fn rejects_status_information_over_the_existing_size_limit() {
        let mut input = position("manager", "open");
        input.statuses[0].information = json!({"information": "x".repeat(MAX_STATUS_INFORMATION_SIZE)});
        let error = request(vec![input], Vec::new()).validate().unwrap_err();

        assert_eq!(error, GraphValidationError::StatusInformationTooLarge);
    }
}
