use std::collections::HashSet;

use serde::Deserialize;

use laravel::config::Section;
use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;

use crate::config::liteparse_api::LiteparseApi;
use crate::jobs::RunBatch;
use crate::models::{Batch, BatchStatus, Document, ParseRun, RunStatus};
use crate::services::parser::ParseOptions;
use crate::support::views::{BatchDetail, BatchView, RunView, run_format};

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewBatch {
    pub document_ids: Vec<i64>,
    pub options: ParseOptions,
}

#[laravel::query]
pub struct BatchFilters {
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
    status: Option<BatchStatus>,
}

pub async fn index(
    Query(filters): Query<BatchFilters>,
) -> laravel::Result<Json<laravel::pagination::Paginator<BatchView>>> {
    let mut query = Batch::query();

    if let Some(status) = filters.status {
        query = query.filter(Batch::status.eq(status));
    }

    let batches = query
        .order_by(Batch::id.desc())
        .paginate(filters.per_page as u64)
        .await?
        .map(|batch| BatchView::from(&batch));

    Ok(Json(batches))
}

pub async fn store(settings: Section<LiteparseApi>, request: Request) -> laravel::Result<Response> {
    let payload: NewBatch = super::document_parses::read_json(&request)?;

    if payload.document_ids.is_empty() {
        laravel::abort!(422, "document_ids must contain at least one document ID.");
    }

    if payload.document_ids.len() > 50 {
        laravel::abort!(422, "A batch may contain at most 50 documents.");
    }

    let unique: HashSet<i64> = payload.document_ids.iter().copied().collect();
    if unique.len() != payload.document_ids.len() {
        laravel::abort!(422, "document_ids must not contain duplicates.");
    }

    if let Err(message) = payload.options.validate(&settings) {
        laravel::abort!(422, "{}", message);
    }

    let mut documents = Document::query()
        .filter(Document::id.is_in(&payload.document_ids))
        .get()
        .await?;

    if documents.len() != payload.document_ids.len() {
        let found: HashSet<i64> = documents.iter().map(|document| document.id).collect();
        let missing: Vec<i64> = payload
            .document_ids
            .iter()
            .copied()
            .filter(|id| !found.contains(id))
            .collect();
        laravel::abort!(422, "Unknown document IDs: {:?}.", missing);
    }

    documents.sort_by_key(|document| {
        payload
            .document_ids
            .iter()
            .position(|id| *id == document.id)
            .unwrap_or(usize::MAX)
    });

    let format = payload.options.format();
    let options_json = serde_json::to_value(&payload.options)?;
    let ocr_enabled = payload.options.ocr.unwrap_or(settings.ocr_enabled);

    let batch = create!(Batch {
        status: BatchStatus::Queued,
        total: documents.len() as i32,
        completed: 0,
        failed: 0,
        options: options_json.clone(),
    })
    .await?;

    for document in &documents {
        create!(ParseRun {
            document_id: document.id,
            batch_id: Some(batch.id),
            status: RunStatus::Queued,
            format: run_format(format),
            target_pages: payload.options.target_pages.clone(),
            ocr_enabled,
            total_pages: None,
            page_count: None,
            character_count: None,
            duration_ms: None,
            output_path: None,
            error: None,
            options: options_json.clone(),
            started_at: None,
            completed_at: None,
        })
        .await?;
    }

    RunBatch { batch_id: batch.id }.dispatch().await?;

    let batch = Batch::find_or_fail(batch.id).await?;
    let runs = ParseRun::query()
        .filter(ParseRun::batch_id.eq(batch.id))
        .order_by(ParseRun::id)
        .get()
        .await?;

    let detail = BatchDetail {
        batch: BatchView::from(&batch),
        runs: runs.iter().map(RunView::from).collect(),
    };

    Ok(Json(detail).with_status(StatusCode::ACCEPTED))
}

pub async fn show(batch: Batch) -> laravel::Result<Json<BatchDetail>> {
    let runs = ParseRun::query()
        .filter(ParseRun::batch_id.eq(batch.id))
        .order_by(ParseRun::id)
        .get()
        .await?;

    Ok(Json(BatchDetail {
        batch: BatchView::from(&batch),
        runs: runs.iter().map(RunView::from).collect(),
    }))
}

pub async fn destroy(batch: Batch) -> laravel::Result<NoContent> {
    if matches!(batch.status, BatchStatus::Queued | BatchStatus::Running) {
        laravel::abort!(409, "An active batch cannot be deleted.");
    }

    batch.delete().await?;

    Ok(NoContent)
}
