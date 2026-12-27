//! 过程调节器的设置文本：走 [`crate::Kind::Configure`]，一行 `regulate:<比例>,<积分>,<阻尼>`。

/// 调节设置的前缀。
pub const REGULATE_PREFIX: &str = "regulate:";

/// 三个旋钮的最大位置。
pub const REGULATE_MAX: u8 = 9;

/// 一条设置的文本：旋钮按比例、积分、阻尼排。
pub fn regulate_item(knobs: [u8; 3]) -> String {
    let [gain, integral, damping] = knobs;
    format!("{REGULATE_PREFIX}{gain},{integral},{damping}")
}

/// [`regulate_item`] 的逆；不是这种编码、个数不对或超出范围为 `None`。
pub fn parse_regulate(spec: &str) -> Option<[u8; 3]> {
    let mut parts = spec.strip_prefix(REGULATE_PREFIX)?.split(',');
    let mut knobs = [0; 3];
    for k in &mut knobs {
        *k = parts.next()?.parse().ok().filter(|v| *v <= REGULATE_MAX)?;
    }
    parts.next().is_none().then_some(knobs)
}
