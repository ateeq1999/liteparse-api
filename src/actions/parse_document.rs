use laravel::model::update;

use crate::config::liteparse_api::LiteparseApi;
use crate::models::{Document, ParseRun, RunStatus};
use crate::services::files;
use crate::services::parser::{self, ParseOptions};

/// Execute a queued or in-flight parse run. Parse failures are recorded on the
/// run instead of bubbling up, so a single bad document never fails a batch.
pub async fn execute(run_id: i64, settings: &LiteparseApi) -> laravel::Result<ParseRun> {
    let mut run = ParseRun::find_or_fail(run_id).await?;

    if matches!(run.status, RunStatus::Completed | RunStatus::Failed) {
        return Ok(run);
    }

    let mut document = Document::find_or_fail(run.document_id).await?;
    update!(run {
        status: RunStatus::Running,
        started_at: laravel::now(),
        error: None::<String>,
    })
    .await?;

    let options: ParseOptions = match serde_json::from_value(run.options.clone()) {
        Ok(options) => options,
        Err(error) => {
            let message = format!("Stored parse options are invalid: {error}");
            update!(run {
                status: RunStatus::Failed,
                error: Some(message.clone()),
                completed_at: laravel::now(),
            })
            .await?;
            tracing::error!(run_id, %message);
            return Ok(run);
        }
    };

    let absolute = files::absolute_path(&document.path);
    let image_dir = options.extract_images.unwrap_or(false).then(|| {
        files::absolute_path(&files::parse_images_dir(run.id))
            .to_string_lossy()
            .into_owned()
    });

    if let Some(dir) = image_dir.as_deref() {
        tokio::fs::create_dir_all(dir).await?;
    }

    match parser::parse_document(&absolute.to_string_lossy(), &options, settings, image_dir.as_deref()).await {
        Ok(outcome) => {
            let output_path = files::parse_output_path(run.id, options.format().extension());
            laravel::storage::put(&output_path, outcome.formatted.as_bytes()).await?;

            update!(document {
                page_count: Some(outcome.total_pages as i32),
                character_count: Some(outcome.character_count),
                last_parsed_at: laravel::now(),
            })
            .await?;

            update!(run {
                status: RunStatus::Completed,
                total_pages: Some(outcome.total_pages as i32),
                page_count: Some(outcome.page_count as i32),
                character_count: Some(outcome.character_count),
                duration_ms: Some(outcome.duration_ms),
                output_path: Some(output_path),
                error: None::<String>,
                completed_at: laravel::now(),
            })
            .await?;
        }
        Err(message) => {
            update!(run {
                status: RunStatus::Failed,
                error: Some(message.clone()),
                completed_at: laravel::now(),
            })
            .await?;
            tracing::warn!(run_id, document_id = document.id, error = %message, "parse failed");
        }
    }

    Ok(run)
}
