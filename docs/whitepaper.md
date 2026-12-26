# NavLine

A shop locks a fund token worth about one dollar and draws cash against it today. The token stays locked until the cash is repaid. A draw is allowed only when two prices agree.

This paper describes the Stellar testnet demo built for Stellar Hacks: Full Orbit. It is not a real fund, not real USDC, and not a lending market. There is no interest and no liquidation.

Live desk: [navline.vercel.app](https://navline.vercel.app)

Repository: [github.com/KaranSingh0014/navline-](https://github.com/KaranSingh0014/navline-)

## The problem

A small shop can hold a token that tracks a short fund, such as a Treasury bill or an overnight fund. Selling that token, or waiting for the fund to redeem it, can take until the next window. The shop still has to pay someone today.

A lender will not hand over cash on a number the shop typed in. The lender needs a published fund value, a live dollar price, and a rule that stops the draw when those two disagree. The shop, in turn, should not have to give the person at the counter the key that unlocks the tokens.

## Who it is for

The treasurer locks the fund token and draws dollars. A named bookkeeper may draw up to a daily cap and cannot unlock the tokens. The lender lets cash out only when the two prices agree, and only up to half the locked value.

A real user would already hold that fund token and need dollars today. This demo uses stand-in tBILL and dUSD, so no shop can use it with real money yet.

## What the demo does

NavLine is one facility on Stellar testnet.

1. A lender seeds the facility with demo dollars.
2. The treasurer locks demo fund tokens.
3. The treasurer, or a named bookkeeper, draws demo dollars up to half the locked value.
4. The draw is refused if the published fund value and Reflector’s live USDC price disagree by more than 2 percent, or if either price is too old.
5. Repaying the dollars unlocks the tokens. The bookkeeper cannot unlock them.

The two stand-in tokens are `tBILL` and `dUSD`. Both have 7 decimal places. `tBILL` stands in for the fund token. `dUSD` stands in for the dollar the shop receives. Neither token is a regulated fund share or a stablecoin.

## The price gate

Every draw reads two prices and compares them on chain.

The published fund value comes from a small contract the demo admin can update. One token at par is stored as `10_000_000`, which is `1.0000000`. This admin is a stand-in for a fund administrator. The number is not a live net asset value from a fund.

The live dollar price is Reflector’s testnet oracle for USDC, read as SEP-40 `Asset::Other("USDC")`. Reflector publishes that price with 14 decimal places. NavLine scales it to 7 decimal places before the comparison. The oracle contract is `CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63`.

A price is fresh when its timestamp is not more than 60 seconds in the future, and not older than its limit. The live oracle must be newer than 30 minutes. The published fund value must be newer than 7 days.

The deviation, in basis points, is the absolute gap divided by the live price:

`deviation_bps = abs(published - live) * 10_000 / live`

The draw is accepted only when both prices are fresh and positive and `deviation_bps` is at most 200. Two hundred basis points is 2 percent. The loan-to-value cap is 5,000 basis points, which is 50 percent. With a published value of 1.00, the most that can be drawn is half the locked token amount.

If the check fails, `draw` and `draw_for` panic with `PriceRejected` (error 2). No dollars move. `note_price_check` can still write that failed check into contract storage, so the refusal is visible on the ledger. Anyone can call it. It does not move funds.

Repay does not read the prices. Unlocking while debt remains does. Unlocking after the debt is zero does not, so a stale price cannot trap tokens that no longer secure a draw.

## A worked position

The public desk, as recorded for judging, has locked 8,000 tBILL and drawn 100 dUSD. At a published value of 1.00 the collateral is worth 8,000 dUSD, the 50 percent cap is 4,000 dUSD, and 3,900 dUSD of room remains, subject to the dollars the lender has supplied.

Publishing a fund value of 100 while Reflector is still near 1.00 makes the deviation far larger than 200 basis points. The next draw is refused. The desk then publishes 1.00 again and writes an accepted check, so the same position stays usable for the next judge.

## The bookkeeper

The treasurer names one bookkeeper and a daily cap. On the public desk the cap is 200 dUSD. The bookkeeper calls `draw_for`. The dollars are paid to the treasurer, not to the bookkeeper. The cap is counted in UTC days from the ledger timestamp. A new day starts the count again. Naming the bookkeeper again also resets the count.

A draw that would pass the cap panics with `DailyCapExceeded` (error 9). The public desk’s “tries past the cap” button asks for one dollar more than the amount still left today, so the refusal holds both on a fresh day and after the 200 has been used.

`withdraw` requires the treasurer’s signature. The bookkeeper cannot unlock the collateral. A stranger who calls `draw_for` panics with `NotBookkeeper` (error 8).

This is a role stored on the position. It is not a Stellar smart account and it is not a signer delegation.

## What a lender is trusting

The lender is trusting three things, and only these three, in this demo:

- The tokens really are locked in the contract until repay and unlock.
- The draw cannot exceed half the value implied by the published price.
- The contract refuses the draw when that published price and the live Reflector price disagree, or when either price is stale.

The lender is not trusting a guarantee that `tBILL` redeems for a dollar. The demo token has no allowlist, no clawback, and no redemption window.

## What this demo leaves out

These are absent on purpose. They are not hidden in another contract.

- No interest, no utilization curve, and no liquidation.
- No real fund administrator and no proof of reserves.
- No mainnet deployment and no real USDC.
- The public desk signs with shared testnet keys. Anyone with the link can press the buttons. The keys are not in the repository.
- If the published value is a normal demo value near 1.00 and older than 2 days, the public desk republishes 1.00 so a judge does not meet a stale-price refusal. A published value of 100 is left in place, because that is the refusal test.
- The public treasurer line returns to 8,000 tBILL locked and 100 dUSD drawn. A visitor can repay, unlock, or draw, and the next read of the desk puts that position back. The bookkeeper cap is cleared the same way.

## Where to check it

| Piece | Contract |
| --- | --- |
| NavLine | `CCM4L5MCMSCJ5MM4YGQ4P4BMKNB2W5CL3J4FB6UR6VBVMDALS26EB26N` |
| tBILL | `CDJDDTVKVCD7JWR5CXS4LOIHXBFBXDXKTD7DGZYETUTMKETSIPGSIUSZ` |
| dUSD | `CB6B2HVV4M4QXTGRCHWFW7KACAJCCCWE2XRUL5DCITVTMKCVDP62Y2KE` |
| Published fund value | `CC43MEQRW5MNFP67PED3YLMHOWHNXVCQ6IF42JEDIRI5MDAZXLGBN4UV` |
| Reflector USDC, testnet | `CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63` |

Open the desk, then Stellar Expert, in that order.

1. On Prices, press **Prove a bad price is refused**. The next draw fails, then the fund value returns to 1.00.
2. On Keys, press **Bookkeeper tries past the cap**. That draw fails.
3. Press **Bookkeeper tries to unlock**. That fails too.

Contract tests cover the same rules: a draw above half the collateral, a bad published value, a stale oracle, a withdraw that would break the cap, the bookkeeper’s daily cap, and a stranger calling `draw_for`. Run `cargo test --workspace`.
