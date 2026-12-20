# syntax=docker/dockerfile:1
# Altitude backend block. Build from the repository root, because the binary
# embeds database/migrations/:
#   docker build -f backend/Dockerfile -t altitude-backend .

FROM rust:1-bookworm AS build
WORKDIR /src
COPY backend/Cargo.toml backend/Cargo.lock backend/
COPY backend/src backend/src
COPY database/migrations database/migrations
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/backend/target \
    cd backend \
 && cargo build --release --locked \
 && cp target/release/altitude-backend /altitude-backend

# glibc and CA certificates only; no shell. Runs as uid 65532.
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /altitude-backend /usr/local/bin/altitude-backend
ENV BIND=0.0.0.0:8080
EXPOSE 8080
HEALTHCHECK --interval=10s --timeout=4s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/altitude-backend", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/altitude-backend"]
CMD ["serve"]
