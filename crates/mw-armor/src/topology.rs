//! 确定性条带、接缝与正交自动止裂拓扑编译器。
//!
//! 仅消费纯净的 [`CellInput`] 与 [`ArmorBudgetConfig`]：
//! 1. 将共面、同材质、同厚、同主轴且沿主轴连续的格合并为 [`StripInfo`]；
//! 2. 将同平面、同主轴且横向相邻的不同条带编译为 [`SeamEdge`]；
//! 3. 自动检测正交 `0°/90°` 交叉叠层与法线正交的相交板材接触面并生成 [`CrossPlyAnchor`]，
//!    无需显式专用肋骨方块；
//! 4. 基于自动锚点站位切分每条条带的有效无支撑屈曲跨距 `L_eff`。
use crate::config::ArmorBudgetConfig;
use crate::topology_anchors::{build_anchors, build_seams, update_effective_spans};
use crate::types::{
    AnchorId, ArmorError, CellInput, CrossPlyAnchor, LocalCell, SeamEdge, SeamId, StripId,
    StripInfo,
};
use std::collections::HashMap;

/// 编译完成后的只读载具装甲拓扑。
#[derive(Clone, Debug, PartialEq)]
pub struct ArmorTopology {
    strips: Vec<StripInfo>,
    seams: Vec<SeamEdge>,
    anchors: Vec<CrossPlyAnchor>,
    cell_to_strip: HashMap<LocalCell, StripId>,
    cell_to_seams: HashMap<LocalCell, Vec<SeamId>>,
}

impl ArmorTopology {
    /// 返回全部编译条带（按 [`StripId`] 顺序）。
    #[must_use]
    pub fn strips(&self) -> &[StripInfo] {
        &self.strips
    }

    /// 返回全部编译接缝（按 [`SeamId`] 顺序）。
    #[must_use]
    pub fn seams(&self) -> &[SeamEdge] {
        &self.seams
    }

    /// 返回全部自动生成的止裂锚点（按 [`AnchorId`] 顺序）。
    #[must_use]
    pub fn anchors(&self) -> &[CrossPlyAnchor] {
        &self.anchors
    }

    /// 按标识查询条带。
    #[must_use]
    pub fn strip(&self, id: StripId) -> Option<&StripInfo> {
        self.strips.get(id.0 as usize)
    }

    /// 按标识查询接缝。
    #[must_use]
    pub fn seam(&self, id: SeamId) -> Option<&SeamEdge> {
        self.seams.get(id.0 as usize)
    }

    /// 按标识查询止裂锚点。
    #[must_use]
    pub fn anchor(&self, id: AnchorId) -> Option<&CrossPlyAnchor> {
        self.anchors.get(id.0 as usize)
    }

    /// 查询局部格所属条带。
    #[must_use]
    pub fn strip_at(&self, cell: LocalCell) -> Option<StripId> {
        self.cell_to_strip.get(&cell).copied()
    }

    /// 返回触及指定局部格的接缝标识列表（升序）。
    #[must_use]
    pub fn seams_touching_cell(&self, cell: LocalCell) -> &[SeamId] {
        self.cell_to_seams.get(&cell).map_or(&[], Vec::as_slice)
    }

    /// 返回拓扑覆盖的局部格总数。
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.cell_to_strip.len()
    }
}

/// 将任意顺序提交的载具装甲格编译为逐字段确定性的 [`ArmorTopology`]。
///
/// # Errors
///
/// 当预算配置非法、输入格数超过 `budget.max_vehicle_cells`、存在重复坐标、板面法线非基向量、
/// 条带主轴与板面法线不垂直、厚度非正有限数或材料参数校验失败时返回 [`ArmorError`]。
pub fn compile_topology(
    inputs: &[CellInput],
    budget: &ArmorBudgetConfig,
) -> Result<ArmorTopology, ArmorError> {
    budget.validate()?;
    if inputs.len() > budget.max_vehicle_cells {
        return Err(ArmorError::CellBudgetExceeded {
            actual: inputs.len(),
            limit: budget.max_vehicle_cells,
        });
    }

    let lookup = cell_lookup(inputs)?;
    // 哈希表只按坐标查找，编号仍由排序后的格子决定。
    let mut cells: Vec<_> = inputs.iter().collect();
    cells.sort_unstable_by_key(|c| c.cell);
    let (mut strips, cell_to_strip) = build_strips(&cells, &lookup);
    let (mut seams, cell_to_seams) = build_seams(&cells, &lookup, &strips, &cell_to_strip);
    let anchors = build_anchors(&cells, &lookup, &mut strips, &mut seams, &cell_to_strip);
    update_effective_spans(&mut strips, &anchors);

    Ok(ArmorTopology {
        strips,
        seams,
        anchors,
        cell_to_strip,
        cell_to_seams,
    })
}

fn cell_lookup(inputs: &[CellInput]) -> Result<HashMap<LocalCell, &CellInput>, ArmorError> {
    let mut map = HashMap::with_capacity(inputs.len());
    for item in inputs {
        validate_cell_input(item)?;
        if map.insert(item.cell, item).is_some() {
            return Err(ArmorError::DuplicateCell(item.cell));
        }
    }
    Ok(map)
}

fn validate_cell_input(item: &CellInput) -> Result<(), ArmorError> {
    let n = item.plate_normal;
    let manhattan = i16::from(n[0].abs()) + i16::from(n[1].abs()) + i16::from(n[2].abs());
    if manhattan != 1 {
        return Err(ArmorError::InvalidInput(format!(
            "格 {:?} 的 plate_normal 必须为六向单位基向量",
            item.cell
        )));
    }
    if item.axis.dot_normal(n) != 0 {
        return Err(ArmorError::InvalidInput(format!(
            "格 {:?} 的条带主轴 {:?} 必须位于板面内（与法线正交）",
            item.cell, item.axis
        )));
    }
    if !item.thickness.is_finite() || item.thickness <= 0.0 {
        return Err(ArmorError::InvalidInput(format!(
            "格 {:?} 的厚度必须为正有限数",
            item.cell
        )));
    }
    item.armor_def.validate()?;
    Ok(())
}

fn build_strips(
    cells: &[&CellInput],
    lookup: &HashMap<LocalCell, &CellInput>,
) -> (Vec<StripInfo>, HashMap<LocalCell, StripId>) {
    let mut strips = Vec::new();
    let mut cell_to_strip = HashMap::with_capacity(cells.len());
    // 按字典序处理，第一次遇到未归属的格子一定是其条带起点。
    for &first in cells {
        if cell_to_strip.contains_key(&first.cell) {
            continue;
        }
        let id = StripId(strips.len() as u32);
        let mut strip_cells = Vec::new();
        let axis = first.axis.index();
        let mut cell = first.cell;
        loop {
            strip_cells.push(cell);
            cell_to_strip.insert(cell, id);
            let Some(next) = cell[axis].checked_add(1) else {
                break;
            };
            cell[axis] = next;
            if !lookup.get(&cell).is_some_and(|candidate| {
                candidate.axis == first.axis
                    && candidate.plate_normal == first.plate_normal
                    && candidate.material == first.material
                    && candidate.thickness == first.thickness
            }) {
                break;
            }
        }
        let span = strip_cells.len() as f32;
        strips.push(StripInfo {
            id,
            material: first.material.clone(),
            axis: first.axis,
            plate_normal: first.plate_normal,
            cells: strip_cells,
            width_cells: 1,
            thickness: first.thickness,
            effective_span: span,
            anchor_ids: Vec::new(),
            armor_def: first.armor_def,
        });
    }
    (strips, cell_to_strip)
}
