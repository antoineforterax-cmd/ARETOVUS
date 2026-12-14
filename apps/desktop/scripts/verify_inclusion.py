"""Offline testnet inclusion verifier. Trust the four external anchors, never the file."""
import argparse
import hashlib
import json
import re
import sys

FIELDS = {"schema_version", "network", "read_only", "status", "txid", "block_hash",
          "header", "index", "leaf_count", "siblings"}
MAX_BYTES = 2048


def digest(tag: bytes, data: bytes) -> bytes:
    return hashlib.sha256(bytes([len(tag)]) + tag + data).digest()


def decode(value, size=32):
    if not isinstance(value, str) or not re.fullmatch(r"[a-f0-9]{%d}" % (2 * size), value):
        raise ValueError("Invalid hex field")
    return bytes.fromhex(value)


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate field")
    return result


def check_withdrawal(raw: bytes, tip: str, txid: str) -> None:
    decode(tip)
    decode(txid)
    if len(raw) > MAX_BYTES:
        raise ValueError("Oversized response")
    p = json.loads(raw.decode("ascii"), object_pairs_hook=unique)
    expected = {
        "schema_version": 1, "network": "testnet", "read_only": True,
        "source": "aretovus-native-explorer", "status": "not_found",
        "chain_tip": tip, "chain_height": 4, "txid": txid,
    }
    if p != expected or any(type(p[k]) is not type(v) for k, v in expected.items()):
        raise ValueError("Unexpected result after four-block replacement")


def verify(raw: bytes, txid: str, block: str, index: int, count: int) -> None:
    if len(raw) > MAX_BYTES or type(index) is not int or type(count) is not int:
        raise ValueError("Invalid bounds")
    if not 0 <= index < count <= 10_000:
        raise ValueError("Invalid position")
    try:
        p = json.loads(raw.decode("ascii"), object_pairs_hook=unique)
    except RecursionError as exc:
        raise ValueError("Nested proof") from exc
    if (type(p) is not dict or set(p) != FIELDS or p["network"] != "testnet"
            or p["status"] != "included" or p["read_only"] is not True
            or type(p["schema_version"]) is not int or p["schema_version"] != 1
            or type(p["index"]) is not int or type(p["leaf_count"]) is not int
            or (p["txid"], p["block_hash"], p["index"], p["leaf_count"]) != (txid, block, index, count)):
        raise ValueError("Unexpected proof or anchor")
    header = decode(p["header"], 117)
    if (header[:5] != bytes.fromhex("0000000102")
            or digest(b"ARETOVUS/exp/v0/block-header", header) != decode(block)):
        raise ValueError("Wrong block header")
    siblings = p["siblings"]
    if not isinstance(siblings, list) or len(siblings) != (count - 1).bit_length():
        raise ValueError("Wrong path length")
    current = digest(b"ARETOVUS/exp/v1/merkle-leaf", decode(txid))
    for encoded in siblings:
        sibling = decode(encoded)
        odd_end = index % 2 == 0 and index + 1 == count
        if (sibling == current) != odd_end:
            raise ValueError("Non-canonical duplicate")
        pair = sibling + current if index % 2 else current + sibling
        current = digest(b"ARETOVUS/exp/v1/merkle-node", pair)
        index //= 2
        count = (count + 1) // 2
    if current != header[69:101]:
        raise ValueError("Merkle root mismatch")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--txid", required=True)
    parser.add_argument("--block", required=True)
    parser.add_argument("--index", type=int, required=True)
    parser.add_argument("--count", type=int, required=True)
    args = parser.parse_args()
    try:
        verify(sys.stdin.buffer.read(MAX_BYTES + 1), args.txid, args.block, args.index, args.count)
    except ValueError:
        sys.exit("Invalid testnet inclusion proof")
    print("Included in the supplied testnet block. Active chain and finality not checked.")
