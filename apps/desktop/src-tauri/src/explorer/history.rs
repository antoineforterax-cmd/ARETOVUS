//! Contract for the bounded read-only address history companion.
use super::*;

pub(super) const LIMIT: usize = 10;
const MAX_UNITS: u64 = 50_000_000_000_000_000;

#[derive(Clone, Copy)]
pub(super) struct Query<'a> {
    pub address: &'a str,
    pub tip: &'a str,
    pub chain_height: u64,
    pub height: u64,
    pub offset: u64,
}

fn units(value: &Value) -> Result<u64, NativeError> {
    let raw = value.as_str().ok_or(InvalidExplorerResponse)?;
    let n = raw.parse::<u64>().map_err(|_| InvalidExplorerResponse)?;
    if n > MAX_UNITS || raw != n.to_string() {
        return Err(InvalidExplorerResponse);
    }
    Ok(n)
}

fn before(height: u64) -> Value {
    match height.checked_sub(1) {
        Some(h) => json!({"height":h,"offset":0}),
        None => Value::Null,
    }
}

impl Query<'_> {
    pub(super) fn argument(self) -> Result<String, NativeError> {
        if !is_hash(self.address)
            || !is_hash(self.tip)
            || self.chain_height >= JS_MAX_SAFE
            || self.height > self.chain_height
            || self.offset >= JS_MAX_SAFE
        {
            return Err(NativeError::InvalidArguments);
        }
        Ok(format!(
            "{}:{}:{}:{}",
            self.address, self.tip, self.height, self.offset
        ))
    }

    pub(super) fn validate(self, page: &Value) -> Result<Value, NativeError> {
        if validate_envelope(page, "verified_local")? != (self.tip, self.chain_height)
            || page.as_object().is_none_or(|o| o.len() != 12)
            || hash(&page["address"])? != self.address
            || bounded_u64(&page["height"])? != self.height
            || bounded_u64(&page["offset"])? != self.offset
        {
            return Err(InvalidExplorerResponse);
        }
        let rows = page["entries"].as_array().ok_or(InvalidExplorerResponse)?;
        if rows.len() > LIMIT {
            return Err(InvalidExplorerResponse);
        }
        let bottom = self.height.saturating_sub(127);
        let mut next = before(bottom);
        let mut seen = HashSet::new();
        let mut blocks = HashSet::new();
        let mut previous = None;
        for (i, row) in rows.iter().enumerate() {
            let h = bounded_u64(&row["height"])?;
            let index = bounded_u64(&row["index"])?;
            let count = bounded_u64(&row["tx_count"])?;
            let block = hash(&row["block_hash"])?;
            let sender = hash(&row["sender"])?;
            let recipient = hash(&row["recipient"])?;
            let amount = units(&row["amount_units"])?;
            let fee = units(&row["fee_units"])?;
            if row.as_object().is_none_or(|o| o.len() != 9)
                || h == 0
                || !(bottom..=self.height).contains(&h)
                || (h == self.chain_height) != (block == self.tip)
                || (h == self.height && index < self.offset)
                || index >= count
                || sender == recipient
                || (sender != self.address && recipient != self.address)
                || !seen.insert(hash(&row["txid"])?)
                || amount == 0
                || amount + fee > MAX_UNITS
            {
                return Err(InvalidExplorerResponse);
            }
            if let Some((last, pos, size, id)) = previous {
                if h > last || (h == last && (index <= pos || count != size || block != id)) {
                    return Err(InvalidExplorerResponse);
                }
            }
            if previous.is_none_or(|(last, ..)| last != h) && !blocks.insert(block) {
                return Err(InvalidExplorerResponse);
            }
            previous = Some((h, index, count, block));
            if i + 1 == LIMIT {
                next = if index + 1 < count {
                    json!({"height":h,"offset":index + 1})
                } else {
                    before(h)
                };
            }
        }
        if page.get("next") != Some(&next) {
            return Err(InvalidExplorerResponse);
        }
        Ok(page.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_checks_the_snapshot_account_order_amount_and_cursor() {
        let address = "a".repeat(64);
        let tip = "b".repeat(64);
        let query = Query {
            address: &address,
            tip: &tip,
            chain_height: 130,
            height: 130,
            offset: 0,
        };
        let row = json!({
            "height":130, "index":0, "tx_count":2, "block_hash":tip,
            "sender":address, "recipient":"c".repeat(64), "txid":"d".repeat(64),
            "amount_units":"9007199254740993", "fee_units":"3"
        });
        let mut page = json!({
            "schema_version":1,"network":"testnet","status":"verified_local",
            "source":"aretovus-native-explorer","read_only":true,
            "chain_tip":tip,"chain_height":130,"address":address,
            "height":130,"offset":0,"entries":[row],"next":{"height":2,"offset":0}
        });
        assert!(query.validate(&page).is_ok());
        for (field, invalid) in [
            ("address", json!(tip)),
            ("chain_tip", json!(address)),
            ("offset", json!(1)),
            ("next", Value::Null),
            ("next", json!({"height":130,"offset":0})),
            ("extra", json!(1)),
        ] {
            let mut bad = page.clone();
            bad[field] = invalid;
            assert_eq!(query.validate(&bad), Err(InvalidExplorerResponse));
        }
        for (field, invalid) in [
            ("amount_units", json!("01")),
            ("amount_units", json!("50000000000000001")),
            ("fee_units", json!(-1)),
            ("sender", json!(tip)),
            ("recipient", json!(address)),
            ("amount_units", json!("50000000000000000")),
            ("height", json!(2)),
            ("index", json!(2)),
            ("auth_data", json!("private")),
        ] {
            let mut bad = page.clone();
            bad["entries"][0][field] = invalid;
            assert_eq!(query.validate(&bad), Err(InvalidExplorerResponse));
        }
        let mut genesis = page.clone();
        genesis["height"] = json!(2);
        genesis["next"] = Value::Null;
        genesis["entries"][0]["height"] = json!(0);
        genesis["entries"][0]["block_hash"] = json!(address);
        let mut low = query;
        low.height = 2;
        assert_eq!(low.validate(&genesis), Err(InvalidExplorerResponse));
        page["entries"] = json!([row, row]);
        assert_eq!(query.validate(&page), Err(InvalidExplorerResponse));
    }
}
