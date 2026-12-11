# LiteParse API Dockerfile
# Multi-stage build: builder -> runtime

# =============================================================================
# BUILDER STAGE
# =============================================================================
FROM rust:1.99-bookworm AS builder

# Install system dependencies needed for building native crates (tesseract-rs, pdfium, etc.)
RUN apt-get update -o Acquire::Retries=3 && apt-get install -y --no-install-recommends \
    build-essential \
    cmake \
    pkg-config \
    libclang-dev \
    clang \
    lld \
    git \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Set working directory
WORKDIR /app

# Copy Cargo.toml first for better layer caching
COPY Cargo.toml ./

# Create dummy source to pre-fetch and cache dependencies
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && echo "pub fn configure() {}" > src/lib.rs
RUN cargo build --release 2>/dev/null || true
RUN rm -rf src

# Copy actual source code (Cargo.lock will be copied here)
COPY . .

# Build the application
# Note: CMAKE_GENERATOR is not needed in Linux container
ENV CARGO_BUILD_BUILD_DIR=/app/target
RUN cargo build --release

# =============================================================================
# RUNTIME STAGE
# =============================================================================
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
# - tesseract-ocr + language data (eng by default, add more as needed)
# - liblept5 (Leptonica runtime)
# - libreoffice for office document conversion
# - imagemagick for image conversion
# - poppler-utils (pdfinfo, pdftotext - used by some backends)
# - fontconfig, fonts-dejavu-core for PDF rendering
# - ca-certificates for HTTPS OCR servers
# - sqlite3 for database
# - tini for proper signal handling
RUN apt-get update && \
    apt-get install -y --no-install-recommends \
        apt-transport-https \
        ca-certificates \
        gnupg \
    && \
    apt-get update -o Acquire::Retries=3 && \
    apt-get install -y --no-install-recommends \
        tesseract-ocr \
        tesseract-ocr-eng \
        liblept5 \
        libreoffice \
        imagemagick \
        poppler-utils \
        fontconfig \
        fonts-dejavu-core \
        sqlite3 \
        tini \
    && rm -rf /var/lib/apt/lists/*

# Fix ImageMagick policy to allow PDF conversion (default policy blocks it)
RUN sed -i 's/rights="none" pattern="PDF"/rights="read|write" pattern="PDF"/' /etc/ImageMagick-6/policy.xml \
    || sed -i 's/rights="none" pattern="PDF"/rights="read|write" pattern="PDF"/' /etc/ImageMagick/policy.xml 2>/dev/null || true

# Create non-root user
RUN groupadd -r liteparse && useradd -r -g liteparse -d /app -s /bin/bash liteparse

# Set working directory
WORKDIR /app

# Create storage directories
RUN mkdir -p storage/app/private/documents \
    storage/app/private/parses \
    storage/app/private/screenshots \
    storage/logs \
    && chown -R liteparse:liteparse storage

# Copy the built binary from builder
COPY --from=builder /app/target/release/liteparse-api /usr/local/bin/liteparse-api

# Copy PDFium shared library from builder
COPY --from=builder /app/target/release/deps/libpdfium.so /usr/local/lib/libpdfium.so

# Ensure the library is in the dynamic linker path
ENV LD_LIBRARY_PATH=/usr/local/lib:${LD_LIBRARY_PATH}

# Copy configuration files
COPY --chown=liteparse:liteparse .env.example .env.example
COPY --chown=liteparse:liteparse database/migrations database/migrations

# Switch to non-root user
USER liteparse

# Environment variables (can be overridden at runtime)
ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    LOG_LEVEL=info \
    DB_CONNECTION=sqlite \
    DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal \
    SESSION_DRIVER=database \
    CACHE_STORE=database \
    QUEUE_CONNECTION=database \
    FILESYSTEM_DISK=local \
    MAIL_MAILER=log \
    LITEPARSE_MAX_UPLOAD_MB=100 \
    LITEPARSE_MAX_PAGES=5000 \
    LITEPARSE_OCR=true \
    LITEPARSE_OCR_LANGUAGE=eng \
    LITEPARSE_OCR_SERVER_URL= \
    LITEPARSE_DPI=150 \
    LITEPARSE_API_TOKEN= \
    TESSDATA_PREFIX=/usr/share/tesseract-ocr/5/tessdata

# Expose the API port
EXPOSE 8000

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:8000/api/health || exit 1

# Use tini as init for proper signal handling
ENTRYPOINT ["tini", "--"]

# Default command: run migrations then start server
CMD ["/bin/sh", "-c", "liteparse-api migrate --force && liteparse-api serve --host 0.0.0.0 --port 8000"]