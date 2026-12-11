# LiteParse API

A document-parsing HTTP API written entirely in Rust with
[Laravel for Rust](https://laravel.com/rust) and
[LiteParse](https://crates.io/crates/liteparse) as the parsing engine.

Upload PDFs, Office documents, or images, then parse them to **Markdown**, **plain text**, or
**JSON**. The API supports OCR (Tesseract, OCRia-nano, or an external OCR server), page targeting,
complexity analysis, page screenshots, asynchronous parsing, and batches.

## Features

- `POST /api/parse` — parse one uploaded file in a single request, with no document record.
- Documents — upload, list, inspect, download, and delete with SHA-256 deduplication.
- Parse runs — sync or queued (`{"async": true}`), using the database queue.
- Formats — Markdown (default), text, and LiteParse's JSON output.
- OCR — enabled by default. Choose `tesseract`, `ocria-nano`, or point `ocr_server_url` at your own
  OCR server (bring-your-own OCR).
- Page targeting — `target_pages: "1-3,7,10-12"` and `max_pages`.
- Complexity checks — per-page text coverage, image density, and OCR recommendations.
- Screenshots — render selected pages (or all pages) to PNG at a chosen DPI.
- Batches — parse up to 50 existing documents with one request.
- Extracted images — runs that extract images expose them over HTTP.
- Optional bearer/X-API-Key authentication, upload limits, and API config/health/stats endpoints.
- SQLite storage out of the box; everything (application and parser) is Rust.

## Requirements

- Rust 1.99 or newer.
- A C++ toolchain and CMake. The Tesseract backend builds Tesseract and Leptonica from source on the
  first build.
- Optional: LibreOffice (`soffice`) for DOCX/XLSX/PPTX/ODT/... conversion.
- Optional: ImageMagick (`magick`) for image-to-PDF conversion.
- Network access the first time Tesseract OCR downloads language data.

On Windows, if CMake selects a Visual Studio generator it does not know (for example
`Visual Studio 18 2026`), pin the installed generator for the build:

```powershell
$env:CMAKE_GENERATOR = "Visual Studio 17 2022"
cargo build
```

## Docker (recommended)

The easiest way to run LiteParse API is with Docker. All native dependencies (Tesseract, Leptonica,
LibreOffice, ImageMagick, PDFium) are pre-installed in the image.

```bash
# Build the image
docker compose build

# Generate an app key (required for production)
docker compose run --rm api cargo run -- key:generate

# Start the API and background worker
docker compose up -d
```

The API will be available at `http://localhost:8000/api`.

### Docker environment variables

| Variable | Default | Description |
| --- | --- | --- |
| `APP_KEY` | *(required for production)* | 32-byte base64 key. Generate with `cargo run -- key:generate`. |
| `LITEPARSE_API_TOKEN` | empty | When set, enables bearer/X-API-Key auth. |
| `LITEPARSE_OCR_SERVER_URL` | empty | Default external OCR server URL. |
| `LITEPARSE_MAX_UPLOAD_MB` | `100` | Max upload size per file. |
| `LITEPARSE_OCR_LANGUAGE` | `eng` | Tesseract language code. |

### Persistent data

The `docker-compose.yml` creates a named volume `liteparse-data` that persists:
- SQLite database (`storage/app/database.sqlite`)
- Uploaded documents (`storage/app/private/documents/`)
- Parse outputs and extracted images (`storage/app/private/parses/`)
- Screenshots (`storage/app/private/screenshots/`)

To backup, copy the volume:
```bash
docker run --rm -v liteparse-data:/data -v $(pwd):/backup alpine tar czf /backup/liteparse-backup.tar.gz -C /data .
```

### Using PostgreSQL with Docker

To use PostgreSQL instead of SQLite, enable the `postgres` profile:

```bash
# Build with PostgreSQL support
docker compose --profile postgres build

# Generate an app key
docker compose --profile postgres run --rm api cargo run -- key:generate

# Start with PostgreSQL
docker compose --profile postgres up -d
```

This starts a `postgres` service alongside `api` and `worker`. The services automatically configure themselves to use PostgreSQL via the `depends_on` healthcheck.

To switch back to SQLite, omit the `--profile postgres` flag.

### Development with Docker

For live-reload development, copy the example override and install `cargo-watch`:

```bash
cp docker-compose.override.yml.example docker-compose.override.yml
# Edit docker-compose.override.yml to set your APP_KEY
docker compose up api
```

## Getting started (without Docker)

```bash
cp .env.example .env          # Windows: copy .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run -- serve --host 127.0.0.1 --port 8000
```

The API is then available at `http://127.0.0.1:8000/api`.

For queued parses and batches, run a worker in another terminal:

```bash
cargo run -- queue:work
```

Tests use the sync queue and a fresh database:

```bash
cargo test
```

## Configuration

All settings live in `.env`:

### Database

| Variable | Default | Description |
| --- | --- | --- |
| `DB_CONNECTION` | `sqlite` | Database driver: `sqlite` or `postgres`. |
| `DATABASE_URL` | `sqlite://storage/app/database.sqlite?...` | Full connection URL (SQLite). |
| `DB_HOST` | `localhost` | PostgreSQL host (when using postgres). |
| `DB_PORT` | `5432` | PostgreSQL port. |
| `DB_DATABASE` | `liteparse` | PostgreSQL database name. |
| `DB_USERNAME` | `liteparse` | PostgreSQL username. |
| `DB_PASSWORD` | `liteparse` | PostgreSQL password. |
| `DB_SSL_MODE` | `prefer` | PostgreSQL SSL mode (`disable`, `prefer`, `require`, `verify-ca`, `verify-full`). |

### LiteParse API

| Variable | Default | Description |
| --- | --- | --- |
| `LITEPARSE_MAX_UPLOAD_MB` | `100` | Maximum size of one uploaded file. |
| `LITEPARSE_MAX_PAGES` | `5000` | Maximum pages parsed per request. |
| `LITEPARSE_OCR` | `true` | Default OCR setting when a request does not specify one. |
| `LITEPARSE_OCR_LANGUAGE` | `eng` | Tesseract language code. |
| `LITEPARSE_OCR_SERVER_URL` | empty | Default HTTP OCR server (bring-your-own OCR). |
| `LITEPARSE_DPI` | `150` | Default render DPI for parsing and screenshots. |
| `LITEPARSE_API_TOKEN` | empty | When set, protected endpoints require a matching token. |

Use `GET /api/config` to inspect the effective limits, formats, and OCR settings.

### Authentication

Leave `LITEPARSE_API_TOKEN` empty for an open local API. When set, every endpoint except `/`,
`/health`, `/version`, and `/config` requires either:

```http
Authorization: Bearer <token>
```

or:

```http
X-API-Key: <token>
```

## API

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api` | Endpoint index. |
| GET | `/api/version` | App, Laravel, and LiteParse versions. |
| GET | `/api/health` | Database and storage health. |
| GET | `/api/config` | Formats, limits, OCR, and auth configuration. |
| GET | `/api/stats` | Counts, sizes, formats, and recent activity. |
| GET | `/api/documents` | List/search documents (`q`, `extension`, `page`, `per_page`). |
| POST | `/api/documents` | Upload one file (`file`, optional `name`). |
| POST | `/api/documents/bulk` | Upload up to 20 files (`files[]`). |
| GET | `/api/documents/{document}` | Document details with latest run and counts. |
| DELETE | `/api/documents/{document}` | Delete the document and all derived files. |
| GET | `/api/documents/{document}/file` | View the original file inline. |
| GET | `/api/documents/{document}/download` | Download the original file. |
| GET | `/api/documents/{document}/parses` | List a document's parse runs. |
| POST | `/api/documents/{document}/parses` | Start a parse run. |
| GET | `/api/documents/{document}/parses/{run}` | Show one run. |
| GET | `/api/documents/{document}/parses/{run}/output` | Download the formatted output. |
| GET | `/api/documents/{document}/complexity` | Analyze per-page complexity. |
| GET | `/api/documents/{document}/screenshots` | List stored screenshots. |
| POST | `/api/documents/{document}/screenshots` | Render screenshots. |
| GET | `/api/documents/{document}/screenshots/{page}` | View a screenshot PNG. |
| DELETE | `/api/documents/{document}/screenshots` | Delete stored screenshots. |
| POST | `/api/parse` | Parse an uploaded file without storing a document. |
| GET | `/api/runs` | List runs (`status`, `format`, `document_id`, `batch_id`). |
| GET | `/api/runs/{parse_run}` | Show a run. |
| GET | `/api/runs/{parse_run}/output` | Download the formatted output. |
| GET | `/api/runs/{parse_run}/images` | List images extracted by the run. |
| GET | `/api/runs/{parse_run}/images/{name}` | View an extracted image. |
| GET | `/api/batches` | List batches. |
| POST | `/api/batches` | Parse multiple documents. |
| GET | `/api/batches/{batch}` | Batch progress and its runs. |
| DELETE | `/api/batches/{batch}` | Delete a finished batch. |

Supported uploads: `pdf`, Word (`doc`, `docx`, `docm`, `dot`, `dotm`, `dotx`, `odt`, `ott`, `rtf`,
`pages`), PowerPoint (`ppt`, `pptx`, `pptm`, `pot`, `potm`, `potx`, `odp`, `otp`, `key`),
spreadsheets (`xls`, `xlsx`, `xlsm`, `xlsb`, `ods`, `ots`, `csv`, `tsv`, `numbers`), and images
(`jpg`, `jpeg`, `png`, `gif`, `bmp`, `tiff`, `tif`, `webp`, `svg`).

## Parse options

Send `options` as a JSON object. Every field is optional:

```json
{
  "options": {
    "format": "markdown",
    "ocr": true,
    "ocr_language": "eng",
    "ocr_backend": "tesseract",
    "ocr_server_url": "http://localhost:9000/ocr",
    "target_pages": "1-3,7",
    "max_pages": 100,
    "dpi": 200,
    "extract_images": true,
    "image_mode": "embed",
    "extract_links": true,
    "include_complexity": true,
    "continue_on_page_error": true
  }
}
```

| Field | Values / default | Notes |
| --- | --- | --- |
| `format` | `markdown` (default), `text`, `json` | `json` matches `lit parse --format json`. |
| `ocr` | boolean, server default (`true`) | OCR text-sparse pages and embedded images. |
| `ocr_language` | Tesseract code, `eng` | E.g. `fra`, `deu`, `spa`. |
| `ocr_backend` | `tesseract`, `ocria-nano` | `ocria-nano` needs its model package installed. |
| `ocr_server_url` | URL | Uses your own HTTP OCR engine instead of Tesseract. |
| `ocr_tiling` | boolean, `false` | Tile large pages for OCR. |
| `ocr_failure_fatal` | boolean, `true` | Fail the parse when OCR fails. |
| `target_pages` | e.g. `"1-3,7"` | Only parse the selected pages. |
| `max_pages` | server limit | Cap pages for this request. |
| `dpi` | `150`, range 36–600 | Render resolution. |
| `password` | string | Password for encrypted PDFs. |
| `extract_images` | boolean, `false` | Save extracted images and expose them over HTTP. |
| `image_mode` | `placeholder` (default), `off`, `embed` | Markdown image handling. |
| `extract_links` | boolean, `true` | Include link metadata. |
| `extract_annotations` | boolean, `false` | Include PDF annotations. |
| `extract_form_fields` | boolean, `false` | Include AcroForm fields. |
| `extract_structure_tree` | boolean, `false` | Include the tagged-PDF structure tree. |
| `extract_blocks` | boolean, `false` | Include layout blocks. |
| `extract_content_bounds` | boolean, `false` | Include page content bounds. |
| `extract_xfa_packets` | boolean, `false` | Include XFA packets. |
| `extract_document_metadata` | boolean, `false` | Include document metadata. |
| `extract_text_metadata` | boolean, `false` | Include per-text-item metadata. |
| `extract_vector_graphics` | boolean, `false` | Include vector graphics. |
| `include_complexity` | boolean, `false` | Include page complexity in the output. |
| `preserve_very_small_text` | boolean, `false` | Keep tiny text. |
| `keep_headers_footers` | boolean, `false` | Keep repeating headers/footers. |
| `keep_clipped_text` | boolean, `false` | Keep clipped text. |
| `normalize_punctuation` | boolean, `true` | Normalize typographic punctuation. |
| `emit_word_boxes` | boolean, `false` | Include per-word boxes. |
| `skip_diagonal_text` | boolean, `false` | Drop diagonal text. |
| `continue_on_page_error` | boolean, `true` | Keep going when one page fails. |
| `num_workers` | `0` (auto) | Parse worker count. |
| `crop` | `{top,right,bottom,left}` | Cropping fractions (0–1). |

## Examples

### Parse an uploaded file

```bash
curl -X POST http://127.0.0.1:8000/api/parse \
  -F "file=@invoice.pdf" \
  -F "format=markdown" \
  -F 'options={"ocr":true,"target_pages":"1-3"}'
```

### Upload and parse a document

```bash
curl -X POST http://127.0.0.1:8000/api/documents \
  -F "file=@report.docx" \
  -F "name=Quarterly report"

curl -X POST http://127.0.0.1:8000/api/documents/1/parses \
  -H "Content-Type: application/json" \
  -d '{"options":{"format":"json","extract_images":true}}'
```

The synchronous response contains the run, the formatted `output`, and parse `meta`:

```json
{
  "run": { "id": 1, "status": "completed", "format": "json" },
  "output": { "pages": [] },
  "meta": { "total_pages": 12, "page_count": 12, "character_count": 34567, "duration_ms": 812 }
}
```

### Queue a parse

```bash
curl -X POST http://127.0.0.1:8000/api/documents/1/parses \
  -H "Content-Type: application/json" \
  -d '{"async":true,"options":{"format":"markdown","ocr":true}}'
# 202 Accepted; poll GET /api/runs/1
```

### Batch parse

```bash
curl -X POST http://127.0.0.1:8000/api/batches \
  -H "Content-Type: application/json" \
  -d '{"document_ids":[1,2,3],"options":{"format":"text","ocr":false}}'
```

### Complexity and screenshots

```bash
curl "http://127.0.0.1:8000/api/documents/1/complexity?target_pages=1-5"
curl -X POST http://127.0.0.1:8000/api/documents/1/screenshots \
  -H "Content-Type: application/json" \
  -d '{"pages":"1-3","dpi":144}'
```

### Downloaded output

```bash
curl -OJ http://127.0.0.1:8000/api/runs/1/output
```

## Storage

- Originals: `storage/app/private/documents/`.
- Parse outputs: `storage/app/private/parses/`.
- Extracted images: `storage/app/private/parses/{run}/images/`.
- Screenshots: `storage/app/private/screenshots/`.
- SQLite database: `storage/app/database.sqlite`.

Paths are stored relative to `storage/app/private`; absolute paths are only composed when handing a
file to LiteParse.

## OCRia-nano

`ocr_backend: "ocria-nano"` selects the OCRia-nano backend. Install its model package with the
LiteParse CLI before using it:

```bash
lit models pull ocria-nano
```

External OCR servers are supported per request with `ocr_server_url`, or globally with
`LITEPARSE_OCR_SERVER_URL`.

## License

MIT. See [LICENSE.md](LICENSE.md).
