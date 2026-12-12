//! Synthetic public test key for the hosted Windows access-control check.
#![cfg(windows)]

use aretovus_wallet::WalletKey;
use std::{fs, path::PathBuf};

#[test]
#[ignore = "requires an isolated, preconfigured Windows ACL test directory"]
fn create_acl_fixture() {
    let dir = PathBuf::from(std::env::var_os("ARETOVUS_ACL_FIXTURE").unwrap());
    assert!(dir.is_dir());
    let key = WalletKey::from_seed_bytes([0x48; 32]);
    key.save_plain_testnet_file(&dir.join("plain.aretkey"))
        .unwrap();
    key.save_encrypted_testnet_file(&dir.join("encrypted.aretkey"), "synthetic test only")
        .unwrap();
    key.save_recovery_file(&dir.join("recovery.txt")).unwrap();
    for name in ["plain.aretkey", "encrypted.aretkey", "recovery.txt"] {
        assert!(!fs::read(dir.join(name)).unwrap().is_empty());
    }
}
