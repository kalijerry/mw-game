//! 读者固定代计数表：引用计数持有某个已提交清单，阻止后台回收删掉它引用的文件。
//!
//! [`PinHandle`] 离开作用域时自动释放计数；最后一个读者退出后，下一次提交或孤儿清理
//! 即可安全回收已不在保留窗口内的旧代文件。

use super::manifest::Manifest;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// 跨读者、协调者与写盘线程共享的固定代引用表。
#[derive(Clone, Default)]
pub struct PinTable(Arc<Mutex<BTreeMap<u64, (usize, Manifest)>>>);

impl PinTable {
    /// 创建一个空的固定代表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 固定一份清单，返回释放句柄。
    pub fn pin(&self, manifest: Manifest) -> PinHandle {
        let gen = manifest.gen;
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.entry(gen)
            .and_modify(|(count, _)| *count += 1)
            .or_insert((1, manifest));
        PinHandle {
            gen,
            table: self.clone(),
        }
    }

    /// 当前被固定的所有清单快照（供回收保留集合使用）。
    pub fn manifests(&self) -> Vec<Manifest> {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.values().map(|(_, m)| m.clone()).collect()
    }

    /// 当前被固定代的数量。
    pub fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// 是否没有任何被固定的代。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 被固定的最旧代号；无固定代返回 `None`。
    pub fn oldest_gen(&self) -> Option<u64> {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.keys().next().copied()
    }

    fn release(&self, gen: u64) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((count, _)) = g.get_mut(&gen) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                g.remove(&gen);
            }
        }
    }
}

/// 单个读者的固定代守卫；离开作用域时自动减少引用计数。
pub struct PinHandle {
    gen: u64,
    table: PinTable,
}

impl PinHandle {
    /// 本句柄固定的代号。
    pub fn generation(&self) -> u64 {
        self.gen
    }
}

impl Drop for PinHandle {
    fn drop(&mut self) {
        self.table.release(self.gen);
    }
}
