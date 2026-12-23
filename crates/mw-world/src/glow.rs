//! 发光变体的命名约定：一个方块可以有两个同外形的兄弟，名字是本名加 `_ready` 与 `_lit`。
//!
//! 设备成形后宿主把部件换成 `_ready`（待机，微亮），运转时换成 `_lit`（全亮），拆掉或不成形时换回本名。
//! 三者占用不同的方块编号，状态就是编号的一部分，区块、存档与网格不需要额外状态；
//! 另有一种 `_whole`：结构成形后整台换成立体造型画，部件换成它，自己不画、不挡光；散了换回本名。
//! 拆除与取块按本名处理，蓝图把它们当作同一种方块。本模块只给命名与查找，不决定谁在什么时候换。

use crate::block::{BlockId, BlockRegistry};

/// 待机变体的名字后缀。
pub const READY_SUFFIX: &str = "_ready";
/// 运转变体的名字后缀。
pub const LIT_SUFFIX: &str = "_lit";

/// 成形后由整台造型代画的变体的名字后缀。
pub const WHOLE_SUFFIX: &str = "_whole";

/// 一个方块的三种外观，`base` 是本名。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glow {
    /// 本名方块。
    pub base: BlockId,
    /// 待机变体。
    pub ready: BlockId,
    /// 运转变体。
    pub lit: BlockId,
}

/// 方块名去掉外观后缀后的本名；没有后缀则原样返回。
pub fn base_name(name: &str) -> &str {
    name.strip_suffix(LIT_SUFFIX)
        .or_else(|| name.strip_suffix(READY_SUFFIX))
        .or_else(|| name.strip_suffix(WHOLE_SUFFIX))
        .unwrap_or(name)
}

/// 按本名查三种外观，缺任一个返回 `None`。
pub fn glow_of(reg: &dyn BlockRegistry, base_name: &str) -> Option<Glow> {
    Some(Glow {
        base: reg.lookup(base_name)?,
        ready: reg.lookup(&format!("{base_name}{READY_SUFFIX}"))?,
        lit: reg.lookup(&format!("{base_name}{LIT_SUFFIX}"))?,
    })
}

/// `base` 的 `_whole` 变体的全部编号，朝北在前；没有就是空的。
pub fn whole_of(reg: &dyn BlockRegistry, base_name: &str) -> Vec<BlockId> {
    let Some(first) = reg.lookup(&format!("{base_name}{WHOLE_SUFFIX}")) else {
        return Vec::new();
    };
    let count = reg.state(first).map_or(1, |s| s.kind.variants());
    (0..u32::from(count))
        .map(|i| BlockId(first.0 + i))
        .collect()
}
