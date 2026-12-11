use serde::Deserialize;

use laravel::http::File;
use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Document, Screenshot};
use crate::services::files;
use crate::services::parser;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotRequest {
    pub pages: Option<String>,
    pub dpi: Option<f32>,
    pub detect_rects: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ScreenshotParam {
    page: u32,
}

pub async fn index(document: Document) -> laravel::Result<Json<serde_json::Value>> {
    let screenshots = Screenshot::query()
        .filter(Screenshot::document_id.eq(document.id))
        .order_by(Screenshot::page_number)
        .get()
        .await?;

    Ok(Json(serde_json::json!({
        "count": screenshots.len(),
        "screenshots": screenshots
            .iter()
            .map(crate::support::views::ScreenshotView::from)
            .collect::<Vec<_>>(),
    })))
}

pub async fn store(
    document: Document,
    settings: laravel::config::Section<crate::config::liteparse_api::LiteparseApi>,
    request: Request,
) -> laravel::Result<Response> {
    let payload: ScreenshotRequest = super::document_parses::read_json(&request)?;
    let dpi = payload.dpi.unwrap_or(settings.dpi);

    if !(36.0..=600.0).contains(&dpi) {
        laravel::abort!(422, "dpi must be between 36 and 600.");
    }

    let pages = match payload.pages.as_deref() {
        Some(value) if !value.trim().is_empty() => match liteparse::config::parse_target_pages(value) {
            Ok(pages) => Some(pages),
            Err(message) => {
                laravel::abort!(422, "{}", message);
            }
        },
        _ => None,
    };

    let path = files::absolute_path(&document.path);
    let rendered = match parser::take_screenshots(
        &path.to_string_lossy(),
        pages,
        dpi,
        payload.detect_rects.unwrap_or(false),
    )
    .await
    {
        Ok(rendered) => rendered,
        Err(message) => {
            laravel::abort!(422, "{}", message);
        }
    };

    let existing = Screenshot::query()
        .filter(Screenshot::document_id.eq(document.id))
        .get()
        .await?;
    for screenshot in existing {
        files::remove_file(&screenshot.path).await;
        screenshot.delete().await?;
    }

    let mut views = Vec::with_capacity(rendered.len());

    for shot in rendered {
        let path = files::screenshot_path(document.id, shot.page_num);
        laravel::storage::put(&path, shot.image_bytes.as_slice()).await?;

        let screenshot = create!(Screenshot {
            document_id: document.id,
            page_number: shot.page_num as i32,
            width: shot.width as i32,
            height: shot.height as i32,
            path,
            size_bytes: shot.image_bytes.len() as i64,
        })
        .await?;

        views.push(crate::support::views::ScreenshotView::from(&screenshot));
    }

    Ok(Json(serde_json::json!({
        "count": views.len(),
        "screenshots": views,
    }))
    .with_status(StatusCode::CREATED))
}

pub async fn show(document: Document, Params(params): Params<ScreenshotParam>) -> laravel::Result<File> {
    let screenshot = Screenshot::query()
        .filter(Screenshot::document_id.eq(document.id) & Screenshot::page_number.eq(params.page as i32))
        .first()
        .await?
        .or_abort(404)?;

    if tokio::fs::metadata(files::absolute_path(&screenshot.path))
        .await
        .is_err()
    {
        laravel::abort!(404, "The screenshot is no longer available.");
    }

    Ok(File::new(format!("storage/app/private/{}", screenshot.path)).content_type("image/png"))
}

pub async fn destroy(document: Document) -> laravel::Result<NoContent> {
    let screenshots = Screenshot::query()
        .filter(Screenshot::document_id.eq(document.id))
        .get()
        .await?;

    for screenshot in screenshots {
        files::remove_file(&screenshot.path).await;
        screenshot.delete().await?;
    }

    files::remove_dir(&format!("screenshots/{}", document.id)).await;

    Ok(NoContent)
}
