//! 宿主和光影包页之间传的数据：要显示什么，玩家点了什么。

/// 页面要显示的全部内容，由宿主给出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderPackView {
    /// 当前渲染后端的显示名；不知道时留空。
    pub backend: String,
    /// 实际在用的包的稳定标识；和已选择的不同说明发生了回退。
    pub in_use: Option<String>,
    /// 实际在用的是不是只有基础效果。
    pub basic_only: bool,
    /// 列表里的包，顺序即显示顺序。
    pub packs: Vec<PackRow>,
    /// 能不能添加本地包和刷新。
    pub import: Availability,
}

impl ShaderPackView {
    /// 按标识找某个包里的某个 Pass。
    pub(crate) fn pass(&self, pack: &str, pass: &str) -> Option<&NativePass> {
        let row = self.packs.iter().find(|p| p.key == pack)?;
        row.passes.iter().find(|p| p.id == pass)
    }
}

/// 一个动作现在能不能做。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Availability {
    /// 可以做。
    Ready,
    /// 做不了，附给玩家看的原因。
    Unavailable(String),
}

/// 列表里的一个光影包。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackRow {
    /// 稳定标识，写成“来源:名字”。
    pub key: String,
    /// 显示名。
    pub name: String,
    /// 版本号；没有就留空。
    pub version: String,
    /// 来源目录或说明。
    pub source: String,
    /// 状态。
    pub status: PackStatus,
    /// 随游戏附带的包不能取消登记。
    pub builtin: bool,
    /// 各项效果和它们实际的状态。
    pub effects: Vec<Effect>,
    /// 随包的原生 Pass；纯数据包为空。
    pub passes: Vec<NativePass>,
    /// 诊断页逐行显示的内容。
    pub diagnostics: Vec<String>,
}

/// 一个包现在的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackStatus {
    /// 正在使用。
    InUse,
    /// 可以启用。
    Ready,
    /// 只有基础效果生效。
    BasicOnly,
    /// 有必需的原生 Pass 还没授权。
    NeedsConsent,
    /// 版本或文件变了，要重新确认。
    UpdatePending,
    /// 目录找不到了。
    Missing,
    /// 当前后端或设备用不了。
    Incompatible,
    /// 上次启用它之后异常退出。
    LastStartFailed,
}

impl PackStatus {
    /// 这种状态下能不能点“启用”。缺授权由宿主在启用时拒绝，界面先拦住。
    pub(crate) fn usable(self) -> bool {
        !matches!(
            self,
            Self::InUse | Self::NeedsConsent | Self::Missing | Self::Incompatible
        )
    }

    /// 语言键。
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::InUse => "shaderpack.status.in_use",
            Self::Ready => "shaderpack.status.ready",
            Self::BasicOnly => "shaderpack.status.basic_only",
            Self::NeedsConsent => "shaderpack.status.needs_consent",
            Self::UpdatePending => "shaderpack.status.update_pending",
            Self::Missing => "shaderpack.status.missing",
            Self::Incompatible => "shaderpack.status.incompatible",
            Self::LastStartFailed => "shaderpack.status.last_start_failed",
        }
    }
}

/// 一项效果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    /// 显示名。
    pub name: String,
    /// 实际状态和原因，直接给玩家看。
    pub state: String,
}

/// 一个需要单独授权的原生 Pass，授权框显示的就是这些内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativePass {
    /// Pass 的稳定标识。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 必需的 Pass 被拒绝时整个包不能启用。
    pub required: bool,
    /// 这个 Pass 做什么。
    pub purpose: String,
    /// 现在的授权状态。
    pub grant: GrantState,
    /// 主库和全部随包依赖。
    pub files: Vec<NativeFile>,
    /// 平台与架构。
    pub platform: String,
    /// 接口版本。
    pub interface: String,
    /// 程序版本。
    pub module_version: String,
    /// 发布者核验结果。
    pub publisher: Publisher,
    /// 对应这组文件和声明的摘要，授权时原样带回。
    pub digest: String,
    /// 和上次允许的内容相比有什么变化。
    pub changes: Vec<Change>,
    /// 预检没通过的原因；有值时只能关闭授权框。
    pub blocked: Option<String>,
}

impl NativePass {
    /// 能不能让玩家选“允许”。
    pub(crate) fn allowable(&self) -> bool {
        self.blocked.is_none() && self.publisher != Publisher::Invalid && !self.files.is_empty()
    }

    /// 主库。
    pub(crate) fn main_file(&self) -> Option<&NativeFile> {
        self.files.iter().find(|f| f.role == FileRole::Main)
    }
}

/// 授权状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantState {
    /// 还没问过。
    NotAsked,
    /// 玩家拒绝了。
    Denied,
    /// 本次运行内允许。
    Session,
    /// 记住了此版本。
    Remembered,
}

impl GrantState {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::NotAsked => "shaderpack.grant.not_asked",
            Self::Denied => "shaderpack.grant.denied",
            Self::Session => "shaderpack.grant.session",
            Self::Remembered => "shaderpack.grant.remembered",
        }
    }

    /// 有没有可撤销的记录。
    pub(crate) fn revocable(self) -> bool {
        matches!(self, Self::Session | Self::Remembered)
    }
}

/// 一个会被加载的文件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeFile {
    /// 主库还是依赖。
    pub role: FileRole,
    /// 相对包目录的路径。
    pub path: String,
    /// 完整路径。
    pub full_path: String,
    /// 字节数。
    pub size: u64,
    /// 内容的 SHA-256。
    pub sha256: String,
    /// 用途。
    pub purpose: String,
}

/// 文件的角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileRole {
    /// 主库。
    Main,
    /// 随包依赖。
    Dependency,
}

/// 发布者核验结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Publisher {
    /// 没有签名。
    Unsigned,
    /// 有署名但无法核实。
    Unverified(String),
    /// 已核验。
    Verified(String),
    /// 签名无效，不能允许。
    Invalid,
}

/// 和上次相比的一处变化。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// 哪一类。
    pub kind: ChangeKind,
    /// 文件路径或来源。
    pub what: String,
}

/// 变化的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// 新增。
    Added,
    /// 删除。
    Removed,
    /// 内容换了。
    Replaced,
    /// 来源变了。
    Source,
}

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
    /// 玩家允许加载某个 Pass 的这一组文件。
    Grant {
        /// 包标识。
        pack: String,
        /// Pass 标识。
        pass: String,
        /// 授权框里显示的那组内容的摘要。
        digest: String,
        /// 允许多久。
        scope: GrantScope,
    },
    /// 玩家拒绝加载某个 Pass。
    Deny {
        /// 包标识。
        pack: String,
        /// Pass 标识。
        pass: String,
    },
    /// 撤销某个包的授权；`pass` 为 `None` 时撤销整个包。
    Revoke {
        /// 包标识。
        pack: String,
        /// Pass 标识。
        pass: Option<String>,
    },
    /// 清除本机全部授权。
    RevokeAll,
}
