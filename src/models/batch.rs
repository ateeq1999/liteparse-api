use laravel::Enum;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    Queued,
    Running,
    Completed,
    Partial,
    Failed,
}

#[model]
pub struct Batch {
    pub id: i64,
    pub status: BatchStatus,
    pub total: i32,
    pub completed: i32,
    pub failed: i32,
    pub options: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
