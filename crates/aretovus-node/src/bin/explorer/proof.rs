//! Inclusion relative to a specific local block, never a promise of finality.
use std::fmt::Write;

use aretovus_consensus::{account_block::AccountBlock, experimental::MAX_BLOCK_TXS};
use aretovus_core::{
    codec::CanonicalEncode,
    hash::Hash256,
    merkle::{merkle_proof, verify_merkle_proof, MerkleProof},
};

const INVALID: &str = "verification_failed";

pub(super) fn checked_path(
    block: &AccountBlock,
    txid: Hash256,
    index: usize,
) -> Result<MerkleProof, &'static str> {
    let count = block.transactions.len();
    if index >= count || count > MAX_BLOCK_TXS {
        return Err(INVALID);
    }
    let ids = block
        .transactions
        .iter()
        .map(|tx| tx.txid().map_err(|_| INVALID))
        .collect::<Result<Vec<_>, _>>()?;
    if ids[index] != txid {
        return Err(INVALID);
    }
    let proof = merkle_proof(&ids, index).map_err(|_| INVALID)?;
    if proof.index as usize != index
        || proof.leaf_count as usize != count
        || !verify_merkle_proof(txid, &proof, block.header.tx_merkle_root)
    {
        return Err(INVALID);
    }
    Ok(proof)
}

pub(super) fn export(
    block: &AccountBlock,
    txid: Hash256,
    block_hash: Hash256,
    proof: &MerkleProof,
) -> Result<String, &'static str> {
    let bytes = block.header.to_canonical_bytes().map_err(|_| INVALID)?;
    let mut header = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(header, "{byte:02x}").map_err(|_| "render_failed")?;
    }
    let mut out = format!(
        "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
         \"status\":\"included\",\"txid\":\"{txid}\",\"block_hash\":\"{block_hash}\",\
         \"header\":\"{header}\",\"index\":{},\"leaf_count\":{},\"siblings\":[",
        proof.index, proof.leaf_count
    );
    for (i, sibling) in proof.siblings.iter().enumerate() {
        if i != 0 {
            out.push(',');
        }
        write!(out, "\"{sibling}\"").map_err(|_| "render_failed")?;
    }
    out.push_str("]}");
    Ok(out)
}

#[test]
fn three_leaf_vector_matches_offline_reader() {
    let ids = [0u8, 1, 2].map(|n| {
        let mut bytes = [0; 32];
        bytes[31] = n;
        Hash256::from_bytes(bytes)
    });
    let hex = "8f00e74238c07c0b7697b9e2ec0725e76f712133c93e58e967393125c0f651d0";
    let root = super::parse_hash(hex).unwrap();
    let mut path = merkle_proof(&ids, 2).unwrap();
    assert!(verify_merkle_proof(ids[2], &path, root));
    path.siblings[0] = Hash256::ZERO;
    assert!(!verify_merkle_proof(ids[2], &path, root));
}
