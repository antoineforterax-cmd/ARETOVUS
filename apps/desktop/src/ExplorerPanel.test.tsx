// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { App } from "./App";
import { parseCanonicalPage } from "./explorer";
import { ExplorerPanel } from "./ExplorerPanel";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const FIRST_TIP = "a".repeat(64);
const NEXT_TIP = "b".repeat(64);
let root: Root | null = null;
let host: HTMLDivElement | null = null;

afterEach(async () => {
  if (root) await act(async () => root!.unmount());
  root = null;
  host?.remove();
  host = null;
  vi.resetAllMocks();
  vi.useRealTimers();
});

it("keeps a verified explorer request when the status refresh finds the bridge busy", async () => {
  vi.useFakeTimers();
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);

  let resolvePage!: (value: unknown) => void;
  vi.mocked(invoke)
    .mockResolvedValueOnce({
      schema_version: 1, network: "testnet", status: "verified", read_only: true,
      source: "aretovus-native-stdio", height: 0, known_blocks: 1, tip: FIRST_TIP,
      chain_work_display: "ChainWork([0, 1])",
    })
    .mockImplementationOnce(() => new Promise(resolve => { resolvePage = resolve; }))
    .mockRejectedValueOnce({ schema_version: 1, code: "bridge_busy" })
    .mockRejectedValueOnce({ schema_version: 1, code: "verification_failed" });

  await act(async () => root!.render(<App />));
  const input = host.querySelector<HTMLInputElement>("#path")!;
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  await act(async () => {
    setValue.call(input, "testnet-a");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await act(async () => host!.querySelector<HTMLButtonElement>("form button")!.click());
  expect(host.textContent).toContain("Snapshot local validé");
  await act(async () => host!.querySelector<HTMLButtonElement>(".explorer-head button")!.click());

  await act(async () => vi.advanceTimersByTimeAsync(20_000));
  expect(vi.mocked(invoke).mock.calls.map(([command]) => command)).toEqual([
    "read_node_status", "read_canonical_page", "read_node_status",
  ]);
  expect(host.textContent).toContain("Snapshot local validé");
  expect(host.textContent).toContain("Une lecture est déjà en cours");
  await act(async () => resolvePage({
    schema_version: 1, network: "testnet", status: "verified_local", read_only: true,
    source: "aretovus-native-explorer", chain_tip: FIRST_TIP, chain_height: 0,
    start: 0, next_start: null, blocks: [{
      height: 0, hash: FIRST_TIP, parent: "0".repeat(64), merkle_root: "0".repeat(64),
      timestamp_decimal: "1", nonce_decimal: "0", tx_count: 0,
    }],
  }));
  expect(host.querySelector("table")?.textContent).toContain(FIRST_TIP);

  await act(async () => vi.advanceTimersByTimeAsync(20_000));
  expect(host.textContent).not.toContain("Snapshot local validé");
  expect(host.querySelector("table")).toBeNull();
});

it("hides a stale versioned error and displays the error of the current request", async () => {
  // React needs a real DOM to exercise effects, UI state and the click path.
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  let rejectRequest!: (reason: unknown) => void;
  vi.mocked(invoke).mockImplementation(() => new Promise((_, reject) => {
    rejectRequest = reject;
  }));

  await act(async () => root!.render(<ExplorerPanel dataDir="testnet-a" snapshot={{ tip: FIRST_TIP, height: 0 }} />));
  const button = () => host!.querySelector<HTMLButtonElement>(".explorer-head button")!;
  await act(async () => button().click());
  expect(button().disabled).toBe(true);

  await act(async () => root!.render(<ExplorerPanel dataDir="testnet-b" snapshot={{ tip: NEXT_TIP, height: 0 }} />));
  expect(button().disabled).toBe(true); // One native request still owns the bridge.
  await act(async () => rejectRequest({ schema_version: 1, code: "explorer_timeout" }));
  expect(button().disabled).toBe(false);
  expect(button().textContent).toBe("Lire les blocs");
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  await act(async () => button().click());
  expect(vi.mocked(invoke)).toHaveBeenCalledTimes(2);
  expect(vi.mocked(invoke)).toHaveBeenLastCalledWith("read_canonical_page", {
    dataDir: "testnet-b", start: 0, limit: 10,
  });
  expect(button().disabled).toBe(true);
  await act(async () => rejectRequest({ schema_version: 1, code: "explorer_timeout" }));
  expect(button().disabled).toBe(false);
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("prend trop de temps");
});

it("jumps to a verified block height and keeps pages aligned", async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);

  const tipHeight = 12;
  const hashAt = (height: number) => height === tipHeight ? FIRST_TIP : height.toString(16).padStart(64, "0");
  const pageAt = (start: number) => ({
    schema_version: 1, network: "testnet", status: "verified_local", read_only: true,
    source: "aretovus-native-explorer", chain_tip: FIRST_TIP, chain_height: tipHeight,
    start, next_start: start === 0 ? 10 : null,
    blocks: Array.from({ length: Math.min(10, tipHeight + 1 - start) }, (_, index) => {
      const height = start + index;
      return {
        height, hash: hashAt(height), parent: hashAt(Math.max(0, height - 1)),
        timestamp_decimal: "1", nonce_decimal: "0", tx_count: 0, merkle_root: hashAt(0),
      };
    }),
  });
  vi.mocked(invoke)
    .mockResolvedValueOnce(pageAt(10))
    .mockResolvedValueOnce(pageAt(0))
    .mockResolvedValueOnce({ ...pageAt(0), chain_height: tipHeight + 1 });

  await act(async () => root!.render(<ExplorerPanel dataDir="testnet-a" snapshot={null} />));
  expect(host.querySelector(".explorer-search")).toBeNull();
  await act(async () => root!.render(
    <ExplorerPanel dataDir="testnet-a" snapshot={{ tip: FIRST_TIP, height: tipHeight }} />,
  ));
  const form = host.querySelector<HTMLFormElement>(".explorer-search")!;
  const input = form.querySelector("input")!;
  const button = form.querySelector("button")!;
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  const typeHeight = async (value: string) => act(async () => {
    setValue.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  expect(form.querySelector("label")?.htmlFor).toBe(input.id);
  for (const invalid of ["13", "-1", "1.2", "1e1", "9007199254740992"]) {
    await typeHeight(invalid);
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(button.disabled).toBe(true);
    await act(async () => { form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })); });
  }
  expect(invoke).not.toHaveBeenCalled();

  await typeHeight("12");
  expect(button.disabled).toBe(false);
  await act(async () => button.click());
  expect(invoke).toHaveBeenLastCalledWith("read_canonical_page", { dataDir: "testnet-a", start: 10, limit: 10 });
  expect(host.querySelector('[role="status"]')?.textContent).toContain("Bloc 12 trouvé");
  expect(host.querySelector("tr:last-child td")?.textContent).toContain("12 · Recherché");

  const [previous, next] = host.querySelectorAll<HTMLButtonElement>(".explorer-pagination button");
  expect(next.disabled).toBe(true);
  await act(async () => previous.click());
  expect(invoke).toHaveBeenLastCalledWith("read_canonical_page", { dataDir: "testnet-a", start: 0, limit: 10 });
  expect(host.querySelector('[role="status"]')).toBeNull();

  await act(async () => host!.querySelector<HTMLButtonElement>(".explorer-head button")!.click());
  expect(host.querySelector("table")).toBeNull();
  expect(host.querySelector('[role="alert"]')?.textContent).toContain("Lecture des blocs indisponible");
});

const CHAIN_HEIGHT = 24;
const FOREIGN_HASH = "f".repeat(64);

function linkedPage(start: number, tip = FIRST_TIP) {
  const hashAt = (height: number) => height === CHAIN_HEIGHT ? tip : (height + 1).toString(16).padStart(64, "0");
  return {
    schema_version: 1, network: "testnet", status: "verified_local", read_only: true,
    source: "aretovus-native-explorer", chain_tip: tip, chain_height: CHAIN_HEIGHT,
    start, next_start: start + 10 <= CHAIN_HEIGHT ? start + 10 : null,
    blocks: Array.from({ length: Math.min(10, CHAIN_HEIGHT - start + 1) }, (_, index) => {
      const height = start + index;
      return {
        height, hash: hashAt(height), parent: height === 0 ? "0".repeat(64) : hashAt(height - 1),
        timestamp_decimal: "1", nonce_decimal: "0", tx_count: 0, merkle_root: "0".repeat(64),
      };
    }),
  };
}

async function renderExplorer(tip = FIRST_TIP) {
  if (!root) {
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
  }
  await act(async () => root!.render(
    <ExplorerPanel dataDir="testnet-a" snapshot={{ tip, height: CHAIN_HEIGHT }} />,
  ));
}

async function clickExplorerButton(label: string) {
  const button = Array.from(host!.querySelectorAll("button")).find(button => button.textContent === label);
  expect(button?.disabled).toBe(false);
  await act(async () => button!.click());
}

async function searchHeight(height: number) {
  const input = host!.querySelector<HTMLInputElement>(".explorer-search input")!;
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  await act(async () => {
    setValue.call(input, String(height));
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await clickExplorerButton("Aller au bloc");
}

it.each(["next", "previous", "search", "hash"] as const)("rejects a broken adjacent parent via %s", async route => {
  const start = route === "previous" ? 0 : 10;
  const response = linkedPage(start);
  if (route === "previous") {
    response.blocks.at(-1)!.hash = FOREIGN_HASH;
  } else {
    response.blocks[0].parent = FOREIGN_HASH;
  }
  expect(parseCanonicalPage(response, FIRST_TIP, start, 10).start).toBe(start);
  vi.mocked(invoke).mockResolvedValueOnce(linkedPage(route === "previous" ? 10 : 0))
    .mockResolvedValueOnce(response);

  await renderExplorer();
  if (route === "previous") {
    await searchHeight(10);
  } else {
    await clickExplorerButton("Lire les blocs");
  }
  expect(host!.querySelector("table")).not.toBeNull();

  if (route === "hash") {
    const blockHash = response.blocks[2].hash;
    await enterHash(blockHash);
    await clickExplorerButton("Chercher par hash");
    expect(invoke).toHaveBeenLastCalledWith("read_canonical_page_by_hash", {
      dataDir: "testnet-a", blockHash, limit: 10, expectedTip: FIRST_TIP, expectedHeight: CHAIN_HEIGHT,
    });
  } else if (route === "search") {
    await searchHeight(12);
  } else {
    await clickExplorerButton(route === "next" ? "Page suivante" : "Page précédente");
  }
  if (route !== "hash") {
    expect(invoke).toHaveBeenLastCalledWith("read_canonical_page", { dataDir: "testnet-a", start, limit: 10 });
  }
  expect(host!.querySelector("table")).toBeNull();
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("Lecture des blocs indisponible");
});

it("allows a valid round trip between adjacent pages and a nonadjacent jump", async () => {
  const lastPage = linkedPage(20);
  lastPage.blocks[0].parent = FOREIGN_HASH;
  vi.mocked(invoke).mockResolvedValueOnce(linkedPage(0))
    .mockResolvedValueOnce(linkedPage(10))
    .mockResolvedValueOnce(linkedPage(0))
    .mockResolvedValueOnce(lastPage);

  await renderExplorer();
  await clickExplorerButton("Lire les blocs");
  await clickExplorerButton("Page suivante");
  expect(host!.querySelector("tbody tr td")?.textContent).toBe("10");
  await clickExplorerButton("Page précédente");
  expect(host!.querySelector("tbody tr td")?.textContent).toBe("0");
  await searchHeight(24);
  expect(host!.querySelector("tbody tr td")?.textContent).toBe("20");
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("Bloc 24 trouvé");
  expect(host!.querySelector('[role="alert"]')).toBeNull();
});

it("ignores a pending adjacent response after the verified snapshot changes", async () => {
  let resolveOldPage!: (value: unknown) => void;
  const oldPage = linkedPage(10);
  oldPage.blocks[0].parent = FOREIGN_HASH;
  vi.mocked(invoke).mockResolvedValueOnce(linkedPage(0))
    .mockImplementationOnce(() => new Promise(resolve => { resolveOldPage = resolve; }))
    .mockResolvedValueOnce(linkedPage(20, NEXT_TIP));

  await renderExplorer();
  await clickExplorerButton("Lire les blocs");
  await clickExplorerButton("Page suivante");
  await renderExplorer(NEXT_TIP);
  await act(async () => resolveOldPage(oldPage));

  expect(host!.querySelector("table")).toBeNull();
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  await searchHeight(24);
  expect(host!.querySelector("tbody")?.textContent).toContain(NEXT_TIP);
});

async function enterHash(value: string) {
  const input = host!.querySelector<HTMLInputElement>(".explorer-hash-search input");
  if (!input) throw new Error("The explorer hash input is missing");
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  await act(async () => {
    setValue.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  return input;
}

it("only submits complete ASCII hashes and locates the matching block", async () => {
  const foundPage = linkedPage(10);
  const target = foundPage.blocks[3];
  vi.mocked(invoke).mockResolvedValueOnce(foundPage);
  await renderExplorer();

  for (const malformed of [target.hash.slice(1), target.hash + "0", target.hash + " ",
    "Ｆ".repeat(64), "--limit=20"]) {
    const input = await enterHash(malformed);
    const form = input.form!;
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(form.querySelector("button")?.disabled).toBe(true);
    await act(async () => { form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })); });
  }
  expect(invoke).not.toHaveBeenCalled();

  const input = await enterHash(target.hash.toUpperCase());
  expect(input.form?.querySelector("label")?.htmlFor).toBe(input.id);
  await clickExplorerButton("Chercher par hash");
  expect(invoke).toHaveBeenCalledExactlyOnceWith("read_canonical_page_by_hash", {
    dataDir: "testnet-a", blockHash: target.hash, limit: 10, expectedTip: FIRST_TIP,
    expectedHeight: CHAIN_HEIGHT,
  });
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("Bloc 13 trouvé");
  expect(host!.querySelector("tbody strong")?.closest("tr")?.textContent).toContain(target.hash);
  expect(host!.querySelector('[role="alert"]')).toBeNull();
});

it.each([
  ["missing hash", linkedPage(10), FOREIGN_HASH],
  ["misaligned start", linkedPage(11), linkedPage(11).blocks[2].hash],
  ["different tip", linkedPage(10, NEXT_TIP), linkedPage(10).blocks[3].hash],
  ["different height", { ...linkedPage(10), chain_height: CHAIN_HEIGHT + 1 }, linkedPage(10).blocks[3].hash],
  ["non-numeric start", { ...linkedPage(10), start: "10" }, linkedPage(10).blocks[3].hash],
] as const)("rejects a hash lookup response with %s", async (_case, response, target) => {
  vi.mocked(invoke).mockResolvedValueOnce(response);
  await renderExplorer();
  await enterHash(target);
  await clickExplorerButton("Chercher par hash");
  expect(host!.querySelector("table")).toBeNull();
  expect(host!.querySelector('[role="status"]')).toBeNull();
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("Lecture des blocs indisponible");
});

it("displays the fixed not-found error from the native hash lookup", async () => {
  vi.mocked(invoke).mockRejectedValueOnce({ schema_version: 1, code: "explorer_block_not_found" });
  await renderExplorer();
  await enterHash(FOREIGN_HASH);
  await clickExplorerButton("Chercher par hash");
  expect(host!.querySelector("table")).toBeNull();
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("Bloc introuvable");
});

it("discards a pending hash lookup after the verified snapshot changes", async () => {
  let resolveOldPage!: (value: unknown) => void;
  const oldPage = linkedPage(10);
  vi.mocked(invoke).mockImplementationOnce(() => new Promise(resolve => { resolveOldPage = resolve; }))
    .mockResolvedValueOnce(linkedPage(20, NEXT_TIP));

  await renderExplorer();
  await enterHash(oldPage.blocks[3].hash);
  await clickExplorerButton("Chercher par hash");
  await renderExplorer(NEXT_TIP);
  expect(host!.querySelector<HTMLButtonElement>(".explorer-hash-search button")?.disabled).toBe(true);
  await act(async () => resolveOldPage(oldPage));
  expect(host!.querySelector("table")).toBeNull();
  expect(host!.querySelector('[role="alert"]')).toBeNull();

  await enterHash(NEXT_TIP);
  await clickExplorerButton("Chercher par hash");
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("Bloc 24 trouvé");
});

it("counts the selected payment block itself and clears the result on a new tip", async () => {
  const page = linkedPage(20);
  page.blocks[3].tx_count = 1;
  vi.mocked(invoke).mockResolvedValueOnce(page).mockResolvedValueOnce(page);
  await renderExplorer();
  await enterHash(page.blocks[3].hash);
  await clickExplorerButton("Chercher par hash");
  expect(host!.querySelector('[role="status"]')?.textContent)
    .toBe("Bloc 23 trouvé dans le snapshot. 1 transaction, 2 confirmations.");
  await searchHeight(24);
  expect(host!.querySelector('[role="status"]')?.textContent)
    .toBe("Bloc 24 trouvé dans le snapshot. 0 transaction, 1 confirmation.");
  await renderExplorer(NEXT_TIP);
  expect(host!.querySelector('[role="status"]')).toBeNull();
});

async function enterTxid(value: string) {
  const input = host!.querySelector<HTMLInputElement>(".explorer-tx-search input")!;
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  await act(async () => {
    setValue.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

function paymentPage() {
  const page = linkedPage(20);
  page.blocks[3].tx_count = 2;
  return { ...page, transaction: { txid: FOREIGN_HASH, block_hash: page.blocks[3].hash, index: 1 } };
}

it("binds a transaction to its own block and clears its confirmations after a reorg", async () => {
  vi.mocked(invoke).mockResolvedValueOnce(paymentPage())
    .mockRejectedValueOnce({ schema_version: 1, code: "explorer_transaction_not_found" });
  await renderExplorer();
  for (const invalid of ["", "g".repeat(64), FOREIGN_HASH.slice(1), FOREIGN_HASH + " "]) {
    await enterTxid(invalid);
    expect(host!.querySelector<HTMLButtonElement>(".explorer-tx-search button")!.disabled).toBe(true);
  }
  await enterTxid(FOREIGN_HASH.toUpperCase());
  await clickExplorerButton("Chercher par TXID");
  expect(invoke).toHaveBeenCalledExactlyOnceWith("read_canonical_page_by_txid", {
    dataDir: "testnet-a", txid: FOREIGN_HASH, expectedTip: FIRST_TIP, expectedHeight: CHAIN_HEIGHT, limit: 10,
  });
  expect(host!.querySelector('[role="status"]')?.textContent)
    .toContain("Transaction 2 sur 2 du bloc 23, 2 confirmations.");
  expect(host!.querySelector("tbody strong")?.closest("tr")?.textContent).toContain(paymentPage().transaction.block_hash);
  await renderExplorer(NEXT_TIP);
  expect(host!.querySelector('[role="status"]')).toBeNull();
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("Transaction introuvable");
  expect(host!.querySelector("table")).toBeNull();
});

it.each([{ txid: FIRST_TIP }, { block_hash: FIRST_TIP }, { index: 2 }, { index: -1 }, { index: "1" }])
("rejects inconsistent transaction metadata %o", async invalid => {
  const page = paymentPage();
  vi.mocked(invoke).mockResolvedValueOnce({ ...page, transaction: { ...page.transaction, ...invalid } });
  await renderExplorer();
  await enterTxid(FOREIGN_HASH);
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')).not.toBeNull();
  expect(host!.querySelector("table")).toBeNull();
});

it("discards a delayed payment response after a same-height tip change", async () => {
  let resolve!: (value: unknown) => void;
  vi.mocked(invoke).mockImplementationOnce(() => new Promise(done => { resolve = done; }));
  await renderExplorer();
  await enterTxid(FOREIGN_HASH);
  await clickExplorerButton("Chercher par TXID");
  await renderExplorer(NEXT_TIP);
  await act(async () => resolve(paymentPage()));
  expect(host!.querySelector('[role="status"]')).toBeNull();
  expect(host!.querySelector("table")).toBeNull();
  expect(host!.querySelector<HTMLButtonElement>(".explorer-tx-search button")!.disabled).toBe(false);
});

it("does not attribute an earlier miss or confirmation to the next pending lookup", async () => {
  let resolve!: (value: unknown) => void;
  vi.mocked(invoke)
    .mockRejectedValueOnce({ schema_version: 1, code: "explorer_transaction_not_found" })
    .mockImplementationOnce(() => new Promise(done => { resolve = done; }))
    .mockRejectedValueOnce({ schema_version: 1, code: "explorer_transaction_not_found" });
  await renderExplorer();
  await enterTxid(FIRST_TIP);
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("Transaction introuvable");
  await enterTxid(FOREIGN_HASH);
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  await act(async () => resolve(paymentPage()));
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("2 confirmations");
  await enterTxid(FIRST_TIP);
  expect(host!.querySelector('[role="status"]')).toBeNull();
  expect(host!.querySelector("tbody strong")).toBeNull();
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("Transaction introuvable");
});

async function findFirstPayment() {
  vi.mocked(invoke).mockResolvedValueOnce(paymentPage());
  await renderExplorer();
  await enterTxid(FOREIGN_HASH);
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("2 confirmations");
}

it("rechecks manually after a new tip and distinguishes a different block at the same height", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(host!.textContent).toContain("Sommet modifié");
  expect(host!.textContent).not.toContain("2 confirmations");
  const changed = paymentPage();
  changed.chain_tip = changed.blocks[4].hash = NEXT_TIP;
  changed.transaction.block_hash = changed.blocks[3].hash = changed.blocks[4].parent = "c".repeat(64);
  vi.mocked(invoke).mockResolvedValueOnce(changed);
  await clickExplorerButton("Chercher par TXID");
  expect(invoke).toHaveBeenLastCalledWith("read_canonical_page_by_txid", {
    dataDir: "testnet-a", txid: FOREIGN_HASH, expectedTip: NEXT_TIP, expectedHeight: CHAIN_HEIGHT, limit: 10,
  });
  expect(host!.textContent).toContain("Paiement retrouvé dans un autre bloc");
  expect(host!.textContent).not.toContain("Sommet modifié");
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("2 confirmations");
});

it("does not report a moved payment when only the tip changed", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  const same = paymentPage();
  same.chain_tip = same.blocks[4].hash = NEXT_TIP;
  vi.mocked(invoke).mockResolvedValueOnce(same);
  await clickExplorerButton("Chercher par TXID");
  expect(host!.textContent).not.toContain("autre bloc");
  expect(host!.textContent).not.toContain("Sommet modifié");
  expect(host!.querySelector('[role="status"]')?.textContent).toContain("2 confirmations");
});

it("only withdraws prior confirmations after a bound miss, never on a timeout or malformed error", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  for (const error of [
    { schema_version: 1, code: "explorer_timeout" },
    { schema_version: 1, code: "explorer_transaction_not_found", extra: true },
    "explorer_transaction_not_found",
  ]) {
    vi.mocked(invoke).mockRejectedValueOnce(error);
    await clickExplorerButton("Chercher par TXID");
    expect(host!.querySelector('[role="alert"]')?.textContent).not.toContain("Transaction introuvable");
    expect(host!.textContent).not.toContain("confirmations retirées");
    expect(host!.querySelector('[role="status"]')).toBeNull();
  }
  vi.mocked(invoke).mockRejectedValueOnce({ schema_version: 1, code: "explorer_transaction_not_found" });
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("confirmations retirées");
  expect(host!.textContent).not.toContain("2 confirmations");
  await enterTxid(FIRST_TIP);
  expect(host!.textContent).not.toContain("confirmations retirées");
  expect(host!.textContent).not.toContain("Sommet modifié");
});

it("discards a delayed miss if the tip changes again during recheck", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  let reject!: (reason: unknown) => void;
  vi.mocked(invoke).mockImplementationOnce(() => new Promise((_resolve, fail) => { reject = fail; }));
  await clickExplorerButton("Chercher par TXID");
  await renderExplorer("d".repeat(64));
  await act(async () => reject({ schema_version: 1, code: "explorer_transaction_not_found" }));
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  expect(host!.textContent).toContain("Sommet modifié");
  expect(host!.textContent).not.toContain("2 confirmations");
});

it("forgets the prior payment on disconnect or directory change", async () => {
  await findFirstPayment();
  await act(async () => root!.render(<ExplorerPanel dataDir="testnet-b" snapshot={{ tip: NEXT_TIP, height: CHAIN_HEIGHT }} />));
  expect(host!.textContent).not.toContain("Sommet modifié");
  expect(host!.querySelector<HTMLInputElement>(".explorer-tx-search input")!.value).toBe("");
  await findFirstPayment();
  await act(async () => root!.render(<ExplorerPanel dataDir="testnet-a" snapshot={null} />));
  await renderExplorer(NEXT_TIP);
  expect(host!.textContent).not.toContain("Sommet modifié");
  expect(host!.querySelector<HTMLInputElement>(".explorer-tx-search input")!.value).toBe("");
});

it("rejects contradictory transaction positions and misses under an unchanged tip", async () => {
  await findFirstPayment();
  const changed = paymentPage();
  changed.transaction.index = 0;
  vi.mocked(invoke).mockResolvedValueOnce(changed)
    .mockRejectedValueOnce({ schema_version: 1, code: "explorer_transaction_not_found" });
  for (let i = 0; i < 2; i++) {
    await clickExplorerButton("Chercher par TXID");
    expect(host!.querySelector('[role="status"]')).toBeNull();
    expect(host!.querySelector('[role="alert"]')?.textContent).toContain("incohérente");
    expect(host!.textContent).not.toContain("confirmations retirées");
  }
});

it("recomputes depth from the verified page after re-inclusion at the new tip", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  const next = linkedPage(20, NEXT_TIP);
  next.blocks[3].hash = next.blocks[4].parent = "c".repeat(64);
  next.blocks[4].tx_count = 1;
  vi.mocked(invoke).mockResolvedValueOnce({
    ...next, transaction: { txid: FOREIGN_HASH, block_hash: NEXT_TIP, index: 0 },
  });
  await clickExplorerButton("Chercher par TXID");
  expect(host!.textContent).toContain("Paiement retrouvé dans un autre bloc");
  expect(host!.querySelector('[role="status"]')?.textContent).toBe("Transaction 1 sur 1 du bloc 24, 1 confirmation.");
  expect(host!.textContent).not.toContain("2 confirmations");
});

it("rejects a moved transaction when its old block is still on the returned chain", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  const next = linkedPage(20, NEXT_TIP);
  next.blocks[4].tx_count = 1;
  vi.mocked(invoke).mockResolvedValueOnce({
    ...next, transaction: { txid: FOREIGN_HASH, block_hash: NEXT_TIP, index: 0 },
  });
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("incohérente");
  expect(host!.querySelector('[role="status"]')).toBeNull();
  expect(host!.querySelector("table")).toBeNull();
});

it("rejects changed transaction counts for an unchanged block on a new tip", async () => {
  await findFirstPayment();
  await renderExplorer(NEXT_TIP);
  const response = paymentPage();
  response.chain_tip = response.blocks[4].hash = NEXT_TIP;
  response.blocks[3].tx_count++;
  vi.mocked(invoke).mockResolvedValueOnce(response);
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("incohérente");
  expect(host!.querySelector('[role="status"]')).toBeNull();
});

it("rejects a miss if the new tip is the previously verified payment block", async () => {
  await findFirstPayment();
  const old = paymentPage().blocks[3];
  await act(async () => root!.render(
    <ExplorerPanel dataDir="testnet-a" snapshot={{ tip: old.hash, height: old.height }} />,
  ));
  vi.mocked(invoke).mockRejectedValueOnce({ schema_version: 1, code: "explorer_transaction_not_found" });
  await clickExplorerButton("Chercher par TXID");
  expect(host!.querySelector('[role="alert"]')?.textContent).toContain("incohérente");
  expect(host!.textContent).not.toContain("confirmations retirées");
});

async function inspectHistory(overrides = {}, response: unknown = paymentPage()) {
  const address = "c".repeat(64);
  const row = {
    sender: "d".repeat(64), recipient: address, txid: FOREIGN_HASH, amount_units: "42", fee_units: "3",
    height: 23, index: 1, tx_count: 2, block_hash: paymentPage().transaction.block_hash, ...overrides,
  };
  vi.mocked(invoke).mockResolvedValueOnce({
    schema_version: 1, source: "aretovus-native-explorer", read_only: true, network: "testnet",
    status: "verified_local", chain_tip: FIRST_TIP, chain_height: CHAIN_HEIGHT, address,
    height: CHAIN_HEIGHT, offset: 0, entries: [row], next: null,
  }).mockImplementationOnce(async () => response);
  await renderExplorer();
  const input = host!.querySelector<HTMLInputElement>('[aria-label="Historique des paiements"] input')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, address);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await clickExplorerButton("Voir les paiements");
  await clickExplorerButton("Vérifier le bloc");
}

it("rechecks the selected history entry against the same snapshot", async () => {
  await inspectHistory();
  expect(invoke).toHaveBeenLastCalledWith("read_canonical_page_by_txid", {
    dataDir: "testnet-a", txid: FOREIGN_HASH, expectedTip: FIRST_TIP, expectedHeight: CHAIN_HEIGHT, limit: 10,
  });
  expect(host!.textContent).toContain("Transaction 2 sur 2 du bloc 23, 2 confirmations.");
  await renderExplorer(NEXT_TIP);
  expect(host!.textContent).not.toContain("2 confirmations.");
  expect(host!.textContent).not.toContain("Vérifier le bloc");
});

it.each([{ height: 22 }, { index: 0 }, { tx_count: 3 }, { block_hash: NEXT_TIP }])
  ("rejects conflicting history evidence %o", async change => {
    await inspectHistory(change);
    expect(host!.textContent).toContain("Réponse incohérente");
    expect(host!.textContent).not.toContain("2 confirmations.");
  });

it("ignores a contradictory history lookup that arrives after a tip change", async () => {
  let resolve!: (value: unknown) => void;
  const delayed = new Promise(done => { resolve = done; });
  await inspectHistory({ index: 0 }, delayed);
  expect(invoke).toHaveBeenCalledTimes(2);
  await renderExplorer(NEXT_TIP);
  await act(async () => resolve(paymentPage()));
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  expect(host!.textContent).not.toContain("2 confirmations.");
  expect(host!.querySelector<HTMLButtonElement>(".explorer-tx-search button")!.disabled).toBe(false);
});
