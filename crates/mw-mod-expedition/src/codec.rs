//! 站点私有状态的小端编码与扩展块标记。
//!
//! 扩展字段以 [`EXT_TAG`] 开头追加在既有 v1 存档尾部：
//! - 旧版 v1 存档在 `outbox` 后直接结束，读档时自动采用默认扩展状态；
//! - 新版存档完整保存贡献记名、配电优先级、滤材补货、返回报告与通关状态；
//! - 非法尾部字节仍然报错拒绝。

use mw_expedition::orders::{OrderState, MAX_CONTRIBUTORS, MAX_SEEN_REQUESTS};
use mw_expedition::rules::{Ledger, Requirement};
use std::collections::{BTreeMap, BTreeSet};

/// 新版扩展状态尾部标记。
pub(crate) const EXT_TAG: u8 = 0xE2;

pub(crate) fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (head, rest) = b.split_at_checked(n).ok_or("站点存档过短")?;
    *b = rest;
    Ok(head)
}

pub(crate) fn byte(b: &mut &[u8]) -> Result<u8, String> {
    Ok(take(b, 1)?[0])
}

pub(crate) fn flag(b: &mut &[u8]) -> Result<bool, String> {
    match byte(b)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("站点标志无效".into()),
    }
}

pub(crate) fn number(b: &mut &[u8]) -> Result<u32, String> {
    let bytes = take(b, 4)?.try_into().map_err(|_| "站点存档过短")?;
    Ok(u32::from_le_bytes(bytes))
}

pub(crate) fn u64_le(b: &mut &[u8]) -> Result<u64, String> {
    let bytes = take(b, 8)?.try_into().map_err(|_| "站点存档过短")?;
    Ok(u64::from_le_bytes(bytes))
}

pub(crate) fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend(v.to_le_bytes());
}

pub(crate) fn put_opt_u64(out: &mut Vec<u8>, v: Option<u64>) {
    match v {
        Some(n) => {
            out.push(1);
            put_u64(out, n);
        }
        None => out.push(0),
    }
}

pub(crate) fn opt_u64(b: &mut &[u8]) -> Result<Option<u64>, String> {
    if flag(b)? {
        Ok(Some(u64_le(b)?))
    } else {
        Ok(None)
    }
}

pub(crate) fn put_ledger(out: &mut Vec<u8>, ledger: &Ledger) {
    for d in ledger.delivered() {
        out.extend(d.to_le_bytes());
    }
}

pub(crate) fn ledger(b: &mut &[u8], needs: &'static [Requirement]) -> Result<Ledger, String> {
    let delivered = needs
        .iter()
        .map(|_| number(b))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Ledger::restore(needs, &delivered)?)
}

pub(crate) fn put_order_meta(out: &mut Vec<u8>, order: &OrderState) {
    put_u64(out, order.revision());
    out.push(u8::from(order.complete()));
    put_opt_u64(out, order.completed_at_ms());
    let contribs = order.contributions();
    out.extend((contribs.len() as u32).to_le_bytes());
    for (&who, &qty) in contribs {
        put_u64(out, who);
        out.extend(qty.to_le_bytes());
    }
    let seen = order.seen_requests();
    out.extend((seen.len() as u32).to_le_bytes());
    for &(who, req_id) in seen {
        put_u64(out, who);
        put_u64(out, req_id);
    }
}

pub(crate) fn bounded_len(
    b: &mut &[u8],
    max_items: usize,
    item_bytes: usize,
    err: &'static str,
) -> Result<usize, String> {
    let raw = number(b)? as usize;
    if raw > max_items || raw > b.len() / item_bytes {
        return Err(err.into());
    }
    Ok(raw)
}

pub(crate) fn order_meta(b: &mut &[u8], base: Ledger) -> Result<OrderState, String> {
    let revision = u64_le(b)?;
    let completed_once = flag(b)?;
    let completed_at_ms = opt_u64(b)?;
    let c_len = bounded_len(b, MAX_CONTRIBUTORS, 12, "贡献者记录数量超出上限")?;
    let mut contributions = BTreeMap::new();
    for _ in 0..c_len {
        let who = u64_le(b)?;
        let qty = number(b)?;
        contributions.insert(who, qty);
    }
    let s_len = bounded_len(b, MAX_SEEN_REQUESTS, 16, "已登记请求数量超出上限")?;
    let mut seen_requests = BTreeSet::new();
    for _ in 0..s_len {
        seen_requests.insert((u64_le(b)?, u64_le(b)?));
    }
    Ok(OrderState::restore(
        base,
        revision,
        completed_once,
        completed_at_ms,
        contributions,
        seen_requests,
    )?)
}

pub(crate) fn put_receipt(
    accepted: u32,
    returned: u32,
    completed_now: bool,
    duplicate: bool,
    revision: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(18);
    out.extend(accepted.to_le_bytes());
    out.extend(returned.to_le_bytes());
    out.push(u8::from(completed_now));
    out.push(u8::from(duplicate));
    put_u64(&mut out, revision);
    out
}

pub(crate) fn put_u64_set(out: &mut Vec<u8>, set: &BTreeSet<u64>) {
    out.extend((set.len() as u32).to_le_bytes());
    for &id in set {
        put_u64(out, id);
    }
}

pub(crate) fn u64_set(b: &mut &[u8], max_items: usize) -> Result<BTreeSet<u64>, String> {
    let len = bounded_len(b, max_items, 8, "集合数量超出上限")?;
    let mut set = BTreeSet::new();
    for _ in 0..len {
        set.insert(u64_le(b)?);
    }
    Ok(set)
}
