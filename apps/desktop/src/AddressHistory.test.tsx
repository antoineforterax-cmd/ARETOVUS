// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { AddressHistory, parseHistory } from "./AddressHistory";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const tip = "a".repeat(64);
const address = "b".repeat(64);
const peer = "c".repeat(64);
const start = { height: 130, offset: 0 };
const row = {
  height: 130, index: 0, tx_count: 12, block_hash: tip, txid: "d".repeat(64),
  sender: peer, recipient: address, amount_units: "9007199254740993", fee_units: "3",
};
const page = {
  schema_version: 1, source: "aretovus-native-explorer", read_only: true, network: "testnet",
  status: "verified_local", chain_tip: tip, chain_height: 130, address,
  ...start, entries: [row], next: { height: 2, offset: 0 },
};
const parse = (data: unknown) => parseHistory(data, address, tip, 130, start);

it("checks snapshot, membership, ordering, unique identifiers and exact amounts", () => {
  expect(parse(page).entries[0].amount_units).toBe("9007199254740993");
  for (const bad of [
    { chain_tip: address }, { address: peer }, { chain_height: 131 }, { offset: 1 },
    { network: "mainnet" }, { read_only: false }, { next: null }, { next: start },
    { entries: [row, row] }, { entries: [{ ...row, index: 1, txid: tip }, row] },
    { entries: [{ ...row, index: 1 }, { ...row, index: 2 }] },
  ]) expect(() => parse({ ...page, ...bad })).toThrow();
  for (const bad of [
    { amount_units: 1 }, { amount_units: "0" }, { fee_units: "03" },
    { amount_units: "50000000000000000" }, { recipient: tip }, { sender: address },
    { height: 2 }, { index: 12 }, { block_hash: peer }, { txid: "x" }, { auth_data: "unexpected" },
  ]) expect(() => parse({ ...page, entries: [{ ...row, ...bad }] })).toThrow();
});

it("resumes a full page inside the same block without accepting a repeat", () => {
  const entries = Array.from({ length: 10 }, (_, index) => ({
    ...row, index, txid: index.toString(16).padStart(64, "0"),
  }));
  const next = { height: 130, offset: 10 };
  expect(parse({ ...page, entries, next }).next).toEqual(next);
  expect(() => parse({ ...page, entries, next: { height: 129, offset: 0 } })).toThrow();
  expect(() => parseHistory({ ...page, ...next }, address, tip, 130, next)).toThrow();
  expect(() => parse({ ...page, entries: [...entries, row] })).toThrow();
});

let host: HTMLDivElement;
let root: Root;
afterEach(async () => {
  if (root) await act(async () => root.unmount());
  host?.remove();
  vi.resetAllMocks();
});

async function render(current = tip) {
  if (!host?.isConnected) {
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
  }
  await act(async () => root.render(
    <AddressHistory dataDir="test" tip={current} height={130} disabled={false} />,
  ));
}
async function enter(value: string) {
  const input = host.querySelector("input")!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}
async function click(selector = "form button") {
  await act(async () => host.querySelector<HTMLButtonElement>(selector)!.click());
}

it("keeps precise amounts and continues past an empty window to an outgoing payment", async () => {
  vi.mocked(invoke).mockResolvedValueOnce({ ...page, entries: [] })
    .mockResolvedValueOnce({ ...page, height: 2, next: null, entries: [
      { ...row, height: 2, block_hash: peer, sender: address, recipient: peer },
    ] });
  await render();
  await enter("g".repeat(64));
  await click();
  expect(invoke).not.toHaveBeenCalled();
  await enter(address.toUpperCase());
  await click();
  expect(host.textContent).toContain("Aucun paiement dans cette tranche");
  await click(".explorer-pagination button");
  expect(invoke).toHaveBeenLastCalledWith("read_address_history", {
    dataDir: "test", address, expectedTip: tip, expectedHeight: 130, height: 2, offset: 0,
  });
  expect(host.textContent).toContain("Envoyé");
  expect(host.textContent).toContain("90071992,54740993");
  expect(host.textContent).toContain("0,00000003");
  expect(host.querySelector(".explorer-pagination button")).toBeNull();
  await enter(peer);
  expect(host.querySelector("table")).toBeNull();
});

it("discards a late history and its cursor even when the old tip returns", async () => {
  let finish!: (value: unknown) => void;
  vi.mocked(invoke).mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }))
    .mockResolvedValueOnce(page);
  await render();
  await enter(address);
  await click();
  await render(peer);
  await render();
  await act(async () => finish(page));
  expect(host.querySelector("table")).toBeNull();
  expect(host.querySelector(".explorer-pagination button")).toBeNull();
  await click();
  expect(host.textContent).toContain("Reçu");
  await render(peer);
  expect(host.querySelector("table")).toBeNull();
  expect(host.querySelector(".explorer-pagination button")).toBeNull();
});

it("binds a continuation to its preceding block and rejects cross-page duplicates", () => {
  const entries = Array.from({ length: 10 }, (_, index) => ({
    ...row, index, height: 129, block_hash: peer, txid: index.toString(16).padStart(64, "0"),
  }));
  const cursor = { height: 129, offset: 10 };
  const first = parse({ ...page, entries, next: cursor });
  const last = { ...row, index: 10, height: 129, block_hash: peer };
  const continueWith = (change: object) => parseHistory({
    ...page, ...cursor, entries: [{ ...last, ...change }], next: { height: 1, offset: 0 },
  }, address, tip, 130, cursor, first);
  expect(continueWith({}).entries).toEqual([last]);
  for (const change of [
    { txid: entries[3].txid }, { block_hash: address }, { tx_count: 13 }, { height: 128 },
  ]) expect(() => continueWith(change)).toThrow();
  expect(continueWith({ height: 128, block_hash: address, index: 0 }).entries[0].height).toBe(128);
});

it("allows an empty genesis page but never a payment in the genesis block", () => {
  const genesis = { height: 0, offset: 0 };
  const last = { ...page, ...genesis, entries: [], next: null };
  expect(parseHistory(last, address, tip, 130, genesis).entries).toEqual([]);
  const invalid = { ...last, entries: [{ ...row, height: 0, block_hash: peer }] };
  expect(() => parseHistory(invalid, address, tip, 130, genesis)).toThrow();
});
