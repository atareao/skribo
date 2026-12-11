# Stage 1: Build admin-ui
FROM node:22-alpine AS ui-builder
WORKDIR /app/admin-ui
COPY admin-ui/package*.json ./
RUN npm ci
COPY admin-ui/ ./
RUN npm run build

# Stage 2: Build Rust binary
FROM rust:1.97-slim AS rust-builder
WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy Cargo files first for better caching
COPY Cargo.toml Cargo.lock ./
COPY migrations/ ./migrations/
COPY templates/ ./templates/
COPY static/ ./static/
COPY src/ ./src/

# Copy built admin-ui from previous stage
COPY --from=ui-builder /app/admin-ui/dist ./admin-ui/dist

# Build release binary
RUN cargo build --release

# Stage 3: Runtime (distroless)
FROM gcr.io/distroless/cc-debian12
COPY --from=rust-builder /app/target/release/skribo /usr/local/bin/skribo

# Volumes for persistent data
VOLUME ["/data"]

# Environment variables (defaults)
ENV SKRIBO_HOST=0.0.0.0 \
    SKRIBO_PORT=8080 \
    SKRIBO_DB_PATH=/data/skribo.db \
    SKRIBO_MEDIA_DIR=/data/media \
    SKRIBO_LOG_LEVEL=info \
    SKRIBO_LOG_FORMAT=text \
    SKRIBO_TRUST_PROXY=true

EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/skribo"]
CMD ["serve"]
