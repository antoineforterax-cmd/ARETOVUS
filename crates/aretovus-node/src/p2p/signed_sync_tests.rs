//! Signed Testnet-format blocks on a private, fixed-difficulty fixture.
use super::*;
use aretovus_core::{
    accounts::{ML_DSA_65_PUBLIC_KEY_BYTES, POST_QUANTUM_AUTH_BYTES},
    amount::Amount,
    signature::post_quantum_account_id,
    state::AccountLedger,
};
use ml_dsa::{Keypair, MlDsa65, Signer, SigningKey};
use std::sync::mpsc;

const SENDERS: u64 = 10;
const RECIPIENT: AccountId = AccountId([0x33; 32]);

fn units(n: u64) -> Amount {
    Amount::from_units(n).unwrap()
}

fn payment(key: &SigningKey<MlDsa65>, nonce: u64) -> AccountTransaction {
    let public = key.verifying_key().encode();
    let mut tx = AccountTransaction {
        version: POST_QUANTUM_ACCOUNT_TX_VERSION,
        network: NetworkId::Testnet,
        sender: post_quantum_account_id(public.as_slice()),
        nonce,
        recipient: RECIPIENT,
        amount: units(5),
        fee: units(1),
        auth_data: vec![0; POST_QUANTUM_AUTH_BYTES],
    };
    tx.auth_data[..ML_DSA_65_PUBLIC_KEY_BYTES].copy_from_slice(public.as_slice());
    let signature = key.sign(tx.signing_digest().unwrap().as_bytes()).encode();
    tx.auth_data[ML_DSA_65_PUBLIC_KEY_BYTES..].copy_from_slice(signature.as_slice());
    tx
}

// The listener is private to this test. Dropping the sender also stops it on error.
fn transfer(
    source: AccountForkChain,
    receiver: &mut AccountForkChain,
    root: &Path,
    expected: usize,
) -> (AccountForkChain, usize) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let (stop, stopped) = mpsc::channel::<()>();
    let server_dir = root.join("source");
    let server = thread::spawn(move || {
        let chain = Mutex::new(source);
        let pool = Mutex::new(Mempool::default());
        let mut sessions = 0;
        while matches!(stopped.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            match listener.accept() {
                Ok((stream, _)) => {
                    handle_peer_shared(stream, &chain, &pool, &server_dir, &[]).unwrap();
                    sessions += 1;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("signed sync accept: {e}"),
            }
        }
        (chain.into_inner().unwrap(), sessions)
    });
    let dir = root.join("receiver");
    let result = sync_from_peer_with_request_limit(address, receiver, &dir, true, 4);
    drop(stop);
    let (source, sessions) = server.join().unwrap();
    assert_eq!(result.unwrap(), expected);
    assert!(sessions > 0, "sync did not contact the source");
    assert_eq!(receiver.tip_hash(), source.tip_hash());
    assert_eq!(receiver.state(), source.state());
    (source, sessions)
}

#[test]
fn signed_tcp_replay_preserves_all_accounts() {
    // Public, deterministic seeds. No wallet files or external addresses.
    let (half, per_sender) = match std::env::var("ARETOVUS_SIGNED_TCP") {
        Ok(mode) if mode == "full" => (50_u64, 10_u64),
        Err(std::env::VarError::NotPresent) => (1, 1),
        _ => panic!("invalid signed TCP test mode"),
    };
    let mut initial = AccountLedger::new(NetworkId::Testnet);
    let mut keys = Vec::new();
    for index in 0..SENDERS {
        let mut seed = ml_dsa::Seed::default();
        seed[0] = index as u8;
        let key = SigningKey::<MlDsa65>::from_seed(&seed);
        let id = post_quantum_account_id(key.verifying_key().encode().as_slice());
        initial.credit_issuance(id, units(10_000)).unwrap();
        keys.push((id, key));
    }
    assert_eq!(initial.account_count(), SENDERS as usize);
    let genesis = AccountBlock::build(NetworkId::Testnet, Hash256::ZERO, 1, 0, vec![]).unwrap();
    let mut source = AccountForkChain::new(genesis, 0, initial.clone()).unwrap();
    let mut receiver = source.clone();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pid = std::process::id();
    let root = std::env::temp_dir().join(format!("aretovus-signed-tcp-{pid}-{stamp}"));
    std::fs::create_dir(&root).unwrap();
    let mut total_sessions = 0;
    for phase in 1..=2 {
        for height in (phase - 1) * half..phase * half {
            let mut payments = Vec::new();
            for offset in 0..per_sender {
                for (_, key) in &keys {
                    payments.push(payment(key, height * per_sender + offset));
                }
            }
            let parent = source.tip_hash();
            let block = AccountBlock::build(NetworkId::Testnet, parent, height + 2, 0, payments);
            source.submit(block.unwrap()).unwrap();
        }
        let (returned, sessions) = transfer(source, &mut receiver, &root, half as usize);
        source = returned;
        if half == 50 {
            assert!(sessions > 1, "expected TCP session rollover");
        }
        total_sessions += sessions;
        drop(receiver);
        let dir = root.join("receiver");
        receiver = aretovus_storage::load_latest_snapshot(dir, initial.clone()).unwrap();
        assert_eq!(receiver.tip_hash(), source.tip_hash());
        assert_eq!(receiver.height(), phase * half);
        assert_eq!(receiver.known_block_count(), (phase * half + 1) as usize);
        let state = receiver.state();
        assert_eq!(state, source.state());
        let sent = phase * half * per_sender;
        for (id, _) in &keys {
            let account = state.account(*id);
            assert_eq!(account.next_nonce, sent);
            assert_eq!(account.balance, units(10_000 - 6 * sent));
        }
        assert_eq!(state.account(RECIPIENT).balance, units(5 * sent * SENDERS));
        assert_eq!(state.total_issued(), units(10_000 * SENDERS));
    }
    // A third sync must not reapply any payment already restored from disk.
    let before = receiver.state().clone();
    transfer(source, &mut receiver, &root, 0);
    assert_eq!(receiver.state(), &before);
    std::fs::remove_dir_all(root).unwrap();
    let count = 2 * half * per_sender * SENDERS;
    println!("signed TCP: senders={SENDERS} payments={count} restores=2 reapplied=0");
    println!("TCP sessions in first two transfers: {total_sessions}");
}
