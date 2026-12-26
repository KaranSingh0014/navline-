# The public desk

https://navline.vercel.app reads the live testnet position and sends the demo transactions. The same page plays the judge walkthrough from https://navline.vercel.app/proof.mp4 The page is `web/index.html`. The signer is `web/server.mjs`, hosted as a Vercel function.

## What a judge should press

1. Shop shows locked tBILL, dollars drawn, and whether the two prices agree.
2. On Prices, press **Prove a bad price is refused**. The desk publishes a fund value of 100, writes the rejection, and the next draw fails. It then publishes 1.00 and writes an accepted check.
3. On Keys, press **Bookkeeper tries past the cap**. The contract rejects it with error 9. Press **Bookkeeper tries to unlock**. That is rejected because `withdraw` requires the treasurer.

**Bookkeeper draws 200** succeeds only while today’s remaining cap is at least 200. After that it fails until the next UTC day. The past-the-cap button does not depend on that. It asks for one dollar more than the amount still left today.

The result bar stays at the bottom of the window.

The public treasurer line is a showcase. A read of `/api/state` puts it back to 8,000 tBILL locked and 100 dUSD drawn, and clears a used bookkeeper cap, once the published fund value is near 1.00 and the two prices agree. A published value of 100 is left alone until the bad-price proof restores it. The page reads state about every 15 seconds, so a repay, an unlock, or an extra draw does not stay.

On 26 December 2026 the public desk ran that path again. Publishing 100 wrote rejection `d3d8bcb9728c510562608e01d60c0e2b8c7bba3d2d2b4067bea9ded6eee90941`. The next draw was refused with contract error 2. Restore wrote `4165565211699a87e2b8bb590e3aab7c72cb55511ef9933187096bd33f4d19f6`, and the accepted check was `93f276533b95f9076aeef3be8838dff456b56f0fcaea72bb19f80532c8a4bb55`. The bookkeeper’s past-the-cap draw was refused with contract error 9. Debt stayed 100.

## Who signs

Until a wallet is connected, the public buttons sign with four testnet keys: admin, treasurer, lender, and bookkeeper. On Vercel those secrets are environment variables. They are not in the git repository. Anyone who can open the link can press the buttons.

Connect wallet asks Freighter, now called Varial, for a Stellar testnet address. A connected wallet can sign the treasurer actions: lock, draw, repay, unlock, name the bookkeeper, and write the price check. The bad-price proof and the bookkeeper buttons stay on the demo keys, because those actions need the admin or the bookkeeper.

Checking an address on Wallet is a read. Nothing is signed.

## Buttons and routes

The page posts to `/api/<action>`. A refused call returns HTTP 409 and the error text. The position is unchanged.

| Button | Route | Signer | Success does |
| --- | --- | --- | --- |
| Lock 2,000 tBILL | `/api/deposit` | Treasurer | Locks 2,000 tBILL. Mints a shortfall of the stand-in token if the treasurer is short. |
| Draw 100 dUSD | `/api/draw` | Treasurer | Draws 100 dUSD if the price gate and the 50 percent cap allow it. |
| Repay the draw | `/api/repay` | Treasurer | Repays the whole debt. |
| Unlock tBILL | `/api/withdraw` | Treasurer | Unlocks the whole collateral position. |
| Prove a bad price is refused | `/api/break-bad`, then `break-check`, `break-draw`, `break-restore` | Admin, then treasurer | Publishes 100, records the rejection, refuses a 10 dUSD draw, restores 1.00, records an accepted check. |
| Republish fund value 1.00 | `/api/republish` | Admin | Publishes 1.00. |
| Write the price check on chain | `/api/record-check` | Treasurer | Calls `note_price_check`. |
| Name the bookkeeper, cap 200 | `/api/name-bookkeeper` | Treasurer | Sets the bookkeeper and a 200 dUSD cap. Resets today’s count. |
| Bookkeeper draws 200 | `/api/bookkeeper-draw` | Bookkeeper | Draws 200 dUSD for the treasurer. |
| Bookkeeper tries past the cap | `/api/bookkeeper-over-cap` | Bookkeeper | Draws one dUSD more than the room left today. This must fail. |
| Bookkeeper tries to unlock | `/api/bookkeeper-unlock` | Bookkeeper | Calls `withdraw` on the treasurer’s tokens. This must fail. |

`GET /api/state` returns the position, both prices, the last stored check, and the bookkeeper cap. It does not take a signature.

## Local desk

```bash
./scripts/demo.sh
cd web && npm install && npm start
```

Open http://127.0.0.1:4173

`scripts/demo.sh` deploys if needed, then runs the same path: seed, lock, draw, bookkeeper cap, bad price, restore, repay, unlock. It prints the transaction hashes. Local signing uses Stellar CLI keys named `navline-admin`, `navline-treasurer`, `navline-lender`, and `navline-bookkeeper`.

The whitepaper and these notes are also served at `/docs/whitepaper.md`, `/docs/architecture.md`, and `/docs/desk.md`.
