use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn the_api_reports_its_version_and_configuration(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));

    app.get("/api/health").await.assert_ok().assert_json(json!({
        "status": "ok",
        "checks": { "database": { "status": "ok" }, "storage": { "status": "ok" } }
    }));

    app.get("/api/config").await.assert_ok().assert_json(json!({
        "formats": ["text", "json", "markdown"],
        "limits": { "max_batch_documents": 50 },
        "ocr": { "backends": ["tesseract", "ocria-nano", "http"] }
    }));
}

#[laravel::test]
async fn documents_can_be_uploaded_parsed_screenshotted_and_batched(app: Application) {
    let upload = app
        .post("/api/documents")
        .attach("file", Attachment::from_path("tests/fixtures/sample.pdf"))
        .form([("name", "Sample Document")])
        .await;
    upload
        .assert_created()
        .assert_json(json!({ "name": "Sample Document", "extension": "pdf" }));
    let document_id = upload.json()["id"].as_i64().unwrap();

    app.get(format!("/api/documents/{document_id}"))
        .await
        .assert_ok()
        .assert_json(json!({
            "name": "Sample Document",
            "runs_count": 0,
            "screenshots_count": 0
        }));

    app.post("/api/documents")
        .attach("file", Attachment::from_path("tests/fixtures/sample.pdf"))
        .await
        .assert_ok()
        .assert_json(json!({ "id": document_id }));

    let second = app
        .post("/api/documents")
        .attach("file", Attachment::from_path("tests/fixtures/second.pdf"))
        .form([("name", "Second Document")])
        .await;
    second.assert_created();
    let second_id = second.json()["id"].as_i64().unwrap();

    let parse = app
        .post(format!("/api/documents/{document_id}/parses"))
        .json(json!({ "options": { "format": "markdown", "ocr": false, "extract_images": true } }))
        .await;
    parse.assert_created().assert_json(json!({
        "run": { "status": "completed", "format": "markdown", "ocr_enabled": false },
        "meta": { "total_pages": 1, "page_count": 1 }
    }));
    let run_id = parse.json()["run"]["id"].as_i64().unwrap();

    let output = app.get(format!("/api/runs/{run_id}/output")).await;
    output
        .assert_ok()
        .assert_header_contains("content-type", "text/markdown");
    assert!(!output.text().is_empty());

    app.get(format!("/api/runs/{run_id}/images"))
        .await
        .assert_ok();

    let json_parse = app
        .post(format!("/api/documents/{document_id}/parses"))
        .json(json!({ "options": { "format": "json", "ocr": false } }))
        .await;
    json_parse
        .assert_created()
        .assert_json_path("run.format", "json")
        .assert_json_path("output.pages.0.page", 1);

    app.get(format!("/api/documents/{document_id}/parses"))
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    app.get(format!("/api/documents/{document_id}/complexity"))
        .await
        .assert_ok()
        .assert_json_path_where("page_count", |pages: u64| pages >= 1);

    let screenshots = app
        .post(format!("/api/documents/{document_id}/screenshots"))
        .json(json!({ "dpi": 72 }))
        .await;
    screenshots
        .assert_created()
        .assert_json_path_where("count", |count: u64| count >= 1);

    app.get(format!("/api/documents/{document_id}/screenshots/1"))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/png");

    let quick = app
        .post("/api/parse")
        .attach("file", Attachment::from_path("tests/fixtures/sample.pdf"))
        .form([("format", "text"), ("options", r#"{"ocr": false}"#)])
        .await;
    quick
        .assert_ok()
        .assert_json(json!({ "format": "text", "meta": { "page_count": 1 } }));

    let batch = app
        .post("/api/batches")
        .json(json!({
            "document_ids": [document_id, second_id],
            "options": { "format": "text", "ocr": false }
        }))
        .await;
    batch.assert_accepted().assert_json(json!({
        "status": "completed",
        "total": 2,
        "completed": 2,
        "failed": 0,
        "pending": 0
    }));
    let batch_id = batch.json()["id"].as_i64().unwrap();

    app.get(format!("/api/batches/{batch_id}"))
        .await
        .assert_ok()
        .assert_json_count_at("runs", 2);

    app.get("/api/stats")
        .await
        .assert_ok()
        .assert_json_path_where("documents.count", |count: u64| count == 2);

    app.delete(format!("/api/documents/{document_id}"))
        .await
        .assert_no_content();

    app.get(format!("/api/documents/{document_id}"))
        .await
        .assert_not_found();
}
