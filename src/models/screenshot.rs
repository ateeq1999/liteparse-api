use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Screenshot {
    pub id: i64,
    pub document_id: i64,
    pub page_number: i32,
    pub width: i32,
    pub height: i32,
    pub path: String,
    pub size_bytes: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
