use laravel::Enum;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Queued,
    Running,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunFormat {
    Text,
    Json,
    Markdown,
}

#[model]
pub struct ParseRun {
    pub id: i64,
    pub document_id: i64,
    pub batch_id: Option<i64>,
    pub status: RunStatus,
    pub format: RunFormat,
    pub target_pages: Option<String>,
    pub ocr_enabled: bool,
    pub total_pages: Option<i32>,
    pub page_count: Option<i32>,
    pub character_count: Option<i64>,
    pub duration_ms: Option<i64>,
    pub output_path: Option<String>,
    pub error: Option<String>,
    pub options: serde_json::Value,
    pub started_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
