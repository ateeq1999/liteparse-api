use serde::Serialize;
use serde_json::Value;

use crate::models::{Batch, BatchStatus, Document, ParseRun, RunFormat, RunStatus, Screenshot};
use crate::services::parser::ParseFormat;

#[derive(Debug, Serialize)]
pub struct DocumentLinks {
    #[serde(rename = "self")]
    pub self_url: String,
    pub file: String,
    pub download: String,
    pub parses: String,
    pub screenshots: String,
    pub complexity: String,
}

#[derive(Debug, Serialize)]
pub struct DocumentView {
    pub id: i64,
    pub name: String,
    pub extension: String,
    pub mime_type: Option<String>,
    pub size_bytes: i64,
    pub checksum: String,
    pub page_count: Option<i32>,
    pub character_count: Option<i64>,
    pub last_parsed_at: Option<laravel::time::Timestamp>,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
    pub links: DocumentLinks,
}

impl From<&Document> for DocumentView {
    fn from(document: &Document) -> Self {
        let base = format!("/api/documents/{}", document.id);

        Self {
            id: document.id,
            name: document.name.clone(),
            extension: document.extension.clone(),
            mime_type: document.mime_type.clone(),
            size_bytes: document.size_bytes,
            checksum: document.checksum.clone(),
            page_count: document.page_count,
            character_count: document.character_count,
            last_parsed_at: document.last_parsed_at,
            created_at: document.created_at,
            updated_at: document.updated_at,
            links: DocumentLinks {
                self_url: base.clone(),
                file: format!("{base}/file"),
                download: format!("{base}/download"),
                parses: format!("{base}/parses"),
                screenshots: format!("{base}/screenshots"),
                complexity: format!("{base}/complexity"),
            },
        }
    }
}

#[derive(Debug, Serialize)]
pub struct DocumentDetail {
    #[serde(flatten)]
    pub document: DocumentView,
    pub runs_count: u64,
    pub screenshots_count: u64,
    pub latest_run: Option<RunView>,
}

#[derive(Debug, Serialize)]
pub struct RunView {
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
    pub error: Option<String>,
    pub options: Value,
    pub started_at: Option<laravel::time::Timestamp>,
    pub completed_at: Option<laravel::time::Timestamp>,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
    pub output_url: Option<String>,
    pub images_url: Option<String>,
}

impl From<&ParseRun> for RunView {
    fn from(run: &ParseRun) -> Self {
        Self {
            id: run.id,
            document_id: run.document_id,
            batch_id: run.batch_id,
            status: run.status,
            format: run.format,
            target_pages: run.target_pages.clone(),
            ocr_enabled: run.ocr_enabled,
            total_pages: run.total_pages,
            page_count: run.page_count,
            character_count: run.character_count,
            duration_ms: run.duration_ms,
            error: run.error.clone(),
            options: run.options.clone(),
            started_at: run.started_at,
            completed_at: run.completed_at,
            created_at: run.created_at,
            updated_at: run.updated_at,
            output_url: run.output_path.as_ref().map(|_| format!("/api/runs/{}/output", run.id)),
            images_url: run.output_path.as_ref().map(|_| format!("/api/runs/{}/images", run.id)),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ScreenshotView {
    pub id: i64,
    pub document_id: i64,
    pub page_number: i32,
    pub width: i32,
    pub height: i32,
    pub size_bytes: i64,
    pub created_at: laravel::time::Timestamp,
    pub url: String,
}

impl From<&Screenshot> for ScreenshotView {
    fn from(screenshot: &Screenshot) -> Self {
        Self {
            id: screenshot.id,
            document_id: screenshot.document_id,
            page_number: screenshot.page_number,
            width: screenshot.width,
            height: screenshot.height,
            size_bytes: screenshot.size_bytes,
            created_at: screenshot.created_at,
            url: format!(
                "/api/documents/{}/screenshots/{}",
                screenshot.document_id, screenshot.page_number
            ),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BatchLinks {
    #[serde(rename = "self")]
    pub self_url: String,
}

#[derive(Debug, Serialize)]
pub struct BatchView {
    pub id: i64,
    pub status: BatchStatus,
    pub total: i32,
    pub completed: i32,
    pub failed: i32,
    pub pending: i32,
    pub progress: f32,
    pub options: Value,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
    pub links: BatchLinks,
}

impl From<&Batch> for BatchView {
    fn from(batch: &Batch) -> Self {
        let pending = (batch.total - batch.completed - batch.failed).max(0);
        let progress = if batch.total == 0 {
            0.0
        } else {
            (batch.completed + batch.failed) as f32 / batch.total as f32
        };

        Self {
            id: batch.id,
            status: batch.status,
            total: batch.total,
            completed: batch.completed,
            failed: batch.failed,
            pending,
            progress,
            options: batch.options.clone(),
            created_at: batch.created_at,
            updated_at: batch.updated_at,
            links: BatchLinks {
                self_url: format!("/api/batches/{}", batch.id),
            },
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BatchDetail {
    #[serde(flatten)]
    pub batch: BatchView,
    pub runs: Vec<RunView>,
}

#[derive(Debug, Serialize)]
pub struct ParseMeta {
    pub total_pages: u32,
    pub page_count: usize,
    pub character_count: i64,
    pub duration_ms: i64,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ParseOutput {
    Text(String),
    Json(Value),
}

impl ParseOutput {
    pub fn from_formatted(format: ParseFormat, formatted: String) -> Self {
        if format == ParseFormat::Json {
            match serde_json::from_str(&formatted) {
                Ok(value) => ParseOutput::Json(value),
                Err(_) => ParseOutput::Text(formatted),
            }
        } else {
            ParseOutput::Text(formatted)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ParseResponse {
    pub run: RunView,
    pub output: Option<ParseOutput>,
    pub meta: Option<ParseMeta>,
}

#[derive(Debug, Serialize)]
pub struct ParsedDocumentInfo {
    pub name: String,
    pub extension: String,
    pub size_bytes: i64,
}

#[derive(Debug, Serialize)]
pub struct OneOffParseResponse {
    pub document: ParsedDocumentInfo,
    pub format: ParseFormat,
    pub output: ParseOutput,
    pub meta: ParseMeta,
}

pub fn run_format(format: ParseFormat) -> RunFormat {
    match format {
        ParseFormat::Text => RunFormat::Text,
        ParseFormat::Json => RunFormat::Json,
        ParseFormat::Markdown => RunFormat::Markdown,
    }
}

pub fn format_from_run(format: RunFormat) -> ParseFormat {
    match format {
        RunFormat::Text => ParseFormat::Text,
        RunFormat::Json => ParseFormat::Json,
        RunFormat::Markdown => ParseFormat::Markdown,
    }
}
