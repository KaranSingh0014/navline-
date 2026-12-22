# Architecture

NavLine is four pieces on Stellar testnet, plus a Node desk that signs the demo transactions. The mock oracle is compiled for unit tests only. It is not deployed.

## Contracts

| Contract | Role |
| --- | --- |
| `contracts/navline` | Lock, draw, repay, unlock, price gate, bookkeeper cap. |
| `contracts/nav-feed` | Admin-published fund value. `1.0000000` is stored as `10_000_000`. |
| `contracts/demo-token` | SEP-41 stand-in used twice, once as tBILL and once as dUSD. The admin can mint. |
| `contracts/mock-oracle` | SEP-40 oracle used by `cargo test`. The deployed line reads Reflector instead. |

The deployed line was constructed with loan-to-value `5000`, max deviation `200`, oracle max age `1800` seconds, and published-value max age `604800` seconds. See `scripts/deploy.sh`.

Reflector is called as `lastprice(Asset::Other(Symbol("USDC")))` and `decimals()`. A 14-decimal price is divided by `10^7` inside `scale_to_7`.

## Call path for a draw

`draw` and `draw_for` both go through `require_price`.

1. Read `last_nav` from the fund-value contract.
2. Read Reflector’s last USDC price and its decimals.
3. Reject a non-positive price, a timestamp more than 60 seconds ahead, or a timestamp older than that feed’s max age.
4. Compute `deviation_bps = abs(published - live) * 10_000 / live`.
5. Panic with `PriceRejected` when the deviation is above 200, or when either feed failed the freshness check.
6. Panic with `InsufficientCollateral` when the new debt would exceed `collateral * published / 10^7 * 5_000 / 10_000`.
7. Panic with `InsufficientLiquidity` when the contract does not hold enough dUSD.
8. Transfer dUSD to the treasurer and store the new debt.

`draw_for` does those steps only after the caller is the stored bookkeeper and the UTC-day total would still be within `daily_cap`. The day key is `ledger.timestamp / 86_400`.

`max_draw` uses the same price check and returns 0 when the check fails. It does not move funds.

## Storage

| Key | Holds |
| --- | --- |
| Instance `Config` | Admin, token ids, oracle, loan-to-value, deviation, max ages. Set in the constructor. |
| Instance `LastCheck` | The last `note_price_check` result, accepted or rejected. |
| Persistent `Position(address)` | Collateral and debt for that treasurer. |
| Persistent `Desk(address)` | Bookkeeper, daily cap, UTC day, and amount drawn that day. |

Instance and persistent entries are bumped for about 30 days of ledgers when a state-changing call runs. `quote` and `max_draw` do not bump storage. They are reads.

## Errors

| Code | Name | When |
| --- | --- | --- |
| 1 | `InvalidAmount` | Amount is zero or negative, or the bookkeeper is the owner. |
| 2 | `PriceRejected` | A price is missing, stale, non-positive, or more than 200 bps from the other. |
| 3 | `InsufficientCollateral` | The draw or the unlock would leave debt above the 50 percent cap. |
| 4 | `InsufficientLiquidity` | The facility does not hold enough dUSD. |
| 5 | `InsufficientDebt` | Repay is larger than the debt. |
| 6 | `MathOverflow` | A checked add or multiply failed. |
| 7 | `BadConfig` | Constructor loan-to-value or deviation is outside 1 to 10,000 basis points, or the two tokens are the same. |
| 8 | `NotBookkeeper` | The caller is not the stored bookkeeper, or the cap is zero. |
| 9 | `DailyCapExceeded` | Today’s bookkeeper draws would pass the cap. |

## Tests and the live oracle

Unit tests register `mock-oracle` at 14 decimals, the same scale Reflector uses, and set the price to `100_000_000_000_000` for one dollar. They do not call Reflector.

The tests in `contracts/navline/src/test.rs` cover a normal lock-draw-repay-unlock, a draw above half the collateral, a published value that fails the gate, a stale oracle, an unlock that would break the cap, a zero-debt unlock with a stale price, a live price near one dollar, the bookkeeper cap and failed unlock, and a stranger calling `draw_for`.

```bash
cargo test --workspace
```

## The desk process

`web/server.mjs` reads `deployments/testnet.json`, simulates `quote`, `last_check`, `get_position`, `max_draw`, `get_desk`, and `liquidity`, and submits transactions with the Stellar SDK.

On each read of the public state it may do two maintenance calls, and only these:

- If the published value is between 0.98 and 1.02 and older than 2 days, it publishes `1.00`.
- If the prices currently agree, and the stored check is missing, rejected, or older than 1 day, it writes a new accepted check.

A published value of 100 is outside that band, so the bad-price test is not overwritten until the restore step publishes 1.00 again.
