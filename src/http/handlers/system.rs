use laravel::config::Section;
use laravel::prelude::*;
use serde_json::json;

use crate::config::liteparse_api::LiteparseApi;
use crate::models::{Batch, BatchStatus, Document, ParseRun, RunFormat, RunStatus, Screenshot};
use crate::services::files;
use crate::support::views::{DocumentView, RunView};

pub async fn index() -> Json<serde_json::Value> {
    Json(json!({
        "name": "liteparse-api",
        "description": "Document parsing API powered by LiteParse and Laravel for Rust.",
        "version": env!("CARGO_PKG_VERSION"),
        "laravel": laravel::VERSION,
        "endpoints": {
            "health": "GET /api/health",
            "version": "GET /api/version",
            "config": "GET /api/config",
            "stats": "GET /api/stats",
            "documents": "GET|POST /api/documents",
            "document": "GET|DELETE /api/documents/{document}",
            "document_file": "GET /api/documents/{document}/file",
            "document_download": "GET /api/documents/{document}/download",
            "document_parses": "GET|POST /api/documents/{document}/parses",
            "document_parse": "GET /api/documents/{document}/parses/{run}",
            "document_parse_output": "GET /api/documents/{document}/parses/{run}/output",
            "document_complexity": "GET /api/documents/{document}/complexity",
            "document_screenshots": "GET|POST|DELETE /api/documents/{document}/screenshots",
            "document_screenshot": "GET /api/documents/{document}/screenshots/{page}",
            "quick_parse": "POST /api/parse",
            "runs": "GET /api/runs",
            "run": "GET /api/runs/{parse_run}",
            "run_output": "GET /api/runs/{parse_run}/output",
            "run_images": "GET /api/runs/{parse_run}/images",
            "run_image": "GET /api/runs/{parse_run}/images/{name}",
            "batches": "GET|POST /api/batches",
            "batch": "GET|DELETE /api/batches/{batch}"
        }
    }))
}

pub async fn version() -> Json<serde_json::Value> {
    Json(json!({
        "laravel": laravel::VERSION,
        "liteparse": "2.23",
        "app": env!("CARGO_PKG_VERSION"),
    }))
}

pub async fn health() -> Response {
    let documents = Document::query().count().await;

    match documents {
        Ok(documents) => {
            let storage = tokio::fs::create_dir_all(files::absolute_path("")).await;
            let storage_ok = storage.is_ok() && tokio::fs::metadata(files::absolute_path("")).await.is_ok();

            let payload = json!({
                "status": if storage_ok { "ok" } else { "degraded" },
                "checks": {
                    "database": { "status": "ok", "documents": documents },
                    "storage": { "status": if storage_ok { "ok" } else { "error" } }
                },
                "version": env!("CARGO_PKG_VERSION"),
            });

            if storage_ok {
                Json(payload).with_status(StatusCode::OK)
            } else {
                Json(payload).with_status(StatusCode::SERVICE_UNAVAILABLE)
            }
        }
        Err(error) => {
            tracing::error!(%error, "health check failed");
            Json(json!({
                "status": "unavailable",
                "checks": { "database": { "status": "error" } },
            }))
            .with_status(StatusCode::SERVICE_UNAVAILABLE)
        }
    }
}

pub async fn config(settings: Section<LiteparseApi>) -> Json<serde_json::Value> {
    Json(json!({
        "formats": ["text", "json", "markdown"],
        "supported_extensions": files::SUPPORTED_EXTENSIONS,
        "ocr": {
            "enabled_by_default": settings.ocr_enabled,
            "default_language": settings.ocr_language,
            "backends": ["tesseract", "ocria-nano", "http"],
            "server_configured": settings.ocr_server_url.as_deref().is_some_and(|url| !url.is_empty()),
            "http_field": "ocr_server_url"
        },
        "defaults": {
            "format": "markdown",
            "dpi": settings.dpi,
            "max_pages": settings.max_pages,
            "continue_on_page_error": true
        },
        "limits": {
            "max_upload_mb": settings.max_upload_mb,
            "max_pages": settings.max_pages,
            "max_batch_documents": 50,
            "max_bulk_upload_files": 20
        },
        "authentication": {
            "required": settings.api_token.as_deref().is_some_and(|token| !token.is_empty()),
            "schemes": ["Authorization: Bearer <token>", "X-API-Key: <token>"]
        },
        "conversion": {
            "office_documents_require": "LibreOffice (soffice) on PATH",
            "images_require": "ImageMagick when PNG/JPEG conversion is needed"
        }
    }))
}

pub async fn stats() -> laravel::Result<Json<serde_json::Value>> {
    let document_count = Document::query().count().await?;
    let document_bytes: Option<i64> = laravel::db::table("documents").sum("size_bytes").await?;
    let character_count: Option<i64> = laravel::db::table("documents").sum("character_count").await?;

    let run_count = ParseRun::query().count().await?;
    let completed_runs = ParseRun::query()
        .filter(ParseRun::status.eq(RunStatus::Completed))
        .count()
        .await?;
    let failed_runs = ParseRun::query()
        .filter(ParseRun::status.eq(RunStatus::Failed))
        .count()
        .await?;
    let active_runs = ParseRun::query()
        .filter(ParseRun::status.eq(RunStatus::Queued) | ParseRun::status.eq(RunStatus::Running))
        .count()
        .await?;
    let average_duration: Option<f64> = laravel::db::table("parse_runs").avg("duration_ms").await?;

    let text_runs = ParseRun::query()
        .filter(ParseRun::format.eq(RunFormat::Text))
        .count()
        .await?;
    let json_runs = ParseRun::query()
        .filter(ParseRun::format.eq(RunFormat::Json))
        .count()
        .await?;
    let markdown_runs = ParseRun::query()
        .filter(ParseRun::format.eq(RunFormat::Markdown))
        .count()
        .await?;

    let screenshot_count = Screenshot::query().count().await?;
    let screenshot_bytes: Option<i64> = laravel::db::table("screenshots").sum("size_bytes").await?;

    let batch_count = Batch::query().count().await?;
    let running_batches = Batch::query()
        .filter(Batch::status.eq(BatchStatus::Queued) | Batch::status.eq(BatchStatus::Running))
        .count()
        .await?;

    let recent_runs = ParseRun::query().order_by(ParseRun::id.desc()).limit(5).get().await?;
    let recent_documents = Document::query().order_by(Document::id.desc()).limit(5).get().await?;

    Ok(Json(json!({
        "documents": {
            "count": document_count,
            "bytes": document_bytes.unwrap_or(0),
            "characters": character_count.unwrap_or(0)
        },
        "runs": {
            "count": run_count,
            "completed": completed_runs,
            "failed": failed_runs,
            "active": active_runs,
            "average_duration_ms": average_duration,
            "by_format": {
                "text": text_runs,
                "json": json_runs,
                "markdown": markdown_runs
            }
        },
        "screenshots": {
            "count": screenshot_count,
            "bytes": screenshot_bytes.unwrap_or(0)
        },
        "batches": {
            "count": batch_count,
            "active": running_batches
        },
        "recent_runs": recent_runs.iter().map(RunView::from).collect::<Vec<_>>(),
        "recent_documents": recent_documents.iter().map(DocumentView::from).collect::<Vec<_>>()
    })))
}
