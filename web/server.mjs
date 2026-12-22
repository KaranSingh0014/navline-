import { createServer } from "node:http";
import { createReadStream, readFileSync, existsSync, statSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  Address,
  Contract,
  Keypair,
  Networks,
  TransactionBuilder,
  nativeToScVal,
  rpc,
  scValToNative,
} from "@stellar/stellar-sdk";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const deployment = JSON.parse(readFileSync(join(root, "deployments/testnet.json"), "utf8"));
const UNIT = 10_000_000n;
const server = new rpc.Server(deployment.rpc);

const ENV_SECRETS = {
  "navline-admin": "NAVLINE_ADMIN_SECRET",
  "navline-treasurer": "NAVLINE_TREASURER_SECRET",
  "navline-bookkeeper": "NAVLINE_BOOKKEEPER_SECRET",
  "navline-lender": "NAVLINE_LENDER_SECRET",
};

function secret(name) {
  const fromEnv = process.env[ENV_SECRETS[name]];
  if (fromEnv && fromEnv.trim()) return fromEnv.trim();
  return execFileSync("stellar", ["keys", "secret", name], { encoding: "utf8" }).trim();
}

function address(name) {
  const fromEnv = process.env[ENV_SECRETS[name]];
  if (fromEnv && fromEnv.trim()) return Keypair.fromSecret(fromEnv.trim()).publicKey();
  return execFileSync("stellar", ["keys", "address", name], { encoding: "utf8" }).trim();
}

function keysReady() {
  try {
    address("navline-admin");
    address("navline-treasurer");
    address("navline-bookkeeper");
    address("navline-lender");
    return true;
  } catch {
    return false;
  }
}

function i128(value) {
  return nativeToScVal(BigInt(value), { type: "i128" });
}

function addr(value) {
  return new Address(value).toScVal();
}

async function simulate(contractId, method, args) {
  const account = await server.getAccount(deployment.admin);
  const tx = new TransactionBuilder(account, {
    fee: "1000000",
    networkPassphrase: Networks.TESTNET,
  })
    .addOperation(new Contract(contractId).call(method, ...args))
    .setTimeout(30)
    .build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) {
    throw new Error(sim.error);
  }
  return scValToNative(sim.result.retval);
}

async function send(sourceName, contractId, method, args) {
  const kp = Keypair.fromSecret(secret(sourceName));
  const account = await server.getAccount(kp.publicKey());
  let tx = new TransactionBuilder(account, {
    fee: "1000000",
    networkPassphrase: Networks.TESTNET,
  })
    .addOperation(new Contract(contractId).call(method, ...args))
    .setTimeout(60)
    .build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) {
    const err = new Error(sim.error);
    err.rejected = true;
    throw err;
  }
  tx = rpc.assembleTransaction(tx, sim).build();
  tx.sign(kp);
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") {
    throw new Error(sent.errorResult?.toString?.() || "submit failed");
  }
  let got = await server.getTransaction(sent.hash);
  for (let i = 0; i < 45 && got.status === "NOT_FOUND"; i++) {
    await new Promise((r) => setTimeout(r, 1000));
    got = await server.getTransaction(sent.hash);
  }
  if (got.status !== "SUCCESS") {
    const err = new Error(`transaction ${sent.hash} ended ${got.status}`);
    err.hash = sent.hash;
    err.rejected = true;
    throw err;
  }
  return sent.hash;
}

function units(value) {
  if (value === null || value === undefined) return null;
  return Number(value) / 1e7;
}

const NAV_MAX_AGE = 604800;
const NAV_REFRESH_AGE = 2 * 86400;
let keepingOpen = null;

function nearPar(price) {
  return price !== null && price >= 0.98 && price <= 1.02;
}

async function keepOpen() {
  if (!keysReady()) return;
  if (keepingOpen) return keepingOpen;
  keepingOpen = (async () => {
    const nav = await simulate(deployment.nav, "last_nav", []);
    const quote = await simulate(deployment.navline, "quote", []);
    const now = quote ? Number(quote.checked_at) : Math.floor(Date.now() / 1000);
    const published = nav ? units(nav.price) : null;
    const age = nav ? now - Number(nav.timestamp) : NAV_MAX_AGE + 1;
    // Refresh only a normal demo value. A published 100 is the break-price test and must stay visible.
    if (nearPar(published) && age > NAV_REFRESH_AGE) {
      await send("navline-admin", deployment.nav, "set_nav", [i128(UNIT)]);
    }
    const freshQuote = await simulate(deployment.navline, "quote", []);
    const last = await simulate(deployment.navline, "last_check", []);
    const lastAge = last ? now - Number(last.checked_at) : NAV_MAX_AGE + 1;
    if (freshQuote?.accepted && (!last || !last.accepted || lastAge > 86400)) {
      await send("navline-treasurer", deployment.navline, "note_price_check", []);
    }
  })().finally(() => {
    keepingOpen = null;
  });
  return keepingOpen;
}

const SHOW_LOCKED = 8000n * UNIT;
const SHOW_DEBT = 100n * UNIT;
let keepingShowcase = null;

async function keepShowcase() {
  // The public line is a showcase. Visitors can repay, unlock, or draw, and the
  // next read puts 8,000 tBILL and 100 dUSD back. A published value of 100 is the
  // bad-price proof, so this waits until the fund value is near 1.00 again.
  if (!keysReady()) return;
  if (keepingShowcase) return keepingShowcase;
  keepingShowcase = (async () => {
    const line = deployment.navline;
    const treasurer = address("navline-treasurer");
    const bookkeeper = address("navline-bookkeeper");
    const nav = await simulate(deployment.nav, "last_nav", []);
    if (!nearPar(nav ? units(nav.price) : null)) return;

    const quote = await simulate(line, "quote", []);
    const pricesOk = Boolean(quote?.accepted);
    let pos = await simulate(line, "get_position", [addr(treasurer)]);
    let collateral = BigInt(pos.collateral);
    let debt = BigInt(pos.debt);

    if (collateral === 0n && debt > 0n) {
      await ensureBalance(deployment.dusd, treasurer, debt);
      await send("navline-treasurer", line, "repay", [addr(treasurer), i128(debt)]);
      debt = 0n;
    }
    if (collateral < SHOW_LOCKED) {
      const need = SHOW_LOCKED - collateral;
      await ensureBalance(deployment.tbill, treasurer, need);
      await send("navline-treasurer", line, "deposit", [addr(treasurer), i128(need)]);
      collateral = SHOW_LOCKED;
    }
    if (debt > SHOW_DEBT) {
      const extra = debt - SHOW_DEBT;
      await ensureBalance(deployment.dusd, treasurer, extra);
      await send("navline-treasurer", line, "repay", [addr(treasurer), i128(extra)]);
      debt = SHOW_DEBT;
    }
    if (pricesOk && debt < SHOW_DEBT) {
      await send("navline-treasurer", line, "draw", [addr(treasurer), i128(SHOW_DEBT - debt)]);
    }
    if (pricesOk && collateral > SHOW_LOCKED) {
      await send("navline-treasurer", line, "withdraw", [addr(treasurer), i128(collateral - SHOW_LOCKED)]);
    }

    const desk = await simulate(line, "get_desk", [addr(treasurer)]);
    const today = quote ? Math.floor(Number(quote.checked_at) / 86400) : null;
    const drawn = desk && today !== null && Number(desk.day) === today ? BigInt(desk.drawn_today) : 0n;
    const capOk = desk && BigInt(desk.daily_cap) === 200n * UNIT && desk.bookkeeper === bookkeeper;
    if (!capOk || drawn > 0n) {
      await send("navline-treasurer", line, "set_bookkeeper", [
        addr(treasurer),
        addr(bookkeeper),
        i128(200n * UNIT),
      ]);
    }
  })().finally(() => {
    keepingShowcase = null;
  });
  return keepingShowcase;
}

async function readState({ healPosition = false } = {}) {
  await keepOpen().catch(() => {});
  if (healPosition) await keepShowcase().catch(() => {});
  const treasurer = keysReady() ? address("navline-treasurer") : null;
  const quote = await simulate(deployment.navline, "quote", []);
  const last = await simulate(deployment.navline, "last_check", []);
  const position = treasurer
    ? await simulate(deployment.navline, "get_position", [addr(treasurer)])
    : { collateral: 0, debt: 0 };
  const maxDraw = treasurer
    ? await simulate(deployment.navline, "max_draw", [addr(treasurer)])
    : 0;
  const desk = treasurer
    ? await simulate(deployment.navline, "get_desk", [addr(treasurer)])
    : null;
  const liquidity = await simulate(deployment.navline, "liquidity", []);
  const nav = await simulate(deployment.nav, "last_nav", []);
  return {
    deployment,
    treasurer,
    bookkeeper: keysReady() ? address("navline-bookkeeper") : null,
    locked: units(position.collateral),
    debt: units(position.debt),
    maxDraw: units(maxDraw),
    liquidity: units(liquidity),
    published: nav ? units(nav.price) : null,
    publishedAt: nav ? Number(nav.timestamp) : null,
    publishedAge: nav && quote ? Math.max(0, Number(quote.checked_at) - Number(nav.timestamp)) : null,
    navMaxAge: NAV_MAX_AGE,
    live: quote ? units(quote.oracle) : null,
    deviationBps: quote ? Number(quote.deviation_bps) : null,
    pricesAgree: Boolean(quote?.accepted),
    checkedAt: quote ? Number(quote.checked_at) : null,
    lastCheck: last
      ? {
          accepted: Boolean(last.accepted),
          published: units(last.nav),
          live: units(last.oracle),
          deviationBps: Number(last.deviation_bps),
          checkedAt: Number(last.checked_at),
        }
      : null,
    desk: desk
      ? {
          bookkeeper: desk.bookkeeper,
          dailyCap: units(desk.daily_cap),
          drawnToday: quote && Number(desk.day) !== Math.floor(Number(quote.checked_at) / 86400)
            ? 0
            : units(desk.drawn_today),
        }
      : null,
  };
}

async function ensureBalance(tokenId, holder, needed) {
  const balance = BigInt(await simulate(tokenId, "balance", [addr(holder)]));
  if (balance >= needed) return;
  await send("navline-admin", tokenId, "mint", [addr(holder), i128(needed - balance)]);
}

async function act(name) {
  const treasurer = address("navline-treasurer");
  const bookkeeper = address("navline-bookkeeper");
  const line = deployment.navline;
  if (name === "deposit") {
    // The lock button spends stand-in tBILL. Mint the shortfall so a judge can lock again.
    await ensureBalance(deployment.tbill, treasurer, 2000n * UNIT);
    return send("navline-treasurer", line, "deposit", [addr(treasurer), i128(2000n * UNIT)]);
  }
  if (name === "draw") {
    return send("navline-treasurer", line, "draw", [addr(treasurer), i128(100n * UNIT)]);
  }
  if (name === "repay") {
    const pos = await simulate(line, "get_position", [addr(treasurer)]);
    if (BigInt(pos.debt) === 0n) throw new Error("Nothing to repay");
    await ensureBalance(deployment.dusd, treasurer, BigInt(pos.debt));
    return send("navline-treasurer", line, "repay", [addr(treasurer), nativeToScVal(BigInt(pos.debt), { type: "i128" })]);
  }
  if (name === "withdraw") {
    const pos = await simulate(line, "get_position", [addr(treasurer)]);
    if (BigInt(pos.collateral) === 0n) throw new Error("Nothing locked");
    return send("navline-treasurer", line, "withdraw", [addr(treasurer), nativeToScVal(BigInt(pos.collateral), { type: "i128" })]);
  }
  if (name === "name-bookkeeper") {
    return send("navline-treasurer", line, "set_bookkeeper", [
      addr(treasurer),
      addr(bookkeeper),
      i128(200n * UNIT),
    ]);
  }
  if (name === "bookkeeper-draw") {
    return send("navline-bookkeeper", line, "draw_for", [
      addr(bookkeeper),
      addr(treasurer),
      i128(200n * UNIT),
    ]);
  }
  if (name === "bookkeeper-over-cap") {
    // Ask for one dollar past whatever is left today, so the refusal holds
    // on a fresh UTC day and after the 200 cap is already used.
    const quote = await simulate(line, "quote", []);
    const desk = await simulate(line, "get_desk", [addr(treasurer)]);
    const cap = desk ? BigInt(desk.daily_cap) : 0n;
    const today = quote ? BigInt(Math.floor(Number(quote.checked_at) / 86400)) : null;
    const drawn = desk && today !== null && BigInt(desk.day) === today ? BigInt(desk.drawn_today) : 0n;
    const room = cap > drawn ? cap - drawn : 0n;
    return send("navline-bookkeeper", line, "draw_for", [
      addr(bookkeeper),
      addr(treasurer),
      i128(room + UNIT),
    ]);
  }
  if (name === "bookkeeper-unlock") {
    // Signed by the bookkeeper, but aimed at the treasurer's locked tokens.
    // The contract requires the treasurer's authorization, so this must fail.
    return send("navline-bookkeeper", line, "withdraw", [addr(treasurer), i128(UNIT)]);
  }
  if (name === "republish") {
    return send("navline-admin", deployment.nav, "set_nav", [i128(UNIT)]);
  }
  if (name === "break-bad") {
    return send("navline-admin", deployment.nav, "set_nav", [i128(100n * UNIT)]);
  }
  if (name === "break-check") {
    return send("navline-treasurer", line, "note_price_check", []);
  }
  if (name === "break-draw") {
    return send("navline-treasurer", line, "draw", [addr(treasurer), i128(10n * UNIT)]);
  }
  if (name === "break-restore") {
    const restoreHash = await send("navline-admin", deployment.nav, "set_nav", [i128(UNIT)]);
    const acceptedHash = await send("navline-treasurer", line, "note_price_check", []);
    return { restoreHash, acceptedHash };
  }
  if (name === "break-price") {
    const navHash = await act("break-bad");
    const checkHash = await act("break-check");
    let drawError = null;
    try {
      await act("break-draw");
    } catch (err) {
      drawError = err.message;
    }
    const restored = await act("break-restore");
    return {
      navHash,
      checkHash,
      drawRejected: Boolean(drawError),
      drawError,
      restoreHash: restored.restoreHash,
      acceptedHash: restored.acceptedHash,
    };
  }
  if (name === "record-check") {
    return send("navline-treasurer", line, "note_price_check", []);
  }
  throw new Error("Unknown action");
}

function json(res, status, body) {
  res.writeHead(status, { "content-type": "application/json" });
  res.end(JSON.stringify(body));
}

function readJson(req) {
  if (req.body && typeof req.body === "object") return Promise.resolve(req.body);
  if (typeof req.body === "string") {
    try {
      return Promise.resolve(req.body ? JSON.parse(req.body) : {});
    } catch {
      return Promise.reject(new Error("Invalid JSON"));
    }
  }
  return new Promise((resolve, reject) => {
    let data = "";
    req.on("data", (chunk) => {
      data += chunk;
      if (data.length > 200_000) reject(new Error("Request too large"));
    });
    req.on("end", () => {
      try {
        resolve(data ? JSON.parse(data) : {});
      } catch {
        reject(new Error("Invalid JSON"));
      }
    });
    req.on("error", reject);
  });
}

function requestPath(req) {
  const raw = req.url || "/";
  const parsed = new URL(raw, "http://navline.local");
  // Vercel catch-all routes append the matched segments as ...path.
  parsed.searchParams.delete("...path");
  const search = parsed.searchParams.toString();
  return parsed.pathname + (search ? "?" + search : "");
}

function requireAddress(value) {
  if (!/^G[A-Z2-7]{55}$/.test(value || "")) {
    const err = new Error("Connect a Stellar wallet address that starts with G.");
    err.rejected = true;
    throw err;
  }
  return value;
}

async function ensureAccount(publicKey) {
  try {
    await server.getAccount(publicKey);
  } catch {
    const funded = await fetch("https://friendbot.stellar.org/?addr=" + publicKey);
    if (!funded.ok) throw new Error("Could not fund this testnet account with XLM for fees.");
    await server.getAccount(publicKey);
  }
}

async function prepare(action, user) {
  await ensureAccount(user);
  const line = deployment.navline;
  let contractId = line;
  let method = action;
  let args = [];
  if (action === "deposit") {
    await ensureBalance(deployment.tbill, user, 2000n * UNIT);
    args = [addr(user), i128(2000n * UNIT)];
  } else if (action === "draw") {
    args = [addr(user), i128(100n * UNIT)];
  } else if (action === "repay") {
    const pos = await simulate(line, "get_position", [addr(user)]);
    if (BigInt(pos.debt) === 0n) throw new Error("Nothing to repay");
    await ensureBalance(deployment.dusd, user, BigInt(pos.debt));
    args = [addr(user), nativeToScVal(BigInt(pos.debt), { type: "i128" })];
  } else if (action === "withdraw") {
    const pos = await simulate(line, "get_position", [addr(user)]);
    if (BigInt(pos.collateral) === 0n) throw new Error("Nothing locked");
    args = [addr(user), nativeToScVal(BigInt(pos.collateral), { type: "i128" })];
  } else if (action === "name-bookkeeper") {
    method = "set_bookkeeper";
    args = [addr(user), addr(address("navline-bookkeeper")), i128(200n * UNIT)];
  } else if (action === "record-check") {
    method = "note_price_check";
  } else {
    throw new Error("This action stays on the demo keys.");
  }
  const account = await server.getAccount(user);
  const tx = new TransactionBuilder(account, {
    fee: "1000000",
    networkPassphrase: Networks.TESTNET,
  })
    .addOperation(new Contract(contractId).call(method, ...args))
    .setTimeout(60)
    .build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) {
    const err = new Error(sim.error);
    err.rejected = true;
    throw err;
  }
  return {
    xdr: rpc.assembleTransaction(tx, sim).build().toXDR(),
    networkPassphrase: Networks.TESTNET,
  };
}

async function submit(signedXdr) {
  const tx = TransactionBuilder.fromXDR(signedXdr, Networks.TESTNET);
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") {
    throw new Error(sent.errorResult?.toString?.() || "submit failed");
  }
  let got = await server.getTransaction(sent.hash);
  for (let i = 0; i < 45 && got.status === "NOT_FOUND"; i++) {
    await new Promise((r) => setTimeout(r, 1000));
    got = await server.getTransaction(sent.hash);
  }
  if (got.status !== "SUCCESS") {
    const err = new Error(`transaction ${sent.hash} ended ${got.status}`);
    err.hash = sent.hash;
    err.rejected = true;
    throw err;
  }
  return sent.hash;
}

export async function handleRequest(req, res) {
  req.url = requestPath(req);
  try {
    if (req.method === "GET" && (req.url === "/" || req.url === "/index.html" || req.url?.startsWith("/?"))) {
      const page = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "index.html"));
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      res.end(page);
      return;
    }
    if (req.method === "GET" && req.url === "/vendor/varial-sdk.min.js") {
      const sdk = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "vendor/varial-sdk.min.js"));
      res.writeHead(200, { "content-type": "text/javascript; charset=utf-8" });
      res.end(sdk);
      return;
    }
    if (req.method === "GET" && req.url?.startsWith("/docs/")) {
      const name = req.url.slice("/docs/".length);
      const allowed = new Set(["whitepaper.md", "architecture.md", "desk.md", "README.md"]);
      if (!allowed.has(name)) {
        json(res, 404, { error: "Not found" });
        return;
      }
      const file = readFileSync(join(root, "docs", name));
      res.writeHead(200, { "content-type": "text/markdown; charset=utf-8" });
      res.end(file);
      return;
    }
    if (req.method === "GET" && req.url === "/proof.mp4") {
      const filePath = join(dirname(fileURLToPath(import.meta.url)), "proof.mp4");
      const size = statSync(filePath).size;
      const range = req.headers.range;
      if (range) {
        const match = /bytes=(\d+)-(\d*)/.exec(range);
        const start = match ? Number(match[1]) : 0;
        const end = match && match[2] ? Number(match[2]) : size - 1;
        res.writeHead(206, {
          "content-type": "video/mp4",
          "content-range": `bytes ${start}-${end}/${size}`,
          "accept-ranges": "bytes",
          "content-length": end - start + 1,
        });
        createReadStream(filePath, { start, end }).pipe(res);
        return;
      }
      res.writeHead(200, {
        "content-type": "video/mp4",
        "content-length": size,
        "accept-ranges": "bytes",
      });
      createReadStream(filePath).pipe(res);
      return;
    }
    if (req.method === "GET" && (req.url === "/logo.png" || req.url === "/favicon.png")) {
      const file = readFileSync(join(dirname(fileURLToPath(import.meta.url)), req.url.slice(1)));
      res.writeHead(200, { "content-type": "image/png", "cache-control": "public, max-age=86400" });
      res.end(file);
      return;
    }
    if (req.method === "GET" && req.url === "/api/state") {
      if (!existsSync(join(root, "deployments/testnet.json"))) {
        json(res, 500, { error: "Run scripts/demo.sh first" });
        return;
      }
      json(res, 200, await readState({ healPosition: true }));
      return;
    }
    if (req.method === "GET" && req.url?.startsWith("/api/position")) {
      const addressValue = new URL(req.url, "http://127.0.0.1").searchParams.get("address") || "";
      if (!/^G[A-Z2-7]{55}$/.test(addressValue)) {
        const error = !addressValue
          ? "Paste a Stellar address that starts with G."
          : addressValue.length !== 56
            ? "A Stellar address is 56 characters. This one has " + addressValue.length + "."
            : "Enter a Stellar public address that starts with G.";
        json(res, 400, { error });
        return;
      }
      const position = await simulate(deployment.navline, "get_position", [addr(addressValue)]);
      const maxDraw = await simulate(deployment.navline, "max_draw", [addr(addressValue)]);
      const desk = await simulate(deployment.navline, "get_desk", [addr(addressValue)]);
      json(res, 200, {
        address: addressValue,
        locked: units(position.collateral),
        debt: units(position.debt),
        maxDraw: units(maxDraw),
        bookkeeper: desk?.bookkeeper || null,
        dailyCap: desk ? units(desk.daily_cap) : null,
        drawnToday: desk
          ? (Number(desk.day) !== Math.floor(Date.now() / 1000 / 86400) ? 0 : units(desk.drawn_today))
          : null,
      });
      return;
    }
    if (req.method === "POST" && req.url === "/api/prepare") {
      const body = await readJson(req);
      const user = requireAddress(body.address);
      json(res, 200, await prepare(body.action, user));
      return;
    }
    if (req.method === "POST" && req.url === "/api/submit") {
      const body = await readJson(req);
      if (!body.signedXdr) throw new Error("Missing signed transaction");
      const hash = await submit(body.signedXdr);
      json(res, 200, { ok: true, result: hash, state: await readState() });
      return;
    }
    if (req.method === "POST" && req.url?.startsWith("/api/")) {
      const name = req.url.slice("/api/".length);
      const result = await act(name);
      json(res, 200, { ok: true, result, state: await readState() });
      return;
    }
    json(res, 404, { error: "Not found" });
  } catch (err) {
    json(res, err.rejected ? 409 : 500, {
      ok: false,
      error: err.message,
      hash: err.hash || null,
      state: await readState().catch(() => null),
    });
  }
}

const startedDirectly = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (startedDirectly) {
  createServer(handleRequest).listen(4173, "0.0.0.0", () => {
    console.log("NavLine desk on http://127.0.0.1:4173");
  });
}
