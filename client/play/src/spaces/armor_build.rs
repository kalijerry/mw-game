//! 载具装甲建造阶段预览与战地应急维修交互状态。
//!
//! - 支持条带主轴 `0°/90°` 旋转预览（`U` ↔ `V`）；
//! - 自动检测同轴相邻装甲格以高亮成条连通；
//! - 自动检测正交 `0°/90°` 叠层或相交板材以提示自动止裂生效；
//! - 提供点焊止裂、敲击整形、补丁加强板三类战地应急维修入口与状态校验。
//!   （当前 `mw_vehicle::World` 仅暴露只读 `armor_state()`，本模块不修改 `crates/` 物理包，
//!   先产出经校验的 [`FieldRepairPlan`] 供宿主后续写入或发往服务端。）

mod logic;

use super::SpaceHost;
use crate::game::VoxelGame;
use mw_fleet::{ArmorState, SeamId};
use mw_scene::scene::armor_overlay::{StripAxis as OverlayStripAxis, ARMOR_FACES};
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockPos, Registry};

/// 建造阶段装甲条带在目标面内的朝向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ArmorStripDir {
    /// `0°`：沿目标面局部 `right`（`+U`）轴。
    #[default]
    U,
    /// `90°`：沿目标面局部 `up`（`+V`）轴。
    V,
}

impl ArmorStripDir {
    /// 在 `0°` 与 `90°` 之间切换条带朝向。
    #[must_use]
    pub const fn rotate(self) -> Self {
        match self {
            Self::U => Self::V,
            Self::V => Self::U,
        }
    }

    /// 映射到叠加层着色器使用的条带轴向。
    #[must_use]
    pub const fn to_overlay_axis(self) -> OverlayStripAxis {
        match self {
            Self::U => OverlayStripAxis::U,
            Self::V => OverlayStripAxis::V,
        }
    }

    /// 计算该朝向在载具局部坐标系下的单位轴向向量。
    #[must_use]
    pub fn local_axis(self, face: u8) -> [i32; 3] {
        let Some(&(_, r, u)) = ARMOR_FACES.get(usize::from(face)) else {
            return [1, 0, 0];
        };
        match self {
            Self::U => r,
            Self::V => u,
        }
    }
}

/// 预览格与相邻装甲的连接形态反馈。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorLinkKind {
    /// 孤立单格。
    None,
    /// 与同轴邻居自动连成更长的装甲条带。
    CoaxialStrip,
    /// 与正交 `0°/90°` 邻居叠层或相交，自动激活止裂。
    CrossPlyArrest,
}

/// 建造阶段单一预览格的朝向、成条连通高亮与止裂反馈。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorPlacementPreview {
    /// 载具局部目标格坐标。
    pub cell: [i32; 3],
    /// 贴附目标面索引 `0..6`。
    pub face: u8,
    /// 当前选择的条带主轴朝向。
    pub strip_dir: ArmorStripDir,
    /// 包含预览格在内的同轴连续条带长度。
    pub strip_len: u32,
    /// 同轴连通的高亮相邻格列表。
    pub connected_cells: Vec<[i32; 3]>,
    /// 是否触发正交 `0°/90°` 自动止裂。
    pub auto_arrest: bool,
    /// 形成正交止裂关系的相邻格列表。
    pub arrest_neighbors: Vec<[i32; 3]>,
    /// 汇总连接形态。
    pub link_kind: ArmorLinkKind,
}

/// 战地应急维修操作种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldRepairKind {
    /// 点焊止裂：修复受损/断开接缝并中止撕裂推进。
    SpotWeld,
    /// 敲击整形：降低受损格的残余塑性凹陷幅值。
    HammerDent,
    /// 补丁加强板：横跨接缝贴装正交止裂锚点。
    PatchPlate,
}

/// 经状态校验生成的战地维修指令计划。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldRepairPlan {
    /// 目标载具空间编号。
    pub space: SpaceKey,
    /// 维修类型。
    pub kind: FieldRepairKind,
    /// 作用局部格（敲击整形必填）。
    pub cell: Option<[i32; 3]>,
    /// 作用接缝（点焊与补丁必填）。
    pub seam: Option<SeamId>,
    /// 目标当前是否满足维修前置条件。
    pub valid: bool,
}

/// 建造预览与战地维修模式状态机。
#[derive(Clone, Debug, Default)]
pub(super) struct ArmorBuildState {
    strip_dir: ArmorStripDir,
    repair_mode: Option<FieldRepairKind>,
    last_preview: Option<ArmorPlacementPreview>,
    last_repair: Option<FieldRepairPlan>,
}

impl ArmorBuildState {
    pub(super) fn rotate_strip(&mut self) -> ArmorStripDir {
        self.strip_dir = self.strip_dir.rotate();
        self.strip_dir
    }

    pub(super) fn strip_dir(&self) -> ArmorStripDir {
        self.strip_dir
    }

    pub(super) fn set_repair_mode(&mut self, mode: Option<FieldRepairKind>) {
        self.repair_mode = mode;
    }

    pub(super) fn repair_mode(&self) -> Option<FieldRepairKind> {
        self.repair_mode
    }

    pub(super) fn last_preview(&self) -> Option<&ArmorPlacementPreview> {
        self.last_preview.as_ref()
    }

    pub(super) fn compute_preview(
        &mut self,
        space: &Space,
        registry: &Registry,
        cell: [i32; 3],
        face: u8,
    ) -> ArmorPlacementPreview {
        let preview = logic::evaluate_preview(self.strip_dir, space, registry, cell, face);
        self.last_preview = Some(preview.clone());
        preview
    }

    pub(super) fn plan_repair(
        &mut self,
        space: SpaceKey,
        kind: FieldRepairKind,
        cell: Option<[i32; 3]>,
        seam: Option<SeamId>,
        state: &ArmorState,
    ) -> FieldRepairPlan {
        let plan = logic::validate_repair(space, kind, cell, seam, state);
        self.last_repair = Some(plan);
        plan
    }
}

impl SpaceHost {
    pub(super) fn note_armor_edit(&mut self, _key: SpaceKey, at: BlockPos) {
        let cell = [at.x as i32, at.y as i32, at.z as i32];
        if self.armor_build.last_preview().is_some_and(|p| {
            p.cell == cell
                || p.connected_cells.contains(&cell)
                || p.arrest_neighbors.contains(&cell)
                || (0..3).all(|i| (p.cell[i] - cell[i]).abs() <= 1)
        }) {
            self.armor_build.last_preview = None;
        }
    }
}

impl VoxelGame {
    /// 旋转建造阶段装甲条带朝向（`0°` ↔ `90°`）。
    pub fn rotate_armor_strip(&mut self) -> ArmorStripDir {
        self.dim.spaces.armor_build.rotate_strip()
    }

    /// 读取当前建造阶段装甲条带朝向。
    #[must_use]
    pub fn armor_strip_dir(&self) -> ArmorStripDir {
        self.dim.spaces.armor_build.strip_dir()
    }

    /// 切换战地应急维修模式（`None` 返回建造模式）。
    pub fn set_armor_repair_mode(&mut self, mode: Option<FieldRepairKind>) {
        self.dim.spaces.armor_build.set_repair_mode(mode);
    }

    /// 读取当前战地应急维修模式。
    #[must_use]
    pub fn armor_repair_mode(&self) -> Option<FieldRepairKind> {
        self.dim.spaces.armor_build.repair_mode()
    }

    /// 计算载具上某格的装甲条带成条连通与正交 `0°/90°` 自动止裂预览。
    pub fn preview_armor_placement(
        &mut self,
        key: SpaceKey,
        cell: [i32; 3],
        face: u8,
    ) -> Option<ArmorPlacementPreview> {
        let space = self.dim.spaces.spaces.get(key)?;
        Some(
            self.dim
                .spaces
                .armor_build
                .compute_preview(space, &self.registry, cell, face),
        )
    }

    /// 校验并返回当前载具的战地应急维修计划。
    pub fn plan_armor_repair(
        &mut self,
        key: SpaceKey,
        kind: FieldRepairKind,
        cell: Option<[i32; 3]>,
        seam: Option<SeamId>,
    ) -> Option<FieldRepairPlan> {
        let state = self.dim.spaces.yard.as_ref()?.fleet.armor_state(key)?;
        Some(
            self.dim
                .spaces
                .armor_build
                .plan_repair(key, kind, cell, seam, state),
        )
    }
}

#[cfg(test)]
mod tests;
