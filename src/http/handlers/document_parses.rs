use serde::Deserialize;
use serde::de::DeserializeOwned;

use laravel::config::Section;
use laravel::http::{Created, File};
use laravel::model::create;
use laravel::prelude::*;

use crate::actions;
use crate::config::liteparse_api::LiteparseApi;
use crate::jobs::RunParse;
use crate::models::{Document, ParseRun, RunFormat, RunStatus};
use crate::services::files;
use crate::services::parser::ParseOptions;
use crate::support::views::{ParseMeta, ParseOutput, ParseResponse, RunView, format_from_run, run_format};

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParseRequest {
    #[serde(rename = "async")]
    pub asynchronous: bool,
    pub options: ParseOptions,
}

#[laravel::query]
pub struct RunFilters {
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
    status: Option<RunStatus>,
    format: Option<RunFormat>,
}

#[derive(Debug, Deserialize)]
pub struct RunParam {
    run: i64,
}

pub async fn index(
    document: Document,
    Query(filters): Query<RunFilters>,
) -> laravel::Result<Json<laravel::pagination::Paginator<RunView>>> {
    let mut query = ParseRun::query().filter(ParseRun::document_id.eq(document.id));

    if let Some(status) = filters.status {
        query = query.filter(ParseRun::status.eq(status));
    }
    if let Some(format) = filters.format {
        query = query.filter(ParseRun::format.eq(format));
    }

    let runs = query
        .order_by(ParseRun::id.desc())
        .paginate(filters.per_page as u64)
        .await?
        .map(|run| RunView::from(&run));

    Ok(Json(runs))
}

pub async fn store(document: Document, settings: Section<LiteparseApi>, request: Request) -> laravel::Result<Response> {
    let payload: ParseRequest = read_json(&request)?;
    if let Err(message) = payload.options.validate(&settings) {
        laravel::abort!(422, "{}", message);
    }

    let options_json = serde_json::to_value(&payload.options)?;
    let format = payload.options.format();

    let run = create!(ParseRun {
        document_id: document.id,
        batch_id: None,
        status: if payload.asynchronous {
            RunStatus::Queued
        } else {
            RunStatus::Running
        },
        format: run_format(format),
        target_pages: payload.options.target_pages.clone(),
        ocr_enabled: payload.options.ocr.unwrap_or(settings.ocr_enabled),
        total_pages: None,
        page_count: None,
        character_count: None,
        duration_ms: None,
        output_path: None,
        error: None,
        options: options_json,
        started_at: if payload.asynchronous {
            None
        } else {
            Some(laravel::now())
        },
        completed_at: None,
    })
    .await?;

    if payload.asynchronous {
        RunParse { run_id: run.id }.dispatch().await?;
        let run = ParseRun::find_or_fail(run.id).await?;

        return Ok(Json(ParseResponse {
            run: RunView::from(&run),
            output: None,
            meta: None,
        })
        .with_status(StatusCode::ACCEPTED));
    }

    let run = actions::parse_document::execute(run.id, &settings).await?;
    let view = RunView::from(&run);

    if run.status == RunStatus::Failed {
        return Ok(Json(serde_json::json!({
            "message": run.error.clone().unwrap_or_else(|| "Parsing failed.".to_string()),
            "run": view,
        }))
        .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let formatted = read_output(&run).await?;

    Ok(Created(ParseResponse {
        run: view,
        output: Some(ParseOutput::from_formatted(format, formatted)),
        meta: Some(meta_from_run(&run)),
    })
    .with_status(StatusCode::CREATED))
}

pub async fn show(document: Document, Params(params): Params<RunParam>) -> laravel::Result<Json<RunView>> {
    let run = run_for_document(&document, params.run).await?;

    Ok(Json(RunView::from(&run)))
}

pub async fn output(document: Document, Params(params): Params<RunParam>) -> laravel::Result<File> {
    let run = run_for_document(&document, params.run).await?;

    output_response(&run).await
}

pub async fn output_response(run: &ParseRun) -> laravel::Result<File> {
    let path = run.output_path.as_deref().or_abort(404)?;
    let absolute = files::absolute_path(path);

    if tokio::fs::metadata(&absolute).await.is_err() {
        laravel::abort!(404, "The parse output is no longer available.");
    }

    let format = format_from_run(run.format);
    let filename = format!("run-{}.{}", run.id, format.extension());

    Ok(File::new(format!("storage/app/private/{path}"))
        .content_type(format.content_type())
        .name(filename))
}

pub async fn read_output(run: &ParseRun) -> laravel::Result<String> {
    let path = run.output_path.as_deref().or_abort(404)?;

    Ok(tokio::fs::read_to_string(files::absolute_path(path)).await?)
}

pub fn meta_from_run(run: &ParseRun) -> ParseMeta {
    ParseMeta {
        total_pages: run.total_pages.unwrap_or(0).max(0) as u32,
        page_count: run.page_count.unwrap_or(0).max(0) as usize,
        character_count: run.character_count.unwrap_or(0),
        duration_ms: run.duration_ms.unwrap_or(0),
    }
}

async fn run_for_document(document: &Document, run_id: i64) -> laravel::Result<ParseRun> {
    let run = ParseRun::find_or_fail(run_id).await?;

    if run.document_id != document.id {
        laravel::abort!(404);
    }

    Ok(run)
}

pub fn read_json<T: DeserializeOwned + Default>(request: &Request) -> laravel::Result<T> {
    let Some(content) = request.content() else {
        return Ok(T::default());
    };

    if content.iter().all(u8::is_ascii_whitespace) {
        return Ok(T::default());
    }

    match serde_json::from_slice(content) {
        Ok(value) => Ok(value),
        Err(error) => {
            laravel::abort!(422, "Invalid JSON body: {}", error);
        }
    }
}
