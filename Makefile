SHELL := /usr/bin/env bash
.DEFAULT_GOAL := help

.PHONY: help env db-up infra-up infra-down infra-reset api migrate \
	test test-contracts test-api build-contracts fmt fmt-check clippy ci

help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-18s\033[0m %s\n", $$1, $$2}'

env: ## Create backend/.env from the example if it does not exist
	@test -f backend/.env || cp backend/.env.example backend/.env
	@echo "backend/.env is ready"

db-up: ## Start PostgreSQL only
	docker compose up -d postgres

infra-up: ## Start PostgreSQL and the local Stellar Quickstart network
	docker compose up -d

infra-down: ## Stop local infrastructure
	docker compose down

infra-reset: ## Destroy local data and recreate infrastructure
	docker compose down -v
	docker compose up -d

api: env ## Run the API (migrations run on startup)
	cd backend && cargo run

migrate: ## Run migrations using sqlx-cli (DATABASE_URL must be set)
	cd backend && sqlx migrate run

test: ## Run all workspace tests (API tests need PostgreSQL)
	cargo test --workspace

test-contracts: ## Run the Soroban contract unit tests
	cargo test -p kopa-shared -p kopagrid-membership -p kopagrid-treasury -p kopagrid-financing

test-api: ## Run the API integration tests (needs DATABASE_URL)
	cd backend && cargo test --test api

build-contracts: ## Build contract WASM with stellar contract build
	./scripts/build-contracts.sh

fmt: ## Format the workspace
	cargo fmt --all

fmt-check: ## Check formatting
	cargo fmt --all -- --check

clippy: ## Lint the whole workspace
	cargo clippy --workspace --all-targets -- -D warnings

ci: fmt-check clippy test-contracts ## Run the checks CI runs without a database
