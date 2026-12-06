<div align="center">

# KopaGrid

**Cooperative finance infrastructure on Stellar.**

Membership, multi-approval treasuries, and community financing — enforced by
Soroban, not by an operator.

[![CI](https://github.com/stephenfederico1/kopaGrid/actions/workflows/ci.yml/badge.svg)](https://github.com/stephenfederico1/kopaGrid/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.93.0-orange.svg)](rust-toolchain.toml)
[![Soroban SDK](https://img.shields.io/badge/soroban--sdk-29.0.1-7B61FF.svg)](https://crates.io/crates/soroban-sdk)
[![Status](https://img.shields.io/badge/status-testnet%20%C2%B7%20unaudited-yellow.svg)](#project-status)

</div>

> [!WARNING]
> KopaGrid v0.1.0 is an **unaudited development foundation**. It targets Stellar
> Testnet and local development only. Do not deploy it to Mainnet or use it to
> custody real funds.

---

## Product preview

<p align="center">
  <img src="docs/assets/kopagrid-dashboard.png" alt="KopaGrid cooperative dashboard UI concept showing treasury balance, members, pending approvals, financing requests, and a 2-of-3 treasury approval panel" width="100%">
</p>

<p align="center"><em>Generated UI concept for the intended cooperative dashboard.</em></p>

> [!NOTE]
> This is a **design preview**, not a screenshot of shipped software. The
> frontend application is not part of v0.1.0; the repository currently contains
> the Soroban contracts, the backend API, and the PostgreSQL schema that a
> frontend will consume. The editable source is
> [`docs/assets/kopagrid-dashboard.svg`](docs/assets/kopagrid-dashboard.svg).

---

## Table of contents

- [About KopaGrid](#about-kopagrid)
- [Project status](#project-status)
- [What is in v0.1.0](#what-is-in-v010)
- [Architecture](#architecture)
- [Security model](#security-model)
- [Repository layout](#repository-layout)
- [Prerequisites](#prerequisites)
- [Quick start](#quick-start)
- [Contracts](#contracts)
- [API](#api)
- [Database](#database)
- [Deploy to Testnet](#deploy-to-testnet)
- [Testing and CI](#testing-and-ci)
- [Security](#security)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

---

## About KopaGrid

**KopaGrid is open-source infrastructure for cooperatives that want to manage
shared money together — without handing custody to a single treasurer or a
platform operator.**

### The problem

Community cooperatives often manage shared money through a single treasurer,
spreadsheets, and informal approvals. That model is hard to audit, hard to
insure, and easy to capture. Members cannot easily verify who approved a
payment, whether the treasury actually holds the funds, or whether a financing
request followed the agreed rules.

### The approach

KopaGrid moves the rules that matter — who is a member, who may approve a
payment, and when a request becomes payable — into Soroban smart contracts on
Stellar. Day-to-day records remain in a familiar relational database, but the
database is a mirror, not the authority.

- **Membership** is a contract, not an admin panel.
- **Treasury spending** requires an on-chain threshold of approver signatures.
- **Financing requests** follow an explicit state machine and cannot skip steps.
- **The backend** indexes and serves data; it holds no keys and cannot approve.

### Who it is for

KopaGrid is designed with and for the first users of community finance:

- Savings groups and rotating credit associations
- Market and vendor cooperatives
- Agricultural collectives and input-buying groups
- Neighbourhood associations and mutual-aid funds
- Diaspora and community investment clubs

### What v0.1.0 provides

- Three independent Soroban contracts per cooperative: membership, treasury,
  and financing.
- A USDC treasury that validates and pins one approved token contract address.
- Multi-approval governance enforced on-chain, with real SEP-41 transfers.
- A Rust/Axum API and PostgreSQL schema for cooperative records and mirrored
  on-chain state.
- Local Quickstart and Testnet deployment tooling.

### Why Stellar

Stellar offers fast finality, low transaction fees, and native access to USDC
through the Stellar Asset Contract. Soroban adds programmable authorization and
state transitions without giving up those properties. That combination fits
small, frequent cooperative transactions better than high-fee general-purpose
networks.

### What it is not

KopaGrid v0.1.0 is **not** an audited lending system, a custody provider, or a
production wallet. It does not include a frontend application, an indexer, or
authentication for the API. Financing disbursement from the treasury is the next
milestone. Do not use it with real funds.

### Design principles

- **On-chain authority.** Membership, approval policy, approvals, and state
  transitions are enforced by Soroban. PostgreSQL is a mirror, not a source of
  truth.
- **Isolation by default.** One membership, treasury, and financing contract per
  cooperative. No pooled treasury across organisations.
- **Token identity by address.** The treasury accepts exactly one approved
  token contract address and never trusts a symbol or asset name.
- **Least privilege.** The admin configures policy; approvers approve; the
  backend does neither.
- **Explicit failure.** Contracts use typed errors and refuse invalid state
  transitions rather than silently degrading.

---

## Project status

| Component | Status | Notes |
| --- | --- | --- |
| Membership contract | ✅ Implemented | Roles, suspension, admin transfer, unit tests |
| Treasury contract | ✅ Implemented | Immutable token allowlist, 2-of-3 approvals, real SEP-41 transfers |
| Financing contract | ✅ Implemented | Request lifecycle and on-chain approvals |
| Treasury-integrated disbursement | 🚧 Next milestone | `mark_disbursed` is the integration seam |
| Backend API | ✅ Scaffold | Axum + SQLx, no authentication or transaction signing |
| PostgreSQL schema | ✅ Implemented | Migrations embedded in the API binary |
| Chain indexer / reconciler | 🚧 Planned | Backend currently accepts mirrored records |
| Frontend | 🎨 Design preview only | See [Product preview](#product-preview) |
| External security audit | ⛔ Not yet | Required before any real-value deployment |

> [!IMPORTANT]
> The API has **no authentication** and **no signer**. It must not be exposed to
> the public internet in its current form.

---

## What is in v0.1.0

| Area | Implementation |
| --- | --- |
| Project model | Multi-cooperative; one independent contract set per cooperative |
| Membership | On-chain registry with `Member`, `Treasurer`, `Approver`, `Admin` roles |
| Treasury | Immutable approved USDC token contract; configurable 2-of-3 approvals; real SEP-41 transfers |
| Financing | Request lifecycle with on-chain multi-approval and a restricted disbursement seam |
| Contracts | Rust + Soroban (`soroban-sdk` 29.0.1) |
| Backend | Rust + Axum 0.8 + SQLx 0.8 |
| Database | PostgreSQL 17 with embedded migrations |
| Local network | Stellar Quickstart (`--local`) |
| Initial network | Stellar Testnet |
| License | Apache-2.0 |

The financing contract establishes the request lifecycle. **Treasury-integrated
disbursement is the next milestone**; `mark_disbursed` is the restricted seam
where that integration will attach. No financing request can move treasury
funds yet.

---

## Architecture

```mermaid
flowchart TB
    subgraph Offchain["Off-chain"]
        API["Axum API"]
        DB[("PostgreSQL<br/>operational mirror")]
        API --> DB
    end

    subgraph Onchain["Stellar · one contract set per cooperative"]
        M["Membership<br/>roles & status"]
        T["Treasury<br/>USDC + approvals"]
        F["Financing<br/>request lifecycle"]
        U["Approved USDC token<br/>SEP-41 contract"]
        T -->|"transfer on execute"| U
        F -.->|"future disbursement"| T
    end

    Admin["Admin and approvers"] -->|"signed Soroban transactions"| Onchain
    API -.->|"reads / future indexer"| Onchain
```

- **Soroban is authoritative.** Membership, approval policy, approvals, and
  state transitions are enforced on-chain. PostgreSQL mirrors state for fast
  reads and future indexing.
- **One contract set per cooperative.** Each cooperative has its own membership,
  treasury, and financing instances, so treasury funds are isolated by contract
  address.
- **Cooperative binding.** Each instance stores a short on-chain
  `cooperative_id` symbol (for example `nairobi_market`). The full cooperative
  record lives off-chain and points to the three contract IDs.

See [docs/architecture.md](docs/architecture.md) for trust boundaries, state
machines, and storage lifecycle.

### Treasury flow

```text
Admin initialises treasury
        │
        ▼
Approver proposes a transfer ──▶ Proposal (Pending)
        │
        ├── approver approves ──▶ threshold reached?
        │
        ▼
Approver executes ──▶ SEP-41 transfer ──▶ Proposal (Executed)
```

### Financing flow

```text
Pending ──approve──▶ Pending ──threshold──▶ Approved ──mark_disbursed──▶ Disbursed
   │
   ├──reject──▶ Rejected
   └──cancel──▶ Cancelled
```

Disbursement is recorded only after the request is `Approved`. The treasury
integration will replace the admin gate with a treasury-authorised call.

---

## Security model

### USDC identity is an address, not a name

The treasury stores one approved token contract address at initialisation and
never changes it. Initialisation calls the SEP-41 `decimals()` function and
requires Stellar's 7-decimal precision; the symbol is recorded for display but
is **not** used for identity. Every transfer uses the stored address. A token
that happens to be called “USDC” is rejected unless its contract address is the
configured one.

### Multi-approval is enforced by Soroban

- Treasury transfers require the configured threshold (default 2 of 3) of
  distinct approver signatures, then execute an actual SEP-41 transfer from the
  treasury contract.
- Financing requests use the same approval model on-chain: a request becomes
  `Approved` only when the threshold is reached.
- The backend cannot approve, execute, or bypass a proposal.

### Trust boundaries

| Threat | Mitigation |
| --- | --- |
| Fake USDC token | Immutable approved contract address; 7-decimal interface check |
| One approver moves funds | Threshold enforced on-chain; no auto-approval |
| Duplicate approval | Approvals list rejects repeats |
| Backend compromise | Backend holds no signing keys and has no contract authority |
| Malicious proposer | Only current approvers may propose; admin can cancel |
| Policy capture | Admin can rotate policy; the admin key should itself be a multisig |
| Lost admin key | Contracts are not upgradeable; recovery requires a new deployment |
| Reentrancy via token | Only the configured token is called; state is written before transfer; Soroban rolls back failures |

Operational guidance:

- Use a multisig or hardware-backed account for the admin.
- Use three independently controlled approver keys.
- Verify the USDC contract address out-of-band before initialisation.
- Monitor `ProposalCreated`, `ProposalApproved`, `ProposalExecuted`,
  `RequestCreated`, `RequestApproved`, and `RequestDisbursed` events.

Full details: [docs/architecture.md](docs/architecture.md).

---

## Repository layout

```text
contracts/
  shared/       Shared no_std contract types
  membership/   Cooperative membership and roles
  treasury/     USDC treasury and multi-approval transfers
  financing/    Financing request state machine
backend/
  src/          Axum API, validation, error handling
  migrations/   PostgreSQL schema (embedded into the binary)
  tests/        API integration tests
scripts/
  build-contracts.sh
  deploy-testnet.sh
docs/
  assets/                 UI concept (SVG + PNG)
  architecture.md
  testnet-deployment.md
```

### A typical cooperative record

```json
{
  "name": "Nairobi Market Cooperative",
  "slug": "nairobi-market",
  "stellar_network": "testnet",
  "cooperative_symbol": "nairobi_market",
  "membership_contract_id": "C...",
  "treasury_contract_id": "C...",
  "financing_contract_id": "C...",
  "treasury_token_address": "C..."
}
```

The full record lives in PostgreSQL; the three contract IDs are the on-chain
anchor points.

---

## Prerequisites

| Tool | Version | Purpose |
| --- | --- | --- |
| Rust | **1.93.0** | Pinned by [`rust-toolchain.toml`](rust-toolchain.toml); includes `wasm32v1-none` |
| Stellar CLI | **30.0.1+** | Build and deploy Soroban contracts |
| Docker | Current | PostgreSQL and Stellar Quickstart |
| PostgreSQL client | Optional | Inspecting the local database |
| `sqlx-cli` | Optional | Manual migrations |

Install the Stellar CLI from the official prebuilt release — do not compile it
with the repository toolchain:

```bash
curl -sSfL \
  "https://github.com/stellar/stellar-cli/releases/download/v30.0.1/stellar-cli-30.0.1-x86_64-unknown-linux-gnu.tar.gz" \
  | tar -xz
sudo install -m 0755 stellar /usr/local/bin/stellar
stellar --version
```

### Version pinning

`soroban-sdk` is pinned to **29.0.1**, not the newer 30.0.0, because 30.0.0 has
not completed a security audit. We will revisit this before any real-value
deployment.

The build toolchain is **Rust 1.93.0** even though the SDK's MSRV is 1.91.0:
Stellar CLI 30.0.1 refuses to build contracts with Rust 1.91.0 due to a
toolchain bug. There is **no 29.x Stellar CLI release** (the CLI line went from
28.1.0 to 30.0.1), so “v29 or newer” means **30.0.1 or newer** in practice.

---

## Quick start

### 1. Configure the API

```bash
cp backend/.env.example backend/.env
```

### 2. Start PostgreSQL

```bash
docker compose up -d postgres
```

### 3. Run the API

```bash
cargo run -p kopagrid-api
```

The API listens on `http://localhost:8080` and runs embedded migrations on
startup.

### 4. Create a cooperative

```bash
curl -s http://localhost:8080/health
curl -s http://localhost:8080/health/ready

curl -s -X POST http://localhost:8080/api/v1/cooperatives \
  -H 'content-type: application/json' \
  -d '{
    "name": "Nairobi Market Cooperative",
    "slug": "nairobi-market",
    "stellar_network": "testnet",
    "cooperative_symbol": "nairobi_market",
    "treasury_token_address": "C..."
  }'
```

Configuration lives in [`backend/.env.example`](backend/.env.example).

### Local Stellar network

```bash
docker compose up -d stellar
```

Quickstart exposes:

- Horizon and Friendbot: `http://localhost:8000`
- Stellar RPC: `http://localhost:8000/rpc`
- Local network passphrase: `Standalone Network ; February 2017`

The local Stellar container is ephemeral by design. Recreate it to reset the
network.

Useful Make targets:

```bash
make help          # list targets
make infra-up      # PostgreSQL + Stellar Quickstart
make api           # run the API
make test          # full workspace tests (API tests need PostgreSQL)
make build-contracts
```

---

## Contracts

### Build

Always build through the Stellar CLI:

```bash
stellar contract build
# or
make build-contracts
```

Artifacts are written to `target/wasm32v1-none/release/`:

- `kopagrid_membership.wasm`
- `kopagrid_treasury.wasm`
- `kopagrid_financing.wasm`

`stellar contract build` only builds crates with `cdylib` crate-type, so the
backend is not compiled to WASM.

> Do not use `cargo build --target wasm32v1-none` directly. The Soroban SDK build
> script intentionally requires the Stellar CLI build environment.

### Test

```bash
make test-contracts
```

### Membership

- `initialize` requires the admin's authorisation and enrols the admin.
- Only the admin can add, remove, suspend, reactivate, or change roles.
- There is exactly one admin. `transfer_admin` requires both old and new admin.
- The admin cannot be removed or demoted in place.
- A suspended member fails `is_member` and `has_role`.

### Treasury

- `token` is set once at initialisation and has no setter.
- Initialisation rejects a token with decimals other than 7.
- Only current approvers can propose, approve, execute, or cancel (admin may
  also cancel).
- `execute` requires the threshold, sufficient balance, and a pending proposal;
  it performs `token.transfer(treasury, recipient, amount)`.
- `set_policy` and `transfer_admin` require the admin.

### Financing

- The borrower authorises creation.
- Only approvers can approve or reject.
- A request becomes `Approved` automatically when the threshold is reached.
- A single approver may reject a pending request.
- Only the borrower may cancel, and only while pending.
- `mark_disbursed` is admin-only in v0.1.0 and requires `Approved`.

---

## API

Base path: `/api/v1`. Pagination uses `?limit=50&offset=0` (maximum limit 200).

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/health` | Liveness |
| `GET` | `/health/ready` | Database readiness |
| `GET` | `/api/v1/cooperatives` | List cooperatives |
| `POST` | `/api/v1/cooperatives` | Create a cooperative |
| `GET` | `/api/v1/cooperatives/{id}` | Get a cooperative |
| `PATCH` | `/api/v1/cooperatives/{id}` | Update network / contract addresses |
| `GET` | `/api/v1/cooperatives/{id}/members` | List members |
| `POST` | `/api/v1/cooperatives/{id}/members` | Add a mirrored member |
| `PATCH` | `/api/v1/cooperatives/{id}/members/{member_id}` | Update a mirrored member |
| `GET` | `/api/v1/cooperatives/{id}/financing-requests` | List financing requests |
| `POST` | `/api/v1/cooperatives/{id}/financing-requests` | Record a financing request |
| `PATCH` | `/api/v1/cooperatives/{id}/financing-requests/{request_id}` | Update mirror status |
| `GET` | `/api/v1/cooperatives/{id}/treasury-proposals` | List treasury proposals |
| `POST` | `/api/v1/cooperatives/{id}/treasury-proposals` | Record a proposal |
| `PATCH` | `/api/v1/cooperatives/{id}/treasury-proposals/{proposal_id}` | Update mirror status |

**No authentication, no signer.** The API is a local development scaffold. It
validates shape and relational constraints; it cannot change contract state.

---

## Database

The schema is embedded into the API binary with `sqlx::migrate!`.

| Table | Purpose |
| --- | --- |
| `cooperatives` | Cooperative record and its three contract IDs |
| `members` | Mirrored on-chain membership |
| `financing_requests` | Mirrored request lifecycle |
| `treasury_proposals` | Mirrored transfer proposals |
| `audit_events` | Operational audit trail |

Records are reconciled by:

- `members (cooperative_id, stellar_address)`
- `financing_requests (cooperative_id, on_chain_request_id)`
- `treasury_proposals (cooperative_id, on_chain_proposal_id)`

The backend stores Stellar StrKey strings and validates their shape. Full
checksum validation is left to the Stellar SDK in the future indexer.

---

## Deploy to Testnet

See the complete walkthrough: [docs/testnet-deployment.md](docs/testnet-deployment.md).

```bash
export SOURCE=kopagrid-testnet
export COOP_SYMBOL=nairobi_market
export APPROVER_1=G...
export APPROVER_2=G...
export APPROVER_3=G...
export USDC_ISSUER=G...
export THRESHOLD=2

./scripts/deploy-testnet.sh
```

The script:

1. Runs `stellar contract build`.
2. Deploys membership, treasury, and financing.
3. Initialises membership and enrols the approvers.
4. Initialises the treasury with the verified token address and policy.
5. Initialises financing with the treasury address and the same policy.
6. Writes non-secret IDs to `deploy/out/${NETWORK}.env`.

Then exercise a real 2-of-3 transfer:

```bash
source deploy/out/testnet.env
stellar contract invoke \
  --id "$TREASURY_CONTRACT_ID" --source approver1 --network testnet --send yes \
  -- propose_transfer --proposer "$APPROVER_1" \
  --recipient "$RECIPIENT_ADDRESS" --amount 10000000 --memo grant
```

> Recipient **classic accounts** need a USDC trustline before they can receive
> the asset. See the deployment guide for the exact `change-trust` command.

---

## Testing and CI

```bash
make fmt-check
make clippy
make test-contracts

# API integration tests need PostgreSQL:
export DATABASE_URL=postgres://kopagrid:kopagrid@localhost:5432/kopagrid
make test-api
```

The suite covers:

- Contract unit tests for membership, treasury, and financing success and
  failure paths.
- Validation and API integration tests, including a full cooperative →
  member → financing → treasury workflow.

CI runs formatting, clippy, contract tests, a `stellar contract build`, and API
integration tests against PostgreSQL. See
[`.github/workflows/ci.yml`](.github/workflows/ci.yml).

---

## Security

This is a development foundation, not an audited lending or custody system.

- Do not deploy to Mainnet or hold real funds.
- Use separate keys for the admin and each approver.
- Verify the USDC contract address against Circle/Stellar documentation before
  initialising a treasury. Never trust a token by symbol alone.
- Keep contract admin and approver keys out of the repository.
- Report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

---

## Roadmap

- [x] Membership, treasury, and financing contracts on Soroban
- [x] Real SEP-41 treasury transfers with 2-of-3 approvals
- [x] Axum API and PostgreSQL mirror
- [x] Local Quickstart and Testnet deployment tooling
- [ ] Treasury-integrated financing disbursement
- [ ] Repayment schedule and repayment state machine
- [ ] Chain indexer / reconciler for PostgreSQL
- [ ] Authenticated API and cooperative-scoped authorisation
- [ ] Frontend application
- [ ] External security review before any real-value deployment
- [ ] Re-evaluate `soroban-sdk` 30.x after audit

---

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). All contributions are accepted under the
Apache-2.0 license.

Good first issues tend to be small, well-scoped contract tests, API validation
improvements, and documentation fixes. Security-relevant changes should explain
their threat-model impact in the pull request.

---

## License

Apache-2.0. See [LICENSE](LICENSE).
