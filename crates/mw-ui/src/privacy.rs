//! 隐私模式（直播/录屏）下的展示脱敏格式化。
//!
//! 仅替换界面与提示文本，绝不改变底层真实坐标、路标数据或网络连接地址。

/// 坐标脱敏占位符（固定长度，避免泄露位数与正负号）。
pub const HIDDEN_COORDS: &str = "•••";

/// 单个坐标轴或数值的展示文本；`hidden` 为真时返回 [`HIDDEN_COORDS`]。
pub fn mask_axis(hidden: bool, value: i64) -> String {
    if hidden {
        HIDDEN_COORDS.to_owned()
    } else {
        value.to_string()
    }
}

/// 已格式化文本（如浮点坐标或距离）的脱敏展示。
pub fn mask_text(hidden: bool, shown: impl Into<String>) -> String {
    if hidden {
        HIDDEN_COORDS.to_owned()
    } else {
        shown.into()
    }
}

/// 隐藏时返回三轴坐标的字符串占位，格式如 `x, z` 或 `•••, •••`。
pub fn mask_xz(hidden: bool, x: i64, z: i64) -> String {
    if hidden {
        format!("{HIDDEN_COORDS}, {HIDDEN_COORDS}")
    } else {
        format!("{x}, {z}")
    }
}

/// 隐藏时返回三轴坐标的空格分隔占位，格式如 `x y z` 或 `••• ••• •••`。
pub fn mask_xyz_space(hidden: bool, x: i64, y: i64, z: i64) -> String {
    if hidden {
        format!("{HIDDEN_COORDS} {HIDDEN_COORDS} {HIDDEN_COORDS}")
    } else {
        format!("{x} {y} {z}")
    }
}

/// 隐藏时返回三轴坐标的逗号分隔占位，格式如 `x, y, z` 或 `•••, •••, •••`。
pub fn mask_xyz_comma(hidden: bool, x: i64, y: i64, z: i64) -> String {
    if hidden {
        format!("{HIDDEN_COORDS}, {HIDDEN_COORDS}, {HIDDEN_COORDS}")
    } else {
        format!("{x}, {y}, {z}")
    }
}

/// 输入框（如服务器地址、房间码、中继地址）的掩码展示。
///
/// 隐藏且非空时使用固定个数 `•` 占位，避免暴露地址长度。
pub fn mask_input(hidden: bool, value: &str) -> String {
    if hidden && !value.is_empty() {
        "••••••••".to_owned()
    } else {
        value.to_owned()
    }
}

/// 服务器或本地控制台地址的展示文本；隐藏时返回本地化占位（`ui.privacy.hidden_addr`）。
pub fn mask_addr(hidden: bool, addr: &str) -> String {
    if hidden {
        crate::i18n::tr("ui.privacy.hidden_addr")
    } else {
        addr.to_owned()
    }
}

/// 端口号的展示文本；隐藏时返回 [`HIDDEN_COORDS`]。
pub fn mask_port(hidden: bool, port: u16) -> String {
    if hidden {
        HIDDEN_COORDS.to_owned()
    } else {
        port.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_coordinates_without_leaking_digits_or_sign() {
        assert_eq!(mask_axis(false, -12345), "-12345");
        assert_eq!(mask_axis(true, -12345), HIDDEN_COORDS);
        assert_eq!(mask_axis(true, 7), HIDDEN_COORDS);

        assert_eq!(mask_xz(false, 10, -20), "10, -20");
        assert_eq!(mask_xz(true, 10, -20), "•••, •••");

        assert_eq!(mask_xyz_space(false, 1, 64, -9), "1 64 -9");
        assert_eq!(mask_xyz_space(true, 1, 64, -9), "••• ••• •••");

        assert_eq!(mask_xyz_comma(false, 1, 64, -9), "1, 64, -9");
        assert_eq!(mask_xyz_comma(true, 1, 64, -9), "•••, •••, •••");

        assert_eq!(mask_text(false, "42 m"), "42 m");
        assert_eq!(mask_text(true, "42 m"), HIDDEN_COORDS);
    }

    #[test]
    fn masks_addresses_and_inputs_with_fixed_length_placeholder() {
        assert_eq!(mask_input(false, "192.168.1.5:28080"), "192.168.1.5:28080");
        assert_eq!(mask_input(true, ""), "");
        assert_eq!(
            mask_input(true, "a"),
            mask_input(true, "long.example.invalid:28080")
        );
        assert!(!mask_input(true, "192.168.1.5:28080").contains("192"));

        assert_eq!(mask_addr(false, "127.0.0.1:28080"), "127.0.0.1:28080");
        let hidden = mask_addr(true, "127.0.0.1:28080");
        assert!(!hidden.contains("127"));
        assert!(!hidden.contains("28080"));
        assert_eq!(hidden, crate::i18n::tr("ui.privacy.hidden_addr"));

        assert_eq!(mask_port(false, 8080), "8080");
        assert_eq!(mask_port(true, 8080), HIDDEN_COORDS);
    }
}
