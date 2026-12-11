use std::path::Path;

use laravel::config::Section;
use laravel::http::{Created, NoContent};
use laravel::http::{File, UploadedFile};
use laravel::model::create;
use laravel::prelude::*;

use crate::config::liteparse_api::LiteparseApi;
use crate::models::{Document, ParseRun, RunStatus, Screenshot};
use crate::services::files;
use crate::support::views::{DocumentDetail, DocumentView, RunView};

#[laravel::input]
#[validate(anyone)]
pub struct NewDocument {
    #[validate(required, max_kilobytes(102400))]
    pub file: UploadedFile,
    #[validate(max_length(255))]
    pub name: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct BulkDocuments {
    #[validate(required, max_items(20))]
    pub files: Vec<UploadedFile>,
}

#[laravel::query]
pub struct DocumentFilters {
    #[default]
    q: String,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
    extension: Option<String>,
}

pub async fn index(
    Query(filters): Query<DocumentFilters>,
) -> laravel::Result<Json<laravel::pagination::Paginator<DocumentView>>> {
    let mut query = Document::query();

    if !filters.q.trim().is_empty() {
        query = query.filter(Document::name.contains(filters.q.trim()));
    }

    if let Some(extension) = filters.extension.as_deref() {
        query = query.filter(Document::extension.eq(extension.to_ascii_lowercase()));
    }

    let documents = query
        .order_by(Document::id.desc())
        .paginate(filters.per_page as u64)
        .await?
        .map(|document| DocumentView::from(&document));

    Ok(Json(documents))
}

pub async fn show(document: Document) -> laravel::Result<Json<DocumentDetail>> {
    let runs_count = ParseRun::query()
        .filter(ParseRun::document_id.eq(document.id))
        .count()
        .await?;
    let screenshots_count = Screenshot::query()
        .filter(Screenshot::document_id.eq(document.id))
        .count()
        .await?;
    let latest_run = ParseRun::query()
        .filter(ParseRun::document_id.eq(document.id))
        .order_by(ParseRun::id.desc())
        .first()
        .await?;

    Ok(Json(DocumentDetail {
        document: DocumentView::from(&document),
        runs_count,
        screenshots_count,
        latest_run: latest_run.as_ref().map(RunView::from),
    }))
}

pub async fn store(settings: Section<LiteparseApi>, Valid(form): Valid<NewDocument>) -> laravel::Result<Response> {
    let (document, reused) = persist_upload(&form.file, form.name.as_deref(), &settings).await?;
    let view = DocumentView::from(&document);

    if reused {
        Ok(Json(view).with_status(StatusCode::OK))
    } else {
        Ok(Created(view).with_header("location", format!("/api/documents/{}", document.id)))
    }
}

pub async fn bulk_store(
    settings: Section<LiteparseApi>,
    Valid(form): Valid<BulkDocuments>,
) -> laravel::Result<Response> {
    let mut documents = Vec::with_capacity(form.files.len());

    for file in &form.files {
        let (document, _) = persist_upload(file, None, &settings).await?;
        documents.push(DocumentView::from(&document));
    }

    Ok(Json(serde_json::json!({
        "count": documents.len(),
        "documents": documents,
    }))
    .with_status(StatusCode::CREATED))
}

pub async fn destroy(document: Document) -> laravel::Result<NoContent> {
    let active = ParseRun::query()
        .filter(
            ParseRun::document_id.eq(document.id)
                & (ParseRun::status.eq(RunStatus::Queued) | ParseRun::status.eq(RunStatus::Running)),
        )
        .count()
        .await?;

    if active > 0 {
        laravel::abort!(
            409,
            "This document has a queued or running parse. Wait for it to finish before deleting."
        );
    }

    let runs = ParseRun::query()
        .filter(ParseRun::document_id.eq(document.id))
        .get()
        .await?;

    for run in &runs {
        if let Some(output) = run.output_path.as_deref() {
            files::remove_file(output).await;
        }
        files::remove_dir(&files::parse_images_dir(run.id)).await;
    }

    let screenshots = Screenshot::query()
        .filter(Screenshot::document_id.eq(document.id))
        .get()
        .await?;

    for screenshot in &screenshots {
        files::remove_file(&screenshot.path).await;
    }

    for run in runs {
        run.delete().await?;
    }
    for screenshot in screenshots {
        screenshot.delete().await?;
    }

    files::remove_dir(&format!("screenshots/{}", document.id)).await;
    files::remove_file(&document.path).await;

    document.delete().await?;

    Ok(NoContent)
}

pub async fn file(document: Document) -> laravel::Result<File> {
    ensure_exists(&document.path).await?;

    Ok(File::new(format!("storage/app/private/{}", document.path)))
}

pub async fn download(document: Document) -> laravel::Result<File> {
    ensure_exists(&document.path).await?;

    Ok(File::download(format!("storage/app/private/{}", document.path)).name(document.name.clone()))
}

async fn ensure_exists(disk_path: &str) -> laravel::Result<()> {
    if tokio::fs::metadata(files::absolute_path(disk_path)).await.is_err() {
        laravel::abort!(404, "The stored file is no longer available.");
    }

    Ok(())
}

async fn persist_upload(
    file: &UploadedFile,
    requested_name: Option<&str>,
    settings: &LiteparseApi,
) -> laravel::Result<(Document, bool)> {
    let max_bytes = settings.max_upload_mb.saturating_mul(1024 * 1024);

    if file.size() > max_bytes {
        laravel::abort!(
            413,
            "The file is larger than the configured {} MB limit.",
            settings.max_upload_mb
        );
    }

    let extension = detect_extension(file);
    if !files::is_supported(&extension) {
        laravel::abort!(
            422,
            "Unsupported file type \"{}\". Supported extensions: {}.",
            extension,
            files::SUPPORTED_EXTENSIONS.join(", ")
        );
    }

    let checksum = files::sha256_file(file.path()).await?;

    if let Some(existing) = Document::query()
        .filter(Document::checksum.eq(&checksum))
        .first()
        .await?
    {
        return Ok((existing, true));
    }

    let disk_path = file.store_as("documents", format!("{checksum}.{extension}")).await?;

    let fallback_name = format!("document.{extension}");
    let name = requested_name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.replace(['/', '\\'], "_"))
        .or_else(|| {
            let client = file.client_name().trim();
            (!client.is_empty()).then(|| {
                Path::new(client)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| client.to_string())
            })
        })
        .unwrap_or(fallback_name);

    let document = create!(Document {
        name,
        path: disk_path,
        extension: extension.clone(),
        mime_type: Some(files::mime_type(&extension).to_string()),
        size_bytes: file.size() as i64,
        checksum,
        page_count: None,
        character_count: None,
        last_parsed_at: None,
    })
    .await?;

    Ok((document, false))
}

pub(crate) fn detect_extension(file: &UploadedFile) -> String {
    file.extension()
        .or_else(|| file.client_extension())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
