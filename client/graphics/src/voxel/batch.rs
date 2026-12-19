//! 体素按页合批规划：排序、连续页合并与多重间接绘制命令生成。

/// 与 `wgpu::util::DrawIndexedIndirectArgs` 对齐的 20 字节间接索引绘制命令。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DrawIndexedIndirectArgs {
    /// 索引数量。
    pub index_count: u32,
    /// 实例数量（体素区块固定为 1）。
    pub instance_count: u32,
    /// 起始索引偏移。
    pub first_index: u32,
    /// 顶点基址偏移。
    pub base_vertex: i32,
    /// 起始实例号（对应 `origins` 缓冲槽位）。
    pub first_instance: u32,
}

/// 待排序与合批的单个区块网格绘制条目。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawEntry {
    /// 区块坐标键，用于确定性次级排序。
    pub key: [i32; 3],
    /// 所在 `Arena` 页编号。
    pub page: u32,
    /// 到相机的距离平方。
    pub dist_sq: f32,
    /// 起始索引偏移。
    pub first_index: u32,
    /// 索引数量。
    pub index_count: u32,
    /// 顶点基址偏移。
    pub base_vertex: u32,
    /// 在 `origins` 存储缓冲中的槽位编号。
    pub slot: u32,
}

/// 同一 `Arena` 页内的一段连续间接绘制命令区间。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRun {
    /// 需要绑定的 `Arena` 页编号。
    pub page: u32,
    /// 在 `BatchPlan::cmds` 中的起始下标。
    pub first_cmd: u32,
    /// 连续命令条数。
    pub cmd_count: u32,
}

/// 单个通道（不透明或半透明）的合批绘制计划。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchPlan {
    /// 按提交顺序排列的间接绘制命令。
    pub cmds: Vec<DrawIndexedIndirectArgs>,
    /// 连续同页命令合并后的页区间。
    pub runs: Vec<PageRun>,
}

impl BatchPlan {
    /// 清空计划内容并复用已分配容量。
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.runs.clear();
    }

    /// 计算该计划在给定 MDI 开关下的 Draw Call 提交次数。
    pub fn draw_calls(&self, mdi: bool) -> usize {
        if mdi {
            self.runs.len()
        } else {
            self.cmds.len()
        }
    }
}

/// 不透明条目按 `(page, dist_sq 近到远, key)` 排序：减少切页并保留页内 Early-Z。
pub fn sort_opaque(entries: &mut [DrawEntry]) {
    entries.sort_unstable_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// 半透明条目严格按 `(dist_sq 远到近, key)` 排序，禁止按页重排以保证混合正确。
pub fn sort_translucent(entries: &mut [DrawEntry]) {
    entries.sort_unstable_by(|a, b| {
        b.dist_sq
            .total_cmp(&a.dist_sq)
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// 将已排序的绘制条目生成 `BatchPlan`（仅合并相邻同页条目，绝不打乱顺序）。
pub fn build_batch_plan(sorted: &[DrawEntry], out: &mut BatchPlan) {
    out.clear();
    out.cmds.reserve(sorted.len());
    for e in sorted {
        out.cmds.push(DrawIndexedIndirectArgs {
            index_count: e.index_count,
            instance_count: 1,
            first_index: e.first_index,
            base_vertex: e.base_vertex as i32,
            first_instance: e.slot,
        });
        match out.runs.last_mut() {
            Some(last) if last.page == e.page => last.cmd_count += 1,
            _ => out.runs.push(PageRun {
                page: e.page,
                first_cmd: (out.cmds.len() - 1) as u32,
                cmd_count: 1,
            }),
        }
    }
}

/// 将 `BatchPlan` 记录到渲染通道：MDI 可用时按页间接多绘，否则逐条 `draw_indexed`。
pub(super) fn record_plan(
    pass: &mut wgpu::RenderPass<'_>,
    arena: &super::arena::Arena,
    plan: &BatchPlan,
    indirect: &wgpu::Buffer,
    mdi: bool,
) {
    const CMD_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
    let mut bound = None;
    for run in &plan.runs {
        if bound != Some(run.page) {
            arena.bind(pass, run.page);
            bound = Some(run.page);
        }
        if mdi {
            pass.multi_draw_indexed_indirect(
                indirect,
                u64::from(run.first_cmd) * CMD_BYTES,
                run.cmd_count,
            );
        } else {
            let start = run.first_cmd as usize;
            let end = start + run.cmd_count as usize;
            for cmd in &plan.cmds[start..end] {
                pass.draw_indexed(
                    cmd.first_index..cmd.first_index + cmd.index_count,
                    cmd.base_vertex,
                    cmd.first_instance..cmd.first_instance + 1,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: [i32; 3], page: u32, dist_sq: f32, slot: u32) -> DrawEntry {
        DrawEntry {
            key,
            page,
            dist_sq,
            first_index: slot * 36,
            index_count: 36,
            base_vertex: slot * 24,
            slot,
        }
    }

    #[test]
    fn indirect_args_size_matches_spec() {
        assert_eq!(std::mem::size_of::<DrawIndexedIndirectArgs>(), 20);
    }

    #[test]
    fn opaque_sorts_by_page_then_near_to_far() {
        let mut entries = vec![
            entry([2, 0, 0], 1, 50.0, 0),
            entry([0, 0, 0], 0, 90.0, 1),
            entry([1, 0, 0], 0, 10.0, 2),
            entry([3, 0, 0], 1, 20.0, 3),
        ];
        sort_opaque(&mut entries);
        let order: Vec<(u32, u32)> = entries.iter().map(|e| (e.page, e.slot)).collect();
        assert_eq!(order, vec![(0, 2), (0, 1), (1, 3), (1, 0)]);

        let mut plan = BatchPlan::default();
        build_batch_plan(&entries, &mut plan);
        assert_eq!(plan.runs.len(), 2);
        assert_eq!(plan.cmds.len(), 4);
        assert_eq!(plan.draw_calls(true), 2);
        assert_eq!(plan.draw_calls(false), 4);
        assert_eq!(plan.cmds[0].first_instance, 2);
        assert_eq!(plan.cmds[3].first_instance, 0);
    }

    #[test]
    fn translucent_keeps_strict_back_to_front_order() {
        let mut entries = vec![
            entry([0, 0, 0], 0, 10.0, 0),
            entry([1, 0, 0], 1, 50.0, 1),
            entry([2, 0, 0], 0, 100.0, 2),
            entry([3, 0, 0], 0, 30.0, 3),
        ];
        sort_translucent(&mut entries);
        let order: Vec<(u32, u32)> = entries.iter().map(|e| (e.page, e.slot)).collect();
        assert_eq!(order, vec![(0, 2), (1, 1), (0, 3), (0, 0)]);

        let mut plan = BatchPlan::default();
        build_batch_plan(&entries, &mut plan);
        // 跨页不合并重排，保持严格的远到近 Alpha 混合顺序。
        assert_eq!(plan.runs.len(), 3);
        assert_eq!(plan.runs[0], PageRun { page: 0, first_cmd: 0, cmd_count: 1 });
        assert_eq!(plan.runs[1], PageRun { page: 1, first_cmd: 1, cmd_count: 1 });
        assert_eq!(plan.runs[2], PageRun { page: 0, first_cmd: 2, cmd_count: 2 });
    }

    #[test]
    fn translucent_single_page_pool_batches_into_one_run() {
        let mut entries: Vec<DrawEntry> = (0..2000)
            .map(|i| entry([i, 0, 0], 0, (i as f32) * 3.0, i as u32))
            .collect();
        sort_translucent(&mut entries);
        let mut plan = BatchPlan::default();
        build_batch_plan(&entries, &mut plan);
        assert_eq!(plan.runs.len(), 1);
        assert_eq!(plan.draw_calls(true), 1);
        assert_eq!(plan.draw_calls(false), 2000);
        assert_eq!(plan.cmds[0].first_instance, 1999);
        assert_eq!(plan.cmds[1999].first_instance, 0);
    }
}
