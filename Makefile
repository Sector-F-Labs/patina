.DEFAULT_GOAL := help

.PHONY: help gallery dev build test check doc screenshot clean

help: ## Show this help
	@echo "Usage: make <target>"
	@echo
	@awk 'BEGIN { FS = ":.*## " } /^[a-z-]+:.*## / { printf "  \033[1m%-14s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

gallery: ## Show every component in the gallery example
	cargo run --release --features markdown,emoji,fallback,webview --example gallery

dev: ## Run the gallery with live reload (requires cargo-watch)
	@command -v cargo-watch >/dev/null 2>&1 || { echo "cargo-watch is required: cargo install cargo-watch"; exit 1; }
	cargo watch -x "run --features markdown,emoji,fallback,webview --example gallery"

build: ## Build the library and the gallery
	cargo build --all-targets

test: ## Run the tests
	cargo test --all-features

check: test ## Run the tests and clippy, as before a release
	cargo clippy --all-targets --all-features -- -D warnings

doc: ## Build the API docs and open them
	cargo doc --no-deps --open

# The docs screenshots, with the tree rooted at this repo: the README's, large and in Everforest Dark,
# then light, dark and Dark Orange at the gallery's own size.
screenshot: ## Regenerate the docs/gallery-*.png screenshots
	PATINA_ROOT=$(CURDIR) PATINA_SIZE=1600x1000 PATINA_SKIN="Everforest Dark" PATINA_SCREENSHOT=docs/gallery-everforest.png cargo run --features markdown,emoji,fallback --example gallery
	PATINA_ROOT=$(CURDIR) PATINA_SKIN=light PATINA_SCREENSHOT=docs/gallery-light.png cargo run --features markdown,emoji,fallback --example gallery
	PATINA_ROOT=$(CURDIR) PATINA_SKIN=dark PATINA_SCREENSHOT=docs/gallery-dark.png cargo run --features markdown,emoji,fallback --example gallery
	PATINA_ROOT=$(CURDIR) PATINA_SKIN="Dark Orange" PATINA_SCREENSHOT=docs/gallery-dark-orange.png cargo run --features markdown,emoji,fallback --example gallery

clean: ## Remove build output
	cargo clean
