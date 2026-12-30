//! 产出空间校验接口与总容量实现。

/// 在提交输入前联合校验全部产出能否放下的抽象。
pub trait Space {
    /// 给定 `(物品标识, 需求数量)` 列表，返回短缺条目；全部可放下时返回空列表。
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)>;
}

/// 仅按总件数校验剩余容量的简单实现（短缺统一标记为 `"*"`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity(
    /// 剩余可用的总容量（件数）。
    pub u32,
);

impl Space for Capacity {
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)> {
        let total = need
            .iter()
            .fold(0u64, |n, (_, count)| n.saturating_add(u64::from(*count)));
        let missing = total.saturating_sub(u64::from(self.0));
        if missing == 0 {
            Vec::new()
        } else {
            vec![("*".into(), u32::try_from(missing).unwrap_or(u32::MAX))]
        }
    }
}
