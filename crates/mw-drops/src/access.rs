//! 按编号读写：查询、就近枚举、绝对改写数量与编号修整。供领域层按编号拾取。

use crate::drops::{Drops, ItemDrop};

impl Drops {
    /// 按编号取一个掉落物。
    pub fn get(&self, id: u64) -> Option<&ItemDrop> {
        self.list.iter().find(|d| d.id == id)
    }

    /// 中心在 `pos`、半径 `r` 以内的掉落物，按编号升序。
    pub fn near(&self, pos: [f32; 3], r: f32) -> Vec<&ItemDrop> {
        let r2 = r * r;
        let mut out: Vec<&ItemDrop> = self
            .list
            .iter()
            .filter(|d| (0..3).map(|k| (d.pos[k] - pos[k]).powi(2)).sum::<f32>() <= r2)
            .collect();
        out.sort_by_key(|d| d.id);
        out
    }

    /// 下一个将分配的编号，至少为 1。
    pub fn next_id(&self) -> u64 {
        self.next.max(1)
    }

    /// 绝对写入某个掉落物的件数，0 表示移除。编号不存在时什么也不做，返回 `false`。
    pub fn set_count(&mut self, id: u64, count: u32) -> bool {
        let Some(at) = self.list.iter().position(|d| d.id == id) else {
            return false;
        };
        if count == 0 {
            self.list.remove(at);
        } else {
            self.list[at].count = count;
        }
        true
    }

    /// 给旧档里编号为 0 的掉落物分配新编号：0 保留给“新建”，不能作为拾取目标。
    pub fn renumber_zero(&mut self) {
        for at in 0..self.list.len() {
            if self.list[at].id == 0 {
                self.list[at].id = self.next.max(1);
                self.next = self.list[at].id + 1;
            }
        }
    }

    /// 为没有稳定键的掉落物补键：`name` 按物品编号给出名称，未知则保持为空。
    pub fn fill_keys(&mut self, name: &dyn Fn(u32) -> Option<String>) {
        for d in self.list.iter_mut().filter(|d| d.key.is_empty()) {
            if let Some(k) = name(d.item) {
                d.key = k;
            }
        }
    }

    /// 按稳定键重新解析物品编号，物品表重排后据此对齐。`id` 未知则保持原值。
    pub fn remap_items(&mut self, id: &dyn Fn(&str) -> Option<u32>) {
        for d in self.list.iter_mut().filter(|d| !d.key.is_empty()) {
            if let Some(i) = id(&d.key) {
                d.item = i;
            }
        }
    }
}
