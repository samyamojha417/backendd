FROM rust:slim-bookworm AS builder
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
ENV CARGO_BUILD_JOBS=1
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/my-rust-backend /app/my-rust-backend
COPY --from=builder /app/migrations /app/migrations
EXPOSE 8080
CMD ["./my-rust-backend"]
