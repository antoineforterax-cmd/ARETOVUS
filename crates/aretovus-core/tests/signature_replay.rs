//! Replay signed transactions captured before the Dalek upgrade.
//! No signing or secret material is needed to run these tests.

use aretovus_core::accounts::{
    AccountTransaction, ACCOUNT_TX_VERSION, HYBRID_ACCOUNT_TX_VERSION, ML_DSA_65_PUBLIC_KEY_BYTES,
    POST_QUANTUM_ACCOUNT_TX_VERSION,
};
use aretovus_core::codec::{CanonicalDecode, CanonicalEncode};
use aretovus_core::network::NetworkId;
use aretovus_core::signature::{
    verify_account_transaction, verify_account_transaction_cached, SignatureCache, SignatureError,
};

const V1: &str = include_str!("signed/v1.hex");
const V2: &str = include_str!("signed/v2.hex");
const V3: &str = include_str!("signed/v3.hex");

fn replay(input: &str) -> AccountTransaction {
    let hex: String = input.lines().collect();
    assert!(hex.is_ascii());
    assert_eq!(hex.len() % 2, 0);
    let bytes: Vec<_> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    let tx = AccountTransaction::from_canonical_bytes(&bytes).unwrap();
    assert_eq!(tx.to_canonical_bytes().unwrap(), bytes);
    tx.check_stateless().unwrap();
    verify_account_transaction(&tx).unwrap();
    tx
}

#[test]
fn original_wire_transactions_remain_valid_on_their_networks() {
    for (input, version, network) in [
        (V1, ACCOUNT_TX_VERSION, NetworkId::Regtest),
        (V2, HYBRID_ACCOUNT_TX_VERSION, NetworkId::Regtest),
        (V3, POST_QUANTUM_ACCOUNT_TX_VERSION, NetworkId::Testnet),
    ] {
        let tx = replay(input);
        assert_eq!((tx.version, tx.network), (version, network));
        let mut bytes = tx.to_canonical_bytes().unwrap();
        let last = bytes.pop().unwrap();
        assert!(AccountTransaction::from_canonical_bytes(&bytes).is_err());
        bytes.extend([last, 0]);
        assert!(AccountTransaction::from_canonical_bytes(&bytes).is_err());
    }
}

fn rejected_after_cache_hit(tx: &AccountTransaction, changed: &AccountTransaction) {
    let mut local = SignatureCache::new(1);
    for _ in 0..2 {
        local.verify(tx).unwrap();
        verify_account_transaction_cached(tx).unwrap();
    }
    let error = verify_account_transaction(changed).unwrap_err();
    for _ in 0..2 {
        assert_eq!(local.verify(changed), Err(error));
        assert_eq!(verify_account_transaction_cached(changed), Err(error));
    }
    local.verify(tx).unwrap();
    verify_account_transaction_cached(tx).unwrap();
}

#[test]
fn regtest_profiles_stay_disabled_on_testnet() {
    for input in [V1, V2] {
        let tx = replay(input);
        let mut changed = tx.clone();
        changed.network = NetworkId::Testnet;
        assert!(changed.check_stateless().is_err());
        assert_eq!(
            verify_account_transaction(&changed),
            Err(SignatureError::UnsupportedTestnetTransactionProfile)
        );
        rejected_after_cache_hit(&tx, &changed);
    }
}

#[test]
fn hybrid_requires_each_signature_and_both_original_keys() {
    let tx = replay(V2);
    let ed_signature = 32 + ML_DSA_65_PUBLIC_KEY_BYTES;
    for offset in [0, 32, ed_signature, ed_signature + 64] {
        let mut changed = tx.clone();
        changed.auth_data[offset] ^= 1;
        rejected_after_cache_hit(&tx, &changed);
    }
}

#[test]
fn noncanonical_ed25519_scalars_are_rejected() {
    for (input, start) in [(V1, 0), (V2, 32 + ML_DSA_65_PUBLIC_KEY_BYTES)] {
        let tx = replay(input);
        let mut changed = tx.clone();
        changed.auth_data[start + 32..start + 64].fill(0xff);
        rejected_after_cache_hit(&tx, &changed);
    }
}

#[test]
fn native_signature_binds_key_and_nonce_even_after_cache_hits() {
    let tx = replay(V3);
    for offset in [0, ML_DSA_65_PUBLIC_KEY_BYTES] {
        let mut changed = tx.clone();
        changed.auth_data[offset] ^= 1;
        rejected_after_cache_hit(&tx, &changed);
    }
    let mut changed = tx.clone();
    changed.nonce += 1;
    rejected_after_cache_hit(&tx, &changed);
}
