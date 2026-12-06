# Contributing to KopaGrid

Thanks for helping build cooperative finance infrastructure. This project is
early and deliberately conservative about security.

## Ground rules

- Be respectful and constructive.
- Keep changes small and reviewable.
- Never commit secrets, seed phrases, private keys, or real user data.
- Contract changes require tests and a short explanation of the threat-model
  impact.
- By contributing, you agree that your contribution is licensed under
  Apache-2.0.

## Development setup

1. Install Rust 1.93.0 via rustup. The repository pins the toolchain and the
   `wasm32v1-none` target in `rust-toolchain.toml`.
2. Install Stellar CLI 30.0.1 or newer from the official prebuilt release.
3. Start PostgreSQL:

   ```bash
   docker compose up -d postgres
   ```

4. Create the API environment:

   ```bash
   cp backend/.env.example backend/.env
   ```

5. Run the checks:

   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test -p kopa-shared -p kopagrid-membership -p kopagrid-treasury -p kopagrid-financing
   cargo test -p kopagrid-api
   ```

   API tests use `sqlx::test` and require `DATABASE_URL`:

   ```bash
   export DATABASE_URL=postgres://kopagrid:kopagrid@localhost:5432/kopagrid
   cargo test -p kopagrid-api
   ```

## Building contracts

Always build through the Stellar CLI:

```bash
stellar contract build
# or
make build-contracts
```

Do not use `cargo build --target wasm32v1-none` directly: the Soroban SDK's
build script intentionally requires the Stellar CLI build environment.

## Making changes

- **Contracts**: add unit tests for success and failure paths. Preserve the
  rule that multi-approval and token identity are enforced on-chain.
- **Migrations**: never edit an applied migration. Add a new numbered file in
  `backend/migrations/`.
- **API**: keep the backend a mirror. It must not be able to bypass contract
  governance.
- **Validation**: mirror database constraints in `backend/src/validation.rs`
  and test both layers.
- **Docs**: update the README or `docs/` when behaviour or deployment steps
  change.

## Commit and pull request guidance

- Use clear commit messages in the imperative mood, for example:
  `treasury: reject duplicate approvals`.
- Describe the motivation, the change, and how you tested it.
- Note any security-relevant behaviour changes explicitly.
- Do not include generated WASM or local `.env` files.

## Reporting bugs and vulnerabilities

- Functional bugs: open a GitHub issue with reproduction steps.
- Security issues: follow [SECURITY.md](SECURITY.md) and do not open a public
  issue.

## Code style

- `cargo fmt` is authoritative.
- Clippy must pass with `-D warnings`.
- Keep public contract functions small and document invariants.
- Prefer explicit validation and explicit error variants over silent fallbacks.
