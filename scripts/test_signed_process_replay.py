"""Disposable loopback test: send, mine, copy, restart offline and verify."""
from contextlib import contextmanager
from pathlib import Path
import re
import subprocess
import tempfile

from testnet_partitions import state
from testnet_smoke import ROOT, free_address, run_node, run_wallet, wait_listening

NODE = ROOT / "target/release/aretovus-node"
WALLET = ROOT / "target/release/aretovus-wallet"
SINK = "43" * 32
MINER = "42" * 32
UNIT = 100_000_000
FEE = 3
PER_SENDER = 4


def require(condition, reason):
    if not condition:
        raise AssertionError(reason)


@contextmanager
def serve(directory, log):
    address = free_address()
    peer = f"{address[0]}:{address[1]}"
    with log.open("w", encoding="utf-8") as stream:
        child = subprocess.Popen(
            [str(NODE), "testnet", "serve", "--data-dir", str(directory), "--listen", peer],
            cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT, text=True,
        )
        try:
            wait_listening(child, address, log)
            yield peer
            require(child.poll() is None, "server exited during test")
        finally:
            if child.poll() is None:
                child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait(timeout=5)
                raise


def account(peer, address):
    reply = run_wallet(WALLET, "account", "--node", peer, "--address", address)
    m = re.search(r"address=([a-f0-9]{64}) pending_adjusted_balance=(\d+)\.(\d{8}) next_nonce=(\d+)", reply)
    require(m and m[1] == address, "account response missing or mismatched")
    return int(m[2]) * UNIT + int(m[3]), int(m[4])


def verify_accounts(peer, balances, count):
    for address, start in balances.items():
        expected = start - count * (UNIT + FEE), count
        require(account(peer, address) == expected, "sender balance or nonce mismatch")
    require(account(peer, SINK) == (count * len(balances) * UNIT, 0), "recipient mismatch")


def check_inclusion(proof, txid, height, block_tips, expected):
    confirmations = expected["height"] - height + 1
    line = (
        f"SPV verified: txid={txid} block_height={height} confirmations={confirmations} "
        f"block={block_tips[height]} tip_height={expected['height']} tip={expected['tip']}"
    )
    require([row for row in proof.splitlines() if row.startswith("SPV verified:")] == [line],
            "proof differs from the mined transaction, block or tip")


def main():
    with tempfile.TemporaryDirectory(prefix="aretovus-signed-") as tmp:
        base = Path(tmp)
        source, copy = base / "source", base / "copy"
        keys = {}
        for i in range(4):
            path = base / f"demo-{i}.aretkey"
            out = run_wallet(WALLET, "keygen", "--out", str(path), "--plain-testnet")
            address = re.search(r"address=([a-f0-9]{64})", out)[1]
            require(address not in keys and address not in (MINER, SINK), "unexpected address")
            keys[address] = str(path)
            run_node(NODE, "testnet", "mine", "--data-dir", str(source),
                     "--miner", address, "--count", "1")
        inclusions = {}
        block_tips = {}
        with serve(source, base / "source.log") as peer:
            balances = {address: account(peer, address)[0] for address in keys}
            verify_accounts(peer, balances, 0)
            for batch in range(2):
                for _ in range(PER_SENDER // 2):
                    for key in keys.values():
                        out = run_wallet(WALLET, "send", "--yes", "--key-file", key,
                                         "--to", SINK, "--amount", "1.00000000",
                                         "--fee", "0.00000003", "--node", peer)
                        txid = re.search(r"transaction_id=([a-f0-9]{64})", out)[1]
                        require(txid not in inclusions and "mempool=pending" in out, "not a new pending payment")
                        inclusions[txid] = 5 + batch
                mined = run_node(NODE, "testnet", "mine", "--data-dir", str(base / "miner"),
                                 "--peer", peer, "--miner", MINER, "--count", "1")
                require(re.search(r"\btransactions=8\b", mined), "incomplete payment block")
                verify_accounts(peer, balances, (batch + 1) * 2)
                run_node(NODE, "testnet", "sync", "--data-dir", str(copy), "--peer", peer)
                expected = state(NODE, source)
                require(expected["height"] == 5 + batch and state(NODE, copy) == expected, "divergent sync")
                block_tips[5 + batch] = expected["tip"]
                print(f"confirmed batch={batch + 1} payments={len(inclusions)} height={expected['height']}", flush=True)
        require(len(inclusions) == 16, "missing transactions")
        # No source process or outgoing peer is available during either restart.
        verified = 0
        for n in range(2):
            with serve(copy, base / f"restart-{n}.log") as peer:
                verify_accounts(peer, balances, PER_SENDER)
                for txid, height in sorted(inclusions.items()):
                    status = run_wallet(WALLET, "status", "--node", peer, "--txid", txid)
                    require("Confirmed" in status, "confirmation lost")
                    proof = run_wallet(WALLET, "verify", "--node", peer, "--txid", txid,
                                       "--confirmations", "1")
                    check_inclusion(proof, txid, height, block_tips, expected)
                    verified += 1
            require(state(NODE, copy) == expected, "disk changed on restart")
        require(verified == 32, "incomplete SPV replay")
        print(f"PASS senders=4 mined_payments=16 offline_starts=2 verified_proofs={verified}")


if __name__ == "__main__":
    main()
