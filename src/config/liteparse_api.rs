use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct LiteparseApi {
    #[env("LITEPARSE_MAX_UPLOAD_MB", default = 100)]
    pub max_upload_mb: u64,

    #[env("LITEPARSE_MAX_PAGES", default = 5000)]
    pub max_pages: usize,

    #[env("LITEPARSE_OCR", default = true)]
    pub ocr_enabled: bool,

    #[env("LITEPARSE_OCR_LANGUAGE", default = "eng")]
    pub ocr_language: String,

    #[env("LITEPARSE_OCR_SERVER_URL")]
    pub ocr_server_url: Option<String>,

    #[env("LITEPARSE_DPI", default = 150.0)]
    pub dpi: f32,

    #[env("LITEPARSE_API_TOKEN")]
    pub api_token: Option<String>,
}
