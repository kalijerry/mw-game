//! 从 `op` 拆出：`parse_valve`、`filter_item`、`parse_filter` 等。

use super::*;

/// [`valve_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_valve(item: &str) -> Option<u64> {
    item.strip_prefix(VALVE_PREFIX)?.parse().ok()
}

/// 入口过滤的设置文本。
pub fn filter_item(keys: &[&str]) -> String {
    format!("{FILTER_PREFIX}{}", keys.join(","))
}

/// [`filter_item`] 的逆：不是这种编码为 `None`。
pub fn parse_filter(item: &str) -> Option<Vec<&str>> {
    Some(split_keys(item.strip_prefix(FILTER_PREFIX)?))
}

/// 分拣名单的设置文本。
pub fn list_item(exit: u8, keys: &[&str]) -> String {
    format!("{LIST_PREFIX}{exit}:{}", keys.join(","))
}

/// [`list_item`] 的逆：出口序号加物品键。不是这种编码或序号不是数为 `None`。
pub fn parse_list(item: &str) -> Option<(u8, Vec<&str>)> {
    let (exit, keys) = item.strip_prefix(LIST_PREFIX)?.split_once(':')?;
    Some((exit.parse().ok()?, split_keys(keys)))
}

/// 各面进出的设置文本。
pub fn faces_item(faces: u16) -> String {
    format!("{FACES_PREFIX}{faces}")
}

/// [`faces_item`] 的逆：不是这种编码、不是数或超出六个面为 `None`。
pub fn parse_faces(item: &str) -> Option<u16> {
    let faces: u16 = item.strip_prefix(FACES_PREFIX)?.parse().ok()?;
    (faces <= 0x0fff).then_some(faces)
}

/// 机器名拆成同种与档位：`crusher_t3` 是 (`crusher`, 3)，没有后缀算第一档。
pub fn machine_tier(name: &str) -> (&str, u32) {
    let split = name.rsplit_once("_t");
    match split.and_then(|(base, n)| n.parse().ok().map(|n| (base, n))) {
        Some(found) => found,
        None => (name, 1),
    }
}

/// [`machine_tier`] 的逆。
pub fn tier_name(family: &str, tier: u32) -> String {
    match tier {
        1 => family.to_owned(),
        n => format!("{family}_t{n}"),
    }
}

/// 限量管的设置文本。
pub fn limit_item(cap: u32) -> String {
    format!("{LIMIT_PREFIX}{cap}")
}

/// [`limit_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_limit(item: &str) -> Option<u32> {
    item.strip_prefix(LIMIT_PREFIX)?.parse().ok()
}

/// 传输节点的设置文本。
pub fn node_item(kits: u8) -> String {
    format!("{NODE_PREFIX}{kits}")
}

/// [`node_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_node(item: &str) -> Option<u8> {
    item.strip_prefix(NODE_PREFIX)?.parse().ok()
}

pub(super) fn split_keys(s: &str) -> Vec<&str> {
    s.split(',').filter(|k| !k.is_empty()).collect()
}
