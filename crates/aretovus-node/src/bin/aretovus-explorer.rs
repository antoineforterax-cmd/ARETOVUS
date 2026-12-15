//! ARETOVUS V2/V5: strictly bounded canonical block page from a verified
//! LOCAL testnet snapshot. No HTTP, P2P sessions, keys or consensus writes.
use std::{env, fmt::Write as FmtWrite, path::PathBuf, process};

use aretovus_consensus::{
    account_fork_chain::AccountForkChain,
    reward::RewardParams,
    testnet::{testnet_genesis_block, TESTNET_DIFFICULTY, TESTNET_INITIAL_BITS, TESTNET_TREASURY},
};
use aretovus_core::{
    hash::{Hash256, HASH_LEN},
    network::NetworkId,
    state::AccountLedger,
};
use aretovus_storage::load_latest_snapshot;

#[path = "explorer/history.rs"]
mod history;
#[path = "explorer/proof.rs"]
mod proof;

const MAX_PAGE: usize = 20;

#[derive(Debug)]
struct Options {
    data_dir: PathBuf,
    selection: PageSelection,
    limit: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum PageSelection {
    Start(u64),
    Hash(Hash256),
    Txid(Hash256),
    Proof(Hash256),
    Payment(Hash256),
    History(history::Query),
}

fn parse_hash(value: &str) -> Result<Hash256, &'static str> {
    if value.len() != 2 * HASH_LEN
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("invalid_hash");
    }
    let mut bytes = [0; HASH_LEN];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte =
            u8::from_str_radix(&value[index * 2..index * 2 + 2], 16).map_err(|_| "invalid_hash")?;
    }
    Ok(Hash256::from_bytes(bytes))
}

fn parse_options<I: Iterator<Item = std::ffi::OsString>>(args: I) -> Result<Options, &'static str> {
    let mut data_dir = None;
    let mut selection = None;
    let mut limit = None;
    let mut args = args;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--data-dir") if data_dir.is_none() => {
                data_dir = Some(PathBuf::from(args.next().ok_or("invalid_arguments")?));
            }
            Some("--start") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_start")?;
                if value.is_empty() || !value.bytes().all(|x| x.is_ascii_digit()) {
                    return Err("invalid_start");
                }
                selection = Some(PageSelection::Start(
                    value.parse::<u64>().map_err(|_| "invalid_start")?,
                ));
            }
            Some("--hash") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_hash")?;
                selection = Some(PageSelection::Hash(parse_hash(value)?));
            }
            Some("--txid") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_txid")?;
                selection = Some(PageSelection::Txid(
                    parse_hash(value).map_err(|_| "invalid_txid")?,
                ));
            }
            Some("--payment") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_txid")?;
                let id = parse_hash(value).map_err(|_| "invalid_txid")?;
                selection = Some(PageSelection::Payment(id));
            }
            Some("--proof") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_txid")?;
                selection = Some(PageSelection::Proof(
                    parse_hash(value).map_err(|_| "invalid_txid")?,
                ));
            }
            Some("--history") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_history")?;
                selection = Some(PageSelection::History(history::parse(value)?));
            }
            Some("--limit") if limit.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_limit")?;
                if value.is_empty() || !value.bytes().all(|x| x.is_ascii_digit()) {
                    return Err("invalid_limit");
                }
                let n = value.parse::<usize>().map_err(|_| "invalid_limit")?;
                if !(1..=MAX_PAGE).contains(&n) {
                    return Err("invalid_limit");
                }
                limit = Some(n);
            }
            _ => return Err("invalid_arguments"),
        }
    }
    let data_dir = data_dir.ok_or("invalid_arguments")?;
    if !data_dir.is_dir() {
        return Err("invalid_data_dir");
    }
    Ok(Options {
        data_dir,
        selection: selection.unwrap_or(PageSelection::Start(0)),
        limit: limit.unwrap_or(10),
    })
}

fn require_native_identity(chain: &AccountForkChain) -> Result<(), &'static str> {
    let expected = testnet_genesis_block()
        .header
        .hash()
        .map_err(|_| "verification_failed")?;
    let actual = chain
        .blocks()
        .next()
        .ok_or("verification_failed")?
        .header
        .hash()
        .map_err(|_| "verification_failed")?;
    if expected != actual
        || chain.initial_difficulty_bits() != TESTNET_INITIAL_BITS
        || chain.difficulty_params() != TESTNET_DIFFICULTY
        || chain.reward_params() != RewardParams::experimental_testnet(TESTNET_TREASURY)
    {
        return Err("verification_failed");
    }
    Ok(())
}

struct TransactionMatch {
    txid: Hash256,
    block_hash: Hash256,
    index: usize,
}

fn render_page(
    chain: &AccountForkChain,
    start: u64,
    limit: usize,
    transaction: Option<TransactionMatch>,
) -> Result<String, &'static str> {
    let mut result = format!(
        "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
         \"source\":\"aretovus-native-explorer\",\"status\":\"verified_local\",\
         \"chain_tip\":\"{}\",\"chain_height\":{},\"start\":{},\"blocks\":[",
        chain.tip_hash(),
        chain.height(),
        start
    );
    let mut count = 0u64;
    for block in chain.canonical_block_page(start, limit) {
        let hash = block.header.hash().map_err(|_| "verification_failed")?;
        if count != 0 {
            result.push(',');
        }
        let height = start.checked_add(count).ok_or("invalid_start")?;
        write!(
            result,
            "{{\"height\":{height},\"hash\":\"{hash}\",\"parent\":\"{}\",\
             \"timestamp\":{},\"nonce\":{},\"tx_count\":{},\
             \"merkle_root\":\"{}\"}}",
            block.header.prev_hash,
            block.header.timestamp,
            block.header.nonce,
            block.transactions.len(),
            block.header.tx_merkle_root,
        )
        .map_err(|_| "render_failed")?;
        count += 1;
    }
    result.push_str("],\"next_start\":");
    let next = start.checked_add(count);
    if count == 0 || next.is_none_or(|n| n > chain.height()) {
        result.push_str("null");
    } else if let Some(next) = next {
        write!(result, "{next}").map_err(|_| "render_failed")?;
    }
    if let Some(found) = transaction {
        write!(
            result,
            ",\"transaction\":{{\"txid\":\"{}\",\"block_hash\":\"{}\",\"index\":{}}}",
            found.txid, found.block_hash, found.index
        )
        .map_err(|_| "render_failed")?;
    }
    result.push('}');
    Ok(result)
}

fn not_found(chain: &AccountForkChain, txid: Option<Hash256>) -> String {
    let query = txid
        .map(|id| format!(",\"txid\":\"{id}\""))
        .unwrap_or_default();
    format!(
        "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
         \"source\":\"aretovus-native-explorer\",\"status\":\"not_found\",\
         \"chain_tip\":\"{}\",\"chain_height\":{}{query}}}",
        chain.tip_hash(),
        chain.height()
    )
}

fn render_selection(
    chain: &AccountForkChain,
    selection: PageSelection,
    limit: usize,
) -> Result<String, &'static str> {
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err("invalid_limit");
    }
    let (start, transaction) = match selection {
        PageSelection::History(query) => return history::render(chain, query, limit),
        PageSelection::Start(start) => (start, None),
        PageSelection::Hash(hash) => match chain.canonical_block_height(hash) {
            Some(height) => (height - height % limit as u64, None),
            None => return Ok(not_found(chain, None)),
        },
        PageSelection::Txid(txid) | PageSelection::Proof(txid) | PageSelection::Payment(txid) => {
            let Some((height, index, block)) = chain.canonical_transaction(txid) else {
                return Ok(not_found(chain, Some(txid)));
            };
            let path = proof::checked_path(block, txid, index)?;
            let block_hash = block.header.hash().map_err(|_| "verification_failed")?;
            if matches!(selection, PageSelection::Payment(_)) {
                let tx = block.transactions.get(index).ok_or("verification_failed")?;
                if tx.version != aretovus_core::accounts::POST_QUANTUM_ACCOUNT_TX_VERSION {
                    return Err("unsupported_payment_version");
                }
                let confirmations = chain
                    .height()
                    .checked_sub(height)
                    .and_then(|depth| depth.checked_add(1))
                    .ok_or("verification_failed")?;
                let tip = chain.tip_hash();
                let top = chain.height();
                let sender = Hash256::from_bytes(tx.sender.0);
                let recipient = Hash256::from_bytes(tx.recipient.0);
                let nonce = tx.nonce;
                let amount = tx.amount.to_units();
                let fee = tx.fee.to_units();
                return Ok(format!(
                    "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
                     \"source\":\"aretovus-native-explorer\",\"status\":\"verified_local\",\
                     \"chain_tip\":\"{tip}\",\"chain_height\":{top},\"txid\":\"{txid}\",\
                     \"block_hash\":\"{block_hash}\",\"height\":{height},\"index\":{index},\
                     \"confirmations\":{confirmations},\"sender\":\"{sender}\",\
                     \"recipient\":\"{recipient}\",\"nonce\":\"{nonce}\",\
                     \"signature_type\":\"ML-DSA-65\",\"amount_units\":\"{amount}\",\
                     \"fee_units\":\"{fee}\"}}"
                ));
            }
            if matches!(selection, PageSelection::Proof(_)) {
                return proof::export(block, txid, block_hash, &path);
            }
            (
                height - height % limit as u64,
                Some(TransactionMatch {
                    txid,
                    block_hash,
                    index,
                }),
            )
        }
    };
    render_page(chain, start, limit, transaction)
}

fn run() -> Result<String, &'static str> {
    let opts = parse_options(env::args_os().skip(1))?;
    let chain = load_latest_snapshot(&opts.data_dir, AccountLedger::new(NetworkId::Testnet))
        .map_err(|_| "verification_failed")?;
    require_native_identity(&chain)?;
    render_selection(&chain, opts.selection, opts.limit)
}

fn main() {
    match run() {
        Ok(page) => println!("{page}"),
        Err(code) => {
            // Do not print arbitrary paths, snapshot errors, key data or backtraces.
            println!("{{\"schema_version\":1,\"status\":\"error\",\"code\":\"{code}\",\"read_only\":true}}");
            process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aretovus_consensus::{account_block::AccountBlock, proof_of_work::mine_nonce};
    use aretovus_core::accounts::AccountId;
    use std::ffi::OsString;

    fn parse(args: &[&str]) -> Result<(PageSelection, usize), &'static str> {
        let result = parse_options(args.iter().map(|x| OsString::from(*x)))?;
        Ok((result.selection, result.limit))
    }

    #[test]
    fn parser_never_allows_unbounded_pages_or_unknown_options() {
        let cwd = std::env::current_dir().unwrap();
        let folder = cwd.to_string_lossy().into_owned();
        assert_eq!(
            parse(&["--data-dir", &folder, "--start", "23", "--limit", "20"]),
            Ok((PageSelection::Start(23), 20))
        );
        assert_eq!(
            parse(&["--data-dir", &folder]),
            Ok((PageSelection::Start(0), 10))
        );
        for args in [
            vec!["--data-dir", &folder, "--limit", "0"],
            vec!["--data-dir", &folder, "--limit", "21"],
            vec!["--data-dir", &folder, "--limit", "-1"],
            vec!["--data-dir", &folder, "--start", "-1"],
            vec!["--data-dir", &folder, "--start", "1.1"],
            vec!["--data-dir", &folder, "--start", "18446744073709551616"],
            vec!["--data-dir", &folder, "--start", "0", "--start", "2"],
            vec!["--data-dir", &folder, "--peer", "127.0.0.1:18444"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }

    fn testnet_chain() -> AccountForkChain {
        AccountForkChain::new_with_protocol_params(
            testnet_genesis_block(),
            TESTNET_INITIAL_BITS,
            TESTNET_DIFFICULTY,
            RewardParams::experimental_testnet(TESTNET_TREASURY),
            AccountLedger::new(NetworkId::Testnet),
        )
        .unwrap()
    }

    #[test]
    fn hash_arguments_accept_only_one_canonical_hex_selector() {
        let folder = std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let hash = "ab".repeat(HASH_LEN);
        assert_eq!(
            parse(&["--data-dir", &folder, "--hash", &hash]),
            Ok((
                PageSelection::Hash(Hash256::from_bytes([0xab; HASH_LEN])),
                10
            ))
        );
        for invalid in [
            "a".repeat(63),
            "a".repeat(65),
            "A".repeat(64),
            "g".repeat(64),
            "é".repeat(32),
            format!("+{}", "a".repeat(63)),
        ] {
            assert_eq!(
                parse(&["--data-dir", &folder, "--hash", &invalid]),
                Err("invalid_hash"),
            );
        }
        for options in [
            vec!["--hash"],
            vec!["--hash", &hash, "--hash", &hash],
            vec!["--hash", &hash, "--start", "0"],
            vec!["--start", "0", "--hash", &hash],
        ] {
            let mut args = vec!["--data-dir", &folder];
            args.extend(options);
            assert_eq!(parse(&args), Err("invalid_arguments"));
        }
    }

    #[test]
    fn only_verified_canonical_genesis_is_emitted() {
        let chain = testnet_chain();
        require_native_identity(&chain).unwrap();
        let page = render_selection(&chain, PageSelection::Start(0), 20).unwrap();
        assert!(page.contains("\"chain_height\":0"));
        assert!(page.contains("\"height\":0"));
        assert!(page.contains("\"next_start\":null"));
        assert!(render_selection(&chain, PageSelection::Start(99), 20)
            .unwrap()
            .contains("\"blocks\":[]"));
        assert_eq!(
            render_selection(&chain, PageSelection::Start(0), 21),
            Err("invalid_limit")
        );
    }

    #[test]
    fn hash_lookup_returns_the_aligned_page_or_a_snapshot_bound_miss() {
        let chain = testnet_chain();
        let tip = chain.tip_hash();
        assert_eq!(
            render_selection(&chain, PageSelection::Hash(tip), 10),
            render_selection(&chain, PageSelection::Start(0), 10),
        );
        assert_eq!(
            render_selection(&chain, PageSelection::Hash(Hash256::ZERO), 10).unwrap(),
            format!(
                "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
                 \"source\":\"aretovus-native-explorer\",\"status\":\"not_found\",\
                 \"chain_tip\":\"{tip}\",\"chain_height\":0}}"
            ),
        );
        assert_eq!(
            render_selection(&chain, PageSelection::Hash(tip), 0),
            Err("invalid_limit")
        );
    }

    fn mined_child(parent: Hash256, timestamp: u64) -> AccountBlock {
        let mut block = AccountBlock::build_with_miner(
            NetworkId::Testnet,
            parent,
            timestamp,
            0,
            Some(AccountId([0x42; 32])),
            vec![],
        )
        .unwrap();
        block.header.nonce = mine_nonce(&block.header, TESTNET_INITIAL_BITS, 0, 100_000).unwrap();
        block
    }

    #[test]
    fn hash_lookup_follows_the_selected_branch_after_reorganization() {
        let mut chain = testnet_chain();
        let genesis = chain.tip_hash();
        let genesis_time = chain.tip_timestamp();
        let first = mined_child(genesis, genesis_time + 1);
        let first_hash = first.header.hash().unwrap();
        let second = mined_child(genesis, genesis_time + 2);
        let second_hash = second.header.hash().unwrap();
        chain.submit(first).unwrap();
        chain.submit(second).unwrap();
        let old_tip = chain.tip_hash();
        let side_tip = if old_tip == first_hash {
            second_hash
        } else {
            first_hash
        };
        assert!(chain.contains_block(side_tip));
        let miss = render_selection(&chain, PageSelection::Hash(side_tip), 2).unwrap();
        assert!(miss.contains("\"status\":\"not_found\""));
        assert!(miss.contains(&format!("\"chain_tip\":\"{old_tip}\"")));

        let extension = mined_child(side_tip, genesis_time + 3);
        let new_tip = extension.header.hash().unwrap();
        assert!(chain.submit(extension).unwrap().became_best);
        assert!(chain.contains_block(old_tip));
        let miss = render_selection(&chain, PageSelection::Hash(old_tip), 2).unwrap();
        assert!(miss.contains("\"status\":\"not_found\""));
        assert!(miss.contains(&format!("\"chain_tip\":\"{new_tip}\"")));
        assert_eq!(
            render_selection(&chain, PageSelection::Hash(new_tip), 2),
            render_selection(&chain, PageSelection::Start(2), 2),
        );
        assert_eq!(
            render_selection(&chain, PageSelection::Hash(side_tip), 2),
            render_selection(&chain, PageSelection::Start(0), 2),
        );
    }

    #[test]
    fn txid_selector_is_strict_and_exclusive() {
        let id = "ab".repeat(HASH_LEN);
        assert_eq!(
            parse(&["--data-dir", ".", "--txid", &id]),
            Ok((PageSelection::Txid(parse_hash(&id).unwrap()), 10))
        );
        assert_eq!(
            parse(&["--data-dir", ".", "--proof", &id]),
            Ok((PageSelection::Proof(parse_hash(&id).unwrap()), 10))
        );
        assert_eq!(
            parse(&["--data-dir", ".", "--payment", &id]),
            Ok((PageSelection::Payment(parse_hash(&id).unwrap()), 10))
        );
        let upper = id.to_uppercase();
        for args in [
            vec!["--payment", &upper],
            vec!["--payment", &id, "--proof", &id],
            vec!["--txid", &id, "--payment", &id],
            vec!["--payment", &id, "--payment", &id],
            vec!["--payment"],
            vec!["--proof", &id, "--txid", &id],
            vec!["--proof", &upper],
            vec!["--proof", &id, "--proof", &id],
            vec!["--txid", &id, "--hash", &id],
            vec!["--start", "0", "--txid", &id],
            vec!["--txid", &id, "--txid", &id],
            vec!["--txid", &id[1..]],
            vec!["--txid", &upper],
            vec!["--txid"],
        ] {
            let mut options = vec!["--data-dir", "."];
            options.extend(args);
            assert!(parse(&options).is_err());
        }
    }

    #[test]
    fn signed_txid_disappears_when_its_block_leaves_the_active_chain() {
        payment_lifecycle(|chain| chain);
    }

    #[test]
    fn signed_payment_lifecycle_survives_four_snapshot_reloads() {
        struct Scratch(PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let pid = process::id();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("aretovus-payment-{pid}-{stamp}"));
        std::fs::create_dir(&path).unwrap();
        let dir = Scratch(path);
        let mut reloads = 0;
        payment_lifecycle(|chain| {
            let tip = chain.tip_hash();
            let known = chain.known_block_count();
            aretovus_storage::save_snapshot(&dir.0, &chain).unwrap();
            drop(chain);
            let ledger = AccountLedger::new(NetworkId::Testnet);
            let restored = load_latest_snapshot(&dir.0, ledger).unwrap();
            require_native_identity(&restored).unwrap();
            assert_eq!(restored.tip_hash(), tip);
            assert_eq!(restored.known_block_count(), known);
            reloads += 1;
            restored
        });
        assert_eq!(reloads, 4);
    }

    fn payment_lifecycle(mut checkpoint: impl FnMut(AccountForkChain) -> AccountForkChain) {
        use aretovus_core::{
            accounts::{
                AccountTransaction, ML_DSA_65_PUBLIC_KEY_BYTES, POST_QUANTUM_ACCOUNT_TX_VERSION,
                POST_QUANTUM_AUTH_BYTES,
            },
            amount::Amount,
            signature::post_quantum_account_id,
        };
        use ml_dsa::{Keypair, MlDsa65, Signer, SigningKey};

        let key = SigningKey::<MlDsa65>::from_seed(&ml_dsa::Seed::default());
        let public = key.verifying_key().encode();
        let sender = post_quantum_account_id(public.as_slice());
        let mut chain = testnet_chain();
        let time = chain.tip_timestamp();
        let mine = |parent, timestamp, txs| {
            let mut block = AccountBlock::build_with_miner(
                NetworkId::Testnet,
                parent,
                timestamp,
                0,
                Some(sender),
                txs,
            )
            .unwrap();
            block.header.nonce =
                mine_nonce(&block.header, TESTNET_INITIAL_BITS, 0, 100_000).unwrap();
            block
        };
        chain
            .submit(mine(chain.tip_hash(), time + 1, vec![]))
            .unwrap();
        let fork = chain.tip_hash();
        let mut tx = AccountTransaction {
            version: POST_QUANTUM_ACCOUNT_TX_VERSION,
            network: NetworkId::Testnet,
            sender,
            nonce: 0,
            recipient: AccountId([0x43; 32]),
            amount: Amount::from_units(10).unwrap(),
            fee: Amount::from_units(3).unwrap(),
            auth_data: vec![0; POST_QUANTUM_AUTH_BYTES],
        };
        tx.auth_data[..ML_DSA_65_PUBLIC_KEY_BYTES].copy_from_slice(public.as_slice());
        let signature = key.sign(tx.signing_digest().unwrap().as_bytes()).encode();
        tx.auth_data[ML_DSA_65_PUBLIC_KEY_BYTES..].copy_from_slice(signature.as_slice());
        let id = tx.txid().unwrap();
        let mut next = tx.clone();
        next.nonce = 1;
        let signature = key.sign(next.signing_digest().unwrap().as_bytes()).encode();
        next.auth_data[ML_DSA_65_PUBLIC_KEY_BYTES..].copy_from_slice(signature.as_slice());
        let next_id = next.txid().unwrap();
        let paid = mine(fork, time + 2, vec![tx.clone(), next.clone()]);
        assert!(proof::checked_path(&paid, id, 1).is_err());
        assert!(proof::checked_path(&paid, id, 2).is_err());
        let mut broken = paid.clone();
        broken.header.tx_merkle_root = Hash256::ZERO;
        assert!(proof::checked_path(&broken, id, 0).is_err());
        chain.submit(paid).unwrap();
        chain = checkpoint(chain);
        let old = chain.tip_hash();
        let detail = render_selection(&chain, PageSelection::Payment(next_id), 2).unwrap();
        assert!(detail.contains("\"height\":2,\"index\":1,\"confirmations\":1"));
        assert!(detail.contains("\"nonce\":\"1\",\"signature_type\":\"ML-DSA-65\""));
        assert!(detail.contains("\"amount_units\":\"10\",\"fee_units\":\"3\""));
        assert!(detail.contains(&format!("\"sender\":\"{}\"", Hash256::from_bytes(sender.0))));
        assert!(detail.contains(&format!("\"recipient\":\"{}\"", "43".repeat(32))));
        assert!(!detail.contains("auth_data"));
        assert!(detail.len() < 1024);
        let proof = render_selection(&chain, PageSelection::Proof(next_id), 2).unwrap();
        assert!(proof.contains(&format!("\"block_hash\":\"{old}\"")));
        assert!(proof.contains("\"index\":1,\"leaf_count\":2"));
        assert!(!proof.contains("auth_data"));
        assert!(proof.len() < 2048);
        let page = render_selection(&chain, PageSelection::Txid(id), 2).unwrap();
        assert!(page.contains("\"start\":2,"));
        assert!(page.contains(&format!(
            "\"transaction\":{{\"txid\":\"{id}\",\"block_hash\":\"{old}\",\"index\":0}}"
        )));
        let address = Hash256::from_bytes(sender.0);
        let first = history::parse(&format!("{address}:{old}:2:0")).unwrap();
        let sent = history::render(&chain, first, 1).unwrap();
        assert!(sent.contains(&id.to_string()));
        assert!(!sent.contains(&next_id.to_string()));
        assert!(sent.contains("\"next\":{\"height\":2,\"offset\":1}"));
        let second = history::parse(&format!("{address}:{old}:2:1")).unwrap();
        let rest = history::render(&chain, second, 1).unwrap();
        assert!(!rest.contains(&id.to_string()));
        assert!(rest.contains(&next_id.to_string()));
        assert!(rest.contains("\"next\":{\"height\":1,\"offset\":0}"));
        let recipient = "43".repeat(32);
        let received = history::parse(&format!("{recipient}:{old}:2:0")).unwrap();
        let payments = history::render(&chain, received, 10).unwrap();
        assert!(payments.contains(&id.to_string()));
        assert!(payments.contains(&next_id.to_string()));
        assert!(payments.contains("\"amount_units\":\"10\",\"fee_units\":\"3\""));
        assert!(payments.contains("\"next\":null"));
        assert!(!payments.contains("auth_data"));

        let other = mine(fork, time + 3, vec![]);
        let parent = other.header.hash().unwrap();
        chain.submit(other).unwrap();
        chain.submit(mine(parent, time + 4, vec![])).unwrap();
        chain = checkpoint(chain);
        assert!(chain.contains_block(old));
        assert!(history::render(&chain, second, 1).is_err());
        let fresh = format!("{address}:{}:3:0", chain.tip_hash());
        let fresh = history::parse(&fresh).unwrap();
        let empty = history::render(&chain, fresh, 10).unwrap();
        assert!(empty.contains("\"entries\":[],\"next\":null"));
        let miss = render_selection(&chain, PageSelection::Txid(id), 2).unwrap();
        let revoked = render_selection(&chain, PageSelection::Proof(id), 2).unwrap();
        let absent = render_selection(&chain, PageSelection::Payment(id), 2).unwrap();
        assert_eq!(absent, miss);
        assert_eq!(revoked, miss);
        assert!(miss.contains("\"status\":\"not_found\""));
        assert!(miss.contains(&format!("\"txid\":\"{id}\"")));
        assert!(miss.contains(&format!("\"chain_tip\":\"{}\"", chain.tip_hash())));
        assert!(!miss.contains("\"blocks\""));

        // Replay the original signed transfers in separate blocks on the winning branch.
        // The second payment must stay absent until its own block is accepted.
        let first = mine(chain.tip_hash(), time + 5, vec![tx]);
        let fourth = first.header.hash().unwrap();
        chain.submit(first).unwrap();
        chain = checkpoint(chain);
        let pending = render_selection(&chain, PageSelection::Proof(next_id), 2).unwrap();
        assert!(pending.contains("\"status\":\"not_found\""));
        assert!(pending.contains(&format!("\"chain_tip\":\"{fourth}\"")));
        assert!(pending.contains(&format!("\"txid\":\"{next_id}\"")));

        let second = mine(fourth, time + 6, vec![next]);
        let fifth = second.header.hash().unwrap();
        chain.submit(second).unwrap();
        chain = checkpoint(chain);
        assert_eq!(chain.tip_hash(), fifth);
        assert!(chain.contains_block(old));
        let first = render_selection(&chain, PageSelection::Payment(id), 2).unwrap();
        assert!(first.contains("\"height\":4,\"index\":0,\"confirmations\":2"));
        assert!(first.contains(&format!("\"block_hash\":\"{fourth}\"")));
        let returned = render_selection(&chain, PageSelection::Payment(next_id), 2).unwrap();
        assert!(returned.contains("\"height\":5,\"index\":0,\"confirmations\":1"));
        assert!(returned.contains(&format!("\"block_hash\":\"{fifth}\"")));
        assert!(!returned.contains(&old.to_string()));
        let current = render_selection(&chain, PageSelection::Proof(next_id), 2).unwrap();
        assert!(current.contains(&format!("\"block_hash\":\"{fifth}\"")));
        assert!(current.contains(&format!("\"txid\":\"{next_id}\"")));
        assert!(current.contains("\"index\":0,\"leaf_count\":1,\"siblings\":[]"));
        assert!(!current.contains(&old.to_string()));
        let page = render_selection(&chain, PageSelection::Txid(next_id), 2).unwrap();
        assert!(page.contains("\"start\":4,"));
        assert!(page.contains(&format!(
            "\"transaction\":{{\"txid\":\"{next_id}\",\"block_hash\":\"{fifth}\",\"index\":0}}"
        )));

        for account in [address.to_string(), recipient] {
            let cursor = history::parse(&format!("{account}:{fifth}:5:0")).unwrap();
            let entries = history::render(&chain, cursor, 10).unwrap();
            assert!(!entries.contains(&old.to_string()));
            assert_eq!(entries.matches("\"txid\":").count(), 2);
            for (height, hash, payment) in [(4, fourth, id), (5, fifth, next_id)] {
                assert!(entries.contains(&format!(
                    "\"height\":{height},\"block_hash\":\"{hash}\",\"index\":0,\
                     \"tx_count\":1,\"txid\":\"{payment}\""
                )));
            }
        }
    }

    #[test]
    fn history_rejects_bad_cursors_and_advances_across_empty_ranges() {
        use aretovus_consensus::difficulty::DifficultyParams;

        let mut chain = AccountForkChain::new_with_protocol_params(
            testnet_genesis_block(),
            TESTNET_INITIAL_BITS,
            DifficultyParams::fixed(TESTNET_INITIAL_BITS),
            RewardParams::experimental_testnet(TESTNET_TREASURY),
            AccountLedger::new(NetworkId::Testnet),
        )
        .unwrap();
        let time = chain.tip_timestamp();
        for n in 1..=128 {
            let block = mined_child(chain.tip_hash(), time + n);
            chain.submit(block).unwrap();
        }
        let tip = chain.tip_hash();
        for raw in [
            format!("{tip}:{tip}:1"),
            format!("{tip}:{tip}:0:-1"),
            format!("{tip}:{tip}:0:0:1"),
            format!("{tip}:{tip}:00:0"),
            format!("{tip}:{tip}:0:18446744073709551616"),
            format!("é:{tip}:0:0"),
        ] {
            assert!(history::parse(&raw).is_err());
        }
        let input = format!("{tip}:{tip}:128:0");
        let opts = parse(&["--data-dir", ".", "--history", &input]).unwrap();
        let page = render_selection(&chain, opts.0, opts.1).unwrap();
        assert!(page.contains("\"entries\":[],\"next\":{\"height\":0,\"offset\":0}"));
        assert!(parse(&["--data-dir", ".", "--history", &input, "--start", "0"]).is_err());
        for cursor in ["129:0", "128:1"] {
            let request = history::parse(&format!("{tip}:{tip}:{cursor}")).unwrap();
            assert!(history::render(&chain, request, 10).is_err());
        }
    }
}
