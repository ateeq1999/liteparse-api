use laravel::config::Section;
use laravel::http::UploadedFile;
use laravel::prelude::*;

use crate::config::liteparse_api::LiteparseApi;
use crate::services::parser::{self, ParseFormat, ParseOptions};
use crate::support::views::{OneOffParseResponse, ParseMeta, ParseOutput, ParsedDocumentInfo};

#[laravel::input]
#[validate(anyone)]
pub struct QuickParse {
    #[validate(required, max_kilobytes(102400))]
    pub file: UploadedFile,
    #[validate(max_length(255))]
    pub name: Option<String>,
    pub format: Option<ParseFormat>,
    pub options: Option<String>,
}

pub async fn store(
    settings: Section<LiteparseApi>,
    Valid(form): Valid<QuickParse>,
) -> laravel::Result<Json<OneOffParseResponse>> {
    let max_bytes = settings.max_upload_mb.saturating_mul(1024 * 1024);
    if form.file.size() > max_bytes {
        laravel::abort!(
            413,
            "The file is larger than the configured {} MB limit.",
            settings.max_upload_mb
        );
    }

    let extension = super::documents::detect_extension(&form.file);
    if !crate::services::files::is_supported(&extension) {
        laravel::abort!(
            422,
            "Unsupported file type \"{}\". Supported extensions: {}.",
            extension,
            crate::services::files::SUPPORTED_EXTENSIONS.join(", ")
        );
    }

    let mut options: ParseOptions = match form.options.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match serde_json::from_str(raw) {
            Ok(options) => options,
            Err(error) => {
                laravel::abort!(422, "Invalid options JSON: {}", error);
            }
        },
        _ => ParseOptions::default(),
    };

    if form.format.is_some() {
        options.format = form.format;
    }

    if let Err(message) = options.validate(&settings) {
        laravel::abort!(422, "{}", message);
    }

    let temp = tempfile::Builder::new()
        .prefix("liteparse-quick-")
        .suffix(&format!(".{extension}"))
        .tempfile()?;
    tokio::fs::copy(form.file.path(), temp.path()).await?;
    let temp_path = temp.path().to_string_lossy().into_owned();

    let outcome = match parser::parse_document(&temp_path, &options, &settings, None).await {
        Ok(outcome) => outcome,
        Err(message) => {
            laravel::abort!(422, "{}", message);
        }
    };

    let format = options.format();
    let name = form
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| form.file.client_name())
        .to_string();

    Ok(Json(OneOffParseResponse {
        document: ParsedDocumentInfo {
            name,
            extension,
            size_bytes: form.file.size() as i64,
        },
        format,
        output: ParseOutput::from_formatted(format, outcome.formatted),
        meta: ParseMeta {
            total_pages: outcome.total_pages,
            page_count: outcome.page_count,
            character_count: outcome.character_count,
            duration_ms: outcome.duration_ms,
        },
    }))
}
