FROM rust:1.77 AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN useradd -m app
WORKDIR /app
COPY --from=builder /app/target/release/oncall-app /app/oncall-app
COPY frontend ./frontend
COPY migrations ./migrations
ENV SERVER_ADDR=0.0.0.0:3000
EXPOSE 3000
USER app
CMD ["/app/oncall-app"]
