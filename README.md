# NavLine

NavLine lets a shop lock a fund token worth about one dollar and draw cash against it today, instead of waiting to sell the token tomorrow. The token stays locked until the cash is repaid.

A draw is allowed only when two prices agree: the fund value published for this demo, and Reflector’s live USDC price on Stellar testnet. If someone publishes a fake value, the draw is refused and that refusal can be written on chain.

This is a hackathon demo on testnet. It is not a real fund, not real USDC, and not a lending market. There is no liquidation and no interest.

## Docs

- [Whitepaper](docs/whitepaper.md)
- [Architecture](docs/architecture.md)
- [Desk notes](docs/desk.md)

The live desk renders the same files at https://navline.vercel.app/#paper

## Who it is for

The treasurer of a shop that already holds a fund token worth about one dollar, and a bookkeeper who is allowed to draw a limited amount and is not handed the keys. The bookkeeper cannot change the fund value and cannot unlock the tokens.

The lender lets cash out only when the published fund value and the live dollar price agree, and only up to half the locked value.

A real user would already hold that fund token and need dollars today. This desk uses stand-in tBILL and dUSD, so no shop can use it with real money yet.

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

The judge walkthrough is on that desk, and at https://navline.vercel.app/proof.mp4

## For judges

Open https://navline.vercel.app. The page reads the live testnet position. The demo buttons sign with shared testnet keys. Anyone with the link can use those buttons.

1. Confirm the shop page shows locked tBILL, dollars drawn, and whether the two prices agree.
2. On Prices, press **Prove a bad price is refused**. The desk publishes a fund value of 100, writes the rejection on chain, and the next draw fails. It then restores 1.00 and writes an accepted check, so the desk stays usable.
3. On Keys, press **Bookkeeper tries past the cap** and **Bookkeeper tries to unlock**. Both must fail. The past-the-cap draw fails even when today’s 200 is still unused. If the cap is already used, **Bookkeeper draws 200** must also fail until the next UTC day.
4. Check a contract id or a transaction hash below on `https://stellar.expert/explorer/testnet`.

If the published fund value is a normal demo value near 1.00 and older than 2 days, the public desk republishes 1.00. A published value of 100 is left in place, because that is the refusal test.

The public line returns to 8,000 tBILL locked and 100 dUSD drawn. Repay, unlock, and an extra draw are put back on the next read, and a used bookkeeper cap is cleared. The bad-price proof is left alone while the published value is 100.

On the local page:

- Lock 2,000 tBILL, draw 100 dUSD, repay, unlock.
- Name the bookkeeper, let them draw 200, then press **Bookkeeper tries past the cap** and **Bookkeeper tries to unlock**. Both of those must fail.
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
| Publish fund value 100 | `2af724a8c1b06e40871c0e4404a2858cfcf0bbd8c25ee41884e76b9e83d92136` |
| Price check rejected | `d59763d3ca7f9394b458cd44563b16be9a52dce13c55d33dff8096518a9b27f8` |
| Restore fund value 1.00 | `07dd18793036480d83beb92efe18da84df4916a1ba44c1a3531b83cf86be3c17` |
| Price check accepted | `85105367a208119276d72a5bcd92f2ad5919839f6af954b2a69be0c7ea71ed63` |

The refused draw did not leave a successful transaction hash. Debt stayed 100.

Recorded 22 December 2026 on the public desk. The same proof, after the line was set to put itself back.

| Step | Hash |
| --- | --- |
| Publish fund value 100 | `c0e3c62944b0bc871367c831df9c29ef4bcfe0efbf39034bbb0067e436b88887` |
| Price check rejected | `9cbae3c9ab5bf322234764fba87eecf96455e8ca37e2f4208bd5dde01e743eb5` |
| Restore fund value 1.00 | `9795c5abf9b59a28e6433e6459f39c7d064e2e45d2304f5cf699b76acf99390e` |
| Price check accepted | `b9107b1f0c97b7ee96fda9a8f16ef7c85a952834dc670cf9364cd2a8bc040ffe` |

The past-the-cap bookkeeper draw was refused in the same session. Debt stayed 100.

Recorded again the same day, with the browser filling the frame.

| Step | Hash |
| --- | --- |
| Publish fund value 100 | `cf1dd6c82458a77d6490f3206e111a9047aed201dc8116b7c9179cacd91e2658` |
| Price check rejected | `b8064d983e82f643215e1a6fb829abbfb202933404df203897d3f30ec04789a0` |
| Restore fund value 1.00 | `48c093712f186a1f60c46bd321b661ac38671c63fec44943240befbe931706ac` |
| Price check accepted | `80cfff17b199777c800d18037ca2d5006e5a53b0b0ff6eb3fa5a96528127bf7c` |

Recorded 26 December 2026 on the public desk. The published value was set to 100, the rejection was written, the next draw was refused with contract error 2, then the value was restored to 1.00. The bookkeeper’s past-the-cap draw was refused with contract error 9. The bookkeeper’s unlock failed. Debt stayed 100. The line then read 8,000 tBILL locked, 100 dUSD drawn, and the two prices agreed.

| Step | Hash |
| --- | --- |
| Publish fund value 100 | `3b34b33c10444b7af58f7ca379a4811ea7d429b23f9004ae39fbe434138510c8` |
| Price check rejected | `d3d8bcb9728c510562608e01d60c0e2b8c7bba3d2d2b4067bea9ded6eee90941` |
| Restore fund value 1.00 | `4165565211699a87e2b8bb590e3aab7c72cb55511ef9933187096bd33f4d19f6` |
| Price check accepted | `93f276533b95f9076aeef3be8838dff456b56f0fcaea72bb19f80532c8a4bb55` |

The refused draw did not leave a successful transaction hash. The failed bookkeeper unlock is `7f5504ae79c0c7ee5e1f23ebf52ac26f665cb25e0bad266c7a8770e92774f8a6`.

Explorer: `https://stellar.expert/explorer/testnet/tx/<hash>`
