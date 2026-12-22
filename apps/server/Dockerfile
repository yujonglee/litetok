# Build from the repository root: docker build -f apps/server/Dockerfile .
FROM lukemathwalker/cargo-chef:0.1.78-rust-1.98.0-slim-trixie AS chef
WORKDIR /src

FROM chef AS plan
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
# Build the static SentencePiece library.
RUN apt-get update && apt-get install -y --no-install-recommends cmake g++ make && rm -rf /var/lib/apt/lists/*
# Dependencies get their own layer, rebuilt only when a manifest, Cargo.lock, or .cargo changes.
COPY --from=plan /src/recipe.json .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo chef cook --locked --release -p stopdividingbyfour-server --recipe-path recipe.json
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --locked --release -p stopdividingbyfour-server

FROM debian:trixie-slim
# Common tokenizers, pinned in crates/stopdividingbyfour-registry/families. Others download on first use.
ADD --checksum=sha256:c0382117ea329cdf097041132f6d735924b697924d6f6fc3945713e96ce87539 --chown=65534:65534 https://huggingface.co/Qwen/Qwen2.5-7B/resolve/d149729398750b98c0af14eb82c78cfe92750796/tokenizer.json /tokenizers/c0382117ea329cdf097041132f6d735924b697924d6f6fc3945713e96ce87539
ADD --checksum=sha256:aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4 --chown=65534:65534 https://huggingface.co/Qwen/Qwen3-8B/resolve/b968826d9c46dd6066d109eabc6255188de91218/tokenizer.json /tokenizers/aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4
ADD --checksum=sha256:5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42 --chown=65534:65534 https://huggingface.co/Qwen/Qwen3.5-9B/resolve/c202236235762e1c871ad0ccb60c8ee5ba337b9a/tokenizer.json /tokenizers/5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42
ADD --checksum=sha256:79e3e522635f3171300913bb421464a87de6222182a0570b9b2ccba2a964b2b4 --chown=65534:65534 https://huggingface.co/aion-labs/Aion-RP-Llama-3.1-8B/resolve/a5aa9152edc978c991977d2717b4eec3a9a82e91/tokenizer.json /tokenizers/79e3e522635f3171300913bb421464a87de6222182a0570b9b2ccba2a964b2b4
ADD --checksum=sha256:c90dfa01249db1be4245780a052ede752e1361c612ac6d08e2bdada7d599476b --chown=65534:65534 https://huggingface.co/deepseek-ai/DeepSeek-V4.1-Flash/resolve/314113f8a7dadb388215396ba5fbee2c610a04d6/tokenizer.json /tokenizers/c90dfa01249db1be4245780a052ede752e1361c612ac6d08e2bdada7d599476b
ADD --checksum=sha256:19e773648cb4e65de8660ea6365e10acca112d42a854923df93db4a6f333a82d --chown=65534:65534 https://huggingface.co/zai-org/GLM-5/resolve/c183ef8c61faee82855eca1ed9bb3a9a7ce3b0b2/tokenizer.json /tokenizers/19e773648cb4e65de8660ea6365e10acca112d42a854923df93db4a6f333a82d
RUN chown 65534:65534 /tokenizers
COPY --from=build /src/crates/stopdividingbyfour-registry/families /families
COPY --from=build /src/target/release/stopdividingbyfour-server /usr/local/bin/
ENV BIND_ADDR=0.0.0.0:3000 TOKENIZER_CATALOG_DIR=/families TOKENIZER_CACHE_DIR=/tokenizers
USER 65534:65534
EXPOSE 3000
CMD ["stopdividingbyfour-server"]
