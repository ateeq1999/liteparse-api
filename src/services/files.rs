use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;

/// Document formats LiteParse can parse directly (PDF) or convert first.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "pdf", "doc", "docx", "docm", "dot", "dotm", "dotx", "odt", "ott", "rtf", "pages", "ppt", "pptx", "pptm", "pot",
    "potm", "potx", "odp", "otp", "key", "xls", "xlsx", "xlsm", "xlsb", "ods", "ots", "csv", "tsv", "numbers", "jpg",
    "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp", "svg",
];

pub fn mime_type(extension: &str) -> &'static str {
    match extension {
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" | "docm" | "dot" | "dotm" | "dotx" => {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        }
        "odt" | "ott" => "application/vnd.oasis.opendocument.text",
        "rtf" => "application/rtf",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" | "pptm" | "pot" | "potm" | "potx" => {
            "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        }
        "odp" | "otp" => "application/vnd.oasis.opendocument.presentation",
        "xls" => "application/vnd.ms-excel",
        "xlsx" | "xlsm" | "xlsb" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ods" | "ots" => "application/vnd.oasis.opendocument.spreadsheet",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tiff" | "tif" => "image/tiff",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

pub fn is_supported(extension: &str) -> bool {
    SUPPORTED_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
}

/// Resolve a path relative to the application's private storage disk.
pub fn absolute_path(disk_path: &str) -> PathBuf {
    laravel::config().app.storage_path(format!("app/private/{disk_path}"))
}

pub fn parse_output_path(run_id: i64, extension: &str) -> String {
    format!("parses/{run_id}.{extension}")
}

pub fn parse_images_dir(run_id: i64) -> String {
    format!("parses/{run_id}/images")
}

pub fn screenshot_path(document_id: i64, page: u32) -> String {
    format!("screenshots/{document_id}/{page}.png")
}

pub async fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];

    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

pub async fn remove_file(disk_path: &str) {
    let _ = tokio::fs::remove_file(absolute_path(disk_path)).await;
}

pub async fn remove_dir(disk_path: &str) {
    let _ = tokio::fs::remove_dir_all(absolute_path(disk_path)).await;
}
