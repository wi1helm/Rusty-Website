pub mod graph;
pub mod member;
pub mod organization;
pub mod profile;
pub mod registration;

#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("database error")]
    Sqlx(#[from] sqlx::Error),

    #[error("invalid organization role in database: {0}")]
    InvalidOrganizationRole(String),

    #[error("invalid profile image type in database: {0}")]
    InvalidProfileImageType(String),

    #[error("failed to create database profile images")]
    InvalidDefaultProfileImage,

    #[error("invalid position status in database: {0}")]
    InvalidPositionStatus(String),

    #[error("database error")]
    Other(String),
}

impl DatabaseError {
    pub fn is_unique_violation(error: &sqlx::Error) -> bool {
        matches!(
            error,
            sqlx::Error::Database(database_error)
                if database_error.code().as_deref() == Some("23505")
        )
    }
}
