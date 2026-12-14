"""Build a disposable signed payment before WebView starts, with no GUI access to keys."""
from __future__ import annotations

from contextlib import contextmanager
import json
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time

HASH = r"[0-9a-f]{64}"


def check_proof(output: str, txid: str, block: str, tip: str) -> None:
    if len({txid, block, tip}) != 3 or not all(re.fullmatch(HASH, h) for h in (txid, block, tip)):
        raise ValueError("Invalid fixture identifiers")
    expected = (
        f"SPV verified: txid={txid} block_height=2 confirmations=2 "
        f"block={block} tip_height=3 tip={tip}"
    )
    if output.strip() != expected:
        raise ValueError("Wallet proof does not match the mined block and tip")


@contextmanager
def local_peer(node: Path, data: str, env: dict[str, str]):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        endpoint = sock.getsockname()
    peer = f"127.0.0.1:{endpoint[1]}"
    server = subprocess.Popen(
        [str(node), "testnet", "serve", "--data-dir", str(data), "--listen", peer],
        env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    try:
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            if server.poll() is not None:
                raise RuntimeError("Disposable node stopped early")
            try:
                with socket.create_connection(endpoint, timeout=0.25):
                    break
            except OSError:
                time.sleep(0.1)
        else:
            raise TimeoutError("Disposable node did not start")

        yield peer
    finally:
        if server.poll() is None:
            server.terminate()
        try:
            server.wait(timeout=10)
        except subprocess.TimeoutExpired:
            server.kill()
            server.wait(timeout=5)
            raise


def create_payment(node: Path, wallet: Path, data: Path, env: dict[str, str]) -> tuple[str, str, str]:
    def run(binary: Path, *args: str) -> str:
        result = subprocess.run(
            [str(binary), *args], env=env, stdin=subprocess.DEVNULL,
            capture_output=True, timeout=90, check=True,
        )
        return result.stdout.decode("utf-8")

    def field(name: str, output: str) -> str:
        matches = re.findall(rf"(?<!\w){name}=({HASH})\b", output)
        if len(matches) != 1:
            raise ValueError(f"Expected one {name} field")
        return matches[0]

    # Only public chain data survives in the snapshot used by the desktop.
    with tempfile.TemporaryDirectory(prefix="aretovus-payment-") as tmp:
        key = str(Path(tmp) / "fixture.aretkey")
        miner = str(Path(tmp) / "miner")
        address = field("address", run(wallet, "keygen", "--out", key, "--plain-testnet"))
        run(node, "testnet", "mine", "--data-dir", str(data), "--miner", address, "--count", "1")
        with local_peer(node, str(data), env) as peer:
            sent = run(wallet, "send", "--yes", "--key-file", key, "--to", "43" * 32,
                       "--amount", "1.00000000", "--fee", "0.00000003", "--node", peer)
            txid = field("transaction_id", sent)
            if "mempool=pending" not in sent:
                raise RuntimeError("Payment did not enter the mempool")

            def mine(height: int, count: int) -> str:
                output = run(node, "testnet", "mine", "--data-dir", miner, "--peer", peer,
                             "--miner", "42" * 32, "--count", "1")
                rows = re.findall(rf"(?m)^height={height} tip=({HASH}) .*transactions={count}\b", output)
                if len(rows) != 1:
                    raise RuntimeError("Unexpected height or transaction count")
                return rows[0]

            block = mine(2, 1)
            tip = mine(3, 0)
            proof = run(wallet, "verify", "--node", peer, "--txid", txid, "--confirmations", "2")
            check_proof(proof, txid, block, tip)
            if server.poll() is not None:
                raise RuntimeError("Disposable node exited unexpectedly")
    print("Signed fixture: wallet SPV verified one payment at height 2 with tip 3")
    return block, tip, txid


def replace_payment_chain(node: Path, bridge: Path, data: Path, env: dict[str, str]) -> str:
    """Sync four independent blocks into the existing three-block testnet."""
    def run(*args: str) -> str:
        result = subprocess.run(
            [str(node), "testnet", *args], env=env, stdin=subprocess.DEVNULL,
            capture_output=True, timeout=90, check=True,
        )
        return result.stdout.decode("utf-8")

    with tempfile.TemporaryDirectory(prefix="aretovus-branch-") as tmp:
        mined = run("mine", "--data-dir", tmp, "--miner", "72" * 32, "--count", "4")
        tips = re.findall(rf"(?m)^height=4 tip=({HASH}) .*transactions=0\b", mined)
        if len(tips) != 1:
            raise RuntimeError("Missing independent four-block branch")
        tip = tips[0]
        with local_peer(node, tmp, env) as peer:
            synced = run("sync", "--data-dir", str(data), "--peer", peer)
            if f"peer sync complete: peer={peer} accepted=4 height=4 tip={tip}" not in synced.splitlines():
                raise RuntimeError("Sync did not select the independent branch")

    result = subprocess.run(
        [str(bridge), "--data-dir", str(data)], input=b'{"schema_version":1,"method":"status"}',
        env=env, capture_output=True, check=True, timeout=30,
    )
    status = json.loads(result.stdout)
    if (status.get("height"), status.get("known_blocks"), status.get("tip")) != (4, 8, tip):
        raise RuntimeError("Expected genesis and both branches in the same snapshot")
    return tip
