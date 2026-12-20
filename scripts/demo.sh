#!/usr/bin/env bash
# One command for a judge: deploy if needed, fund the demo accounts, run the
# treasurer path, break the price, and print every transaction hash.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
NETWORK="${NETWORK:-testnet}"
ADMIN_KEY="${ADMIN_KEY:-navline-admin}"
DEPLOY="$ROOT/deployments/testnet.json"
HASHES="$ROOT/deployments/demo-hashes.txt"
UNIT=10000000

need() {
  command -v "$1" >/dev/null 2>&1 || { echo "Missing $1" >&2; exit 1; }
}
need stellar
need python3

if [[ "${FRESH:-}" == "1" || ! -f "$DEPLOY" ]]; then
  "$ROOT/scripts/deploy.sh"
fi

# The bookkeeper methods exist only on the current contract. Redeploy if this
# checkout is pointed at an older deployment.
LINE_NOW="$(python3 -c "import json; print(json.load(open('$DEPLOY'))['navline'])")"
if ! stellar contract invoke --id "$LINE_NOW" --source "$ADMIN_KEY" --network "$NETWORK" --send=no -- get_desk --owner "$(stellar keys address "$ADMIN_KEY")" >/dev/null 2>&1; then
  echo "Current deployment has no bookkeeper role. Redeploying."
  "$ROOT/scripts/deploy.sh"
fi

json() { python3 -c "import json; print(json.load(open('$DEPLOY'))['$1'])"; }
TBILL="$(json tbill)"
DUSD="$(json dusd)"
NAV="$(json nav)"
LINE="$(json navline)"

ensure_key() {
  local name="$1"
  if ! stellar keys address "$name" >/dev/null 2>&1; then
    stellar keys generate "$name" --network "$NETWORK" --fund
  else
    # Friendbot is idempotent enough for a demo account that already exists.
    stellar keys fund "$name" --network "$NETWORK" >/dev/null 2>&1 || true
  fi
}

ensure_key "$ADMIN_KEY"
ensure_key navline-treasurer
ensure_key navline-lender
ensure_key navline-bookkeeper

TREASURER="$(stellar keys address navline-treasurer)"
LENDER="$(stellar keys address navline-lender)"
BOOKKEEPER="$(stellar keys address navline-bookkeeper)"

: > "$HASHES"
record() {
  local label="$1"
  local output="$2"
  local hash
  hash="$(printf '%s\n' "$output" | sed -n 's#.*explorer/testnet/tx/\([0-9a-f]\{64\}\).*#\1#p' | tail -1)"
  if [[ -z "$hash" ]]; then
    echo "No transaction hash for: $label" >&2
    printf '%s\n' "$output" >&2
    exit 1
  fi
  printf '%s %s\n' "$label" "$hash" | tee -a "$HASHES"
}

invoke() {
  local source="$1"
  local id="$2"
  shift 2
  stellar contract invoke --id "$id" --source "$source" --network "$NETWORK" -- "$@"
}

echo "Publishing a fresh fund value of 1.00"
record "republish-nav" "$(invoke "$ADMIN_KEY" "$NAV" set_nav --price "$UNIT" 2>&1)"

echo "Minting demo tokens"
invoke "$ADMIN_KEY" "$TBILL" mint --to "$TREASURER" --amount $((2000 * UNIT)) >/dev/null
invoke "$ADMIN_KEY" "$DUSD" mint --to "$LENDER" --amount $((10000 * UNIT)) >/dev/null
invoke "$ADMIN_KEY" "$DUSD" mint --to "$TREASURER" --amount $((2000 * UNIT)) >/dev/null

echo "Lender funds the facility"
record "seed" "$(invoke navline-lender "$LINE" seed --from "$LENDER" --amount $((5000 * UNIT)) 2>&1)"

echo "Treasurer locks 2000 tBILL"
record "deposit" "$(invoke navline-treasurer "$LINE" deposit --user "$TREASURER" --amount $((2000 * UNIT)) 2>&1)"

echo "Recording a passing price check"
record "price-check-pass" "$(invoke navline-treasurer "$LINE" note_price_check 2>&1)"

echo "Treasurer draws 100 dUSD"
record "owner-draw" "$(invoke navline-treasurer "$LINE" draw --user "$TREASURER" --amount $((100 * UNIT)) 2>&1)"

echo "Owner names the bookkeeper with a daily cap of 200"
record "set-bookkeeper" "$(invoke navline-treasurer "$LINE" set_bookkeeper --owner "$TREASURER" --bookkeeper "$BOOKKEEPER" --daily_cap $((200 * UNIT)) 2>&1)"

echo "Bookkeeper draws 200"
record "bookkeeper-draw" "$(invoke navline-bookkeeper "$LINE" draw_for --bookkeeper "$BOOKKEEPER" --owner "$TREASURER" --amount $((200 * UNIT)) 2>&1)"

echo "Bookkeeper tries one more dollar, which must fail"
if invoke navline-bookkeeper "$LINE" draw_for --bookkeeper "$BOOKKEEPER" --owner "$TREASURER" --amount "$UNIT" >/dev/null 2>&1; then
  echo "Bookkeeper draw over the daily cap should have failed" >&2
  exit 1
fi
echo "bookkeeper-over-cap rejected"

echo "Bookkeeper tries to unlock collateral, which must fail"
if invoke navline-bookkeeper "$LINE" withdraw --user "$TREASURER" --amount "$UNIT" >/dev/null 2>&1; then
  echo "Bookkeeper unlock should have failed" >&2
  exit 1
fi
echo "bookkeeper-unlock rejected"

echo "Publishing a bad fund value of 100"
record "break-price" "$(invoke "$ADMIN_KEY" "$NAV" set_nav --price $((100 * UNIT)) 2>&1)"

echo "Recording the rejection on chain"
record "price-check-reject" "$(invoke navline-treasurer "$LINE" note_price_check 2>&1)"

echo "Draw must fail while the published value is 100"
if invoke navline-treasurer "$LINE" draw --user "$TREASURER" --amount $((10 * UNIT)) >/dev/null 2>&1; then
  echo "Draw should have failed after the bad price" >&2
  exit 1
fi
echo "draw-after-bad-price rejected"

echo "Restoring the fund value to 1.00"
record "restore-nav" "$(invoke "$ADMIN_KEY" "$NAV" set_nav --price "$UNIT" 2>&1)"

echo "Repaying the 300 dUSD drawn"
record "repay" "$(invoke navline-treasurer "$LINE" repay --user "$TREASURER" --amount $((300 * UNIT)) 2>&1)"

echo "Unlocking the 2000 tBILL"
record "withdraw" "$(invoke navline-treasurer "$LINE" withdraw --user "$TREASURER" --amount $((2000 * UNIT)) 2>&1)"

echo
echo "Demo finished. Hashes:"
cat "$HASHES"
echo
echo "Start the treasurer screen with: cd web && npm install && npm start"
