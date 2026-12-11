use crate::storage::database::repositories::DatabaseError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[async_trait]
pub trait GraphRepository: Send + Sync {
    async fn find_positions_by_organization_id(&self, organization_id: i64) -> Result<Vec<Position>, DatabaseError>;

    async fn find_position_connections_by_organization_id(&self, organization_id: i64) -> Result<Vec<PositionConnection>, DatabaseError>;

    async fn replace_graph_by_organization_id(&self, organization_id: i64, positions: Vec<NewPosition>, connections: Vec<NewPositionConnection>) -> Result<(), DatabaseError>;
}

#[derive(Debug, Clone)]
pub struct Position {
    pub id: Uuid,
    pub organization_id: i64,
    pub title: String,
    pub description: String,
    pub current_status_id: Uuid,
    pub statuses: Vec<PositionStatusRecord>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PositionConnection {
    pub from: Uuid,
    pub to: Uuid,
}

#[derive(Debug, Clone)]
pub struct NewPosition {
    pub id: Option<Uuid>,
    pub client_id: String,
    pub title: String,
    pub description: String,
    pub current_status: PositionStatus,
    pub statuses: Vec<NewPositionStatus>,
}

#[derive(Debug, Clone)]
pub struct NewPositionStatus {
    pub status: PositionStatus,
    pub information: Value,
}

#[derive(Debug, Clone)]
pub struct NewPositionConnection {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PositionStatus {
    Open,
    Closed,
    Archived,
    Filled,
}

impl PositionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Archived => "archived",
            Self::Filled => "filled",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "open" => Some(Self::Open),
            "closed" => Some(Self::Closed),
            "archived" => Some(Self::Archived),
            "filled" => Some(Self::Filled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionStatusRecord {
    pub id: Uuid,
    pub position_id: Uuid,
    pub status: PositionStatus,
    pub information: Value,
    pub created_at: DateTime<Utc>,
}
