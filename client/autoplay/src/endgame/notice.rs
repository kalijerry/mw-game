//! 权威服务端发来的终局通关通知。

/// 通知的前缀。
pub const FACTORY_VICTORY_PREFIX: &str = "factory_victory:";

/// 解析权威服务端发来的 `factory_victory:<at_ms>:<medals_csv>` 系统通知。
pub fn parse_factory_victory_notice(text: &str) -> Option<(u64, Vec<String>)> {
    let rest = text.trim().strip_prefix(FACTORY_VICTORY_PREFIX)?;
    let (at_raw, medals_raw) = rest.split_once(':')?;
    let at_ms = at_raw.parse::<u64>().ok()?;
    let medals = medals_raw
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some((at_ms, medals))
}

pub(super) fn victory_since(told: &[String], first: usize) -> Option<u64> {
    told.iter().skip(first).find_map(|text| {
        let (at, medals) = parse_factory_victory_notice(text)?;
        medals
            .iter()
            .any(|m| m == "base:medal_warp_gate")
            .then_some(at)
    })
}
