//! 工艺结构控制器的只读快照查询（供窗口展示层数、缺错块清单、停工原因与各口内容）。

use super::{AssemblyWait, ProcessSite, PROCESS_SPECS};
use mw_machine::MachineView;
use mw_structure::PortKind;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::sync::Weak;

/// 工艺结构停工原因（只读快照与窗口共用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ProcessStall {
    /// 未因结构层停工（实际运行或等待料/电由机器自身诊断给出）。
    None = 0,
    /// 结构散架或未成形，控制器暂停并保留在制批次、预留和缓冲。
    Unformed = 1,
    /// 缺少所需耗材。
    MissingSupply = 2,
    /// 蓝图含能量口但尚未接入供电网络。
    NoPowerPort = 3,
    /// 萃取塔还没有完整矿床成分。
    MissingSurvey = 4,
    /// 线圈上限达不到配方温度。
    CoilTooCold = 5,
    /// 炉温尚未达到配方温度。
    Heating = 6,
    /// 催化床用完，等待补充催化剂。
    MissingCatalyst = 7,
}

/// 一条缺块或错块报告项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessIssue {
    /// 出错格子的世界坐标。
    pub pos: BlockPos,
    /// 该格期望的首选方块。
    pub expected: BlockId,
    /// 该格当前方块（`None` 表示区块未载入）。
    pub found: Option<BlockId>,
}

/// 一个口位在窗口里的内容快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessPortView {
    /// 口位类型。
    pub kind: PortKind,
    /// 同类口位编号。
    pub index: u8,
    /// 口位世界坐标。
    pub pos: BlockPos,
    /// 口位内容：`(物品或流体内部编号, 数量或毫升, 是否流体)`。
    pub contents: Vec<(u32, u32, bool)>,
}

/// 控制器窗口所需的只读结构快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessView {
    /// 当前是否完整成形。
    pub formed: bool,
    /// 当前伸缩层数（未成形时为最接近摆法的层数或上次成形层数）。
    pub segments: u32,
    /// 当前层数映射出的工位数。
    pub slots: u32,
    /// 结构层停工原因。
    pub stall: ProcessStall,
    /// 分段装配线的缺料或交接等待原因，其余结构为空。
    pub assembly_wait: Option<AssemblyWait>,
    /// 分馏塔满口掩码。低五位按层编号，第六位是塔底残油口。
    pub blocked_fractionation_outlets: u8,
    /// 缺块或错块列表（最多 64 项供窗口展示）。
    pub issues: Vec<ProcessIssue>,
    /// 各口位内容。
    pub ports: Vec<ProcessPortView>,
    /// 耗材缓冲件数（仅当结构消耗耗材时有意义）。
    pub supply_buf: u32,
}

impl ProcessSite {
    /// 这种方块是不是已登记工艺结构的控制器。
    pub fn is_controller(&self, block: BlockId) -> bool {
        self.by_block.contains_key(&block)
    }

    /// [`PROCESS_SPECS`] 里全部已登记的工艺结构控制器方块（供电走蓝图能量口，不直接接控制器）。
    pub fn controller_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
        PROCESS_SPECS
            .iter()
            .filter_map(|s| blocks.lookup(s.controller_block))
            .collect()
    }

    /// 该控制器是否“从未成形且没有任何库存或批次”，用于未首成形前显示 `PlanSheet`。
    pub fn is_unformed_empty(&self, pos: BlockPos) -> bool {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let Some(unit) = state.units.get(&pos) else {
            return false;
        };
        if unit.formed || unit.ever_formed {
            return false;
        }
        let Some(ctrl_arc) = unit.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return true;
        };
        let ctrl = ctrl_arc.read().unwrap_or_else(|e| e.into_inner());
        ctrl.batches().is_empty()
            && ctrl.input.items().is_empty()
            && ctrl.output.items().is_empty()
            && ctrl.fluids().is_empty()
    }

    /// 该控制器处的结构窗口只读快照；不是工艺结构控制器返回 `None`。
    pub fn view_at(&self, pos: BlockPos) -> Option<ProcessView> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let unit = state.units.get(&pos)?;
        let tower_outlets = unit.tower_outlets.as_ref().filter(|_| unit.formed);
        let mut blocked_fractionation_outlets = 0;
        let ports = unit
            .ports
            .iter()
            .map(|p| {
                let mut contents = Vec::new();
                if let Some(m) = p.machine.as_ref().and_then(Weak::upgrade) {
                    let m = m.read().unwrap_or_else(|e| e.into_inner());
                    match p.kind {
                        PortKind::ItemIn | PortKind::Supply => {
                            contents
                                .extend(m.input.items().into_iter().map(|(i, n)| (i, n, false)));
                        }
                        PortKind::ItemOut | PortKind::Exhaust => {
                            contents
                                .extend(m.output.items().into_iter().map(|(i, n)| (i, n, false)));
                        }
                        PortKind::FluidIn => {
                            for t in &m.tanks_in {
                                if let Some((f, ml)) =
                                    t.read().unwrap_or_else(|e| e.into_inner()).contents()
                                {
                                    contents.push((f, ml, true));
                                }
                            }
                        }
                        PortKind::FluidOut => {
                            for (index, t) in m.tanks_out.iter().enumerate() {
                                let tank = t.read().unwrap_or_else(|e| e.into_inner());
                                if let Some((f, ml)) = tank.contents() {
                                    contents.push((f, ml, true));
                                }
                                if let Some(outlets) = tower_outlets {
                                    let reserved = m.output_tank_reserved(index);
                                    if index == 0 && tank.space() <= reserved {
                                        blocked_fractionation_outlets |=
                                            outlets.outlet_bit(p.index);
                                    }
                                }
                            }
                        }
                        PortKind::Power => {}
                    }
                }
                if p.kind == PortKind::Supply && unit.supply_buf > 0 {
                    if let Some(item) = unit.supply_item {
                        contents.push((item, unit.supply_buf, false));
                    }
                }
                ProcessPortView {
                    kind: p.kind,
                    index: p.index,
                    pos: p.pos,
                    contents,
                }
            })
            .collect();
        Some(ProcessView {
            formed: unit.formed,
            segments: unit.segments,
            slots: unit.cap.slots as u32,
            assembly_wait: unit.assembly_wait(),
            stall: if unit.formed && unit.extractor.as_ref().is_some_and(|t| !t.has_survey()) {
                ProcessStall::MissingSurvey
            } else {
                unit.stall
            },
            blocked_fractionation_outlets,
            issues: unit.issues.clone(),
            ports,
            supply_buf: unit.supply_buf,
        })
    }
}
