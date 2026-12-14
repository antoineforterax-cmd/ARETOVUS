"""Cross-check the proof reader with independently constructed, ordered trees."""
import hashlib
import json
import unittest

from verify_inclusion import check_withdrawal, verify


def tagged(name, data):
    tag = ("ARETOVUS/exp/" + name).encode()
    return hashlib.sha256(len(tag).to_bytes(1, "big") + tag + data).digest()


def fixture(count, index):
    ids = [i.to_bytes(32, "big") for i in range(count)]
    nodes = [tagged("v1/merkle-leaf", tx) for tx in ids]
    siblings = []
    pos = index
    while len(nodes) > 1:
        if len(nodes) % 2:
            nodes.append(nodes[-1])
        siblings.append(nodes[pos ^ 1].hex())
        nodes = [tagged("v1/merkle-node", a + b) for a, b in zip(nodes[::2], nodes[1::2])]
        pos >>= 1
    header = bytes.fromhex("0000000102") + bytes(64) + nodes[0] + bytes(16)
    return dict(schema_version=1, network="testnet", read_only=True, status="included",
                txid=ids[index].hex(), block_hash=tagged("v0/block-header", header).hex(),
                header=header.hex(), index=index, leaf_count=count, siblings=siblings)


def anchors(p):
    return p["txid"], p["block_hash"], p["index"], p["leaf_count"]


def wire(p):
    return json.dumps(p, separators=(",", ":")).encode()


class Inclusion(unittest.TestCase):
    def test_four_block_replacement(self):
        tip, txid = "ab" * 32, "cd" * 32
        p = dict(schema_version=1, network="testnet", read_only=True, source="aretovus-native-explorer",
                 status="not_found", chain_tip=tip, chain_height=4, txid=txid)
        check_withdrawal(wire(p), tip, txid)
        for data in (wire(dict(p, chain_height=4.0)), wire(dict(p, read_only=1)),
                     wire(dict(p, schema_version=True)), wire(dict(p, chain_tip=txid)),
                     b'{"status":"included",' + wire(p)[1:]):
            with self.assertRaises(ValueError):
                check_withdrawal(data, tip, txid)

    def test_three_leaf_vector(self):
        p = fixture(3, 2)
        self.assertEqual(p["header"][138:202],
                         "8f00e74238c07c0b7697b9e2ec0725e76f712133c93e58e967393125c0f651d0")
        verify(wire(p), *anchors(p))

    def test_positions(self):
        for count in range(1, 34):
            for index in range(count):
                p = fixture(count, index)
                verify(wire(p), *anchors(p))
                for i in range(len(p["siblings"])):
                    bad = p["siblings"].copy()
                    bad[i] = "00" * 32
                    with self.assertRaises(ValueError):
                        verify(wire(dict(p, siblings=bad)), *anchors(p))
        for index in (0, 9999):
            p = fixture(10000, index)
            verify(wire(p), *anchors(p))

    def test_shape_and_binding(self):
        p = fixture(3, 2)
        for key, value in (("index", True), ("leaf_count", 3.0), ("network", "mainnet"),
                           ("txid", "00" * 32), ("block_hash", "00" * 32), ("status", "not_found"),
                           ("read_only", 1), ("extra", None), ("schema_version", True),
                           ("header", "00" * 117), ("siblings", p["siblings"][1:]),
                           ("siblings", p["siblings"] + ["00" * 32])):
            with self.assertRaises(ValueError):
                verify(wire(dict(p, **{key: value})), *anchors(p))
        for data in (wire(p)[:-1], wire(p) + bytes(2048), b'{"index":2,' + wire(p)[1:],
                     b"[" * 1010 + b"]" * 1010, b"null", b"[]"):
            with self.assertRaises(ValueError):
                verify(data, *anchors(p))

    def test_duplicate_tail_cannot_create_phantom_position(self):
        p = fixture(3, 2)
        # Reinterpreting the odd padding as a fourth transfer gives the same root.
        for position in (2, 3):
            forged = dict(p, index=position, leaf_count=4)
            with self.assertRaises(ValueError):
                verify(wire(forged), *anchors(forged))


if __name__ == "__main__":
    unittest.main()
