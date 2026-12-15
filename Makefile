.PHONY: help test test-all test-train lint fmt check \
        train train-family train-all \
        bench bench-criterion py py-test node node-test docs docs-build docs-bench package publish clean

CARGO  ?= cargo
TRAIN  := $(CARGO) run --release -p litetok-train --
BENCH  := $(CARGO) run --locked --release -p litetok-bench --

# Overrides: T="cl100k_base o200k_base"  FAMILY=bpe|wordpiece|unigram
#            ARGS="extra passthrough args"
T      ?= llama3
FAMILY ?= bpe
ARGS   ?=

help: ## List targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-16s %s\n", $$1, $$2}'

## --- test ---
test: ## Default members (incl. golden tests)
	$(CARGO) test --locked

test-train: ## Trainer unit tests
	$(CARGO) test --locked -p litetok-train

test-all: ## Whole workspace
	$(CARGO) test --locked --workspace

fmt: ## Format
	$(CARGO) fmt --all

lint: ## fmt check + clippy
	$(CARGO) fmt --all --check
	$(CARGO) clippy --locked --workspace --all-targets -- -D warnings

check: lint test-all ## Lint + all tests

## --- train (reads crates/litetok-train/data/corpus) ---
train: ## Train tokenizer(s) T=...
	$(TRAIN) tokenizer $(T)

train-family: ## Train a family FAMILY=bpe
	$(TRAIN) tokenizer --family $(FAMILY)

train-all: ## Train every tokenizer
	$(TRAIN) tokenizer --all

## --- bench ---
bench: ## Throughput harness (ARGS="--engine litetok --tokenizer llama3")
	$(BENCH) --rounds 3 $(ARGS)

bench-criterion: ## Criterion count bench (ARGS="-- --save-baseline before")
	$(CARGO) bench --locked -p litetok-bench --bench count $(ARGS)

## --- python ---
py: ## Build Python extension in place
	cd bindings/python && maturin develop --release

py-test: py ## Smoke test Python binding
	python -c "import litetok; print(litetok.Tokenizer('$(T)').count_estimate('Hello, world!'))"

## --- node ---
node: ## Build the npm package in place: wasm module and native addon (needs the wasm32-unknown-unknown target)
	npm --prefix bindings/node ci && npm --prefix bindings/node run build

node-test: node ## Test both npm entries
	npm --prefix bindings/node test

## --- docs ---
docs: ## Docs dev server
	npm --prefix docs ci && npm --prefix docs run dev

docs-build: ## Build static docs
	npm --prefix docs ci && npm --prefix docs run build

docs-bench: ## Regenerate docs/bench.json
	npm --prefix docs ci && npm --prefix docs run bench

## --- publish (crates.io; members with `publish = false` are skipped) ---
package: ## Dry run: package every publishable crate and build each from its tarball
	$(CARGO) publish --locked --workspace --dry-run $(ARGS)

publish: ## Publish to crates.io in dependency order
	$(CARGO) publish --locked --workspace

clean:
	$(CARGO) clean
