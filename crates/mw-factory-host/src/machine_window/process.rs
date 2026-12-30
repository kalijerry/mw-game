//! 工艺结构控制器窗口的数据：成形状态、层数、工位数、停工原因、缺错块清单与各口内容。

use super::{assembly_reason, AssemblyReason};
use crate::FactoryState;
use mw_mod_machine::ProcessStall;
use mw_mod_structure::PortKind;
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 工艺结构控制器窗口里的一条缺块或错块项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessIssueRow {
    /// 出错格子的世界坐标。
    pub pos: [Coord; 3],
    /// 期望的首选方块名（带 `base:`）。
    pub expected: String,
    /// 当前方块名；空串表示空气或区块未载入。
    pub found: String,
}

/// 工艺结构控制器窗口里的一个口位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessPortRow {
    /// 口位种类编码：0 物品入、1 物品出、2 流体入、3 流体出、4 能量、5 耗材、6 排放。
    pub kind: u8,
    /// 同类口位编号。
    pub index: u8,
    /// 口位世界坐标。
    pub pos: [Coord; 3],
    /// 口位内容：`(稳定键, 数量或毫升, 是否流体)`。
    pub contents: Vec<(String, u32, bool)>,
}

const FRACTIONATION_BLOCKED: u8 = 0x40;
const FRACTIONATION_RESIDUE: u8 = 1 << 5;

/// 工艺结构控制器窗口附加数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessWindow {
    /// 是否完整成形。
    pub formed: bool,
    /// 当前伸缩层数。
    pub segments: u32,
    /// 当前结构对应的工位上限。
    pub slots: u32,
    /// 微粒阵列实际运行的单元数。其他结构或缺少读数时为空。
    pub particle_array_running_cells: Option<u8>,
    /// 停工原因编码：0 无、1 散架/未成形、2 缺耗材、3 未接能量口、4 缺勘测成分，5 线圈过低、6 升温中、7 缺催化剂。
    /// 分馏塔的满口编码是 0x40 加六位出口掩码。
    pub stall: u8,
    /// 缺块或错块清单。
    pub issues: Vec<ProcessIssueRow>,
    /// 各口位内容。
    pub ports: Vec<ProcessPortRow>,
    /// 耗材缓冲件数。
    pub supply_buf: u32,
}

impl ProcessWindow {
    /// 这一口是否没有可用容量；只有分馏塔流体出口才会返回真。
    pub fn fractionation_outlet_blocked(&self, port: &ProcessPortRow) -> bool {
        if !self.formed || self.stall & FRACTIONATION_BLOCKED == 0 || port.kind != 3 {
            return false;
        }
        let index = u32::from(port.index);
        let bit = if index < self.segments && index < 5 {
            1 << index
        } else if index == self.segments && self.segments < 5 {
            FRACTIONATION_RESIDUE
        } else {
            return false;
        };
        self.stall & bit != 0
    }

    pub(crate) fn valid_stall(stall: u8, formed: bool, segments: u32) -> bool {
        if stall <= 7 {
            return true;
        }
        if !formed || !(2..=5).contains(&segments) {
            return false;
        }
        let mut allowed = (1 << segments) - 1;
        if segments < 5 {
            allowed |= FRACTIONATION_RESIDUE;
        }
        let mask = stall ^ FRACTIONATION_BLOCKED;
        mask != 0 && mask & !allowed == 0
    }
}

fn port_kind_code(kind: PortKind) -> u8 {
    match kind {
        PortKind::ItemIn => 0,
        PortKind::ItemOut => 1,
        PortKind::FluidIn => 2,
        PortKind::FluidOut => 3,
        PortKind::Power => 4,
        PortKind::Supply => 5,
        PortKind::Exhaust => 6,
    }
}

impl FactoryState {
    /// 生成指定控制器位置的工艺结构窗口数据；不是工艺结构控制器返回 `None`。
    pub(super) fn process_window(
        &self,
        pos: BlockPos,
    ) -> Option<(ProcessWindow, Option<AssemblyReason>)> {
        let view = self.process.view_at(pos)?;
        let items = self.industry.items();
        let name = |id: u32| {
            ((id as usize) < items.len()).then(|| items.get(mw_items::ItemId(id)).key.clone())
        };
        let assembly = view
            .assembly_wait
            .and_then(|wait| assembly_reason(wait, name));
        let blocks = &self.process_blocks;
        let block_name = |id| blocks.get(&id).cloned().unwrap_or_default();
        let issues = view
            .issues
            .into_iter()
            .map(|i| ProcessIssueRow {
                pos: [i.pos.x, i.pos.y, i.pos.z],
                expected: block_name(i.expected),
                found: i.found.map(block_name).unwrap_or_default(),
            })
            .collect();
        let ports = view
            .ports
            .into_iter()
            .map(|p| {
                let contents = p
                    .contents
                    .into_iter()
                    .filter_map(|(id, n, is_fluid)| {
                        let key = if is_fluid {
                            self.industry.fluid_key(id)?.to_owned()
                        } else {
                            name(id)?
                        };
                        Some((key, n, is_fluid))
                    })
                    .collect();
                ProcessPortRow {
                    kind: port_kind_code(p.kind),
                    index: p.index,
                    pos: [p.pos.x, p.pos.y, p.pos.z],
                    contents,
                }
            })
            .collect();
        let stall = match view.stall {
            ProcessStall::None if view.blocked_fractionation_outlets != 0 => {
                FRACTIONATION_BLOCKED | view.blocked_fractionation_outlets
            }
            ProcessStall::None => 0,
            ProcessStall::Unformed => 1,
            ProcessStall::MissingSupply => 2,
            ProcessStall::NoPowerPort => 3,
            ProcessStall::MissingSurvey => 4,
            ProcessStall::CoilTooCold => 5,
            ProcessStall::Heating => 6,
            ProcessStall::MissingCatalyst => 7,
        };
        let window = ProcessWindow {
            formed: view.formed,
            segments: view.segments,
            slots: view.slots,
            particle_array_running_cells: self
                .process
                .particle_array_running_cells(pos, &self.industry.shop.factory.plant),
            stall,
            issues,
            ports,
            supply_buf: view.supply_buf,
        };
        Some((window, assembly))
    }
}

/// 建立方块编号到稳定方块名的只读查表（供缺错块窗口显示）。
pub(crate) fn block_names(
    registry: &dyn BlockRegistry,
) -> std::collections::BTreeMap<mw_world::BlockId, String> {
    (0..registry.len() as u32)
        .filter_map(|i| {
            let id = mw_world::BlockId(i);
            let def = registry.def(id)?;
            Some((id, def.name.clone()))
        })
        .collect()
}
