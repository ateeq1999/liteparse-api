use laravel::config::Section;
use laravel::prelude::*;

use crate::config::liteparse_api::LiteparseApi;
use crate::models::Document;
use crate::services::files;
use crate::services::parser::{self, ParseOptions};

#[laravel::query]
pub struct ComplexityFilters {
    target_pages: Option<String>,
    max_pages: Option<usize>,
    dpi: Option<f32>,
}

pub async fn show(
    document: Document,
    Query(filters): Query<ComplexityFilters>,
    settings: Section<LiteparseApi>,
) -> laravel::Result<Json<serde_json::Value>> {
    let options = ParseOptions {
        target_pages: filters.target_pages,
        max_pages: filters.max_pages,
        dpi: filters.dpi,
        ocr: Some(false),
        ..ParseOptions::default()
    };

    if let Err(message) = options.validate(&settings) {
        laravel::abort!(422, "{}", message);
    }

    let path = files::absolute_path(&document.path);
    let stats = match parser::analyze_complexity(&path.to_string_lossy(), &options, &settings).await {
        Ok(stats) => stats,
        Err(message) => {
            laravel::abort!(422, "{}", message);
        }
    };

    let needs_ocr: Vec<u32> = stats
        .iter()
        .filter(|page| page.needs_ocr)
        .map(|page| page.page_number as u32)
        .collect();

    Ok(Json(serde_json::json!({
        "document_id": document.id,
        "page_count": stats.len(),
        "needs_ocr_pages": needs_ocr,
        "pages": stats,
    })))
}
