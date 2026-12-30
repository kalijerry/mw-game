//! 通道分配：线缆只管连通，容量由控制核提供，没有控制核的小网有一个固定上限。
//!
//! 一张网是一组相连的线缆与控制核。网里的控制核无论是否相邻，容量都合并计算，
//! 核数不设上限。容量不够时离控制核近的设备先接入，同距离按设备编号升序。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::routing::{distances, neighbors};
use crate::{Cell, DeviceId};
mod allocate_with;

/// 一张网能接多少台占通道设备。容量算法只经过这个接口，换一种算法不用动分配和连通。
pub trait Capacity {
    /// `cores` 是这张网里控制核的块数，零表示没有控制核的小网。
    fn total(&self, cores: u32) -> u32;
}

/// 容量数值，默认值读自 `data/vault_channels.json`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// 每块控制核提供的通道数。
    pub per_core: u32,
    /// 没有控制核的小网最多接入的占通道设备数。
    pub small_net: u32,
}

impl Default for Rules {
    fn default() -> Self {
        static RULES: OnceLock<Rules> = OnceLock::new();
        *RULES.get_or_init(|| {
            Rules::parse(include_str!("../data/vault_channels.json")).expect("内置通道数值合法")
        })
    }
}

impl Capacity for Rules {
    fn total(&self, cores: u32) -> u32 {
        match cores {
            0 => self.small_net,
            n => self.per_core.saturating_mul(n),
        }
    }
}

impl Rules {
    /// 解析数据文件。两个字段都必填。
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let field = |name: &str| {
            value
                .get(name)
                .and_then(serde_json::Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| format!("通道数值缺少 {name}"))
        };
        Ok(Self {
            per_core: field("per_core")?,
            small_net: field("small_net")?,
        })
    }
}

/// 线缆外观。两种线缆在通道上没有区别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// 轻型线缆。
    Light,
    /// 干线线缆。
    Trunk,
}

/// 染色线缆的颜色，方块名后缀。颜色编号是下标加一，0 表示没染色。
pub const LINE_COLORS: [&str; 6] = ["red", "orange", "yellow", "green", "cyan", "blue"];

/// 把线缆方块名（可带 `base:`）拆成没染色的本名和颜色编号。不是线缆返回 `None`。
pub fn line_color(name: &str) -> Option<(&str, u8)> {
    let dyed = LINE_COLORS.iter().zip(1u8..).find_map(|(c, i)| {
        let base = name.strip_suffix(c)?.strip_suffix('_')?;
        Some((base, i))
    });
    let (base, color) = dyed.unwrap_or((name, 0));
    let short = base.strip_prefix("base:").unwrap_or(base);
    matches!(short, "vault_line_light" | "vault_line_trunk").then_some((base, color))
}

/// 占 1 条通道的设备种类：终端、驱动器、外部存储接口、供料口、隔离口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    /// 终端。
    Terminal,
    /// 驱动器（盘架）。
    Rack,
    /// 外部存储接口。
    ExtPort,
    /// 供料口。
    Feed,
    /// 隔离口。
    Gate,
    /// 单品巨库的控制器。
    BulkItem,
    /// 单液巨库的控制器。
    BulkFluid,
    /// 库存信号口。
    Signal,
    /// 全厂统筹的设备：统筹台、厂务口、打包器和拆包器。
    Works,
}

/// 线缆、控制核和占通道设备的摆放。线缆与控制核导电，设备是挂在导电格旁的叶子。
#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// 各格线缆及其外观类型。
    pub lines: BTreeMap<Cell, LineKind>,
    /// 控制核所在格集合。
    pub cores: BTreeSet<Cell>,
    /// 占通道设备及其类型与所在格。
    pub devices: BTreeMap<DeviceId, (DeviceKind, Cell)>,
    /// 扳手断开的面：第 i 位依次为 +x、-x、+y、-y、+z、-z。任一侧断开就不通。
    pub cuts: BTreeMap<Cell, u8>,
    /// 染过色的线缆及颜色编号。两格颜色不同就不通；没染色的和什么都通。
    pub colors: BTreeMap<Cell, u8>,
    /// 通道容量规则。
    pub rules: Rules,
}

/// 每台设备的结果，可直接显示给玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 在线，附到最近控制核（小网则到起点设备）经过的导电格数。
    Online {
        /// 到达最近控制核（或小网起点）的导电格跳数。
        hops: u32,
    },
    /// 全网的通道总量用完。
    NoChannel,
    /// 小网设备超过上限，需要控制核。
    NeedsController,
    /// 没有挨着任何线缆或控制核。
    Unreachable,
}

impl Verdict {
    /// 设备是否处于在线状态。
    pub fn online(&self) -> bool {
        matches!(self, Verdict::Online { .. })
    }
}

/// 一张网的通道账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetUsage {
    /// 已接入的设备数。
    pub used: u32,
    /// 通道总量。
    pub total: u32,
    /// 挂在这张网上但没接上的设备，编号升序。
    pub offline: Vec<DeviceId>,
}

/// 一次分配的全部结果。
#[derive(Clone, Debug, Default)]
pub struct Allocation {
    /// 各设备的通道分配结论。
    pub verdicts: BTreeMap<DeviceId, Verdict>,
    /// 每个导电格所属网络的序号。
    pub labels: BTreeMap<Cell, usize>,
    /// 按网络序号排列。
    pub nets: Vec<NetUsage>,
}

impl Layout {
    /// `at` 周围接得通的格子。
    pub fn around(&self, at: Cell) -> impl Iterator<Item = Cell> + '_ {
        let cut = |c: &Cell| self.cuts.get(c).copied().unwrap_or(0);
        let own = cut(&at);
        let color = self.colors.get(&at).copied();
        // `neighbors` 的第 i 个方向对应断面位 `i ^ 1`，对面那一侧对应位 `i`。
        neighbors(at)
            .into_iter()
            .enumerate()
            .filter(move |(i, n)| own & (1 << (i ^ 1)) == 0 && cut(n) & (1 << i) == 0)
            .filter(move |(_, n)| match (color, self.colors.get(n)) {
                (Some(a), Some(&b)) => a == b,
                _ => true,
            })
            .map(|(_, n)| n)
    }

    fn conducts(&self, c: &Cell) -> bool {
        self.lines.contains_key(c) || self.cores.contains(c)
    }

    /// 导电格的连通块，以及每格所属块的序号。
    fn components(&self) -> (Vec<BTreeSet<Cell>>, BTreeMap<Cell, usize>) {
        let mut label: BTreeMap<Cell, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for &start in self.lines.keys().chain(self.cores.iter()) {
            if label.contains_key(&start) {
                continue;
            }
            label.insert(start, out.len());
            let mut comp = BTreeSet::from([start]);
            let mut stack = vec![start];
            while let Some(c) = stack.pop() {
                for n in self.around(c) {
                    if self.conducts(&n) && comp.insert(n) {
                        label.insert(n, out.len());
                        stack.push(n);
                    }
                }
            }
            out.push(comp);
        }
        (out, label)
    }

    /// 给每台设备算出结果。互不相连的网络分别计算。
    pub fn allocate(&self) -> BTreeMap<DeviceId, Verdict> {
        self.allocate_nets().verdicts
    }

    /// 同 [`Layout::allocate`]，另给出网络划分和每张网的通道账。
    pub fn allocate_nets(&self) -> Allocation {
        self.allocate_with(&self.rules)
    }
}
