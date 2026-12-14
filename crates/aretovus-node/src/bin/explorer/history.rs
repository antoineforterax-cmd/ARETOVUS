//! Read-only transfer history. Cursor format: address:expected_tip:height:offset.
use super::{parse_hash, AccountForkChain, Hash256, MAX_PAGE};
use std::fmt::Write;

const WINDOW: u64 = 128;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) struct Query {
    address: Hash256,
    tip: Hash256,
    height: u64,
    offset: usize,
}

fn number(raw: &str) -> Result<u64, &'static str> {
    let n = raw.parse::<u64>().map_err(|_| "invalid_cursor")?;
    if raw != n.to_string() {
        return Err("invalid_cursor");
    }
    Ok(n)
}

pub(super) fn parse(value: &str) -> Result<Query, &'static str> {
    let mut fields = value.split(':');
    let address = parse_hash(fields.next().ok_or("invalid_history")?)?;
    let tip = parse_hash(fields.next().ok_or("invalid_history")?)?;
    let height = number(fields.next().ok_or("invalid_cursor")?)?;
    let skip = number(fields.next().ok_or("invalid_cursor")?)?;
    let offset = usize::try_from(skip).map_err(|_| "invalid_cursor")?;
    if fields.next().is_some() {
        return Err("invalid_history");
    }
    Ok(Query {
        address,
        tip,
        height,
        offset,
    })
}

pub(super) fn render(
    chain: &AccountForkChain,
    query: Query,
    limit: usize,
) -> Result<String, &'static str> {
    if query.tip != chain.tip_hash() || query.height > chain.height() {
        return Err("snapshot_mismatch");
    }
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err("invalid_limit");
    }
    let mut result = format!(
        "{{\"schema_version\":1,\"network\":\"testnet\",\"read_only\":true,\
         \"source\":\"aretovus-native-explorer\",\"status\":\"verified_local\",\
         \"chain_tip\":\"{}\",\"chain_height\":{},\"address\":\"{}\",\
         \"height\":{},\"offset\":{},\"entries\":[",
        query.tip,
        chain.height(),
        query.address,
        query.height,
        query.offset
    );
    let bottom = query.height.saturating_sub(WINDOW - 1);
    let mut next = bottom.checked_sub(1).map(|height| (height, 0));
    let mut count = 0;
    let mut skip = query.offset;
    'blocks: for height in (bottom..=query.height).rev() {
        let block = chain
            .canonical_block_page(height, 1)
            .next()
            .ok_or("verification_failed")?;
        let size = block.transactions.len();
        if skip != 0 && skip >= size {
            return Err("invalid_cursor");
        }
        let hash = block.header.hash().map_err(|_| "verification_failed")?;
        for (index, tx) in block.transactions.iter().enumerate().skip(skip) {
            let sender = Hash256::from_bytes(tx.sender.0);
            let recipient = Hash256::from_bytes(tx.recipient.0);
            if query.address != sender && query.address != recipient {
                continue;
            }
            let id = tx.txid().map_err(|_| "verification_failed")?;
            if count > 0 {
                result.push(',');
            }
            write!(
                result,
                "{{\"height\":{height},\"block_hash\":\"{hash}\",\"index\":{index},\
                 \"tx_count\":{size},\"txid\":\"{id}\",\"sender\":\"{sender}\",\
                 \"recipient\":\"{recipient}\",\"amount_units\":\"{}\",\"fee_units\":\"{}\"}}",
                tx.amount.to_units(),
                tx.fee.to_units()
            )
            .map_err(|_| "render_failed")?;
            count += 1;
            if count == limit {
                next = if index + 1 < size {
                    Some((height, index + 1))
                } else {
                    height.checked_sub(1).map(|h| (h, 0))
                };
                break 'blocks;
            }
        }
        skip = 0;
    }
    result.push_str("],\"next\":");
    if let Some((height, offset)) = next {
        write!(result, "{{\"height\":{height},\"offset\":{offset}}}")
            .map_err(|_| "render_failed")?;
    } else {
        result.push_str("null");
    }
    result.push('}');
    Ok(result)
}
