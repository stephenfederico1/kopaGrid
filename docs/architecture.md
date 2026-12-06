# Architecture

KopaGrid v0.1.0 supports many cooperatives. Each cooperative gets its own set
of three Soroban contracts, so treasury funds and governance are isolated by
contract address.

## Goals and non-goals

**Goals**

- Cooperative membership and role management on Stellar.
- A USDC-only treasury that validates the approved token contract address.
- Multi-approval governance enforced by Soroban, not the backend.
- A financing request lifecycle with on-chain approvals.
- A clean seam for treasury-integrated disbursement.
- A Rust API and PostgreSQL schema that can grow into an indexer.

**Non-goals for v0.1.0**

- Real-value custody.
- An audited lending or credit-scoring system.
- Automatic treasury disbursement for financing requests.
- Repayment schedules, interest, or collateral.
- API authentication or a transaction-signing service.
- Contract upgrades or migrations.

## Deployment model

A cooperative is an off-chain record in PostgreSQL with three on-chain
contract IDs:

```text
cooperative
  ├── membership_contract_id
  ├── treasury_contract_id
  └── financing_contract_id
```

Each contract stores the same short `cooperative_id` symbol (for example
`nairobi_market`). The symbol binds the set together and makes indexing easier;
it is not a security boundary on its own. The contract addresses are the real
boundary.

This model was chosen over a single shared contract because a shared treasury
would pool funds across cooperatives. Per-cooperative instances keep balances,
approvers, and proposals separate. The trade-off is more deployment and
upgrade overhead, which the deployment script and backend records absorb.

## Contract responsibilities

### Membership

`kopagrid-membership` stores one record per member:

```text
Member {
  address, role, status, joined_at
}
```

Roles: `Member`, `Treasurer`, `Approver`, `Admin`.
Statuses: `Active`, `Suspended`.

Key rules:

- `initialize` requires the admin's authorisation and enrols the admin.
- Only the admin can add, remove, suspend, reactivate, or change roles.
- There is exactly one admin. `transfer_admin` requires both the old and new
  admin to authorise.
- The admin cannot be removed or demoted in place.
- A suspended member fails `is_member` and `has_role`.
- Removing a member deletes the record; re-adding is allowed later.

The membership contract does not gate treasury or financing actions in v0.1.0.
Those contracts carry their own approver allowlists. This avoids a cross-contract
dependency in the initial scaffold and lets each contract's policy be audited
independently. A future version may require approvers to hold an on-chain
membership role.

### Treasury

`kopagrid-treasury` stores:

```text
TreasuryConfig {
  admin, cooperative_id, token, token_symbol, token_decimals,
  approvers, threshold, created_at
}

TransferProposal {
  id, proposer, recipient, amount, memo, approvals,
  status, created_at, executed_at
}
```

Key rules:

- `token` is set once at initialisation and has no setter.
- Initialisation rejects a token with decimals other than 7.
- The stored symbol is informational; identity is the stored contract address.
- Only current approvers can propose, approve, execute, or cancel (admin may
  also cancel).
- An approver can approve a proposal only once.
- `execute` requires `approvals >= threshold`, sufficient token balance, and a
  pending proposal. It performs `token.transfer(treasury, recipient, amount)`.
- `set_policy` and `transfer_admin` require the admin.
- Pending proposals are not retroactively cancelled when the policy changes;
  the threshold and approvals recorded at execution time are checked against
  the current policy. Operators should rotate policies deliberately.

### Financing

`kopagrid-financing` stores:

```text
FinancingConfig {
  admin, cooperative_id, treasury, approvers, threshold, created_at
}

FinancingRequest {
  id, borrower, amount, purpose, term_days, approvals,
  status, created_at, disbursed_at, treasury_ref
}
```

State machine:

```text
                 threshold reached
Pending ─────────────────────────────▶ Approved ──mark_disbursed──▶ Disbursed
   │
   ├── one approver rejects ──────────▶ Rejected
   └── borrower cancels ───────────────▶ Cancelled
```

Key rules:

- The borrower authorises creation.
- Only approvers can approve or reject.
- A request becomes `Approved` automatically when the threshold is reached.
- A single approver may reject a pending request.
- Only the borrower may cancel, and only while pending.
- `mark_disbursed` is admin-only in v0.1.0 and requires `Approved`.
- Approved requests cannot be edited, rejected, or cancelled.

`treasury` is recorded at initialisation and exposed through
`treasury_contract()`. The next milestone will add a treasury entry point that
creates a financing disbursement proposal and a restricted callback that records
the treasury reference. Until then, no funds move through this contract.

## Authorisation model

The contracts use Soroban's native `Address::require_auth()`:

- Admin actions require the admin address.
- Proposals require the proposer/approver address.
- Borrower actions require the borrower address.
- Treasury transfers use the treasury contract's own address as the token
  sender, which is authorised as part of the contract invocation.

There are no off-chain signatures consumed by the contracts. Every state
transition is a Soroban invocation with the required auth entries.

## Token validation

The treasury's security model has three parts:

1. **Address allowlist.** `TreasuryConfig.token` is immutable and every transfer
   uses it. There is no "find a token by symbol" logic.
2. **Interface validation.** Initialisation calls SEP-41 `decimals()` and
   `symbol()`. The former is checked to equal 7; the latter is recorded for
   display only.
3. **Balance accounting.** The contract uses the token's own `balance()` for
   reads. It does not cache or hardcode a balance.

This means a lookalike token named USDC is rejected unless its contract address
is the one configured. It also means the admin must verify the USDC contract
address before initialisation. Deploy scripts intentionally require an explicit
`USDC_ISSUER` or `TREASURY_TOKEN_ADDRESS`.

## Backend and database

The Axum API is a coordination and mirror layer:

- Create and read cooperative records and their contract IDs.
- Mirror members, financing requests, and treasury proposals using their
  on-chain numeric IDs.
- Enforce shape validation and relational constraints.
- Provide a place for a future indexer to reconcile chain state.

The API cannot sign Soroban transactions, approve proposals, or alter contract
state. A compromised backend can serve incorrect off-chain data, but cannot
move treasury funds.

Reconciliation keys:

- `members (cooperative_id, stellar_address)`
- `financing_requests (cooperative_id, on_chain_request_id)`
- `treasury_proposals (cooperative_id, on_chain_proposal_id)`

Contract IDs are stored as Stellar StrKey strings and validated by shape.
Checksum validation is left to the Stellar SDK in the future indexer.

## Trust boundaries and threats

| Threat | Mitigation |
| --- | --- |
| Fake USDC token | Immutable approved contract address; 7-decimal interface check |
| One approver moves funds | Threshold enforced on-chain; no auto-approval |
| Duplicate approval | Approvals list rejects repeats |
| Backend compromise | Backend has no signing keys and no contract authority |
| Malicious proposer | Only current approvers may propose; admin can cancel |
| Policy capture | Admin can rotate policy; admin key should itself be a multisig |
| Lost admin key | Contracts are not upgradeable; recovery requires a new deployment |
| Reentrancy via token | Only the configured token is called; state is written before transfer; Soroban rolls back failures |

Operational guidance:

- Use a multisig or hardware-backed account for the admin.
- Use three independently controlled approver keys.
- Verify the USDC contract address out-of-band.
- Monitor `ProposalCreated`, `ProposalApproved`, `ProposalExecuted`,
  `RequestCreated`, `RequestApproved`, and `RequestDisbursed` events.

## Storage and lifecycle

- Configuration and counters live in instance storage.
- Members, proposals, and requests live in persistent storage with a 30-day
  TTL bump on write.
- Contracts are immutable in v0.1.0. A future upgrade path will deploy a new
  contract set and migrate off-chain references, with an explicit migration
  window.
- An archived persistent entry can be restored through Stellar tooling; this is
  an operational concern for low-activity cooperatives.
