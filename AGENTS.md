# LiteParse API — Agent Guide

A JSON API written entirely in Rust with Laravel for Rust. LiteParse performs document parsing;
uploads and outputs are stored on the local private disk. There is no frontend in this repository.

## Layout

- `src/app.rs` — application bootstrap: migrations, auth, health probe, and routing.
- `src/routes/` — `web.rs` (public index) and `api.rs` (the API).
- `src/http/handlers/` — endpoints grouped by resource: documents, parses, screenshots, batches,
  runs, quick parse, and system.
- `src/http/middleware/` — optional API-token authentication.
- `src/models/` — `Document`, `ParseRun`, `Batch`, `Screenshot`, and the scaffold `User`.
- `src/actions/` — `parse_document::execute`, shared by synchronous requests and queued jobs.
- `src/jobs/` — database-queue jobs for single runs and batches.
- `src/services/` — `parser` (LiteParse options/config/execution) and `files` (paths, hashing,
  supported extensions, cleanup).
- `src/support/views.rs` — serializable response views for API resources.
- `src/config/liteparse_api.rs` — `LITEPARSE_*` configuration section.
- `database/migrations/` — forward-only schema.
- `tests/api.rs` — end-to-end HTTP tests with a PDF fixture.

## Commands

- `cargo test` — run the test suite. Tests use the sync queue and a fresh SQLite database copy.
- `cargo run -- migrate` — run pending migrations.
- `cargo run -- serve --host 127.0.0.1 --port 8000` — start the API.
- `cargo run -- queue:work` — run queued parses and batches.
- `cargo clippy --all-targets -- -D warnings` — lint.
- `cargo fmt` — format.

On Windows, the Tesseract native build may select an unsupported CMake generator. Pin the installed
Visual Studio before building:

```powershell
$env:CMAKE_GENERATOR = "Visual Studio 17 2022"
cargo test
```

## Conventions

- Read the installed framework docs before using a Laravel API. The version-matched Markdown lives
  under `C:\Users\<user>\.cargo\registry\src\index.crates.io-*\laravel-rust-0.3.0\docs\`; use the
  `writing-laravel-rust-apps` skill to locate them. Do not infer APIs from Laravel PHP.
- Handlers stay lean and resource-oriented (`index`, `show`, `store`, `destroy`). Body-reading
  extractors such as `Valid<T>` or `Request` must be the **last** handler argument.
- Route model bindings use the snake_case model name: `ParseRun` binds `{parse_run}`.
- Use `laravel::storage` or the `files` service for disk paths. LiteParse receives absolute paths;
  the database stores paths relative to `storage/app/private`.
- Parse failures are recorded on the run (`status: failed`, `error`) rather than returned as a 500.
  Validation and unsupported formats return 422; active-resource conflicts return 409.
- Keep responses in `src/support/views.rs` rather than serializing models directly.
- Add tests to `tests/api.rs` for endpoint behavior. Use `Attachment::from_path` for uploads and
  request `options: {"ocr": false}` where OCR is not under test.
- Do not commit `.env`, the SQLite database, or files under `storage/app/private`.

## Skills

Load the relevant skill under `.agents/skills/` when working in these areas:

- `writing-laravel-rust-apps` — docs lookup, structure, handlers, actions, and Rust style.
- `database-and-models` — models, typed queries, relationships, migrations, factories.
- `validation-and-input` — `Valid<T>`, query structs, authorization hooks, custom rules.
- `auth-and-authorization` — request authentication and policies.
- `queues-and-workflows` — queued jobs, events, listeners, schedules.
- `testing-laravel-rust-apps` — feature tests, database setup, fakes.
- `upgrading-laravel-rust` — applying framework upgrades.
