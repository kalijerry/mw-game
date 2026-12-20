//! 掉落域的意图与计划：纯数据。

use mw_runtime::action::ResKey;

/// 纯数据意图，由操作表生成。
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// 在 `pos` 生成 `count` 件物品，超过堆叠上限时拆成多堆。
    ///
    /// 账行记在 `Place::Ground(0)`：新建的掉落物尚无编号，约定与账本辅助一致，
    /// 提交时按到达顺序依次分配真实编号。
    Spawn {
        /// 位置，单位米。
        pos: [f32; 3],
        /// 物品键：稳定名称加完整附加数据，数据不同的物品不合并。
        key: ResKey,
        /// 件数，须大于 0。
        count: u32,
        /// 初速，单位米每秒；`None` 为静止。
        vel: Option<[f32; 3]>,
        /// 拾取冷却，单位毫秒。
        delay_ms: u32,
    },
    /// 按编号拾取至多 `max` 件，同刻后到的请求读到的是已减少的余量。
    Take {
        /// 掉落编号，不为 0。
        id: u64,
        /// 本次至多取走的件数，须大于 0。
        max: u32,
        /// 请求读到的域内修订，不符则 `Stale`；`None` 不核对，容忍并发抢拾。
        expect: Option<u64>,
    },
}

/// 域内私有计划，纯数据。
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// 生成：每个元素是一堆的件数。
    Spawn {
        /// 位置。
        pos: [f32; 3],
        /// 初速。
        vel: [f32; 3],
        /// 物品编号，核对时由视图解析。
        item: u32,
        /// 物品键。
        key: ResKey,
        /// 各堆件数，每堆不超过堆叠上限。
        stacks: Vec<u32>,
        /// 拾取冷却，毫秒。
        delay_ms: u32,
    },
    /// 拾取：把该掉落物的件数改为 `left`。
    Take {
        /// 掉落编号。
        id: u64,
        /// 取走的件数。
        take: u32,
        /// 取走后的余量。
        left: u32,
        /// 物品键，用于账行与核对。
        key: ResKey,
    },
}
