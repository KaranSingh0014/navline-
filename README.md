# NavLine

NavLine lets a shop lock a fund token worth about one dollar and draw cash against it today, instead of waiting to sell the token tomorrow. The token stays locked until the cash is repaid.

A draw is allowed only when two prices agree: the fund value published for this demo, and Reflector’s live USDC price on Stellar testnet. If someone publishes a fake value, the draw is refused and that refusal can be written on chain.

This is a hackathon demo on testnet. It is not a real fund, not real USDC, and not a lending market. There is no liquidation and no interest.

## Who it is for

The treasurer of a small shop, and a bookkeeper who is allowed to draw a limited amount and is not handed the keys. The bookkeeper cannot change the fund value and cannot unlock the tokens.

## What is mocked

- `tBILL` is a demo token standing in for a fund such as a T-bill or overnight fund. It has no allowlist, no clawback, and no next-day redemption.
- `dUSD` is a demo dollar standing in for USDC.
- The published fund value is set by the demo admin. It is not a fund administrator’s live NAV.
- The live check is real: Reflector testnet USDC/USD, contract `CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63`.
- The bookkeeper is a stored role with a daily cap. It is not smart-account delegation.

## How to run

You need Rust with the `wasm32v1-none` target, Stellar CLI 30, and Node 22.

```bash
./scripts/demo.sh
cd web && npm install && npm start
```

`scripts/demo.sh` deploys if needed, funds the demo accounts, locks tokens, draws, lets the bookkeeper draw up to the cap, publishes a fund value of 100, records the rejection, restores the value, repays, and unlocks. It prints the transaction hashes.

Then open http://127.0.0.1:4173

The public desk is https://navline.vercel.app

## For judges

Open https://navline.vercel.app. The page reads the live testnet position. The demo buttons sign with shared testnet keys. Anyone with the link can use those buttons.

1. Confirm the shop page shows locked tBILL, dollars drawn, and whether the two prices agree.
2. On Prices, press **Prove a bad price is refused**. The desk publishes a fund value of 100, writes the rejection on chain, and the next draw fails. It then restores 1.00 and writes an accepted check, so the desk stays usable.
3. On Keys, press **Bookkeeper tries 1 more** and **Bookkeeper tries to unlock**. Both must fail.
4. Check a contract id or a transaction hash below on `https://stellar.expert/explorer/testnet`.

If the published fund value is a normal demo value near 1.00 and older than 2 days, the public desk republishes 1.00. A published value of 100 is left in place, because that is the refusal test.

On the local page:

- Lock 2,000 tBILL, draw 100 dUSD, repay, unlock.
- Name the bookkeeper, let them draw 200, then try one more dollar and try to unlock. Both of those must fail.
- **Republish fund value 1.00** if the published value is older than 7 days.
- **Prove a bad price is refused** publishes 100, writes the rejection, refuses the draw, then restores 1.00.

Connect wallet asks Freighter, now called Varial, for a Stellar Testnet address. Until a wallet is connected, the page signs with local Stellar CLI keys named `navline-admin`, `navline-treasurer`, `navline-lender`, and `navline-bookkeeper`. Those keys are testnet only and are not stored in this repo.

Contract tests:

```bash
cargo test --workspace
```

## Testnet deployment

Recorded 20 December 2026.

| What | Id |
| --- | --- |
| NavLine | `CCM4L5MCMSCJ5MM4YGQ4P4BMKNB2W5CL3J4FB6UR6VBVMDALS26EB26N` |
| Demo fund token tBILL | `CDJDDTVKVCD7JWR5CXS4LOIHXBFBXDXKTD7DGZYETUTMKETSIPGSIUSZ` |
| Demo dollar dUSD | `CB6B2HVV4M4QXTGRCHWFW7KACAJCCCWE2XRUL5DCITVTMKCVDP62Y2KE` |
| Published fund value | `CC43MEQRW5MNFP67PED3YLMHOWHNXVCQ6IF42JEDIRI5MDAZXLGBN4UV` |
| Reflector USDC oracle | `CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63` |

## Transaction hashes from the recorded demo

| Step | Hash |
| --- | --- |
| Republish fund value 1.00 | `529e5d181fa56f541f3dfacab0aa6467a7b93898fef7728f6131f0ffb70170a1` |
| Lender funds the facility | `c81b6fad0b98925ec277c80223788e89e2231f61a686d16954fc686cfc626164` |
| Treasurer locks 2,000 tBILL | `a47365d9da167b343c669372b43889a32e9fc4c0107a6f966cf31924e9fed082` |
| Price check accepted | `771bbda27e29897f836aa5536285739299c5ca9be187f31dea91fffe1c3b3c55` |
| Treasurer draws 100 dUSD | `473d25c661cacf9100957bf8edcb6af56f15e2e7e7582d69b370ae30764b05de` |
| Owner names the bookkeeper | `31bac4949b6199bd988ff1e8b67d4fb0206538439fafd1cf04f05d62d86d5cc6` |
| Bookkeeper draws 200 | `cc09f7dcdd28db7a6f868857af944b359bdc26eb45a76df6b20b513b1182e466` |
| Publish fund value 100 | `db360a83d5008d109727839bb40f72e120620f1ce0fc0846c7ac9dc7677e4db5` |
| Price check rejected | `df04645e5afc63b233ecc677ce79d8efcc0b714a4e099622390856a27124fd5d` |
| Restore fund value 1.00 | `f365dfa882b47aab083e28e8c69c65610d7e4b72ebb1c0f23f3942cada7642f7` |
| Repay | `619881165c359e4c335bb66c39bd6de0de17656aecde332f8297a63c348818eb` |
| Unlock | `e8e7ed53842c7cb296fec35992e22a01080a1a71a5d50d043bae260c0dc36b12` |

The bookkeeper’s extra draw, the bookkeeper’s unlock, and the draw after the bad price were refused by the contract. A refused call does not leave a successful transaction hash.

## Latest judge proof

Recorded 21 December 2026. The published value was set to 100, the rejection was written, the next draw was refused, then the value was restored to 1.00.

| Step | Hash |
| --- | --- |
| Publish fund value 100 | `e1d16106c078a9049ba9134c6005c802a7724832d3d22a55fafe00a5be21a04c` |
| Price check rejected | `afc3581e219021735fce950f213fc743359e8ab48cf7358d7ed3d3ccebec861a` |
| Restore fund value 1.00 | `5cc9567f89714751dff5f0fbaad4bd3e06b99ba48b8da6a80a058cdc68f1395e` |
| Price check accepted | `6e43d646c45d1ae3a9e5edf5d636cbc1b0162185126a8e44070c73dd3bb1f039` |

The refused draw did not leave a successful transaction hash. Debt stayed 100.

Explorer: `https://stellar.expert/explorer/testnet/tx/<hash>`
