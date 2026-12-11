use std::path::Path;

use laravel::prelude::*;
use serde::Deserialize;

use crate::models::{ParseRun, RunFormat, RunStatus};
use crate::services::files;
use crate::support::views::RunView;

#[laravel::query]
pub struct RunQuery {
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
    status: Option<RunStatus>,
    format: Option<RunFormat>,
    document_id: Option<i64>,
    batch_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ImageParam {
    name: String,
}

pub async fn index(Query(filters): Query<RunQuery>) -> laravel::Result<Json<laravel::pagination::Paginator<RunView>>> {
    let mut query = ParseRun::query();

    if let Some(status) = filters.status {
        query = query.filter(ParseRun::status.eq(status));
    }
    if let Some(format) = filters.format {
        query = query.filter(ParseRun::format.eq(format));
    }
    if let Some(document_id) = filters.document_id {
        query = query.filter(ParseRun::document_id.eq(document_id));
    }
    if let Some(batch_id) = filters.batch_id {
        query = query.filter(ParseRun::batch_id.eq(batch_id));
    }

    let runs = query
        .order_by(ParseRun::id.desc())
        .paginate(filters.per_page as u64)
        .await?
        .map(|run| RunView::from(&run));

    Ok(Json(runs))
}

pub async fn show(run: ParseRun) -> Json<RunView> {
    Json(RunView::from(&run))
}

pub async fn output(run: ParseRun) -> laravel::Result<laravel::http::File> {
    super::document_parses::output_response(&run).await
}

pub async fn images(run: ParseRun) -> laravel::Result<Json<serde_json::Value>> {
    let dir = files::absolute_path(&files::parse_images_dir(run.id));
    let mut entries = match tokio::fs::read_dir(&dir).await {
        Ok(entries) => entries,
        Err(_) => {
            laravel::abort!(404, "This parse has no extracted images.");
        }
    };

    let mut images: Vec<(String, u64)> = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let metadata = entry.metadata().await?;
        if !metadata.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        images.push((name, metadata.len()));
    }

    images.sort_by(|left, right| left.0.cmp(&right.0));

    let images: Vec<serde_json::Value> = images
        .into_iter()
        .map(|(name, size_bytes)| {
            serde_json::json!({
                "name": name,
                "size_bytes": size_bytes,
                "url": format!("/api/runs/{}/images/{}", run.id, name),
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "count": images.len(),
        "images": images,
    })))
}

pub async fn image(run: ParseRun, Params(params): Params<ImageParam>) -> laravel::Result<laravel::http::File> {
    let name = Path::new(&params.name)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();

    if name.is_empty() || name != params.name || name.starts_with('.') {
        laravel::abort!(404);
    }

    let disk_path = format!("{}/{}", files::parse_images_dir(run.id), name);
    if tokio::fs::metadata(files::absolute_path(&disk_path)).await.is_err() {
        laravel::abort!(404, "The image is no longer available.");
    }

    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    Ok(laravel::http::File::new(format!("storage/app/private/{disk_path}"))
        .content_type(files::mime_type(extension))
        .name(name.to_string()))
}
