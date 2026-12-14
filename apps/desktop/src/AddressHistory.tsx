import { useId, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { nativeErrorMessage } from "./nativeErrors";

type Cursor = { height: number; offset: number };
export type Transfer = {
  height: number; block_hash: string; index: number; tx_count: number;
  sender: string; recipient: string; txid: string; amount_units: string; fee_units: string;
};
type HistoryPage = { entries: Transfer[]; next: Cursor | null };
type Props = { dataDir: string; tip: string; height: number; disabled: boolean; onInspect?: (tx: Transfer) => void };
const hash = (v: unknown): v is string => typeof v === "string" && /^[0-9a-f]{64}$/.test(v);
const units = (v: unknown): v is string => typeof v === "string" && /^(0|[1-9][0-9]{0,16})$/.test(v);
const safe = (v: unknown): v is number => typeof v === "number" && Number.isSafeInteger(v) && v >= 0;
const before = (height: number) => height > 0 ? { height: height - 1, offset: 0 } : null;

function record(value: unknown, fields: number): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value) || Object.keys(value).length !== fields) {
    throw Error("invalid_history");
  }
  return value as Record<string, unknown>;
}

export function parseHistory(
  raw: unknown, address: string, tip: string, height: number, cursor: Cursor, prior?: HistoryPage,
): HistoryPage {
  const page = record(raw, 12);
  if (!hash(address) || !hash(tip) || !safe(height) || !safe(cursor.height) ||
      !safe(cursor.offset) || cursor.height > height ||
      page.source !== "aretovus-native-explorer" || page.network !== "testnet" ||
      page.read_only !== true || page.status !== "verified_local" || page.schema_version !== 1 ||
      page.chain_tip !== tip || page.chain_height !== height || page.address !== address ||
      page.height !== cursor.height || page.offset !== cursor.offset ||
      !Array.isArray(page.entries) || page.entries.length > 10) throw Error("invalid_history");

  const bottom = Math.max(0, cursor.height - 127);
  const entries: Transfer[] = [];
  if (prior && (prior.next?.height !== cursor.height || prior.next.offset !== cursor.offset)) {
    throw Error("unrelated_cursor");
  }
  // Retain one page only. A split block must keep the same identity and size.
  const boundary = prior?.entries.at(-1);
  const ids = new Set(prior?.entries.map(tx => tx.txid));
  const blocks = new Set(prior?.entries.filter(tx => tx.height !== cursor.height).map(tx => tx.block_hash));
  for (const value of page.entries) {
    const row = record(value, 9);
    const previous = entries.at(-1);
    if (!safe(row.height) || row.height === 0 || row.height < bottom || row.height > cursor.height ||
        !safe(row.index) || !safe(row.tx_count) || row.index >= row.tx_count ||
        (row.height === cursor.height && row.index < cursor.offset) ||
        !hash(row.block_hash) || (row.height === height) !== (row.block_hash === tip) ||
        !hash(row.sender) || !hash(row.recipient) || row.sender === row.recipient ||
        (row.sender !== address && row.recipient !== address) || !hash(row.txid) || ids.has(row.txid) ||
        !units(row.amount_units) || row.amount_units === "0" || !units(row.fee_units) ||
        BigInt(row.amount_units) + BigInt(row.fee_units) > 50_000_000_000_000_000n ||
        (previous && previous.height < row.height)) throw Error("invalid_transfer");
    if (boundary && boundary.height === cursor.height) {
      if (row.height === cursor.height) {
        if (row.block_hash !== boundary.block_hash || row.tx_count !== boundary.tx_count) {
          throw Error("split_block_changed");
        }
      } else if (row.block_hash === boundary.block_hash) throw Error("repeated_block");
    }
    if (previous?.height === row.height) {
      if (row.index <= previous.index || row.block_hash !== previous.block_hash ||
          row.tx_count !== previous.tx_count) throw Error("invalid_order");
    } else if (blocks.has(row.block_hash)) throw Error("repeated_block");
    ids.add(row.txid);
    blocks.add(row.block_hash);
    entries.push(row as Transfer);
  }

  let next = before(bottom);
  const last = entries.at(-1);
  if (entries.length === 10 && last) {
    next = last.index + 1 < last.tx_count
      ? { height: last.height, offset: last.index + 1 } : before(last.height);
  }
  if (next) {
    const actual = record(page.next, 2);
    if (actual.height !== next.height || actual.offset !== next.offset) throw Error("invalid_cursor");
  } else if (page.next !== null) throw Error("invalid_cursor");
  return { entries, next };
}

function coins(raw: string) {
  const digits = raw.padStart(9, "0");
  return digits.slice(0, -8) + "," + digits.slice(-8);
}

export function AddressHistory({ dataDir, tip, height, disabled, onInspect }: Props) {
  const input = useId();
  const hint = useId();
  const [query, setQuery] = useState("");
  const [page, setPage] = useState<HistoryPage | null>(null);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const generation = useRef(0);
  const busy = useRef(false);
  const address = query.toLowerCase();
  const valid = /^[0-9a-fA-F]{64}$/.test(query);

  useLayoutEffect(() => {
    generation.current++;
    setPage(null);
    setError("");
  }, [dataDir, tip, height, query]);

  async function read(cursor: Cursor, prior?: HistoryPage) {
    if (disabled || busy.current || !valid) return;
    busy.current = true;
    const request = generation.current;
    setLoading(true);
    setError("");
    try {
      const raw = await invoke<unknown>("read_address_history", {
        dataDir, address, expectedTip: tip, expectedHeight: height, ...cursor,
      });
      if (request === generation.current) setPage(parseHistory(raw, address, tip, height, cursor, prior));
    } catch (reason) {
      if (request === generation.current) {
        setPage(null);
        setError(nativeErrorMessage(reason, "Historique indisponible. Actualise le nœud puis relance la recherche."));
      }
    } finally {
      busy.current = false;
      setLoading(false);
    }
  }

  return <section aria-label="Historique des paiements">
    <form className="explorer-search" onSubmit={event => {
      event.preventDefault();
      void read({ height, offset: 0 });
    }}>
      <label htmlFor={input}>Adresse du compte</label>
      <div className="formline">
        <input id={input} value={query} type="text" autoComplete="off" autoCapitalize="none"
          spellCheck={false} aria-describedby={hint} aria-invalid={!!query && !valid}
          onChange={event => setQuery(event.target.value)} disabled={disabled || loading} />
        <button type="submit" disabled={!valid || disabled || loading}>Voir les paiements</button>
      </div>
      <small id={hint}>Adresse publique de 64 caractères hexadécimaux. Paiements confirmés du testnet, hors récompenses de minage.</small>
    </form>
    {loading && <p role="status">Lecture des paiements…</p>}
    {error && <p role="alert" className="warning">{error}</p>}
    {page && <>
      <p role="status">{page.entries.length === 0 ? "Aucun paiement dans cette tranche." :
        `${page.entries.length} paiement${page.entries.length > 1 ? "s" : ""} dans cette tranche.`}
        {page.next ? " La recherche peut continuer." : " Début de la chaîne atteint."}
      </p>
      {page.entries.length > 0 && <div className="explorer-table-scroll">
        <table className="explorer-table">
          <thead><tr><th>Bloc</th><th>Sens</th><th>Montant</th><th>Frais de l’envoi</th><th>TXID</th>{onInspect && <th>Action</th>}</tr></thead>
          <tbody>{page.entries.map(tx => <tr key={tx.txid}>
            <td>{tx.height}</td>
            <td>{tx.sender === address ? "Envoyé" : "Reçu"}</td>
            <td>{coins(tx.amount_units)}</td>
            <td>{coins(tx.fee_units)}</td>
            <td><code>{tx.txid}</code></td>
            {onInspect && <td><button type="button" disabled={disabled || loading}
              onClick={() => onInspect(tx)}>Vérifier le bloc</button></td>}
          </tr>)}</tbody>
        </table>
      </div>}
      {page.next && <div className="explorer-pagination">
        <button type="button" disabled={disabled || loading}
          onClick={() => { if (page.next) void read(page.next, page); }}>Remonter l’historique</button>
        <span>Jusqu’à 128 blocs par lecture</span>
      </div>}
    </>}
  </section>;
}
