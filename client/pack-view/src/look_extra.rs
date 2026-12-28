//! 玩法包在准星面板上显示的文字。

/// 面板上的一行。`detail` 为真的只在按住 Shift 展开时显示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookLine {
    /// 已按当前语言格式化的显示内容。
    pub text: String,
    /// 是否只在面板展开时显示。
    pub detail: bool,
}

impl LookLine {
    /// 始终可见的摘要。
    pub fn brief(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: false,
        }
    }

    /// 展开后可见的详情。
    pub fn detail(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: true,
        }
    }
}
