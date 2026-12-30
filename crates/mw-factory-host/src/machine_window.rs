//! 机器窗口的只读内容：状态、进度、能耗、输入输出槽，发电机另有出力与油箱。
//!
//! 单机界面与联机查询（`MWF1`）共用同一份数据：宿主只把它画出来。物品用稳定物品键而不是
//! 工厂内部编号，所以客户端的物品表与服务端不同也能显示。编码为规范小端，版本字节在前，
//! 解码拒绝截断与多余字节。

use crate::plant_reason::{missing_part, plant_reason};
use crate::{FactoryState, MeterReadout};
use mw_gridstore::power_monitoring_later::OutageReason;
use mw_machine::{Diagnosis, MachineView, Resource};
use mw_mod_storage::PumpedReadout;
use mw_power::{LinkKind, TermStatus, Wait};
use mw_world::{BlockPos, Coord};
mod compartment_settings;
mod compartment_tank;
mod forming;
mod machine_window_2;
pub use forming::{FORMING_CHANGING, FORMING_DRAINING, FORMING_MISSING_MOLD};
mod assembly;
mod process;
mod structure_hold;
use assembly::{assembly_override, assembly_reason, AssemblyReason};
pub use assembly::{ASSEMBLY_LENGTH, ASSEMBLY_MISSING, ASSEMBLY_OCCUPIED, ASSEMBLY_OUTPUT_SPACE};
pub use compartment_settings::CompartmentTankSettings;
pub use compartment_tank::{
    COMPARTMENT_AUTO_FULL, COMPARTMENT_CELL_FULL, COMPARTMENT_CELL_MIXED, COMPARTMENT_TANK_BROKEN,
    COMPARTMENT_TANK_READY,
};
pub(crate) use process::block_names;
pub use process::{ProcessIssueRow, ProcessPortRow, ProcessWindow};

/// 状态大类：运转、停摆（电网没给够）、闲置（没活干）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    /// 正在生产。
    Running,
    /// 有批次但电网没给够，原因见 [`MachineWindow::reason`]。
    Paused,
    /// 没有批次可做，原因见 [`MachineWindow::reason`]。
    Idle,
}

/// 机器窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineWindow {
    /// 工厂域修订，窗口命令的 `expect_rev` 用它。
    pub rev: u64,
    /// 状态大类。
    pub state: WindowState,
    /// 原因编码：停摆时 1 过压、2 档位不符、3 无供电、4 电量不足、5 端口限流、6 线路过载、
    /// 7 远程链路满、8 母线端站满、9 无供电而且挨着没带动它的水轮或风机；
    /// 闲置时 1 没有配方、2 档位太低、3 缺料、4 输出满、5 输出罐满、6 开关件停机、7 反应堆没有厂房，
    /// 发电设备另有 8 头顶被挡、9 没有风或日光、10 旁边没有流水、11 没有燃料、12 没有机器用电；
    /// 13 输入罐里剩着别的流体；大型发电设备另有 14 没有水、15 没有蒸汽、16 没有叶轮、17 蒸汽送不出去
    /// 而停堆、18 冷凝水排不出去、19 出口满、20 被人关到零、21 没有冷却液、22 待机，缺燃料与没人用电
    /// 仍是 11、12；要挨着柜子的机器另有 23 缺控制柜、24 缺配电柜、25 缺上下料台、26 控制柜关着，27 发电设备缺部件，28 缺工序段；激光工位另有 32 没有光、33 光太弱、34 精度太差；35 畜力转盘旁没有牲口，36 处理设备没东西可处理，37 地热井没有热源；38 要挨着水面的机器旁边没有水面，39 靠日光的机器天黑了，40 潮汐机不在海里或正逢平潮，41 余热回收机旁边没有在用电的机器；50 筛分台等人手筛；63 要先选配方；0 为无。
    /// 微粒阵列运行中使用 5 表示下一批回水空间不足，已有批次状态照常显示。
    pub reason: u8,
    /// 放不下的产物：物品键（输出满）或流体键（输出罐满）；暂停原因 1、2 时是
    /// `最低:最高:现在接的` 电压档。分格罐使用从一开始的格号。其他原因各自约定，没有则为空。
    pub reason_item: String,
    /// 缺料时缺哪几种、差多少。
    pub missing: Vec<MissingRow>,
    /// 最靠前批次的进度与总时长（毫秒），没有批次为 `(0, 0)`。
    pub progress: (u64, u64),
    /// 已耗能量（毫单位）。
    pub energy: u64,
    /// 输入槽内容：物品键与件数。
    pub inputs: Vec<(String, u32)>,
    /// 输出槽内容：物品键与件数。
    pub outputs: Vec<(String, u32)>,
    /// 机器是发电机时的出力与油箱。
    pub generator: Option<GeneratorWindow>,
    /// 这台机器能做的全部配方，按配方表顺序；发电机为空。
    pub recipes: Vec<RecipeRow>,
    /// 玩家指定的配方编号，`None` 为按库存自动选。
    pub choice: Option<u32>,
    /// 要先选配方才开工：没有按库存自动选这一档，`choice` 为 `None` 时不做东西。
    pub must_pick: bool,
    /// 汽轮机的进汽阀：有效值、叶轮默认值与上限（毫升/秒）；不是装着叶轮的汽轮机为 `None`。
    pub valve: Option<(u64, u64, u64)>,
    /// 电网计量表的通过功率与时段累计；不是计量表为 `None`。
    pub meter: Option<MeterReadout>,
    /// 断电记录仪最近的记录（最新在前，最多 8 条）；不是记录仪为 `None`。
    pub outages: Option<Vec<OutageRow>>,
    /// 抽水蓄能站的读数；不是蓄能站为 `None`。
    pub pumped: Option<PumpedReadout>,
    /// 动力从哪来，窗口左边那一栏按它起名。
    pub feed: PowerFeed,
    /// 六个面进出的打包值（见 `mw_machine::Machine::faces`）；不是机器或全通为 0。
    pub faces: u16,
    /// 机器自带的小储罐，输入在前。
    pub tanks: Vec<crate::SideTank>,
    /// 专用页面或窗口附加数据的编码，以各自的标记区分；没有为空。
    pub page: Vec<u8>,
    /// 工艺多方块控制器窗口附加信息（层数、工位数、停工原因、缺错块清单、各口内容）。
    pub process: Option<ProcessWindow>,
}

impl MachineWindow {
    /// 微粒阵列运行中，下一批需要的回水空间不足。
    pub const PARTICLE_ARRAY_RETURN_BLOCKED: u8 = 5;
}

/// 机器窗口里的动力来源。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PowerFeed {
    /// 配方不耗动力（徒手、漏斗喂料的工位），窗口不画动力条。
    #[default]
    Unneeded = 0,
    /// 贴着电缆。
    Cable = 1,
    /// 水轮、风机或轴系带动。
    Drive = 2,
    /// 要动力但什么都没接。
    Loose = 3,
}

/// 窗口里列出的一条停摆记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutageRow {
    /// 距现在的游戏毫秒。
    pub age_ms: u64,
    /// 停摆机器的位置。
    pub pos: [Coord; 3],
    /// 是断电（无供电、无路径）；否则是其他原因的暂停。
    pub blackout: bool,
}

/// 缺的一种料。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingRow {
    /// 物品键或流体键。
    pub key: String,
    /// 是否为流体（量的单位是毫升）。
    pub fluid: bool,
    /// 现有量。
    pub have: u32,
    /// 做一批需要的量。
    pub need: u32,
}

/// 窗口里列出的一条配方：编号、需要的与产出的物品（稳定物品键与件数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeRow {
    /// 配方编号，选配方命令用它。
    pub id: u32,
    /// 输入。
    pub inputs: Vec<(String, u32)>,
    /// 产出。
    pub outputs: Vec<(String, u32)>,
    /// 流体输入：流体键与毫升。
    pub fluid_inputs: Vec<(String, u32)>,
    /// 流体产出。
    pub fluid_outputs: Vec<(String, u32)>,
}

/// 发电机一侧的窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorWindow {
    /// 当前出力与最大出力。
    pub output: (u64, u64),
    /// 免费电源（日光、风）没有油箱。
    pub free: bool,
    /// 油箱现量与容量（毫单位）。
    pub fuel: (u64, u64),
    /// 可接受的燃料：物品键与每件能量。
    pub fuel_items: Vec<(String, u64)>,
}

/// `link` 是被占满的那条链路的种类（若知道）：7 为远程链路，8 为母线端站。
fn wait_code(w: Wait, link: impl Fn(usize) -> Option<LinkKind>) -> u8 {
    match w {
        Wait::None => 0,
        Wait::Status(TermStatus::Overvoltage) => 1,
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => 2,
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => 3,
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => 4,
        Wait::PortLimit => 5,
        Wait::Link(i) => match link(i) {
            Some(LinkKind::Remote) => 7,
            Some(LinkKind::Terminal { .. }) => 8,
            _ => 6,
        },
    }
}

mod source;
use source::source_state;

/// 没有任何配方的件（进料口这类）的空闲原因码：只显示“空闲”，不叫玩家放原料。
pub const NO_RECIPE_IDLE: u8 = 30;
/// 地热井旁边没有熔岩。
pub const NO_HEAT_IDLE: u8 = 37;
/// 只进不出的处理设备（火炬、废料处理炉、放汽阀）还没有东西送进来。
pub const SINK_EMPTY_IDLE: u8 = 36;
/// 要挨着水面的机器旁边没有水面。
pub const NO_SURFACE_IDLE: u8 = 38;
/// 靠日光的机器天黑了。
pub const NIGHT_IDLE: u8 = 39;
/// 取水口不在海面上，或离排水口太近。
pub const NO_SEA_IDLE: u8 = 47;
/// 车站和发运场没有配方，状态在自己的页面里看。
pub const STATION_IDLE: u8 = 49;
/// 潮汐机周围没有海水、高度不对，或正逢平潮。
pub const NO_TIDE_IDLE: u8 = 40;
/// 余热回收机六个面上没有在用电的机器。
pub const NO_WASTE_IDLE: u8 = 41;
/// 危险工序旁边挤着别的机器。
pub const CROWDED_IDLE: u8 = 42;
/// 闲置原因：这种工位要先选配方才开工，还没选。
pub const PICK_RECIPE_IDLE: u8 = 63;
/// 恒温做法旁边有热源；状态是运行中时，表示这一批在热源旁开工、会出超差件。
pub const UNSTEADY_IDLE: u8 = 48;
/// 筛分台料齐了但没接传动：状态为暂停，空手右键手筛。
pub const HAND_SIEVE: u8 = 50;
/// 流体管有一端没接机器或储罐，或两端接到了同一台。
pub const PIPE_OPEN_IDLE: u8 = 43;
/// 流体管的一端同时贴着两台以上机器或储罐。
pub const PIPE_CROWDED_IDLE: u8 = 44;
/// 流体管分了岔。
pub const PIPE_BRANCH_IDLE: u8 = 45;
/// 流体管首尾成环，或管上的箭头方向打架。
pub const PIPE_LOOP_IDLE: u8 = 46;
/// 余热锅炉正在抽汽：状态为运行，`reason_item` 是上一秒送出的毫升数。
pub const STEAM_EXTRACTING: u8 = 61;

/// 停摆原因码：线上有档位太低的电缆，电过不来。`reason_item` 是“要几档:现在几档”。
pub const WEAK_CABLE_WAIT: u8 = 10;
/// 发电设备的空闲原因码：出线的电缆档位太低。`reason_item` 同上。
pub const WEAK_CABLE_IDLE: u8 = 62;

#[cfg(test)]
mod wait_tests;
