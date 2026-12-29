# ---- Build stage ----
FROM rust:1-bookworm AS builder
WORKDIR /app

# Use the committed .sqlx query cache instead of a live database.
ENV SQLX_OFFLINE=true

# Cache dependencies: build once with stub sources.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo "fn main() {}" > src/main.rs \
    && touch src/lib.rs \
    && cargo build --release \
    && rm -rf src

# Build the real application.
COPY .sqlx ./.sqlx
COPY migrations ./migrations
COPY src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release

# ---- Runtime stage ----
FROM debian:bookworm-slim
LABEL app=vlajna-bot
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/vlajna-bot /usr/local/bin/vlajna-bot
CMD ["vlajna-bot"]
