//! 原子配方填料纯规则规划器：支持 1×、最大批量、补齐与部分填料，
//! 按“合成格 → 主背包 → 快捷栏 → 行囊 → 副手 → 可达容器”优先级取料，
//! 优先拆散小堆、支持满包原位交换，并严格保护带附加数据的物品。

mod returns;
mod solve;
mod targets;

use std::collections::BTreeMap;

use mw_coord::Coord;

use crate::data::DataId;
use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::{PlayerInv, GRID_ROW, GRID_SLOTS};
use crate::recipe::{Kind, Recipe};

pub use solve::plan_fill;

/// 填料模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FillMode {
    /// 填入 1× 配方原料（若合成格已有同配方完整批次则再追加 1×）。
    Once,
    /// 一键填入当前可做的最大批次，受堆叠上限与不可堆叠物品约束。
    MaxBatch,
    /// 仅补齐当前合成格已有材料到完整批次所缺的部分。
    TopUpMissing,
    /// 填入当前拥有的部分原料，其余缺口槽位保留在 `deficits` 供虚影提示。
    Partial,
}

impl FillMode {
    /// 协议与日志使用的稳定一字节编码。
    pub const fn code(self) -> u8 {
        match self {
            Self::Once => 0,
            Self::MaxBatch => 1,
            Self::TopUpMissing => 2,
            Self::Partial => 3,
        }
    }

    /// 从一字节编码还原填料模式。
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Once),
            1 => Some(Self::MaxBatch),
            2 => Some(Self::TopUpMissing),
            3 => Some(Self::Partial),
            _ => None,
        }
    }
}

/// 填料取用或归还的物品来源，按优先级严格排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FillSource {
    /// 合成格内现有匹配物品，原地复用或重分配。
    Grid,
    /// 玩家主背包（`9..`）。
    PlayerMain,
    /// 玩家快捷栏（`0..9`），在主背包之后取用。
    PlayerHotbar,
    /// 已装备行囊（`player.pack`）。
    PlayerPack,
    /// 副手槽（`player.off`）。
    PlayerOffhand,
    /// 打开或可达范围内的未上锁邻近容器。
    Container([Coord; 3]),
}

/// 单个可达容器的只读槽位快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerSnap {
    /// 容器的世界方块坐标。
    pub pos: [Coord; 3],
    /// 槽位内容快照。
    pub slots: Vec<Option<ItemStack>>,
}

/// 规划器读取的全部物品来源只读快照。
#[derive(Clone, Copy, Debug)]
pub struct FillSnapshot<'a> {
    /// 玩家主背包（含前 `HOTBAR` 格快捷栏）。
    pub inv: &'a Inventory,
    /// 已装备行囊。
    pub pack: &'a Inventory,
    /// 副手槽。
    pub off: &'a Inventory,
    /// 当前合成格（3×3，行宽 `GRID_ROW`）。
    pub grid: &'a Inventory,
    /// 已按距离升序 + 坐标字典序排列的可达未上锁容器列表。
    pub containers: &'a [ContainerSnap],
}

impl<'a> FillSnapshot<'a> {
    /// 从玩家随身背包与候选容器列表构造只读快照。
    pub fn from_player(player: &'a PlayerInv, containers: &'a [ContainerSnap]) -> Self {
        Self {
            inv: &player.inv,
            pack: &player.pack,
            off: &player.off,
            grid: &player.grid,
            containers,
        }
    }
}

/// 从外部来源抽取的单项记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FillPull {
    /// 来源区域或容器坐标。
    pub source: FillSource,
    /// 该来源内的槽位序号（`PlayerMain`/`PlayerHotbar` 均使用 `inv` 下标）。
    pub slot: usize,
    /// 取出的物品堆（含数量与附加数据句柄）。
    pub stack: ItemStack,
}

/// 将合成格无关或多余物品安全归还（或原位交换）至背包/行囊的记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FillReturn {
    /// 原合成格序号（`0..9`）。
    pub grid_slot: usize,
    /// 归还目标区域（`PlayerMain`、`PlayerHotbar` 或 `PlayerPack`）。
    pub dest: FillSource,
    /// 目标槽位序号。
    pub dest_slot: usize,
    /// 归还的物品堆。
    pub stack: ItemStack,
}

/// 单个合成格槽位的目标规划。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FillSlotPlan {
    /// 3×3 合成格下标（`0..9`）。
    pub grid_slot: usize,
    /// 目标物品编号。
    pub item: ItemId,
    /// 附加数据句柄（标准配方为 `None`）。
    pub data: Option<DataId>,
    /// 该格最终件数。
    pub count: u32,
}

/// 单个配方槽位的缺料统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotDeficit {
    /// 3×3 合成格下标（`0..9`）。
    pub grid_slot: usize,
    /// 缺失物品编号。
    pub item: ItemId,
    /// 当前全部来源合计可用量。
    pub have: u32,
    /// 本次目标所需总量。
    pub need: u32,
}

/// 纯规划器产出的原子填料计划，保证总件数严格守恒。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FillPlan {
    /// 稳定配方标识。
    pub recipe_id: String,
    /// 合成格边长（2 或 3）。
    pub dim: u8,
    /// 执行的填料模式。
    pub mode: FillMode,
    /// 达成的完整批次数（部分填料未齐时为 0）。
    pub batches: u32,
    /// 目标合成格各非空槽位明细。
    pub slots: Vec<FillSlotPlan>,
    /// 从非合成格来源抽取的明细（按来源优先级有序）。
    pub pulls: Vec<FillPull>,
    /// 从合成格退回或原位交换至玩家背包/行囊的明细。
    pub returns: Vec<FillReturn>,
    /// 未填满的槽位缺口（仅 `Partial` 模式可能非空）。
    pub deficits: Vec<SlotDeficit>,
    /// 执行完成后的完整 3×3 合成格内容。
    pub target_grid: [Option<ItemStack>; GRID_SLOTS],
}

/// 填料规划失败原因；出错时调用方不应对状态做任何改动。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillError {
    /// 非合成格配方（例如设备加工）或合成格边长非法。
    UnsupportedRecipe,
    /// 配方需要 3×3 工作台，无法放入当前 2×2 随身格。
    NeedsWorkbench,
    /// 可用材料不足，附各缺料槽位明细。
    MissingIngredients {
        /// 缺料槽位列表。
        deficits: Vec<SlotDeficit>,
    },
    /// 背包与行囊已满，无法安全归还合成格内无关物品。
    InventoryFull {
        /// 至少还需空出的槽位数。
        need_slots: usize,
    },
}

/// 按距 `origin` 的平方距离升序、坐标字典序去重排序容器坐标，兼容 64 位坐标不溢出。
pub fn sort_container_coords(origin: [Coord; 3], coords: &mut Vec<[Coord; 3]>) {
    coords.sort_unstable_by_key(|&p| {
        let dx = i128::from(p[0]) - i128::from(origin[0]);
        let dy = i128::from(p[1]) - i128::from(origin[1]);
        let dz = i128::from(p[2]) - i128::from(origin[2]);
        (dx * dx + dy * dy + dz * dz, p)
    });
    coords.dedup();
}

/// 配方映射到 3×3 合成格槽位：`(grid_slot, item)`。不适配 `dim` 时返回 `None`。
pub fn recipe_layout(recipe: &Recipe, dim: usize) -> Option<Vec<(usize, ItemId)>> {
    if !recipe.is_grid() || !(2..=3).contains(&dim) {
        return None;
    }
    let station_ok = recipe.station == "hand" || (dim >= 3 && recipe.station == "workbench");
    if !station_ok {
        return None;
    }
    let at = |x: usize, y: usize| y * GRID_ROW + x;
    match &recipe.kind {
        Kind::Shaped { w, h, cells } => (*w <= dim && *h <= dim).then(|| {
            cells
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.map(|item| (at(i % w, i / w), item)))
                .collect()
        }),
        Kind::Shapeless(items) => (items.len() <= dim * dim).then(|| {
            items
                .iter()
                .enumerate()
                .map(|(i, &item)| (at(i % dim, i / dim), item))
                .collect()
        }),
        Kind::Process { .. } => None,
    }
}

/// 这一堆能否拿来填料。标准合成只消耗无附加数据的物品，避免吞掉附魔或受损工具；
/// 合成手具不会被消耗，磨损过的照样能用。
pub(crate) fn usable(reg: &ItemRegistry, stack: ItemStack) -> bool {
    stack.data.is_none() || reg.is_grid_tool(stack.item)
}

/// [`usable`] 且正是要找的物品。
pub(crate) fn matches(reg: &ItemRegistry, stack: ItemStack, item: ItemId) -> bool {
    stack.item == item && usable(reg, stack)
}

/// 统计快照全部来源中每种无附加数据物品的可用总量。
pub fn available_counts(reg: &ItemRegistry, snapshot: &FillSnapshot<'_>) -> BTreeMap<ItemId, u32> {
    let mut map = BTreeMap::new();
    let mut add = |slots: &[Option<ItemStack>]| {
        for s in slots.iter().flatten().filter(|s| usable(reg, **s)) {
            let e = map.entry(s.item).or_insert(0u32);
            *e = e.saturating_add(s.count);
        }
    };
    add(snapshot.grid.slots());
    add(snapshot.inv.slots());
    add(snapshot.pack.slots());
    add(snapshot.off.slots());
    for c in snapshot.containers {
        add(&c.slots);
    }
    map
}

/// 计算单条配方在给定快照下最多可做的完整批次数。
pub fn max_batches(
    reg: &ItemRegistry,
    snapshot: &FillSnapshot<'_>,
    recipe: &Recipe,
    dim: u8,
) -> Result<u32, FillError> {
    solve::max_batches_inner(reg, snapshot, recipe, dim)
}
