use std::time::Instant;

use liteparse::config::{CropBox, ImageMode, OcrBackend, parse_target_pages};
use liteparse::types::PdfInput;
use liteparse::{LiteParse, LiteParseConfig, OutputFormat};
use serde::{Deserialize, Serialize};

use crate::config::liteparse_api::LiteparseApi;

/// Output format requested by an API client.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::Enum)]
#[serde(rename_all = "lowercase")]
pub enum ParseFormat {
    Text,
    Json,
    #[default]
    Markdown,
}

impl ParseFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ParseFormat::Text => "txt",
            ParseFormat::Json => "json",
            ParseFormat::Markdown => "md",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            ParseFormat::Text => "text/plain; charset=utf-8",
            ParseFormat::Json => "application/json; charset=utf-8",
            ParseFormat::Markdown => "text/markdown; charset=utf-8",
        }
    }

    pub fn output_format(self) -> OutputFormat {
        match self {
            ParseFormat::Text => OutputFormat::Text,
            ParseFormat::Json => OutputFormat::Json,
            ParseFormat::Markdown => OutputFormat::Markdown,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageModeOption {
    Off,
    #[default]
    Placeholder,
    Embed,
}

impl From<ImageModeOption> for ImageMode {
    fn from(value: ImageModeOption) -> Self {
        match value {
            ImageModeOption::Off => ImageMode::Off,
            ImageModeOption::Placeholder => ImageMode::Placeholder,
            ImageModeOption::Embed => ImageMode::Embed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OcrBackendOption {
    Tesseract,
    OcriaNano,
}

impl From<OcrBackendOption> for OcrBackend {
    fn from(value: OcrBackendOption) -> Self {
        match value {
            OcrBackendOption::Tesseract => OcrBackend::Tesseract,
            OcrBackendOption::OcriaNano => OcrBackend::OcriaNano,
        }
    }
}

/// Fraction of each page edge to crop away before parsing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CropBoxOption {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl CropBoxOption {
    fn is_empty(&self) -> bool {
        self.top == 0.0 && self.right == 0.0 && self.bottom == 0.0 && self.left == 0.0
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("top", self.top),
            ("right", self.right),
            ("bottom", self.bottom),
            ("left", self.left),
        ] {
            if !(0.0..1.0).contains(&value) {
                return Err(format!("crop.{name} must be between 0 and 1 (exclusive)."));
            }
        }
        if self.left + self.right >= 1.0 || self.top + self.bottom >= 1.0 {
            return Err("crop leaves no page area to parse.".to_string());
        }
        Ok(())
    }

    fn into_liteparse(self) -> CropBox {
        CropBox {
            top: self.top,
            right: self.right,
            bottom: self.bottom,
            left: self.left,
        }
    }
}

/// Tunable parsing options accepted by every parse endpoint.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParseOptions {
    pub format: Option<ParseFormat>,
    pub ocr: Option<bool>,
    pub ocr_language: Option<String>,
    pub ocr_server_url: Option<String>,
    pub ocr_backend: Option<OcrBackendOption>,
    pub ocr_tiling: Option<bool>,
    pub ocr_failure_fatal: Option<bool>,
    pub target_pages: Option<String>,
    pub max_pages: Option<usize>,
    pub dpi: Option<f32>,
    pub password: Option<String>,
    pub extract_images: Option<bool>,
    pub image_mode: Option<ImageModeOption>,
    pub extract_links: Option<bool>,
    pub extract_annotations: Option<bool>,
    pub extract_form_fields: Option<bool>,
    pub extract_structure_tree: Option<bool>,
    pub extract_blocks: Option<bool>,
    pub extract_content_bounds: Option<bool>,
    pub extract_xfa_packets: Option<bool>,
    pub extract_document_metadata: Option<bool>,
    pub extract_text_metadata: Option<bool>,
    pub extract_vector_graphics: Option<bool>,
    pub include_complexity: Option<bool>,
    pub preserve_very_small_text: Option<bool>,
    pub keep_headers_footers: Option<bool>,
    pub keep_clipped_text: Option<bool>,
    pub normalize_punctuation: Option<bool>,
    pub emit_word_boxes: Option<bool>,
    pub skip_diagonal_text: Option<bool>,
    pub continue_on_page_error: Option<bool>,
    pub num_workers: Option<usize>,
    pub crop: Option<CropBoxOption>,
}

impl ParseOptions {
    pub fn format(&self) -> ParseFormat {
        self.format.unwrap_or_default()
    }

    pub fn validate(&self, settings: &LiteparseApi) -> Result<(), String> {
        if let Some(target) = self.target_pages.as_deref()
            && !target.trim().is_empty()
        {
            parse_target_pages(target)?;
        }

        if let Some(max_pages) = self.max_pages
            && (max_pages == 0 || max_pages > settings.max_pages)
        {
            return Err(format!("max_pages must be between 1 and {}.", settings.max_pages));
        }

        if let Some(dpi) = self.dpi
            && !(36.0..=600.0).contains(&dpi)
        {
            return Err("dpi must be between 36 and 600.".to_string());
        }

        if let Some(workers) = self.num_workers
            && !(1..=64).contains(&workers)
        {
            return Err("num_workers must be between 1 and 64.".to_string());
        }

        if let Some(language) = self.ocr_language.as_deref()
            && language.trim().is_empty()
        {
            return Err("ocr_language must not be empty.".to_string());
        }

        if let Some(url) = self.ocr_server_url.as_deref()
            && !url.is_empty()
            && !(url.starts_with("http://") || url.starts_with("https://"))
        {
            return Err("ocr_server_url must start with http:// or https://.".to_string());
        }

        if let Some(crop) = self.crop {
            crop.validate()?;
        }

        Ok(())
    }

    /// Translate API options into a LiteParse configuration, using server
    /// defaults for anything the client left out.
    pub fn to_config(&self, settings: &LiteparseApi) -> LiteParseConfig {
        LiteParseConfig {
            ocr_enabled: self.ocr.unwrap_or(settings.ocr_enabled),
            ocr_language: self
                .ocr_language
                .clone()
                .unwrap_or_else(|| settings.ocr_language.clone()),
            ocr_server_url: self
                .ocr_server_url
                .clone()
                .or_else(|| settings.ocr_server_url.clone())
                .filter(|url| !url.is_empty()),
            ocr_backend: self.ocr_backend.map(Into::into),
            ocr_tiling: self.ocr_tiling.unwrap_or(false),
            ocr_failure_fatal: self.ocr_failure_fatal.unwrap_or(true),
            max_pages: self.max_pages.unwrap_or(settings.max_pages),
            target_pages: self.target_pages.clone().filter(|target| !target.trim().is_empty()),
            dpi: Some(self.dpi.unwrap_or(settings.dpi)),
            password: self.password.clone(),
            output_format: self.format().output_format(),
            extract_images: self.extract_images.unwrap_or(false),
            image_mode: self.image_mode.unwrap_or_default().into(),
            extract_links: self.extract_links.unwrap_or(true),
            extract_annotations: self.extract_annotations.unwrap_or(false),
            extract_form_fields: self.extract_form_fields.unwrap_or(false),
            extract_structure_tree: self.extract_structure_tree.unwrap_or(false),
            extract_blocks: self.extract_blocks.unwrap_or(false),
            extract_content_bounds: self.extract_content_bounds.unwrap_or(false),
            extract_xfa_packets: self.extract_xfa_packets.unwrap_or(false),
            extract_document_metadata: self.extract_document_metadata.unwrap_or(false),
            extract_text_metadata: self.extract_text_metadata.unwrap_or(false),
            extract_vector_graphics: self.extract_vector_graphics.unwrap_or(false),
            include_complexity: self.include_complexity.unwrap_or(false),
            preserve_very_small_text: self.preserve_very_small_text.unwrap_or(false),
            keep_headers_footers: self.keep_headers_footers.unwrap_or(false),
            keep_clipped_text: self.keep_clipped_text.unwrap_or(false),
            normalize_punctuation: self.normalize_punctuation.unwrap_or(true),
            emit_word_boxes: self.emit_word_boxes.unwrap_or(false),
            skip_diagonal_text: self.skip_diagonal_text.unwrap_or(false),
            continue_on_page_error: self.continue_on_page_error.unwrap_or(true),
            num_workers: self.num_workers.unwrap_or(0),
            crop_box: self
                .crop
                .filter(|crop| !crop.is_empty())
                .map(CropBoxOption::into_liteparse),
            quiet: true,
            ..LiteParseConfig::default()
        }
    }
}

/// Format a parse result exactly like the LiteParse CLI does.
pub struct ParseOutcome {
    pub formatted: String,
    pub total_pages: u32,
    pub page_count: usize,
    pub character_count: i64,
    pub duration_ms: i64,
}

pub async fn parse_document(
    path: &str,
    options: &ParseOptions,
    settings: &LiteparseApi,
    image_output_dir: Option<&str>,
) -> Result<ParseOutcome, String> {
    options.validate(settings)?;

    let mut config = options.to_config(settings);
    if let Some(dir) = image_output_dir {
        config.image_output_dir = Some(dir.to_string());
        config.extract_images = true;
        config.image_mode = ImageMode::Embed;
    }

    let format = options.format();
    let parser = LiteParse::new(config.clone());
    let started = Instant::now();

    let result = parser
        .parse_input(PdfInput::Path(path.to_string()))
        .await
        .map_err(|error| error.to_string())?;

    let formatted = match format {
        ParseFormat::Json => liteparse::output::json::format_json_result(&result, config.extract_text_metadata)
            .map_err(|error| error.to_string())?,
        ParseFormat::Text => liteparse::output::text::format_text(&result.pages),
        ParseFormat::Markdown => result.text.clone(),
    };

    let character_count = result.pages.iter().map(|page| page.text.chars().count()).sum::<usize>() as i64;

    Ok(ParseOutcome {
        formatted,
        total_pages: result.total_pages,
        page_count: result.pages.len(),
        character_count,
        duration_ms: started.elapsed().as_millis() as i64,
    })
}

pub async fn analyze_complexity(
    path: &str,
    options: &ParseOptions,
    settings: &LiteparseApi,
) -> Result<Vec<liteparse::stages::PageComplexityStats>, String> {
    let mut config = options.to_config(settings);
    config.output_format = OutputFormat::Text;
    config.extract_screenshots = false;

    LiteParse::new(config)
        .is_complex(PdfInput::Path(path.to_string()))
        .await
        .map_err(|error| error.to_string())
}

pub async fn take_screenshots(
    path: &str,
    pages: Option<Vec<u32>>,
    dpi: f32,
    detect_rects: bool,
) -> Result<Vec<liteparse::ScreenshotResult>, String> {
    let config = LiteParseConfig {
        ocr_enabled: false,
        output_format: OutputFormat::Text,
        dpi: Some(dpi),
        detect_screenshot_rects: detect_rects,
        quiet: true,
        ..LiteParseConfig::default()
    };

    LiteParse::new(config)
        .screenshot_input(PdfInput::Path(path.to_string()), pages)
        .await
        .map_err(|error| error.to_string())
}
