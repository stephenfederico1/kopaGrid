# Testnet deployment

This guide deploys one cooperative's contract set to **Stellar Testnet**. The
same steps work on a local Quickstart network by changing `NETWORK`.

> This software is unaudited. Testnet only. Never use real USDC or production
> keys.

## 1. Prerequisites

- Rust 1.93.0 via rustup (the repository's `rust-toolchain.toml` pins it).
- Stellar CLI **30.0.1 or newer**, installed from the official prebuilt release:

  ```bash
  curl -sSfL \
    https://github.com/stellar/stellar-cli/releases/download/v30.0.1/stellar-cli-30.0.1-x86_64-unknown-linux-gnu.tar.gz \
    | tar -xz
  sudo install -m 0755 stellar /usr/local/bin/stellar
  stellar --version
  ```

- The `wasm32v1-none` target. Rustup installs it automatically from
  `rust-toolchain.toml`; to add it manually:

  ```bash
  rustup target add wasm32v1-none
  ```

## 2. Create and fund keys

Create an admin identity and three approver identities. Keep them separate.

```bash
stellar keys generate kopagrid-testnet --network testnet --fund
stellar keys address kopagrid-testnet

for name in approver1 approver2 approver3; do
  stellar keys generate "$name" --network testnet --fund
  stellar keys address "$name"
done
```

The admin identity must be the account used as `SOURCE` during deployment,
because initialisation and member enrolment require admin authorisation.

## 3. Resolve the approved USDC token contract

Do **not** trust a token because its symbol is `USDC`. Obtain the official
Testnet USDC issuer from Circle/Stellar documentation, then derive the Stellar
Asset Contract (SAC) address:

```bash
export USDC_ISSUER=G...   # official Testnet USDC issuer, verified out-of-band
stellar contract id asset --asset "USDC:${USDC_ISSUER}" --network testnet
```

If the SAC has not been deployed yet:

```bash
stellar contract asset deploy \
  --asset "USDC:${USDC_ISSUER}" \
  --source kopagrid-testnet \
  --network testnet
```

Alternatively, provide a known contract address directly:

```bash
export TREASURY_TOKEN_ADDRESS=C...
```

## 4. Deploy

```bash
export SOURCE=kopagrid-testnet
export COOP_SYMBOL=nairobi_market
export APPROVER_1=G...
export APPROVER_2=G...
export APPROVER_3=G...
export THRESHOLD=2

./scripts/deploy-testnet.sh
```

The script:

1. Runs `stellar contract build`.
2. Deploys membership, treasury, and financing.
3. Initialises membership with the admin.
4. Adds the three approvers as cooperative members.
5. Initialises the treasury with the verified token address and 2-of-3 policy.
6. Initialises financing with the treasury address and the same policy.
7. Writes non-secret IDs to `deploy/out/${NETWORK}.env` (for example
   `deploy/out/testnet.env`).

Load them later with:

```bash
source deploy/out/testnet.env
```

## 5. Verify the deployment

Read the treasury configuration:

```bash
stellar contract invoke \
  --id "$TREASURY_CONTRACT_ID" \
  --source "$SOURCE" \
  --network testnet \
  --send no \
  -- config
```

Check that:

- `token` equals the USDC contract address you verified.
- `token_decimals` is `7`.
- `threshold` is `2`.
- `approvers` contains exactly your three approver addresses.

Read membership:

```bash
stellar contract invoke \
  --id "$MEMBERSHIP_CONTRACT_ID" \
  --source "$SOURCE" \
  --network testnet \
  --send no \
  -- member_count
```

## 6. Fund the treasury

Send Testnet USDC to the treasury contract address
(`$TREASURY_CONTRACT_ID`). The treasury reads its balance from the token
contract; it does not maintain a separate ledger.

```bash
stellar contract invoke \
  --id "$TREASURY_TOKEN_ADDRESS" \
  --source "$SOURCE" \
  --network testnet \
  --send yes \
  -- transfer \
  --from "$ADMIN_ADDRESS" \
  --to "$TREASURY_CONTRACT_ID" \
  --amount 100000000
```

`100000000` base units is 10 USDC at 7 decimals.

The treasury contract address is a Stellar account-like address, but it can
hold the token without a trustline because the treasury contract calls the
token contract directly. Any **classic account** that should *receive* USDC
(for example the recipient in the next section) must first establish a
trustline to the asset:

```bash
stellar tx new change-trust \
  --source <recipient-key> \
  --line "USDC:${USDC_ISSUER}" \
  --network testnet
```

Check the treasury balance:

```bash
stellar contract invoke \
  --id "$TREASURY_CONTRACT_ID" \
  --source "$SOURCE" \
  --network testnet \
  --send no \
  -- balance
```

## 7. Exercise a 2-of-3 treasury transfer

Load the deployment variables first so `$TREASURY_CONTRACT_ID`, `$APPROVER_1`,
and `$APPROVER_2` are set:

```bash
source deploy/out/testnet.env
```

Propose a transfer as approver 1:

```bash
stellar contract invoke \
  --id "$TREASURY_CONTRACT_ID" \
  --source approver1 \
  --network testnet \
  --send yes \
  -- propose_transfer \
  --proposer "$APPROVER_1" \
  --recipient "$RECIPIENT_ADDRESS" \
  --amount 10000000 \
  --memo grant
```

The return value is the proposal ID, usually `1` on a fresh deployment.

Approve with approvers 1 and 2:

```bash
stellar contract invoke --id "$TREASURY_CONTRACT_ID" --source approver1 \
  --network testnet --send yes -- approve \
  --approver "$APPROVER_1" --proposal_id 1

stellar contract invoke --id "$TREASURY_CONTRACT_ID" --source approver2 \
  --network testnet --send yes -- approve \
  --approver "$APPROVER_2" --proposal_id 1
```

Execute:

```bash
stellar contract invoke --id "$TREASURY_CONTRACT_ID" --source approver2 \
  --network testnet --send yes -- execute \
  --caller "$APPROVER_2" --proposal_id 1
```

Verify the recipient's token balance and the treasury balance. The proposal
should now be `Executed`.

Try executing with only one approval on a fresh proposal to confirm the
on-chain threshold is enforced.

## 8. Exercise a financing request

Create a request as the borrower:

```bash
stellar contract invoke \
  --id "$FINANCING_CONTRACT_ID" \
  --source "$BORROWER_KEY" \
  --network testnet \
  --send yes \
  -- create_request \
  --borrower "$BORROWER_ADDRESS" \
  --amount 25000000 \
  --purpose seed_stock \
  --term_days 180
```

Approve with two approvers:

```bash
stellar contract invoke --id "$FINANCING_CONTRACT_ID" --source approver1 \
  --network testnet --send yes -- approve \
  --approver "$APPROVER_1" --request_id 1

stellar contract invoke --id "$FINANCING_CONTRACT_ID" --source approver2 \
  --network testnet --send yes -- approve \
  --approver "$APPROVER_2" --request_id 1
```

The request becomes `Approved`. Treasury disbursement is **not** implemented in
v0.1.0; the admin can record the next-step reference:

```bash
stellar contract invoke --id "$FINANCING_CONTRACT_ID" --source "$SOURCE" \
  --network testnet --send yes -- mark_disbursed \
  --admin "$ADMIN_ADDRESS" --request_id 1 --treasury_ref tx_123
```

## 9. Troubleshooting

| Symptom | Cause / fix |
| --- | --- |
| `use a rust version other than ... 1.91.0` | Build with Rust 1.93.0 (`rustup show`). |
| `soroban-sdk requires stellar-cli ...` | Build through `stellar contract build`, not `cargo build --target wasm32v1-none`. |
| `InvalidTokenDecimals` | The configured token is not a 7-decimal SEP-41 token. |
| `ThresholdNotReached` | Collect the required number of distinct approvals first. |
| `InsufficientBalance` | Fund the treasury contract with the approved token. |
| `NotApprover` | The signing account is not in the current on-chain approver list. |
| `HostError: Error(Contract, #13)` when executing | The recipient account has no trustline for the token asset. Create one with `stellar tx new change-trust --source <recipient-key> --line "USDC:<issuer>"`. USDC SAC transfers to classic accounts require it. |
| `a value is required for '--caller ...'` | The shell variable is empty; run `source deploy/out/testnet.env` first. |
| Auth failure during deploy | `--source` must control `ADMIN_ADDRESS` for initialisation and member enrolment. |
| Contract not found | Check `deploy/out/testnet.env` and the network passphrase. |

## 10. Cleanup

Testnet contracts and keys can remain, but do not reuse these keys for Mainnet.
To redeploy a fresh cooperative, rerun the script with a new `COOP_SYMBOL` and
new contract instances.
