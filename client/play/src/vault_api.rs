//! 游戏会话对外的库网终端查询条件与行类型：界面按这些普通类型查看库存，不必认识库网。

/// 终端页的查询条件，只用普通类型，界面外壳不必认识库网。
#[derive(Clone, Debug, Default)]
pub struct VaultFilter {
    pub search: String,
    pub items: bool,
    pub fluids: bool,
    pub by_count: bool,
    pub descending: bool,
}

/// 终端页的一行库存。流体数量是毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultLine {
    pub key: u32,
    pub fluid: bool,
    pub name: String,
    pub count: u64,
    pub craftable: bool,
}
