//! 从 `ui_scan` 拆出：`is_enabled_color`。

pub(super) fn is_enabled_color(c: mw_ui::draw::Color) -> bool {
    use mw_ui::draw::Color;
    // 对照 Classic / Light / Dark / Raw 四套皮肤的次要（禁用）文字色判定。
    c.3 >= 160
        && !matches!(
            c,
            Color(0x44, 0x47, 0x4f, _)
                | Color(0x50, 0x54, 0x5c, _)
                | Color(0xa9, 0xb4, 0xbd, _)
                | Color(0x8d, 0x9a, 0xa2, _)
        )
}
