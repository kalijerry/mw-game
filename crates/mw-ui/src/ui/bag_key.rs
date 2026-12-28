//! 背包键和 Esc 一样关窗口；正在打字时留给输入框。

use super::Screen;

impl Screen {
    /// 这一页的背包键是否当 Esc 用。背包、机器、配方、任务书等页面自己处理。
    pub(super) fn bag_key_closes(&self) -> bool {
        match self {
            Self::Drive(_)
            | Self::Cabinet(_)
            | Self::Disposal(_)
            | Self::Tank(_)
            | Self::Fleet(_)
            | Self::Site(_)
            | Self::Order(_) => true,
            Self::List(s) => !s.typing(),
            Self::Form(s) => !s.typing(),
            Self::Route(s) => !s.typing(),
            Self::Providers(s) => !s.is_search_focused(),
            Self::Pattern(s) => !s.is_search_focused(),
            // 终端不点搜索框也能直接打字，搜到一半时背包键仍是字母。
            Self::Vault(s) => !s.is_search_focused() && s.query.search.is_empty(),
            _ => false,
        }
    }
}
