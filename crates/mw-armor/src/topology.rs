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
    AnchorId, ArmorError, CellInput, CrossPlyAnchor, LocalCell, SeamEdge, SeamId, StripAxis,
    StripId, StripInfo,
};
use mw_physics::MaterialId;
use std::collections::BTreeMap;

/// 编译完成后的只读载具装甲拓扑。
#[derive(Clone, Debug, PartialEq)]
pub struct ArmorTopology {
    strips: Vec<StripInfo>,
    seams: Vec<SeamEdge>,
    anchors: Vec<CrossPlyAnchor>,
    cell_to_strip: BTreeMap<LocalCell, StripId>,
    cell_to_seams: BTreeMap<LocalCell, Vec<SeamId>>,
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

    let cells = canonicalize_cells(inputs)?;
    let (mut strips, cell_to_strip) = build_strips(&cells);
    let (mut seams, cell_to_seams) = build_seams(&cells, &strips, &cell_to_strip);
    let anchors = build_anchors(&cells, &mut strips, &mut seams, &cell_to_strip);
    update_effective_spans(&mut strips, &anchors);

    Ok(ArmorTopology {
        strips,
        seams,
        anchors,
        cell_to_strip,
        cell_to_seams,
    })
}

fn canonicalize_cells(inputs: &[CellInput]) -> Result<BTreeMap<LocalCell, CellInput>, ArmorError> {
    let mut map = BTreeMap::new();
    for item in inputs {
        validate_cell_input(item)?;
        if map.insert(item.cell, item.clone()).is_some() {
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

type LineKey = ([i8; 3], StripAxis, MaterialId, u32, i32, i32);

fn build_strips(
    cells: &BTreeMap<LocalCell, CellInput>,
) -> (Vec<StripInfo>, BTreeMap<LocalCell, StripId>) {
    let mut lines: BTreeMap<LineKey, Vec<(i32, &CellInput)>> = BTreeMap::new();
    for input in cells.values() {
        let axis_idx = input.axis.index();
        let along = input.cell[axis_idx];
        let (p1, p2) = perp_coords(input.cell, axis_idx);
        let t_bits = canonical_f32_bits(input.thickness);
        let key = (
            input.plate_normal,
            input.axis,
            input.material.clone(),
            t_bits,
            p1,
            p2,
        );
        lines.entry(key).or_default().push((along, input));
    }

    let mut raw_runs: Vec<Vec<&CellInput>> = Vec::new();
    for mut line in lines.into_values() {
        line.sort_by_key(|(along, _)| *along);
        let mut run: Vec<&CellInput> = Vec::new();
        for (along, input) in line {
            let contiguous = run
                .last()
                .is_some_and(|prev| along == prev.cell[prev.axis.index()] + 1);
            if !run.is_empty() && !contiguous {
                raw_runs.push(std::mem::take(&mut run));
            }
            run.push(input);
        }
        if !run.is_empty() {
            raw_runs.push(run);
        }
    }

    raw_runs.sort_by(|a, b| {
        let fa = a[0];
        let fb = b[0];
        (fa.cell, fa.axis, fa.plate_normal, &fa.material).cmp(&(
            fb.cell,
            fb.axis,
            fb.plate_normal,
            &fb.material,
        ))
    });

    let mut strips = Vec::with_capacity(raw_runs.len());
    let mut cell_to_strip = BTreeMap::new();
    for (idx, run) in raw_runs.into_iter().enumerate() {
        let id = StripId(idx as u32);
        let first = run[0];
        let mut strip_cells: Vec<LocalCell> = run.iter().map(|c| c.cell).collect();
        strip_cells.sort();
        for &c in &strip_cells {
            cell_to_strip.insert(c, id);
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

const fn perp_coords(cell: LocalCell, axis_idx: usize) -> (i32, i32) {
    match axis_idx {
        0 => (cell[1], cell[2]),
        1 => (cell[0], cell[2]),
        _ => (cell[0], cell[1]),
    }
}

fn canonical_f32_bits(value: f32) -> u32 {
    if value == 0.0 {
        0.0_f32.to_bits()
    } else {
        value.to_bits()
    }
}
