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
const MAX_STATUS_INFORMATION_SIZE: usize = 512 * 1024;
const MAX_LOCATION_VERTICES: usize = 20_000;
const MAX_LOCATION_POLYGONS: usize = 128;
const MAX_LOCATION_INTERSECTION_CANDIDATES: usize = 2_000_000;
const LOCATION_EARTH_RADIUS_METERS: f64 = 6_371_008.8;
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
    if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude) || !latitude.is_finite() || !(-90.0..=90.0).contains(&latitude) || !zoom.is_finite() || !(MIN_LOCATION_VIEW_ZOOM..=MAX_LOCATION_VIEW_ZOOM).contains(&zoom) {
        return Err(invalid());
    }
    Ok(())
}

fn validate_location(location: &Value) -> Result<(), GraphValidationError> {
    let invalid = || GraphValidationError::InvalidLocation;
    let Some(object) = location.as_object() else {
        return Err(invalid());
    };
    if object.len() != 2 {
        return Err(invalid());
    }
    let Some(coordinates) = object.get("coordinates").and_then(Value::as_array) else {
        return Err(invalid());
    };
    let location_type = object.get("type").and_then(Value::as_str).ok_or_else(invalid)?;
    let ring_values = match location_type {
        "Polygon" if coordinates.len() == 1 => vec![&coordinates[0]],
        "MultiPolygon" if !coordinates.is_empty() && coordinates.len() <= MAX_LOCATION_POLYGONS => {
            let mut rings = Vec::with_capacity(coordinates.len());
            for polygon in coordinates {
                let Some(polygon) = polygon.as_array() else {
                    return Err(invalid());
                };
                if polygon.len() != 1 {
                    return Err(invalid());
                }
                rings.push(&polygon[0]);
            }
            rings
        }
        _ => return Err(invalid()),
    };

    let mut vertices = Vec::with_capacity(ring_values.len());
    let mut total_vertices = 0;
    for ring_value in ring_values {
        let Some(ring) = ring_value.as_array() else {
            return Err(invalid());
        };
        if ring.len() < 4 || ring.len() > MAX_LOCATION_VERTICES + 1 {
            return Err(invalid());
        }
        let mut coordinates = Vec::with_capacity(ring.len());
        let mut distinct_vertices = HashSet::with_capacity(ring.len());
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
            distinct_vertices.insert((coordinate_key(longitude), coordinate_key(latitude)));
        }
        if coordinates.first() != coordinates.last() {
            return Err(invalid());
        }
        let ring_vertices = &coordinates[..coordinates.len() - 1];
        if distinct_vertices.len() < 3 {
            return Err(invalid());
        }
        let mut unwrapped = Vec::with_capacity(ring_vertices.len());
        for &(longitude, latitude) in ring_vertices {
            let mut longitude = longitude;
            if let Some((previous_longitude, _)) = unwrapped.last() {
                while longitude - previous_longitude > 180.0 {
                    longitude -= 360.0;
                }
                while longitude - previous_longitude < -180.0 {
                    longitude += 360.0;
                }
            }
            unwrapped.push((longitude, latitude));
        }
        let closing_longitude = unwrapped[0].0 + 360.0 * ((unwrapped.last().expect("ring has points").0 - unwrapped[0].0) / 360.0).round();
        if (closing_longitude - unwrapped.last().expect("ring has points").0).abs() > 180.0 || (closing_longitude - unwrapped[0].0).abs() > 1e-10 {
            return Err(invalid());
        }
        if spherical_ring_area(&unwrapped) <= 1e-4 {
            return Err(invalid());
        }
        total_vertices += ring_vertices.len();
        if total_vertices > MAX_LOCATION_VERTICES {
            return Err(invalid());
        }
        vertices.push(unwrapped);
    }

    if location_type == "MultiPolygon" {
        let reference_longitude = vertices[0][0].0;
        for ring in vertices.iter_mut().skip(1) {
            let shift = 360.0 * ((reference_longitude - ring[0].0) / 360.0).round();
            for coordinate in ring {
                coordinate.0 += shift;
            }
        }
    }
    if has_location_intersections(&vertices).map_err(|_| invalid())? {
        return Err(invalid());
    }
    if location_type == "MultiPolygon" {
        for first in 0..vertices.len() {
            for second in first + 1..vertices.len() {
                if point_in_ring(vertices[first][0], &vertices[second]) || point_in_ring(vertices[second][0], &vertices[first]) {
                    return Err(invalid());
                }
            }
        }
    }
    Ok(())
}

fn coordinate_key(value: f64) -> u64 {
    if value == 0.0 { 0.0f64.to_bits() } else { value.to_bits() }
}

#[derive(Clone, Copy)]
struct LocationSegment {
    ring_index: usize,
    index: usize,
    ring_length: usize,
    start: (f64, f64),
    end: (f64, f64),
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

fn has_location_intersections(rings: &[Vec<(f64, f64)>]) -> Result<bool, ()> {
    let mut segments = Vec::new();
    for (ring_index, ring) in rings.iter().enumerate() {
        for index in 0..ring.len() {
            let start = ring[index];
            let end = ring[(index + 1) % ring.len()];
            let segment_length = angular_distance(vector_for(start), vector_for(end)).to_degrees();
            let maximum_latitude = start.1.abs().max(end.1.abs()) + segment_length;
            let longitude_margin = if maximum_latitude >= 89.999_999 { 180.0 } else { segment_length / maximum_latitude.to_radians().cos().max(0.000_001) * 1.01 };
            segments.push(LocationSegment { ring_index, index, ring_length: ring.len(), start, end, min_x: start.0.min(end.0) - longitude_margin, max_x: start.0.max(end.0) + longitude_margin, min_y: (start.1.min(end.1) - segment_length).max(-90.0), max_y: (start.1.max(end.1) + segment_length).min(90.0) });
        }
    }
    segments.sort_by(|left, right| left.min_x.total_cmp(&right.min_x));

    let mut comparisons = 0;
    for first in 0..segments.len() {
        let left = segments[first];
        for right in segments.iter().skip(first + 1).take_while(|right| right.min_x <= left.max_x) {
            if left.ring_index == right.ring_index {
                let index_difference = left.index.abs_diff(right.index);
                if index_difference == 1 || index_difference == left.ring_length - 1 {
                    continue;
                }
            }
            comparisons += 1;
            if comparisons > MAX_LOCATION_INTERSECTION_CANDIDATES {
                return Err(());
            }
            if right.max_y < left.min_y || left.max_y < right.min_y {
                continue;
            }
            if spherical_segments_intersect(left.start, left.end, right.start, right.end) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn point_in_ring(point: (f64, f64), ring: &[(f64, f64)]) -> bool {
    let point = vector_for(point);
    let mut winding = 0.0;
    for index in 0..ring.len() {
        let start = vector_for(ring[index]);
        let end = vector_for(ring[(index + 1) % ring.len()]);
        let start_dot = dot(point, start);
        let end_dot = dot(point, end);
        let projected_start = [start[0] - point[0] * start_dot, start[1] - point[1] * start_dot, start[2] - point[2] * start_dot];
        let projected_end = [end[0] - point[0] * end_dot, end[1] - point[1] * end_dot, end[2] - point[2] * end_dot];
        if vector_length(projected_start) < 1e-12 || vector_length(projected_end) < 1e-12 {
            return true;
        }
        winding += dot(point, cross(projected_start, projected_end)).atan2(dot(projected_start, projected_end));
    }
    winding.abs() > std::f64::consts::PI
}

fn vector_for((longitude, latitude): (f64, f64)) -> [f64; 3] {
    let longitude = longitude.to_radians();
    let latitude = latitude.to_radians();
    let latitude_radius = latitude.cos();
    [latitude_radius * longitude.cos(), latitude_radius * longitude.sin(), latitude.sin()]
}

fn cross(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[1] * right[2] - left[2] * right[1], left[2] * right[0] - left[0] * right[2], left[0] * right[1] - left[1] * right[0]]
}

fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn vector_length(vector: [f64; 3]) -> f64 {
    dot(vector, vector).sqrt()
}

fn angular_distance(left: [f64; 3], right: [f64; 3]) -> f64 {
    vector_length(cross(left, right)).atan2(dot(left, right))
}

fn point_on_minor_arc(point: [f64; 3], start: [f64; 3], end: [f64; 3]) -> bool {
    angular_distance(start, point) + angular_distance(point, end) <= angular_distance(start, end) + 1e-9
}

fn spherical_segments_intersect(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let first = [vector_for(a), vector_for(b)];
    let second = [vector_for(c), vector_for(d)];
    let first_normal = cross(first[0], first[1]);
    let second_normal = cross(second[0], second[1]);
    let intersections = cross(first_normal, second_normal);
    let intersection_length = vector_length(intersections);
    if vector_length(first_normal) < 1e-12 || vector_length(second_normal) < 1e-12 {
        return true;
    }
    if intersection_length < 1e-12 {
        return point_on_minor_arc(first[0], second[0], second[1]) || point_on_minor_arc(first[1], second[0], second[1]) || point_on_minor_arc(second[0], first[0], first[1]) || point_on_minor_arc(second[1], first[0], first[1]);
    }
    let intersection = intersections.map(|value| value / intersection_length);
    let opposite = intersection.map(|value| -value);
    [intersection, opposite].into_iter().any(|point| point_on_minor_arc(point, first[0], first[1]) && point_on_minor_arc(point, second[0], second[1]))
}

fn spherical_ring_area(ring: &[(f64, f64)]) -> f64 {
    let area = ring
        .iter()
        .enumerate()
        .fold(0.0, |sum, (index, current)| {
            let next = ring[(index + 1) % ring.len()];
            sum + (next.0 - current.0).to_radians() * (2.0 + current.1.to_radians().sin() + next.1.to_radians().sin())
        })
        .abs()
        / 2.0;
    let sphere_area = 4.0 * std::f64::consts::PI;
    let area = area.rem_euclid(sphere_area);
    area.min(sphere_area - area) * LOCATION_EARTH_RADIUS_METERS.powi(2)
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
        return api_error(StatusCode::FORBIDDEN, ApiErrorCode::Forbidden, "Your organization role cannot edit profiles.", "api.profile.roleCannotEdit");
    }

    let (positions_input, connections) = match input.validate() {
        Ok(graph) => graph,
        Err(error) => {
            let (message, message_key, field_message, field_key) = match error {
                GraphValidationError::InvalidGraph => ("The organization graph contains invalid or unsupported data.", "validation.graph.invalid", "Check the positions and connections.", "validation.graph.checkPositions"),
                GraphValidationError::InvalidLocation => (
                    "An open-position location must be a valid closed GeoJSON Polygon or MultiPolygon with at most 20,000 total vertices and coordinates in longitude and latitude ranges.",
                    "validation.graph.invalidLocation",
                    "Check the open-position location.",
                    "validation.graph.checkLocation",
                ),
                GraphValidationError::InvalidLocationView => (
                    "An open-position location view must have a valid center and zoom and be saved with its location.",
                    "validation.graph.invalidLocationView",
                    "Check the open-position map view.",
                    "validation.graph.checkLocationView",
                ),
                GraphValidationError::LocationNotAllowed => ("Location data is only allowed on open positions.", "validation.graph.locationNotAllowed", "Remove location data from non-open positions.", "validation.graph.removeLocation"),
                GraphValidationError::StatusInformationTooLarge => (
                    "Each status information value, including its location and map view, must be 512 KiB or less.",
                    "validation.graph.statusTooLarge",
                    "Reduce the position status information.",
                    "validation.graph.reduceStatus",
                ),
            };
            return validation_error(message, message_key, &[("positions", field_message, field_key)]);
        }
    };
    match graph.replace_graph_by_organization_id(user.organization.id, positions_input, connections).await {
        Ok(()) => api_success(StatusCode::OK, serde_json::json!({})),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to update organization graph");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "The organization graph could not be saved. Please try again.", "api.profile.graphSave")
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

    fn detailed_ring(vertex_count: usize, radius: f64) -> Vec<Value> {
        let mut ring = (0..vertex_count)
            .map(|index| {
                let angle = index as f64 * std::f64::consts::TAU / vertex_count as f64;
                let longitude = (18.0 + angle.cos() * radius * 1_000_000.0).round() / 1_000_000.0;
                let latitude = (59.0 + angle.sin() * radius * 1_000_000.0).round() / 1_000_000.0;
                json!([longitude, latitude])
            })
            .collect::<Vec<_>>();
        ring.push(ring[0].clone());
        ring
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
    fn accepts_antimeridian_polygons_and_preserves_their_coordinates() {
        let location = json!({
            "type": "Polygon",
            "coordinates": [[[179.0, 10.0], [-179.0, 10.0], [-179.0, 12.0], [179.0, 12.0], [179.0, 10.0]]]
        });
        let (positions, _) = request(vec![location_status("open", location.clone())], Vec::new()).validate().expect("a valid polygon crossing the antimeridian should be accepted");

        assert_eq!(positions[0].statuses[0].information["location"], location);
    }

    #[test]
    fn accepts_exact_multipart_location_geometry_over_the_old_limits() {
        let ring = detailed_ring(16_680, 0.25);
        let location = json!({"type": "MultiPolygon", "coordinates": [[ring]]});
        let (positions, _) = request(vec![location_status("open", location.clone())], Vec::new()).validate().expect("exact multipart locations within the new bounded limits should be accepted");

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

        assert_eq!(
            positions[0].statuses[0].information["locationView"],
            json!({
                "center": [18.06, 59.33],
                "zoom": 5.25
            })
        );
    }

    #[test]
    fn rejects_invalid_or_unattached_location_views() {
        let invalid_views = [json!({"center": [181.0, 0.0], "zoom": 5.0}), json!({"center": [0.0, 91.0], "zoom": 5.0}), json!({"center": [0.0, 0.0], "zoom": 99.0}), json!({"center": [0.0], "zoom": 5.0}), json!({"center": [0.0, 0.0], "zoom": "5"})];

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

        let ring = detailed_ring(MAX_LOCATION_VERTICES + 1, 0.1);
        let too_many_vertices = json!({"type": "MultiPolygon", "coordinates": [[ring]]});
        let error = request(vec![location_status("open", too_many_vertices)], Vec::new()).validate().unwrap_err();
        assert_eq!(error, GraphValidationError::InvalidLocation);
    }

    #[test]
    fn rejects_status_information_over_the_expanded_size_limit() {
        let mut input = position("manager", "open");
        input.statuses[0].information = json!({"information": "x".repeat(MAX_STATUS_INFORMATION_SIZE)});
        let error = request(vec![input], Vec::new()).validate().unwrap_err();

        assert_eq!(error, GraphValidationError::StatusInformationTooLarge);
    }
}
