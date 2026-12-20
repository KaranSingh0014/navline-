#!/usr/bin/env bash
# Deploy NavLine to Stellar testnet and write deployments/testnet.json.
# Requires: stellar CLI, a funded identity named by ADMIN_KEY (default navline-admin).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

NETWORK="${NETWORK:-testnet}"
ADMIN_KEY="${ADMIN_KEY:-navline-admin}"
ORACLE="${ORACLE:-CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63}"

if ! stellar keys address "$ADMIN_KEY" >/dev/null 2>&1; then
  echo "Creating and funding $ADMIN_KEY on $NETWORK"
  stellar keys generate "$ADMIN_KEY" --network "$NETWORK" --fund
fi

ADMIN="$(stellar keys address "$ADMIN_KEY")"
echo "Admin $ADMIN"

stellar contract build

WASM="$ROOT/target/wasm32v1-none/release"

deploy() {
  local wasm="$1"
  shift
  stellar contract deploy \
    --wasm "$wasm" \
    --source "$ADMIN_KEY" \
    --network "$NETWORK" \
    -- "$@"
}

TBILL="$(deploy "$WASM/demo_token.wasm" --admin "$ADMIN" --decimal 7 --name "Demo T-Bill" --symbol tBILL)"
DUSD="$(deploy "$WASM/demo_token.wasm" --admin "$ADMIN" --decimal 7 --name "Demo Dollar" --symbol dUSD)"
NAV="$(deploy "$WASM/nav_feed.wasm" --admin "$ADMIN")"
LINE="$(deploy "$WASM/navline.wasm" \
  --admin "$ADMIN" \
  --collateral "$TBILL" \
  --debt_token "$DUSD" \
  --nav "$NAV" \
  --oracle "$ORACLE" \
  --oracle_asset USDC \
  --ltv_bps 5000 \
  --max_dev_bps 200 \
  --oracle_max_age 1800 \
  --nav_max_age 604800)"

echo "Publishing NAV 1.0000000"
stellar contract invoke --id "$NAV" --source "$ADMIN_KEY" --network "$NETWORK" -- set_nav --price 10000000 >/dev/null

mkdir -p "$ROOT/deployments"
cat > "$ROOT/deployments/testnet.json" <<EOF
{
  "network": "testnet",
  "rpc": "https://soroban-testnet.stellar.org",
  "passphrase": "Test SDF Network ; September 2015",
  "admin": "$ADMIN",
  "tbill": "$TBILL",
  "dusd": "$DUSD",
  "nav": "$NAV",
  "navline": "$LINE",
  "oracle": "$ORACLE",
  "oracleAsset": "USDC",
  "oracleName": "Reflector external CEX/DEX, testnet",
  "ltvBps": 5000,
  "maxDevBps": 200
}
EOF

echo "Wrote deployments/testnet.json"
cat "$ROOT/deployments/testnet.json"
