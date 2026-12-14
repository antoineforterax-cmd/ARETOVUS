//! ARETOVUS V2/V5: strictly bounded canonical block page from a verified
//! LOCAL testnet snapshot. No HTTP, P2P sessions, keys or consensus writes.
use std::{env, fmt::Write as FmtWrite, path::PathBuf, process};

use aretovus_consensus::{
    account_fork_chain::AccountForkChain,
    reward::RewardParams,
    testnet::{testnet_genesis_block, TESTNET_DIFFICULTY, TESTNET_INITIAL_BITS, TESTNET_TREASURY},
};
use aretovus_core::{
    accounts::AccountId,
    hash::{Hash256, HASH_LEN},
    network::NetworkId,
    state::AccountLedger,
};
use aretovus_storage::load_latest_snapshot;

const MAX_PAGE: usize = 20;
const MAX_HISTORY_BLOCKS: usize = 20;
const MAX_HISTORY_SCAN: usize = 256;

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
    Address(AccountId, Option<HistoryCursor>),
}

#[derive(Debug, PartialEq, Eq)]
struct HistoryCursor {
    tip: Hash256,
    height: u64,
    index: usize,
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

fn parse_address(value: &str) -> Result<AccountId, &'static str> {
    parse_hash(value).map_err(|_| "invalid_address")?;
    AccountId::from_hex(value).map_err(|_| "invalid_address")
}

fn parse_history_cursor(value: &str) -> Result<PageSelection, &'static str> {
    let mut parts = value.split(':');
    let address = parse_address(parts.next().ok_or("invalid_cursor")?)
        .map_err(|_| "invalid_cursor")?;
    let tip = parse_hash(parts.next().ok_or("invalid_cursor")?).map_err(|_| "invalid_cursor")?;
    let height = parts.next().ok_or("invalid_cursor")?;
    let index = parts.next().ok_or("invalid_cursor")?;
    if parts.next().is_some()
        || height.is_empty()
        || index.is_empty()
        || !height.bytes().all(|b| b.is_ascii_digit())
        || !index.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("invalid_cursor");
    }
    Ok(PageSelection::Address(
        address,
        Some(HistoryCursor {
            tip,
            height: height.parse().map_err(|_| "invalid_cursor")?,
            index: index.parse().map_err(|_| "invalid_cursor")?,
        }),
    ))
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
            Some("--address") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_address")?;
                selection = Some(PageSelection::Address(parse_address(value)?, None));
            }
            Some("--address-cursor") if selection.is_none() => {
                let raw = args.next().ok_or("invalid_arguments")?;
                let value = raw.to_str().ok_or("invalid_cursor")?;
                selection = Some(parse_history_cursor(value)?);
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

// This is a bounded scan of canonical transactions, not a persistent address
// index. Empty pages may have a continuation; only a null cursor is exhaustive.
fn render_history(
    chain: &AccountForkChain,
    address: AccountId,
    cursor: Option<HistoryCursor>,
    limit: usize,
) -> Result<String, &'static str> {
    let tip = chain.tip_hash();
    let mut height = 0;
    let mut index = 0;
    if let Some(cursor) = cursor {
        if cursor.tip != tip {
            return Err("stale_cursor");
        }
        height = cursor.height;
        index = cursor.index;
    }
    let initial = chain
        .canonical_block_page(height, 1)
        .next()
        .ok_or("invalid_cursor")?;
    if index != 0 && index >= initial.transactions.len() {
        return Err("invalid_cursor");
    }
    let address_hex = Hash256::from_bytes(address.0);
    let mut result = format!(
        "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
         \"source\":\"aretovus-native-explorer\",\"status\":\"verified_local\",\
         \"chain_tip\":\"{tip}\",\"chain_height\":{},\"address\":\"{address_hex}\",\"transactions\":[",
        chain.height()
    );
    let mut scanned = 0;
    let mut count = 0;
    let mut complete = false;
    for block in chain.canonical_block_page(height, MAX_HISTORY_BLOCKS) {
        while index < block.transactions.len() {
            if scanned == MAX_HISTORY_SCAN || count == limit {
                break;
            }
            let tx = &block.transactions[index];
            scanned += 1;
            if tx.sender == address || tx.recipient == address {
                let direction = if tx.sender == address { "sent" } else { "received" };
                let txid = tx.txid().map_err(|_| "verification_failed")?;
                let hash = block.header.hash().map_err(|_| "verification_failed")?;
                if count != 0 {
                    result.push(',');
                }
                write!(
                    result,
                    "{{\"height\":{height},\"block_hash\":\"{hash}\",\"index\":{index},\
                     \"txid\":\"{txid}\",\"direction\":\"{direction}\",\
                     \"amount_units\":\"{}\",\"fee_units\":\"{}\"}}",
                    tx.amount.to_units(),
                    tx.fee.to_units()
                )
                .map_err(|_| "render_failed")?;
                count += 1;
            }
            index += 1;
        }
        if index < block.transactions.len() {
            break;
        }
        if height == chain.height() {
            complete = true;
            break;
        }
        height = height.checked_add(1).ok_or("verification_failed")?;
        index = 0;
        if scanned == MAX_HISTORY_SCAN || count == limit {
            break;
        }
    }
    result.push_str("],\"next_cursor\":");
    if complete {
        result.push_str("null");
    } else {
        write!(result, "\"{address_hex}:{tip}:{height}:{index}\"").map_err(|_| "render_failed")?;
    }
    result.push('}');
    Ok(result)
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
        PageSelection::Start(start) => (start, None),
        PageSelection::Address(address, cursor) => {
            return render_history(chain, address, cursor, limit);
        }
        PageSelection::Hash(hash) => match chain.canonical_block_height(hash) {
            Some(height) => (height - height % limit as u64, None),
            None => return Ok(not_found(chain, None)),
        },
        PageSelection::Txid(txid) => {
            let Some((height, index, block)) = chain.canonical_transaction(txid) else {
                return Ok(not_found(chain, Some(txid)));
            };
            // Recompute the ID at the indexed position in the same verified snapshot.
            let tx = block.transactions.get(index).ok_or("verification_failed")?;
            if tx.txid().map_err(|_| "verification_failed")? != txid {
                return Err("verification_failed");
            }
            let block_hash = block.header.hash().map_err(|_| "verification_failed")?;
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
        let upper = id.to_uppercase();
        for args in [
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
    fn address_history_parser_and_snapshot_cursor_are_strict() {
        let address = "ab".repeat(HASH_LEN);
        let chain = testnet_chain();
        let tip = chain.tip_hash();
        assert_eq!(
            parse(&["--data-dir", ".", "--address", &address]),
            Ok((PageSelection::Address(AccountId([0xab; HASH_LEN]), None), 10))
        );
        let valid = format!("{address}:{tip}:0:0");
        let (selection, limit) = parse(&["--data-dir", ".", "--address-cursor", &valid]).unwrap();
        let page = render_selection(&chain, selection, limit).unwrap();
        assert!(page.contains("\"transactions\":[]"));
        assert!(page.contains("\"next_cursor\":null"));
        for invalid in [
            format!("{address}:{tip}:0:0:0"),
            format!("{address}:{tip}:-1:0"),
            format!("{address}:{tip}:18446744073709551616:0"),
            format!("{address}:{tip}:0:+1"),
        ] {
            assert!(parse(&["--data-dir", ".", "--address-cursor", &invalid]).is_err());
        }
        assert!(parse(&["--data-dir", ".", "--address", &address, "--start", "0"]).is_err());
        assert!(parse(&["--data-dir", ".", "--address", &address.to_uppercase()]).is_err());
        for (cursor, error) in [
            (format!("{address}:{}:0:0", Hash256::ZERO), "stale_cursor"),
            (format!("{address}:{tip}:1:0"), "invalid_cursor"),
            (format!("{address}:{tip}:0:1"), "invalid_cursor"),
        ] {
            let selection = parse_history_cursor(&cursor).unwrap();
            assert_eq!(render_selection(&chain, selection, 10), Err(error));
        }
    }

    #[test]
    fn signed_txid_disappears_when_its_block_leaves_the_active_chain() {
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
        let mut second_tx = tx.clone();
        second_tx.nonce = 1;
        let signature = key
            .sign(second_tx.signing_digest().unwrap().as_bytes())
            .encode();
        second_tx.auth_data[ML_DSA_65_PUBLIC_KEY_BYTES..].copy_from_slice(signature.as_slice());
        let second_id = second_tx.txid().unwrap();
        chain
            .submit(mine(fork, time + 2, vec![tx, second_tx]))
            .unwrap();
        let old = chain.tip_hash();
        let page = render_selection(&chain, PageSelection::Txid(id), 2).unwrap();
        assert!(page.contains("\"start\":2,"));
        assert!(page.contains(&format!(
            "\"transaction\":{{\"txid\":\"{id}\",\"block_hash\":\"{old}\",\"index\":0}}"
        )));
        let history = render_selection(&chain, PageSelection::Address(sender, None), 1).unwrap();
        assert!(history.contains(&format!("\"txid\":\"{id}\"")));
        assert!(history.contains("\"direction\":\"sent\""));
        assert!(history.contains("\"amount_units\":\"10\""));
        let cursor = format!("{}:{old}:2:1", Hash256::from_bytes(sender.0));
        assert!(history.contains(&format!("\"next_cursor\":\"{cursor}\"")));
        assert!(!history.contains(&second_id.to_string()));
        assert!(!history.contains("auth_data"));
        let next = render_selection(&chain, parse_history_cursor(&cursor).unwrap(), 1).unwrap();
        assert!(next.contains(&second_id.to_string()));
        assert!(!next.contains(&id.to_string()));
        assert!(next.contains("\"next_cursor\":null"));
        let received = render_selection(
            &chain,
            PageSelection::Address(AccountId([0x43; 32]), None),
            1,
        )
        .unwrap();
        assert!(received.contains("\"direction\":\"received\""));
        let other = mine(fork, time + 3, vec![]);
        let parent = other.header.hash().unwrap();
        chain.submit(other).unwrap();
        chain.submit(mine(parent, time + 4, vec![])).unwrap();
        assert!(chain.contains_block(old));
        let miss = render_selection(&chain, PageSelection::Txid(id), 2).unwrap();
        assert!(miss.contains("\"status\":\"not_found\""));
        assert!(miss.contains(&format!("\"txid\":\"{id}\"")));
        assert!(miss.contains(&format!("\"chain_tip\":\"{}\"", chain.tip_hash())));
        assert!(!miss.contains("\"blocks\""));
        let history = render_selection(&chain, PageSelection::Address(sender, None), 1).unwrap();
        assert!(history.contains("\"transactions\":[]"));
        let stale = PageSelection::Address(
            sender,
            Some(HistoryCursor {
                tip: old,
                height: 2,
                index: 0,
            }),
        );
        assert_eq!(render_selection(&chain, stale, 1), Err("stale_cursor"));
    }
}
