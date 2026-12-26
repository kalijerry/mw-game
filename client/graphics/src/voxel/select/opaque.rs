//! 按页暂存不透明命令，直接按页号顺序汇总。
use super::super::batch::PageRun;
use super::{BatchPlan, DrawIndexedIndirectArgs, Scratch};

impl Scratch {
    #[inline]
    pub(super) fn page(&mut self, page: u32) -> &mut Vec<DrawIndexedIndirectArgs> {
        // 连续页直接定位。
        let i = page as usize;
        if self.pages.get(i).is_some_and(|p| p.0 == page) {
            return &mut self.pages[i].1;
        }
        // 稀疏页先试上次的位置。插入新页或下标冲突都可能使它失效，须核对页号。
        let key = i & self.lookup.len().wrapping_sub(1);
        if let Some(&i) = self.lookup.get(key) {
            if self.pages.get(i).is_some_and(|p| p.0 == page) {
                return &mut self.pages[i].1;
            }
        }
        let i = self.pages.partition_point(|p| p.0 < page);
        if self.pages.get(i).is_none_or(|p| p.0 != page) {
            self.pages.insert(i, (page, Vec::new()));
        }
        &mut self.pages[i].1
    }

    pub(super) fn finish(&mut self, plan: &mut BatchPlan) {
        // 全部背向观察者时保留上次的空缓冲，下一次仍可复用。
        if self.pages.iter().all(|(_, cmds)| cmds.is_empty()) {
            return;
        }
        self.pages.retain(|(_, cmds)| !cmds.is_empty());
        // 下标表按实际页数扩展到二的幂，避免按最大页号分配。
        let slots = (self.pages.len() * 2).next_power_of_two();
        self.lookup.resize(slots, 0);
        let single = self.pages.len() == 1;
        if !single {
            let total = self.pages.iter().map(|p| p.1.len()).sum();
            plan.cmds.reserve(total);
        }
        for (i, (page, cmds)) in self.pages.iter_mut().enumerate() {
            self.lookup[*page as usize & (slots - 1)] = i;
            let count = cmds.len();
            plan.runs.push(PageRun {
                page: *page,
                first_cmd: plan.cmds.len() as u32,
                cmd_count: count as u32,
            });
            if single {
                std::mem::swap(&mut plan.cmds, cmds);
            } else {
                plan.cmds.extend_from_slice(cmds);
                cmds.clear();
            }
            // 允许容量翻倍后再波动一倍，避免转向时逐页积攒各自的历史峰值。
            if cmds.capacity() > count * 4 {
                cmds.shrink_to(count);
            }
        }
    }
}
