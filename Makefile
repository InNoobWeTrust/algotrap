.DEFAULT_GOAL := help

.PHONY: help fmt lint test check ci-setup-qemu ci-setup-builder ci-verify-cryptobot ci-verify-market-agent ci-verify-images

help: ## Display available commands.
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) | \
		awk 'BEGIN { FS = ":.*?## " } { printf "%-28s %s\n", $$1, $$2 }'

fmt: ## Check Rust formatting across workspace.
	cargo fmt --all --check

lint: ## Run Clippy across Rust workspace with warnings denied.
	cargo clippy --workspace --all-targets --locked -- -D warnings

test: ## Run all Rust and market-agent tests and quality checks.
	cargo test --workspace --all-targets --locked
	cd bins/market-agent && bun run quality

check: fmt lint test ## Run all formatting, lint, and test gates.

BUILDER ?= algotrap-ci
PLATFORMS ?= linux/amd64,linux/arm64
QEMU_IMAGE ?= tonistiigi/binfmt:latest

ci-setup-qemu: ## Register QEMU emulators for multi-platform builds.
	docker run --privileged --rm "$(QEMU_IMAGE)" --install all

ci-setup-builder: ## Create and validate the containerized Buildx builder.
	@if ! docker buildx inspect "$(BUILDER)" >/dev/null 2>&1; then \
		docker buildx create --name "$(BUILDER)" --driver docker-container; \
	fi
	@if ! docker buildx inspect "$(BUILDER)" --bootstrap | \
		grep -Eq '^Driver:[[:space:]]+docker-container$$'; then \
		echo "Buildx builder '$(BUILDER)' must use docker-container" >&2; \
		exit 2; \
	fi

ci-verify-cryptobot: ci-setup-qemu ci-setup-builder ## Verify cryptobot container build.
	docker buildx build \
		--builder "$(BUILDER)" \
		--platform "$(PLATFORMS)" \
		--file bins/cryptobot/deployment/Dockerfile \
		--progress=plain \
		--provenance=false \
		--output=type=cacheonly \
		.

ci-verify-market-agent: ci-setup-qemu ci-setup-builder ## Verify market-agent container build.
	docker buildx build \
		--builder "$(BUILDER)" \
		--platform "$(PLATFORMS)" \
		--file bins/market-agent/deployment/Dockerfile \
		--progress=plain \
		--provenance=false \
		--output=type=cacheonly \
		.

ci-verify-images: ci-verify-cryptobot ci-verify-market-agent ## Verify all production container images.
