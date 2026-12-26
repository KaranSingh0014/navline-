# DoraHacks text

Paste the block below over the current build description. The live button is **Prove a bad price is refused**. The paper is on the desk. The mock oracle is for unit tests only. It is not deployed.

```
NavLine lets a shop lock a demo fund token and draw demo dollars today, instead of waiting to sell the token tomorrow. A draw is refused when the published fund value and Reflector’s live USDC price disagree by more than 2 percent.

Live desk: https://navline.vercel.app
Walkthrough: https://navline.vercel.app/proof.mp4
Whitepaper: https://navline.vercel.app/#paper
Repository: https://github.com/KaranSingh0014/navline-

Who it is for: the treasurer of a shop that already holds a fund token worth about one dollar, and a bookkeeper who may draw a capped amount and cannot unlock the tokens. A real user would already hold that fund token. This desk uses stand-in tBILL and dUSD, so no shop can use it with real money yet.

The treasurer locks tBILL and draws dUSD up to 50 percent of the locked value. The tokens stay locked until the dollars are repaid. A bookkeeper can draw up to 200 dUSD a day and cannot unlock the tokens.

Prove a bad price is refused: the desk publishes a fake fund value, writes the rejection on chain, refuses the next draw, then restores the fund value to 1.00.

On Keys, Bookkeeper tries past the cap and Bookkeeper tries to unlock. Both must fail.

The public line returns to 8,000 tBILL locked and 100 dUSD drawn, so the proof is still there for the next judge.

This is a testnet demo. tBILL and dUSD are stand-ins. It is not a real fund, not real USDC, and not a lending market. There is no interest and no liquidation. The published fund value is set by the demo admin. The live check is Reflector’s testnet USDC price. The mock oracle in the repository is for unit tests only. It is not deployed.

How to check it:
1. Open the live desk and confirm locked tBILL, dollars drawn, and whether the two prices agree.
2. On Prices, press Prove a bad price is refused.
3. On Keys, press Bookkeeper tries past the cap, then Bookkeeper tries to unlock.
4. Open a contract id or a hash below on https://stellar.expert/explorer/testnet

NavLine: CCM4L5MCMSCJ5MM4YGQ4P4BMKNB2W5CL3J4FB6UR6VBVMDALS26EB26N
tBILL: CDJDDTVKVCD7JWR5CXS4LOIHXBFBXDXKTD7DGZYETUTMKETSIPGSIUSZ
dUSD: CB6B2HVV4M4QXTGRCHWFW7KACAJCCCWE2XRUL5DCITVTMKCVDP62Y2KE
Published fund value: CC43MEQRW5MNFP67PED3YLMHOWHNXVCQ6IF42JEDIRI5MDAZXLGBN4UV
Reflector USDC: CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63

Proof recorded 26 December 2026 on the public desk:
Publish fund value 100: 3b34b33c10444b7af58f7ca379a4811ea7d429b23f9004ae39fbe434138510c8
Price check rejected: d3d8bcb9728c510562608e01d60c0e2b8c7bba3d2d2b4067bea9ded6eee90941
Restore fund value 1.00: 4165565211699a87e2b8bb590e3aab7c72cb55511ef9933187096bd33f4d19f6
Price check accepted: 93f276533b95f9076aeef3be8838dff456b56f0fcaea72bb19f80532c8a4bb55
The draw after the bad price was refused with contract error 2. Debt stayed 100. The bookkeeper’s past-the-cap draw was refused with contract error 9. The bookkeeper’s unlock failed.
```
