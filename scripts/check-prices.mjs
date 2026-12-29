// A second opinion on the price guest, without any of its code. For the ledgers in
// test-data/ this program
//   1. reads the trades out of the archive files, with its own XDR reader,
//   2. asks Stellar's Horizon server for the same trades, and compares,
//   3. works out both averages from Horizon's amounts, in whole numbers,
//   4. builds the journal that gives, and compares it with prices.json.
// Horizon is only compared with. The guest never sees its answers.
//
//   node scripts/check-prices.mjs           (Node 18 or later, nothing to install)
//   node scripts/check-prices.mjs --saved   compares with Horizon's saved answer instead
//   node scripts/check-prices.mjs --write   writes prices.json and horizon-trades.json
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** By folder in test-data/. */
const MARKETS = {
  testnet: {
    network: "testnet",
    horizon: "https://horizon-testnet.stellar.org",
    base: "native",
    quote: "USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU",
  },
  "testnet-6497651-6497662": {
    network: "testnet",
    horizon: "https://horizon-testnet.stellar.org",
    base: "native",
    quote: "USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5", // Circle
  },
  pubnet: {
    network: "pubnet",
    horizon: "https://horizon.stellar.org",
    base: "native",
    quote: "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN", // Circle
  },
};
const DECIMALS = 14;
const ONE = 10n ** BigInt(DECIMALS);

const sha256 = (bytes) => createHash("sha256").update(bytes).digest();
const sum = (numbers) => numbers.reduce((total, number) => total + number, 0n);
/** A whole number as big-endian bytes. */
const bytes = (number, length) =>
  Buffer.from(BigInt(number).toString(16).padStart(length * 2, "0"), "hex");

// --- Reading XDR ---

class Reader {
  constructor(xdr) {
    this.xdr = xdr;
    this.at = 0;
  }
  take(length) {
    assert(this.at + length <= this.xdr.length, "the XDR ends too early");
    this.at += length;
    return this.xdr.subarray(this.at - length, this.at);
  }
  int() {
    return this.take(4).readInt32BE();
  }
  long() {
    return this.take(8).readBigInt64BE();
  }
  opaque() {
    const length = this.int();
    const content = this.take(length);
    this.take((4 - (length % 4)) % 4);
    return content;
  }
  list(item) {
    return Array.from({ length: this.int() }, () => item(this));
  }
  end() {
    assert.equal(this.at, this.xdr.length, "bytes left over");
  }
}

/** The records of an archive file, without the four bytes in front of each. */
function records(path) {
  const file = new Reader(readFileSync(path));
  const all = [];
  while (file.at < file.xdr.length) all.push(file.take(file.int() & 0x7fffffff));
  return all;
}

const account = (r) => {
  assert.equal(r.int(), 0, "not an Ed25519 key");
  return r.take(32);
};

/** An asset as the journal names it: 4 bytes of type, 12 of code, 32 of issuer. */
const asset = (r) => {
  const type = r.int();
  const id = Buffer.alloc(48);
  id.writeInt32BE(type);
  if (type !== 0) {
    r.take(type === 1 ? 4 : 12).copy(id, 4);
    account(r).copy(id, 16);
  }
  return id.toString("hex");
};

const claimAtom = (r) => {
  const type = r.int();
  assert(type === 1 || type === 2, `unexpected claim atom ${type}`);
  if (type === 1) {
    account(r);
    r.long(); // offer ID
  } else {
    r.take(32); // pool ID
  }
  const [sold, soldAmount, bought, boughtAmount] = [asset(r), r.long(), asset(r), r.long()];
  return { sold, soldAmount, bought, boughtAmount };
};

/** What an operation that succeeded holds after its type and code, and its fills. */
const succeeded = {
  2: pathPayment,
  3: offer,
  4: offer,
  8: (r) => void r.long(), // account merge: the balance
  9: (r) => void r.list((payout) => [account(payout), payout.long()]), // inflation
  12: offer,
  13: pathPayment,
  14: (r) => void r.take(36), // claimable balance: its ID
  24: (r) => void r.take(32), // contract call: a hash
};
function pathPayment(r) {
  const fills = r.list(claimAtom);
  account(r), asset(r), r.long(); // the last payment
  return fills;
}
function offer(r) {
  const fills = r.list(claimAtom);
  if (r.int() !== 2) {
    // The offer that is left: seller, ID, both assets, amount, price, flags, extension.
    account(r), r.long(), asset(r), asset(r), r.long(), r.take(8), r.int(), r.int();
  }
  return fills;
}

const operation = (r) => {
  if (r.int() !== 0) return [];
  const [type, code] = [r.int(), r.int()];
  if (code === 0) return succeeded[type]?.(r) ?? [];
  if ((type === 2 || type === 13) && code === -9) asset(r); // no issuer: which asset
  return [];
};

/** The fills of each operation. None if the transaction failed: it changed nothing. */
const transaction = (r) => {
  r.take(32), r.long(); // hash, fee
  let code = r.int();
  const feeBump = code === 1 || code === -13;
  if (feeBump) {
    r.take(32), r.long();
    code = r.int();
  }
  const operations = code === 0 || code === -1 ? r.list(operation) : [];
  if (feeBump) r.int();
  r.int();
  return code === 0 ? operations : [];
};

const header = (r) => {
  r.int(), r.take(32), r.take(32), r.long(); // version, parent, transaction set, seconds
  r.list((upgrade) => upgrade.opaque());
  assert.equal(r.int(), 3, "not a close time in milliseconds");
  const closeTime = r.long();
  account(r), r.opaque(); // who proposed it
  const results = r.take(32);
  r.take(32); // bucket list
  return { ledger: r.int(), closeTime, results };
};

// --- From the archive files ---

/** Closing times and trades of the pair, with the hash of the last ledger. */
function fromArchive(folder, base, quote) {
  const results = new Map(
    records(`${folder}/results.xdr`).map((record) => [record.readInt32BE(), record.subarray(4, -4)]),
  );
  const closes = [];
  const trades = [];
  let hash;
  for (const record of records(`${folder}/ledger.xdr`)) {
    const xdr = record.subarray(32, -4);
    hash = sha256(xdr);
    assert.deepEqual(hash, record.subarray(0, 32), "not the hash of this header");
    const { ledger, closeTime, results: resultsHash } = header(new Reader(xdr));
    closes.push({ ledger, closeTime });
    assert.deepEqual(sha256(results.get(ledger)), resultsHash, "not this ledger's results");
    const r = new Reader(results.get(ledger));
    r.list(transaction).forEach((operations, t) =>
      operations.forEach((fills, o) =>
        fills.forEach((fill, f) => {
          const baseSold = fill.sold === base && fill.bought === quote;
          if (!baseSold && !(fill.sold === quote && fill.bought === base)) return;
          const trade = {
            ledger,
            transaction: t + 1,
            operation: o + 1,
            fill: f,
            base_amount: baseSold ? fill.soldAmount : fill.boughtAmount,
            quote_amount: baseSold ? fill.boughtAmount : fill.soldAmount,
            base_sold: baseSold,
          };
          if (trade.base_amount > 0n && trade.quote_amount > 0n) trades.push(trade);
        }),
      ),
    );
    r.end();
  }
  return { hash, closes, trades };
}

// --- From Horizon ---

/** Horizon numbers an operation by its ledger, transaction and place in one number. */
const horizonId = (ledger, transaction, operation) =>
  (BigInt(ledger) << 32n) | (BigInt(transaction) << 12n) | BigInt(operation);

function horizonUrl({ horizon, quote }, closes, limit) {
  const [code, issuer] = quote.split(":");
  const query = new URLSearchParams({
    base_asset_type: "native",
    counter_asset_type: "credit_alphanum4",
    counter_asset_code: code,
    counter_asset_issuer: issuer,
    order: "asc",
    limit,
    cursor: `${horizonId(closes[0].ledger, 0, 0)}-0`,
  });
  return `${horizon}/trades?${query}`;
}

async function ask(url) {
  const answer = await fetch(url, { headers: { "User-Agent": "audit-client" } });
  assert(answer.ok, `Horizon answered ${answer.status}`);
  return answer.text();
}

/** Horizon's trades in these ledgers, in the same form as ours. */
function parseHorizon(text, closes) {
  const units = (amount) => BigInt(amount.replace(".", "")); // always 7 decimals
  const rows = JSON.parse(text)._embedded.records.map((row) => {
    const [id, fill] = row.id.split("-");
    const ledger = Number(BigInt(id) >> 32n);
    const close = closes.find((close) => close.ledger === ledger);
    if (close) {
      const seconds = BigInt(Date.parse(row.ledger_close_time) / 1000);
      assert.equal(seconds, close.closeTime / 1000n, "another closing time");
    }
    return {
      ledger,
      transaction: Number((BigInt(id) >> 12n) & 0xfffffn),
      operation: Number(BigInt(id) & 0xfffn),
      fill: Number(fill),
      base_amount: units(row.base_amount),
      quote_amount: units(row.counter_amount),
      base_sold: row.base_is_seller,
    };
  });
  const last = closes.at(-1).ledger;
  assert(rows.at(-1).ledger > last, "Horizon may have more trades in these ledgers");
  return rows.filter((row) => row.ledger <= last);
}

// --- The averages and the journal ---

function averages(trades, closes) {
  const price = (some) =>
    (sum(some.map((t) => t.quote_amount)) * ONE) / sum(some.map((t) => t.base_amount));
  const prices = closes
    .map(({ ledger, closeTime }) => [closeTime, trades.filter((t) => t.ledger === ledger)])
    .filter(([, some]) => some.length > 0)
    .map(([closeTime, some]) => [closeTime, price(some)]);
  // As the definition says it: the price in force, averaged over every millisecond.
  const [start, end] = [prices[0][0], closes.at(-1).closeTime];
  let total = 0n;
  for (let now = start; now < end; now++) {
    total += prices.findLast(([since]) => since <= now)[1];
  }
  return { start, end, twap: total / (end - start), vwap: price(trades) };
}

/** "native" or "CODE:ISSUER" as the 48 bytes in the journal. */
function assetId(name) {
  if (name === "native") return Buffer.alloc(48);
  const [code, issuer] = name.split(":");
  const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const bits = [...issuer].map((c) => letters.indexOf(c).toString(2).padStart(5, "0")).join("");
  const key = bytes(BigInt(`0b${bits}`), 35).subarray(1, 33); // without version and checksum
  const id = Buffer.alloc(48);
  id.writeInt32BE(code.length <= 4 ? 1 : 2);
  id.write(code, 4);
  key.copy(id, 16);
  return id;
}

const folderOf = (name) => fileURLToPath(new URL(`../test-data/${name}`, import.meta.url));

for (const [name, market] of Object.entries(MARKETS)) {
  const folder = folderOf(name);
  const [base, quote] = [assetId(market.base), assetId(market.quote)];
  const archive = fromArchive(folder, base.toString("hex"), quote.toString("hex"));

  // One more than we found: if Horizon knows of a trade we missed, it is in the answer.
  const url = horizonUrl(market, archive.closes, archive.trades.length + 1);
  const saved = process.argv.includes("--saved");
  const text = saved ? readFileSync(`${folder}/horizon-trades.json`, "utf8") : await ask(url);
  const trades = parseHorizon(text, archive.closes);
  assert.deepEqual(trades, archive.trades, "Horizon has other trades");

  const { start, end, twap, vwap } = averages(trades, archive.closes);
  // The network and its validators, from the older journal.
  const version1 = JSON.parse(readFileSync(`${folderOf(market.network)}/journal.json`));
  const volume = (side) => sum(trades.map((trade) => trade[side]));
  const fields = {
    schema_version: 2,
    network_id: version1.network_id,
    quorum_set_hash: version1.quorum_set_hash,
    checkpoint_id: archive.hash.toString("hex"),
    start_ledger: archive.closes[0].ledger,
    end_ledger: archive.closes.at(-1).ledger,
    base: market.base,
    quote: market.quote,
    twap_start_ms: start,
    twap_end_ms: end,
    trade_count: trades.length,
    base_volume: volume("base_amount"),
    quote_volume: volume("quote_amount"),
    twap,
    vwap,
    decimals: DECIMALS,
  };
  const journal = Buffer.concat([
    bytes(fields.schema_version, 4),
    Buffer.from(fields.network_id, "hex"),
    Buffer.from(fields.quorum_set_hash, "hex"),
    Buffer.from(fields.checkpoint_id, "hex"),
    bytes(fields.start_ledger, 4),
    bytes(fields.end_ledger, 4),
    base,
    quote,
    bytes(fields.twap_start_ms, 8),
    bytes(fields.twap_end_ms, 8),
    bytes(fields.trade_count, 4),
    bytes(fields.base_volume, 16),
    bytes(fields.quote_volume, 16),
    bytes(fields.twap, 16),
    bytes(fields.vwap, 16),
    bytes(fields.decimals, 4),
  ]);
  const result = {
    ...fields,
    journal: journal.toString("hex"),
    journal_digest: sha256(journal).toString("hex"),
    trades,
  };
  const numbersAsText = (_, value) => (typeof value === "bigint" ? value.toString() : value);
  const json = JSON.stringify(result, numbersAsText, 2) + "\n";

  if (process.argv.includes("--write")) {
    writeFileSync(`${folder}/prices.json`, json);
    writeFileSync(`${folder}/horizon-trades.json`, text);
  } else {
    const expected = JSON.parse(readFileSync(`${folder}/prices.json`));
    assert.deepEqual(JSON.parse(json), expected, "prices.json says something else");
  }
  const source = saved ? "in Horizon's saved answer, not asked again, from" : "at";
  console.log(`${name}: ${trades.length} trades, the same in the archive and ${source}\n  ${url}`);
  const decimal = (number) => `${number / ONE}.${(number % ONE).toString().padStart(DECIMALS, "0")}`;
  console.log(`  TWAP ${decimal(twap)}, VWAP ${decimal(vwap)}, digest ${result.journal_digest}`);
}
