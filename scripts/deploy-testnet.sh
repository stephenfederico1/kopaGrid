#!/usr/bin/env bash
#
# Deploy one cooperative's contract set to Stellar Testnet.
#
# Required:
#   SOURCE              stellar-cli key name that controls ADMIN_ADDRESS
#   APPROVER_1..3       three distinct Stellar account addresses ("G...")
#   USDC_ISSUER         official testnet USDC issuer, unless
#                       TREASURY_TOKEN_ADDRESS is provided directly
#
# Optional:
#   NETWORK             default: testnet
#   COOP_SYMBOL         default: kopagrid
#   THRESHOLD           default: 2
#   ADMIN_ADDRESS       default: address of SOURCE
#
# The script writes non-secret contract IDs to deploy/out/<network>.env.

set -euo pipefail

cd "$(dirname "$0")/.."

NETWORK="${NETWORK:-testnet}"
SOURCE="${SOURCE:-kopagrid-testnet}"
COOP_SYMBOL="${COOP_SYMBOL:-kopagrid}"
THRESHOLD="${THRESHOLD:-2}"

if ! command -v stellar >/dev/null 2>&1; then
  echo "error: stellar-cli is required (30.0.1 or newer)." >&2
  exit 1
fi

ADMIN_ADDRESS="${ADMIN_ADDRESS:-$(stellar keys address "$SOURCE")}"
: "${APPROVER_1:?Set APPROVER_1 to a G... Stellar account address}"
: "${APPROVER_2:?Set APPROVER_2 to a G... Stellar account address}"
: "${APPROVER_3:?Set APPROVER_3 to a G... Stellar account address}"

if [[ -z "${TREASURY_TOKEN_ADDRESS:-}" ]]; then
  : "${USDC_ISSUER:?Set TREASURY_TOKEN_ADDRESS, or USDC_ISSUER for the official USDC issuer}"
  TREASURY_TOKEN_ADDRESS="$(
    stellar contract id asset \
      --asset "USDC:${USDC_ISSUER}" \
      --network "$NETWORK"
  )"
fi

echo "Building contracts..."
stellar contract build

WASM_DIR="target/wasm32v1-none/release"
MEMBERSHIP_WASM="${WASM_DIR}/kopagrid_membership.wasm"
TREASURY_WASM="${WASM_DIR}/kopagrid_treasury.wasm"
FINANCING_WASM="${WASM_DIR}/kopagrid_financing.wasm"

for wasm in "$MEMBERSHIP_WASM" "$TREASURY_WASM" "$FINANCING_WASM"; do
  [[ -f "$wasm" ]] || { echo "error: missing $wasm" >&2; exit 1; }
done

deploy() {
  local wasm="$1"
  local id
  id="$(
    stellar contract deploy \
      --wasm "$wasm" \
      --source "$SOURCE" \
      --network "$NETWORK"
  )"
  # Keep the last non-empty line in case the CLI emits progress output.
  printf '%s\n' "$id" | awk 'NF { line = $0 } END { print line }'
}

invoke() {
  local contract_id="$1"
  shift
  stellar contract invoke \
    --id "$contract_id" \
    --source "$SOURCE" \
    --network "$NETWORK" \
    --send yes \
    -- "$@"
}

echo "Deploying membership contract..."
MEMBERSHIP_ID="$(deploy "$MEMBERSHIP_WASM")"
echo "Deploying treasury contract..."
TREASURY_ID="$(deploy "$TREASURY_WASM")"
echo "Deploying financing contract..."
FINANCING_ID="$(deploy "$FINANCING_WASM")"

APPROVERS_JSON="$(printf '["%s","%s","%s"]' "$APPROVER_1" "$APPROVER_2" "$APPROVER_3")"

echo "Initialising membership..."
invoke "$MEMBERSHIP_ID" initialize \
  --admin "$ADMIN_ADDRESS" \
  --cooperative_id "$COOP_SYMBOL"

for approver in "$APPROVER_1" "$APPROVER_2" "$APPROVER_3"; do
  invoke "$MEMBERSHIP_ID" add_member \
    --caller "$ADMIN_ADDRESS" \
    --member "$approver" \
    --role Approver
done

echo "Initialising treasury with the approved USDC token contract..."
invoke "$TREASURY_ID" initialize \
  --admin "$ADMIN_ADDRESS" \
  --cooperative_id "$COOP_SYMBOL" \
  --token "$TREASURY_TOKEN_ADDRESS" \
  --approvers "$APPROVERS_JSON" \
  --threshold "$THRESHOLD"

echo "Initialising financing..."
invoke "$FINANCING_ID" initialize \
  --admin "$ADMIN_ADDRESS" \
  --cooperative_id "$COOP_SYMBOL" \
  --treasury "$TREASURY_ID" \
  --approvers "$APPROVERS_JSON" \
  --threshold "$THRESHOLD"

mkdir -p deploy/out
OUTPUT_FILE="deploy/out/${NETWORK}.env"
cat > "$OUTPUT_FILE" <<EOF
NETWORK=${NETWORK}
COOP_SYMBOL=${COOP_SYMBOL}
ADMIN_ADDRESS=${ADMIN_ADDRESS}
MEMBERSHIP_CONTRACT_ID=${MEMBERSHIP_ID}
TREASURY_CONTRACT_ID=${TREASURY_ID}
FINANCING_CONTRACT_ID=${FINANCING_ID}
TREASURY_TOKEN_ADDRESS=${TREASURY_TOKEN_ADDRESS}
APPROVER_1=${APPROVER_1}
APPROVER_2=${APPROVER_2}
APPROVER_3=${APPROVER_3}
APPROVERS=${APPROVERS_JSON}
THRESHOLD=${THRESHOLD}
EOF

echo
echo "Deployment complete. Saved non-secret IDs to ${OUTPUT_FILE}"
echo "  membership: ${MEMBERSHIP_ID}"
echo "  treasury:   ${TREASURY_ID}"
echo "  financing:  ${FINANCING_ID}"
echo "  token:      ${TREASURY_TOKEN_ADDRESS}"
