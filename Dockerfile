# Build stage
FROM rust:1.75 as builder

WORKDIR /app

# Copy manifests
COPY Cargo.toml ./

# Copy source code
COPY src ./src
COPY config.toml ./

# Build release binary
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && \
    apt-get install -y ca-certificates && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/file-indexer /usr/local/bin/file-indexer
COPY config.toml ./

# Set default environment variables
ENV RUST_LOG=info
ENV INDEXER_BASE_PATH=/data
ENV INDEXER_SERVER_HOST=0.0.0.0
ENV INDEXER_SERVER_PORT=8080

# Expose HTTP port
EXPOSE 8080

# Run the binary
CMD ["file-indexer"]
