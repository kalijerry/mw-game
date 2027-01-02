//! 玩家在光影包页上点了什么，回传给宿主。

/// 允许多久。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantScope {
    /// 仅本次运行。
    Session,
    /// 记住此版本。
    Remember,
}

/// 玩家在页面上做的事，交给宿主处理。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackIntent {
    /// 添加本地包（选目录由宿主做）。
    Add,
    /// 重新读取目录。
    Refresh,
    /// 启用某个包。
    Use(String),
    /// 取消登记，不删除玩家文件。
    Unregister(String),
    /// 在文件管理器里定位包目录。
    Locate(String),
    /// 重新校验某个包。
    Recheck(String),
    /// 玩家允许加载某份主库和它带的依赖。
    Grant {
        /// 包标识。
        pack: String,
        /// 主库的相对路径。
        library: String,
        /// 授权框里显示的那组内容的摘要。
        digest: String,
        /// 允许多久。
        scope: GrantScope,
    },
    /// 玩家拒绝加载某份主库。
    Deny {
        /// 包标识。
        pack: String,
        /// 主库的相对路径。
        library: String,
    },
    /// 撤销某个包的授权；`file` 为 `None` 时撤销整个包。
    /// 撤销共用依赖时，宿主要停掉所有带着它的主库。
    Revoke {
        /// 包标识。
        pack: String,
        /// 主库或依赖的相对路径。
        file: Option<String>,
    },
    /// 清除本机全部授权。
    RevokeAll,
}
