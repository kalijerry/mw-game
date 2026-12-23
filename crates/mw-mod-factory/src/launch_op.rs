//! 发射控制台按钮的设置文本：`launch:<动作>`，作用在发射台或它的任一配套上。

/// 发射按钮的前缀。
pub const LAUNCH_PREFIX: &str = "launch:";

/// 发射控制台能下的令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchOrder {
    /// 加满就自动发射。
    Auto,
    /// 加满了等人按。
    Hold,
    /// 发射台上这一枚。
    Go,
}

/// 命令的设置文本。
pub fn launch_item(order: LaunchOrder) -> String {
    let word = match order {
        LaunchOrder::Auto => "auto",
        LaunchOrder::Hold => "hold",
        LaunchOrder::Go => "go",
    };
    format!("{LAUNCH_PREFIX}{word}")
}

/// [`launch_item`] 的逆：不是这种编码为 `None`。
pub fn parse_launch(item: &str) -> Option<LaunchOrder> {
    match item.strip_prefix(LAUNCH_PREFIX)? {
        "auto" => Some(LaunchOrder::Auto),
        "hold" => Some(LaunchOrder::Hold),
        "go" => Some(LaunchOrder::Go),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_round_trip_and_other_text_is_refused() {
        for order in [LaunchOrder::Auto, LaunchOrder::Hold, LaunchOrder::Go] {
            assert_eq!(parse_launch(&launch_item(order)), Some(order));
        }
        for bad in ["launch:", "launch:now", "lane:1", "go"] {
            assert_eq!(parse_launch(bad), None);
        }
    }
}
