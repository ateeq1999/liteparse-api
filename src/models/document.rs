use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Document {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub extension: String,
    pub mime_type: Option<String>,
    pub size_bytes: i64,
    pub checksum: String,
    pub page_count: Option<i32>,
    pub character_count: Option<i64>,
    pub last_parsed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
