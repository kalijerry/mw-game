//! 供召唤卵登记读取野生动物显示名与主色的只读查询。

/// 返回野生动物 `(中文名, 英文名, 配色槽位)`；不是野生动物返回 `None`。
pub fn wild_egg_info(kind: &str) -> Option<(&'static str, &'static str, &'static [String])> {
    let a = mw_fauna::animal(kind)?;
    Some((a.zh.as_str(), a.en.as_str(), a.colors.as_slice()))
}

/// 返回全部已登记野生动物的种类名（与 `mw_fauna::animals()` 同源）。
pub fn wild_kinds() -> Vec<&'static str> {
    mw_fauna::animals()
        .iter()
        .map(|a| a.kind.as_str())
        .collect()
}
