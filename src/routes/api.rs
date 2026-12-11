use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::{
    batches, document_complexity, document_parses, document_screenshots, documents, parse, runs, system,
};
use crate::http::middleware::authenticate_api;

pub fn routes(route: &mut Router) {
    route.get("/", system::index);
    route.get("/health", system::health);
    route.get("/config", system::config);
    route.get("/version", system::version);

    route
        .middleware(authenticate_api)
        .middleware(LimitUploads::megabytes(105))
        .group(|route| {
            route.get("/stats", system::stats);

            route.get("/documents", documents::index);
            route.post("/documents", documents::store);
            route.post("/documents/bulk", documents::bulk_store);
            route.get("/documents/{document}", documents::show);
            route.delete("/documents/{document}", documents::destroy);
            route.get("/documents/{document}/file", documents::file);
            route.get("/documents/{document}/download", documents::download);

            route.get("/documents/{document}/parses", document_parses::index);
            route.post("/documents/{document}/parses", document_parses::store);
            route.get("/documents/{document}/parses/{run}", document_parses::show);
            route.get("/documents/{document}/parses/{run}/output", document_parses::output);

            route.get("/documents/{document}/complexity", document_complexity::show);

            route.get("/documents/{document}/screenshots", document_screenshots::index);
            route.post("/documents/{document}/screenshots", document_screenshots::store);
            route.delete("/documents/{document}/screenshots", document_screenshots::destroy);
            route.get("/documents/{document}/screenshots/{page}", document_screenshots::show);

            route.post("/parse", parse::store);

            route.get("/runs", runs::index);
            route.get("/runs/{parse_run}", runs::show);
            route.get("/runs/{parse_run}/output", runs::output);
            route.get("/runs/{parse_run}/images", runs::images);
            route.get("/runs/{parse_run}/images/{name}", runs::image);

            route.get("/batches", batches::index);
            route.post("/batches", batches::store);
            route.get("/batches/{batch}", batches::show);
            route.delete("/batches/{batch}", batches::destroy);
        });
}
