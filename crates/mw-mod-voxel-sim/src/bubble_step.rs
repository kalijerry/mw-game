//! 气泡柱、强效硫块间歇泉升降机、冰道滑移与可再生刷块的物理域步进接线。
//!
//! 本模块仅调用 `mw_world` 既有的纯底座规则与只读视图 [`PhysicsRead`]，
//! 零新增依赖、不修改 `base:voxel_sim` 存档格式。所有世界坐标统一使用 64 位 [`Coord`]，
//! 竖直扫描与推升高度计算均使用检查加法，避免极端坐标溢出。

use crate::cells::{bp, PhysicsRead, Pos};
use mw_world::{
    blocks_fluid_only, bubble_column_at, bubble_contact_effect, bubble_step_velocity,
    fluid_regen_outcome, geyser_state_at, ice_slip_drag, mud_dehydrates_to_clay, step_ice_item_vel,
    BlockAccess, BlockId, BlockPos, Coord, FluidClass, BUBBLE_UP_SPEED, CLAY_BLOCK,
    GROUND_SLIP_DRAG, MAX_BUBBLE_COLUMN_HEIGHT,
};

pub use mw_world::{BubbleContact, BubbleKind, GeyserMode, GeyserState, RegenProduct};

struct ReadWorld<'a>(&'a dyn PhysicsRead);

impl BlockAccess for ReadWorld<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block([pos.x, pos.y, pos.z])
    }
}

/// 气泡柱在某格处的完整采样结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleSample {
    /// 气泡柱方向类型（上升或下沉漩涡）。
    pub kind: BubbleKind,
    /// `pos` 下方到柱底之间的连续水源格数（不含 `pos` 本身，上限 [`MAX_BUBBLE_COLUMN_HEIGHT`]）。
    pub depth_below: usize,
    /// 对该格实体的接触效果（补氧、灼伤与目标竖直速度）。
    pub contact: BubbleContact,
}

/// 强效硫块间歇泉单步采样结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeyserStepOut {
    /// 当前游戏时刻的间歇泉状态快照。
    pub state: GeyserState,
    /// 喷发推升顶界的 64 位 Y 坐标（`pos[1] + lift_height`）；若算术溢出则为 `None`。
    pub top_y: Option<Coord>,
    /// 喷发时施加的向上目标速度（格/秒）；未喷发时为 `0.0`。
    pub lift_target_vel_y: f32,
    /// 当前是否向周围散发反胃毒气。
    pub emits_toxic_gas: bool,
}

fn scan_water_depth_below(view: &dyn PhysicsRead, pos: Pos) -> usize {
    let reg = view.registry();
    let mut y = pos[1];
    let mut depth = 0usize;
    for _ in 0..MAX_BUBBLE_COLUMN_HEIGHT {
        let Some(next_y) = y.checked_add(-1) else {
            break;
        };
        let Some(id) = view.block([pos[0], next_y, pos[2]]) else {
            break;
        };
        let is_src = reg.fluid_class(id) == Some(FluidClass::Water)
            && reg.fluid(id).is_some_and(|f| f.is_source());
        if !is_src {
            break;
        }
        depth += 1;
        y = next_y;
    }
    depth
}

/// 采样 `pos` 处的气泡柱类型、下方水源扫深与接触效果（补氧/灼伤/目标竖直速度）。
pub fn sample_bubble_column(
    view: &dyn PhysicsRead,
    pos: Pos,
    sneaking: bool,
) -> Option<BubbleSample> {
    let world = ReadWorld(view);
    let kind = bubble_column_at(&world, view.registry(), bp(pos))?;
    let depth_below = scan_water_depth_below(view, pos);
    let contact = bubble_contact_effect(kind, sneaking);
    Some(BubbleSample {
        kind,
        depth_below,
        contact,
    })
}

/// 若 `pos` 位于有效气泡柱内，按固定步长 `dt_sec`（秒）推进竖直速度并返回采样结果。
pub fn step_bubble_velocity(
    view: &dyn PhysicsRead,
    pos: Pos,
    vel_y: f32,
    sneaking: bool,
    dt_sec: f32,
) -> Option<(f32, BubbleSample)> {
    let sample = sample_bubble_column(view, pos, sneaking)?;
    let next_vel_y = bubble_step_velocity(vel_y, sample.kind, dt_sec);
    Some((next_vel_y, sample))
}

/// 采样并步进 `pos` 处的强效硫块间歇泉升降机状态。
pub fn step_geyser(view: &dyn PhysicsRead, pos: Pos, now_ms: u64) -> Option<GeyserStepOut> {
    let world = ReadWorld(view);
    let state = geyser_state_at(&world, view.registry(), bp(pos), now_ms)?;
    let top_y = pos[1].checked_add(Coord::from(state.lift_height));
    let lift_target_vel_y = if state.erupting { BUBBLE_UP_SPEED } else { 0.0 };
    Some(GeyserStepOut {
        state,
        top_y,
        lift_target_vel_y,
        emits_toxic_gas: state.emits_toxic_gas,
    })
}

/// 若间歇泉正在喷发且 `entity_y` 处于 `(pos[1], pos[1] + lift_height]` 推升区间内，
/// 按固定步长 `dt_sec`（秒）推进实体竖直速度。
pub fn step_geyser_entity_velocity(
    view: &dyn PhysicsRead,
    pos: Pos,
    entity_y: Coord,
    vel_y: f32,
    now_ms: u64,
    dt_sec: f32,
) -> Option<(f32, GeyserStepOut)> {
    let out = step_geyser(view, pos, now_ms)?;
    if !out.state.erupting {
        return None;
    }
    let top_y = out.top_y?;
    if entity_y <= pos[1] || entity_y > top_y {
        return None;
    }
    let next_vel_y = bubble_step_velocity(vel_y, BubbleKind::Up, dt_sec);
    Some((next_vel_y, out))
}

/// 判定 `pos` 处流体格是否触发可再生刷块或凝结转化。
pub fn check_fluid_regen(view: &dyn PhysicsRead, pos: Pos) -> Option<RegenProduct> {
    let world = ReadWorld(view);
    fluid_regen_outcome(&world, view.registry(), bp(pos))
}

/// 将 [`RegenProduct`] 解析为当前注册表中的方块编号。
pub fn resolve_regen_block(view: &dyn PhysicsRead, product: RegenProduct) -> Option<BlockId> {
    view.registry().lookup(product.block_name())
}

/// 判定 `pos` 处泥巴是否满足下方隔一格存在滴水石锥的脱水成粘土条件。
pub fn check_mud_dehydration(view: &dyn PhysicsRead, pos: Pos) -> bool {
    let world = ReadWorld(view);
    mud_dehydrates_to_clay(&world, view.registry(), bp(pos))
}

/// 若 `pos` 处泥巴满足脱水条件且注册表含粘土方块，返回拟议的粘土写入。
pub fn step_mud_dehydration(view: &dyn PhysicsRead, pos: Pos) -> Option<(Pos, BlockId)> {
    if !check_mud_dehydration(view, pos) {
        return None;
    }
    let clay = view.registry().lookup(CLAY_BLOCK)?;
    Some((pos, clay))
}

/// 按确定性坐标序扫描候选格，返回所有命中的可再生刷块/凝结及泥巴脱水拟议写入。
///
/// 相同世界状态与候选集合下，无论输入顺序如何，均产生完全一致的输出。
pub fn step_regen_candidates(view: &dyn PhysicsRead, candidates: &[Pos]) -> Vec<(Pos, BlockId)> {
    let mut sorted = candidates.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = Vec::new();
    for pos in sorted {
        if let Some(product) = check_fluid_regen(view, pos) {
            if let Some(id) = resolve_regen_block(view, product) {
                out.push((pos, id));
                continue;
            }
        }
        if let Some(write) = step_mud_dehydration(view, pos) {
            out.push(write);
        }
    }
    out
}

/// 按脚下方块 `ground_pos` 的滑移阻尼与水流速度 `flow_xz`，推进一步物品水平速度。
pub fn step_ice_slide(
    view: &dyn PhysicsRead,
    ground_pos: Pos,
    vel_xz: [f32; 2],
    flow_xz: [f32; 2],
    dt_sec: f32,
) -> [f32; 2] {
    let drag = view
        .block(ground_pos)
        .map_or(GROUND_SLIP_DRAG, |id| ice_slip_drag(view.registry(), id));
    step_ice_item_vel(vel_xz, flow_xz, drag, dt_sec)
}

/// 判断 `pos` 处方块是否属于“仅截断水流、不阻挡物品滑行”的辅件。
pub fn is_fluid_blocker_only(view: &dyn PhysicsRead, pos: Pos) -> bool {
    view.block(pos)
        .is_some_and(|id| blocks_fluid_only(view.registry(), id))
}
