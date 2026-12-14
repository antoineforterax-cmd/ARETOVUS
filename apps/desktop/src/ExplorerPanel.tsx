import { useCallback, useId, useLayoutEffect, useRef, useState } from "react";
import { AddressHistory, type Transfer } from "./AddressHistory";
import { invoke } from "@tauri-apps/api/core";
import { parseCanonicalPage, parseCanonicalPageByHash, parseCanonicalPageByTxid, type CanonicalBlock, type CanonicalPage } from "./explorer";
import { nativeErrorCode, nativeErrorMessage } from "./nativeErrors";
import type { VerifiedNodeStatus } from "./status";

type Props = {
  dataDir: string;
  snapshot: Pick<VerifiedNodeStatus, "tip" | "height"> | null;
};
type Inclusion = {
  txid: string;
  tip: string;
  block: CanonicalBlock;
  chainHeight: number;
  pageHashes: string[];
  index: number;
};
const LIMIT = 10;
const inconsistent = "Réponse incohérente pour ce paiement. Actualise le nœud, puis réessaie.";

function coherentInclusion(previous: Inclusion, block: CanonicalBlock, index: number, page: CanonicalPage) {
  if (previous.tip === page.chain_tip && previous.chainHeight !== page.chain_height) return false;
  const old = previous.block;
  if (old.hash === block.hash) {
    return previous.index === index && old.height === block.height && old.tx_count === block.tx_count
      && old.merkle_root === block.merkle_root && old.parent === block.parent
      && old.timestamp_decimal === block.timestamp_decimal && old.nonce_decimal === block.nonce_decimal;
  }
  // Both inclusions cannot belong to one canonical chain. Compare only
  // the available page links and tips, without claiming a full fork proof.
  return previous.tip !== page.chain_tip && old.hash !== page.chain_tip
    && previous.tip !== block.hash && !previous.pageHashes.includes(block.hash)
    && !page.blocks.some(entry => entry.hash === old.hash || entry.parent === old.hash);
}

export function ExplorerPanel({ dataDir, snapshot }: Props) {
  const verifiedTip = snapshot?.tip;
  const verifiedHeight = snapshot?.height;
  const [page, setPage] = useState<CanonicalPage | null>(null);
  const [heightQuery, setHeightQuery] = useState("");
  const [hashQuery, setHashQuery] = useState("");
  const [txQuery, setTxQuery] = useState("");
  const [payment, setPayment] = useState<{ txid: string; index: number; moved: boolean } | null>(null);
  // One comparison point in memory, never a source of current confirmations.
  const [prior, setPrior] = useState<Inclusion | null>(null);
  const [foundHeight, setFoundHeight] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const busy = useRef(false);
  const generation = useRef(0);
  const heightInputId = useId();
  const heightHintId = useId();
  const hashInputId = useId();
  const hashHintId = useId();
  const txInputId = useId();
  const txHintId = useId();
  const hasSnapshot = !!dataDir && !!verifiedTip && verifiedHeight !== undefined;
  const enteredHeight = /^[0-9]{1,16}$/.test(heightQuery) ? Number(heightQuery) : NaN;
  const validHeight = verifiedHeight !== undefined && Number.isSafeInteger(enteredHeight)
    && enteredHeight <= verifiedHeight;
  const validTxid = /^[0-9a-fA-F]{64}$/.test(txQuery);
  const validHash = /^[0-9a-fA-F]{64}$/.test(hashQuery);

  useLayoutEffect(() => {
    setPrior(null);
    setTxQuery("");
  }, [dataDir, hasSnapshot]);

  useLayoutEffect(() => {
    // Clear the old snapshot before it can paint or anchor a new request.
    generation.current++;
    setPage(null);
    setFoundHeight(null);
    setPayment(null);
    setError("");
  }, [dataDir, verifiedTip, verifiedHeight]);

  const load = useCallback(async (query: number | string | { txid: string; history?: Transfer }, targetHeight: number | null = null) => {
    if (!verifiedTip || verifiedHeight === undefined || !dataDir || busy.current) return;
    const expectedGeneration = generation.current;
    const previous = typeof query === "object" && query.txid === prior?.txid ? prior : null;
    if (!previous) setPrior(null);
    busy.current = true;
    setLoading(true);
    setError("");
    setFoundHeight(null);
    setPayment(null);
    try {
      let validated: CanonicalPage;
      let matchedHeight = targetHeight;
      let matchedPayment: typeof payment = null;
      if (typeof query === "object") {
        const raw = await invoke<unknown>("read_canonical_page_by_txid", {
          dataDir, txid: query.txid, limit: LIMIT, expectedTip: verifiedTip, expectedHeight: verifiedHeight,
        });
        // A late contradiction belongs to the old snapshot, too.
        if (expectedGeneration !== generation.current) return;
        const result = parseCanonicalPageByTxid(raw, verifiedTip, query.txid, LIMIT);
        const row = query.history;
        if (row) {
          const block = result.page.blocks[result.height - result.page.start];
          if (row.height !== result.height || row.block_hash !== block?.hash ||
              row.index !== result.index || row.tx_count !== block.tx_count) {
            setPage(null);
            setError(inconsistent);
            return;
          }
        }
        validated = result.page;
        matchedHeight = result.height;
        matchedPayment = { txid: query.txid, index: result.index, moved: false };
      } else if (typeof query === "string") {
        const raw = await invoke<unknown>("read_canonical_page_by_hash", {
          dataDir, blockHash: query, limit: LIMIT, expectedTip: verifiedTip,
          expectedHeight: verifiedHeight,
        });
        const result = parseCanonicalPageByHash(raw, verifiedTip, query, LIMIT);
        validated = result.page;
        matchedHeight = result.height;
      } else {
        const raw = await invoke<unknown>("read_canonical_page", {
          dataDir, start: query, limit: LIMIT,
        });
        validated = parseCanonicalPage(raw, verifiedTip, query, LIMIT);
      }
      if (validated.chain_height !== verifiedHeight) throw new Error("snapshot_height_mismatch");
      if (expectedGeneration === generation.current) {
        // Each cursor has already been checked against its page's block count.
        if (page && (
          (page.next_start === validated.start && page.blocks.at(-1)?.hash !== validated.blocks[0]?.parent)
          || (validated.next_start === page.start && validated.blocks.at(-1)?.hash !== page.blocks[0]?.parent)
        )) {
          throw new Error("page_parent_mismatch");
        }
        if (matchedPayment && matchedHeight !== null) {
          const block = validated.blocks[matchedHeight - validated.start];
          const { txid, index } = matchedPayment;
          if (previous) {
            if (!coherentInclusion(previous, block, index, validated)) {
              setPage(null);
              setError(inconsistent);
              return;
            }
            matchedPayment.moved = previous.block.hash !== block.hash;
          }
          setPrior({
            txid, tip: verifiedTip, chainHeight: verifiedHeight, block, index,
            pageHashes: validated.blocks.flatMap(entry => [entry.hash, entry.parent]),
          });
        }
        setPage(validated);
        setFoundHeight(matchedHeight);
        setPayment(matchedPayment);
      }
    } catch (error) {
      if (expectedGeneration === generation.current) {
        setPage(null);
        if (nativeErrorCode(error) === "explorer_transaction_not_found") {
          // A legacy string, a different command or an unchanged tip cannot
          // establish the loss of a previously verified inclusion.
          if (typeof error === "string" || typeof query !== "object"
            || query.history || previous?.tip === verifiedTip || previous?.block.hash === verifiedTip) {
            setError(inconsistent);
            return;
          }
          if (previous) {
            setPrior(null);
            setError("Transaction introuvable dans la nouvelle chaîne active, confirmations retirées. Le paiement peut encore être en attente.");
            return;
          }
        }
        setError(nativeErrorMessage(error, "Lecture des blocs indisponible ou sommet modifié. Actualise le nœud, puis réessaie."));
      }
    } finally {
      busy.current = false;
      // Only one native request can own the bridge. Even when its response is
      // stale, releasing that request must enable the new tip's load button.
      setLoading(false);
    }
  }, [dataDir, page, prior, verifiedTip, verifiedHeight]);

  const found = page?.blocks.find(block => block.height === foundHeight);
  const confirmations = page && found ? BigInt(page.chain_height) - BigInt(found.height) + 1n : 0n;

  return <section className="explorer">
    <div className="explorer-head">
      <div>
        <h2>Explorateur de blocs</h2>
        <p>Blocs canoniques du snapshot local, pas une vue P2P en direct.</p>
      </div>
      <button type="button" className="refresh"
        disabled={!hasSnapshot || loading}
        onClick={() => void load(0)}>
        {loading ? "Chargement…" : "Lire les blocs"}
      </button>
    </div>
    {hasSnapshot && <form className="explorer-search" onSubmit={event => {
      event.preventDefault();
      if (!validHeight || loading) return;
      // Keep every jump aligned with the existing previous/next page buttons.
      void load(enteredHeight - enteredHeight % LIMIT, enteredHeight);
    }}>
      <label htmlFor={heightInputId}>Hauteur du bloc</label>
      <div className="formline">
        <input id={heightInputId} type="text" inputMode="numeric" value={heightQuery}
          disabled={loading} autoComplete="off"
          aria-describedby={heightHintId} aria-invalid={heightQuery !== "" && !validHeight}
          onChange={event => setHeightQuery(event.target.value)} />
        <button type="submit" disabled={!validHeight || loading}>Aller au bloc</button>
      </div>
      <small id={heightHintId}>Saisis une hauteur entière de 0 à {verifiedHeight?.toLocaleString("fr-FR")}.</small>
    </form>}
    {hasSnapshot && <form className="explorer-search explorer-hash-search" onSubmit={event => {
      event.preventDefault();
      if (!validHash || loading) return;
      void load(hashQuery.toLowerCase());
    }}>
      <label htmlFor={hashInputId}>Hash du bloc</label>
      <div className="formline">
        <input id={hashInputId} type="text" value={hashQuery}
          disabled={loading} autoComplete="off" autoCapitalize="none" spellCheck={false}
          aria-describedby={hashHintId} aria-invalid={hashQuery !== "" && !validHash}
          onChange={event => setHashQuery(event.target.value)} />
        <button type="submit" disabled={!validHash || loading}>Chercher par hash</button>
      </div>
      <small id={hashHintId}>Saisis le hash complet du bloc en 64 caractères hexadécimaux.</small>
    </form>}
    {hasSnapshot && <form className="explorer-search explorer-tx-search" onSubmit={event => {
      event.preventDefault();
      if (!validTxid || loading) return;
      void load({ txid: txQuery.toLowerCase() });
    }}>
      <label htmlFor={txInputId}>Identifiant de transaction (TXID)</label>
      <div className="formline">
        <input id={txInputId} type="text" value={txQuery}
          disabled={loading} autoComplete="off" autoCapitalize="none" spellCheck={false}
          aria-describedby={txHintId} aria-invalid={txQuery !== "" && !validTxid}
          onChange={event => {
            setTxQuery(event.target.value);
            setPrior(null);
            setError("");
            if (payment) {
              setFoundHeight(null);
              setPayment(null);
            }
          }} />
        <button type="submit" disabled={!validTxid || loading}>Chercher par TXID</button>
      </div>
      <small id={txHintId}>Saisis les 64 caractères hexadécimaux du paiement. Seule la chaîne active du snapshot est consultée.</small>
    </form>}
    {prior && !page && !loading && !error && <p className="warning" aria-live="polite">
      Sommet modifié. Relance la recherche par TXID pour vérifier le bloc et les confirmations de ce paiement.
    </p>}
    {error && <p className="warning" role="alert">{error}</p>}
    {page && <>
      <div className="explorer-meta">
        <span>Snapshot vérifié localement</span>
        <span>Hauteur {page.chain_height.toLocaleString("fr-FR")}</span>
      </div>
      {found && payment?.moved && <p className="warning" role="alert">Paiement retrouvé dans un autre bloc. Les confirmations ont été recalculées.</p>}
      {found && payment && <p>TXID recherché <code className="explorer-payment-id">{payment.txid}</code></p>}
      {found && <p role="status">{
        (payment
          ? `Transaction ${(payment.index + 1).toLocaleString("fr-FR")} sur ${found.tx_count.toLocaleString("fr-FR")} du bloc ${found.height.toLocaleString("fr-FR")}, `
          : `Bloc ${found.height.toLocaleString("fr-FR")} trouvé dans le snapshot. ` +
            `${found.tx_count.toLocaleString("fr-FR")} transaction${found.tx_count > 1 ? "s" : ""}, `) +
        `${confirmations.toLocaleString("fr-FR")} confirmation${confirmations > 1n ? "s" : ""}.`
      }</p>}
      <div className="explorer-table-scroll">
        <table className="explorer-table">
          <thead><tr><th>Hauteur</th><th>Hash du bloc</th><th>Transactions</th><th>Timestamp (s)</th></tr></thead>
          <tbody>{page.blocks.map(block => <tr key={block.hash}>
            <td>{block.height.toLocaleString("fr-FR")}{block.height === foundHeight && <strong> · Recherché</strong>}</td>
            <td><code title={block.hash}>{block.hash}</code></td>
            <td>{block.tx_count}</td>
            <td><code>{block.timestamp_decimal}</code></td>
          </tr>)}</tbody>
        </table>
      </div>
      {page.blocks.length === 0 && <p>Aucun bloc pour cette page du snapshot.</p>}
      <div className="explorer-pagination">
        <button type="button" disabled={loading || page.start === 0}
          onClick={() => void load(Math.max(0, page.start - LIMIT))}>
          Page précédente
        </button>
        <span>Départ : {page.start.toLocaleString("fr-FR")}</span>
        <button type="button" disabled={loading || page.next_start === null}
          onClick={() => { if (page.next_start !== null) void load(page.next_start); }}>
          Page suivante
        </button>
      </div>
      <p className="explorer-note">Le sommet d'une chaîne peut changer après une réorganisation. Les pages doivent correspondre au sommet vérifié et deux pages voisines doivent se raccorder. Aucune transaction n'est envoyée.</p>
    </>}
    {hasSnapshot && <AddressHistory key={dataDir} dataDir={dataDir}
      tip={verifiedTip} height={verifiedHeight} disabled={loading}
      onInspect={history => {
        setTxQuery(history.txid);
        void load({ txid: history.txid, history });
      }} />}
    {!hasSnapshot && <p className="explorer-empty">Connecte ton nœud pour lire les blocs et les paiements.</p>}
  </section>;
}
