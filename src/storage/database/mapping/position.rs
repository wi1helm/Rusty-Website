use crate::storage::database::DatabaseError;
use crate::storage::database::repositories::graph::{Position, PositionStatus, PositionStatusRecord};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::HashMap;
use uuid::Uuid;

pub struct PositionRow {
    // Position
    pub id: Uuid,
    pub organization_id: i64,
    pub title: String,
    pub description: String,
    pub current_status_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,

    // Status
    pub status_id: Uuid,
    pub status_position_id: Uuid,
    pub status: String,
    pub information: Value,
    pub status_created_at: DateTime<Utc>,
}
pub fn map_positions(rows: Vec<PositionRow>) -> Result<Vec<Position>, DatabaseError> {
    let mut positions: Vec<Position> = Vec::new();
    let mut position_indexes = HashMap::new();

    for row in rows {
        let status = PositionStatus::from_str(&row.status).ok_or_else(|| DatabaseError::InvalidPositionStatus(row.status.clone()))?;

        let status = PositionStatusRecord { id: row.status_id, position_id: row.status_position_id, status, information: row.information, created_at: row.status_created_at };
        let position_index = match position_indexes.get(&row.id) {
            Some(position_index) => *position_index,
            None => {
                let position_index = positions.len();
                position_indexes.insert(row.id, position_index);
                positions.push(Position { id: row.id, organization_id: row.organization_id, title: row.title, description: row.description, current_status_id: row.current_status_id, statuses: Vec::new(), created_at: row.created_at, updated_at: row.updated_at });
                position_index
            }
        };
        positions[position_index].statuses.push(status);
    }

    Ok(positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(position_id: Uuid, status_id: Uuid, title: &str) -> PositionRow {
        let now = Utc::now();
        PositionRow { id: position_id, organization_id: 1, title: title.to_owned(), description: String::new(), current_status_id: status_id, created_at: now, updated_at: now, status_id, status_position_id: position_id, status: "open".to_owned(), information: Value::Null, status_created_at: now }
    }

    #[test]
    fn maps_statuses_even_when_rows_for_positions_are_interleaved() {
        let first_position = Uuid::new_v4();
        let second_position = Uuid::new_v4();
        let first_status = Uuid::new_v4();
        let second_status = Uuid::new_v4();
        let third_status = Uuid::new_v4();

        let positions = map_positions(vec![row(first_position, first_status, "First"), row(second_position, second_status, "Second"), row(first_position, third_status, "First")]).unwrap();

        assert_eq!(positions.len(), 2);
        assert_eq!(positions[0].id, first_position);
        assert_eq!(positions[0].statuses.len(), 2);
        assert_eq!(positions[1].id, second_position);
        assert_eq!(positions[1].statuses.len(), 1);
    }
}
