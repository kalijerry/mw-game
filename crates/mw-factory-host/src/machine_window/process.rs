//! 工艺结构控制器窗口的数据：成形状态、层数、工位数、停工原因、缺错块清单与各口内容。

use super::MissingRow;
use crate::FactoryState;
use mw_mod_machine::{AssemblyWait, ProcessStall};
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

/// 工艺结构控制器窗口附加数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessWindow {
    /// 是否完整成形。
    pub formed: bool,
    /// 当前伸缩层数。
    pub segments: u32,
    /// 当前同时在制工位数。
    pub slots: u32,
    /// 停工原因编码：0 无、1 散架/未成形、2 缺耗材、3 未接能量口。
    pub stall: u8,
    /// 缺块或错块清单。
    pub issues: Vec<ProcessIssueRow>,
    /// 各口位内容。
    pub ports: Vec<ProcessPortRow>,
    /// 耗材缓冲件数。
    pub supply_buf: u32,
}

/// 装配段缺料，`reason_item` 为实际段号，`missing` 记录入口现量和一批用量。
pub const ASSEMBLY_MISSING: u8 = 64;
/// 下游装配段被占用，`reason_item` 为该段实际段号。
pub const ASSEMBLY_OCCUPIED: u8 = 65;
/// 首段开工前无法为产物预留一批输出空间。
pub const ASSEMBLY_OUTPUT_SPACE: u8 = 66;

pub(super) struct AssemblyReason {
    pub(super) code: u8,
    pub(super) stage: Option<usize>,
    pub(super) missing: Option<MissingRow>,
}

fn assembly_reason(
    wait: AssemblyWait,
    name: impl Fn(u32) -> Option<String>,
) -> Option<AssemblyReason> {
    let (code, stage, missing) = match wait {
        AssemblyWait::Missing {
            stage,
            item,
            have,
            need,
        } => (
            ASSEMBLY_MISSING,
            Some(stage),
            Some(MissingRow {
                key: name(item)?,
                fluid: false,
                have,
                need,
            }),
        ),
        AssemblyWait::Occupied { stage } => (ASSEMBLY_OCCUPIED, Some(stage), None),
        AssemblyWait::OutputSpace => (ASSEMBLY_OUTPUT_SPACE, None, None),
    };
    Some(AssemblyReason {
        code,
        stage,
        missing,
    })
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
            ProcessStall::None => 0,
            ProcessStall::Unformed => 1,
            ProcessStall::MissingSupply => 2,
            ProcessStall::NoPowerPort => 3,
        };
        let window = ProcessWindow {
            formed: view.formed,
            segments: view.segments,
            slots: view.slots,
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
