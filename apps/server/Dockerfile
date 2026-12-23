# Build from the repository root: docker build -f apps/server/Dockerfile .
FROM lukemathwalker/cargo-chef:0.1.78-rust-1.98.0-slim-trixie AS chef
WORKDIR /src

FROM chef AS plan
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
# Dependencies get their own layer, rebuilt only when a manifest, Cargo.lock, or .cargo changes.
COPY --from=plan /src/recipe.json .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo chef cook --locked --release -p stopdividingbyfour-server --recipe-path recipe.json
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --locked --release -p stopdividingbyfour-server

FROM debian:trixie-slim
COPY --from=build /src/crates/stopdividingbyfour-registry/families /families
COPY --from=build /src/target/release/stopdividingbyfour-server /usr/local/bin/
ENV BIND_ADDR=0.0.0.0:3000 TOKENIZER_CATALOG_DIR=/families
USER 65534:65534
EXPOSE 3000
CMD ["stopdividingbyfour-server"]
