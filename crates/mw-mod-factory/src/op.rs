//! 意图：一次窗口操作要对哪台机器、哪种物品、多少件做什么。

use mw_runtime::Coord;
mod parse_valve_ops;
pub use parse_valve_ops::faces_item;
pub use parse_valve_ops::filter_item;
pub use parse_valve_ops::limit_item;
pub use parse_valve_ops::list_item;
pub use parse_valve_ops::machine_tier;
pub use parse_valve_ops::node_item;
pub use parse_valve_ops::parse_faces;
pub use parse_valve_ops::parse_filter;
pub use parse_valve_ops::parse_limit;
pub use parse_valve_ops::parse_list;
pub use parse_valve_ops::parse_node;
pub use parse_valve_ops::parse_valve;
pub use parse_valve_ops::tier_name;

/// 操作种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 往机器输入口放入物品。
    Insert,
    /// 往发电机油箱加燃料。
    Fuel,
    /// 从机器输出口取出物品。
    Take,
    /// 把输入口里的物品取回背包。
    Withdraw,
    /// 给机器指定配方：物品名是 [`recipe_item`] 的编码，件数固定为 1，不动任何库存。
    Choose,
    /// 使用方块（右键转动之类）：物品名固定为 [`USE_ITEM`]，件数固定为 1，不动任何库存。
    Use,
    /// 设置管件：物品名是带类型前缀的文本（`filter:`、`list:` 等），件数固定为 1，不动任何库存。
    Configure,
    /// 原地换档：物品名是背包里更高档的同种机器，件数固定为 1；旧机器退回背包，库存与设置留着。
    Upgrade,
    /// 整体搬迁：`pos` 是原位置，物品名是目的坐标（[`FactoryStage::haul`]），件数固定为 1。
    /// 只由服务端自己记账和重放，客户端发来的一律拒绝。
    Haul,
}

impl Kind {
    /// 线上与日志里的一字节编码：0 放入、1 加燃料、2 取走、3 选配方、4 从输入口取回、5 使用方块、6 设置管件、7 原地换档、8 整体搬迁。
    pub fn code(self) -> u8 {
        match self {
            Self::Insert => 0,
            Self::Fuel => 1,
            Self::Take => 2,
            Self::Choose => 3,
            Self::Withdraw => 4,
            Self::Use => 5,
            Self::Configure => 6,
            Self::Upgrade => 7,
            Self::Haul => 8,
        }
    }

    /// 还原窗口命令的种类字节：返回种类和是否带 [`crate::HAND`]。不搬物品的种类不许带。
    pub fn from_wire(code: u8) -> Option<(Self, bool)> {
        let hand = code & crate::HAND != 0;
        let kind = Self::from_code(code & !crate::HAND)?;
        let moves = matches!(
            kind,
            Self::Insert | Self::Fuel | Self::Take | Self::Withdraw
        );
        (moves || !hand).then_some((kind, hand))
    }

    /// 按一字节编码还原种类，未知编码为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Insert,
            1 => Self::Fuel,
            2 => Self::Take,
            3 => Self::Choose,
            4 => Self::Withdraw,
            5 => Self::Use,
            6 => Self::Configure,
            7 => Self::Upgrade,
            8 => Self::Haul,
            _ => return None,
        })
    }
}

/// 一次操作：种类、机器方块坐标、物品名、请求件数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryOp {
    /// 种类。
    pub kind: Kind,
    /// 机器（或发电机）的方块坐标。
    pub pos: [Coord; 3],
    /// 稳定物品名，不带命名空间前缀的差异由宿主处理。
    pub item: String,
    /// 请求件数，实际件数按空位或库存截断。
    pub n: u32,
}

/// 域意图：预期工厂修订加一次操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    /// 请求方读到的工厂修订；`None` 表示不核对。
    pub expect_rev: Option<u64>,
    /// 操作。
    pub op: FactoryOp,
}

/// 个体进出背包的请求前缀（[`Kind::Configure`]），后接页面按钮键。
pub const SPECIMEN_REQUEST: &str = "specimen:";

/// 个体差量的前缀：只由核对生成，不能作为客户端命令。
pub const SPECIMEN_LOG: &str = "specimen-op:";

/// 使用方块操作的物品名。
pub const USE_ITEM: &str = "use";

/// 选配方操作的物品名：`recipe:<配方编号>`，`None`（按库存自动选）为 `recipe:auto`。
pub fn recipe_item(choice: Option<u32>) -> String {
    choice.map_or_else(|| "recipe:auto".to_owned(), |id| format!("recipe:{id}"))
}

/// [`recipe_item`] 的逆：不是这种编码为 `None`，否则给出选择（`Some(None)` 为自动）。
pub fn parse_recipe(item: &str) -> Option<Option<u32>> {
    match item.strip_prefix("recipe:")? {
        "auto" => Some(None),
        id => id.parse().ok().map(Some),
    }
}

/// 入口过滤的前缀：`filter:<键>,<键>`，空名单清除过滤。
pub const FILTER_PREFIX: &str = "filter:";

/// 分拣名单的前缀：`list:<出口序号>:<键>,<键>`，空名单清除这个出口的名单。
pub const LIST_PREFIX: &str = "list:";

/// 规则卡片的前缀：`rule:in:<规则>` 设入口，`rule:<出口序号>:<规则>` 设分拣出口。
/// 规则文本见 `mw-filter`。
pub const RULE_PREFIX: &str = "rule:";

/// 规则卡片的设置文本，`exit` 为 `None` 表示入口。
pub fn rule_item(exit: Option<u8>, rule: &str) -> String {
    match exit {
        Some(n) => format!("{RULE_PREFIX}{n}:{rule}"),
        None => format!("{RULE_PREFIX}in:{rule}"),
    }
}

/// [`rule_item`] 的逆：不是这种编码为 `None`。
pub fn parse_rule(item: &str) -> Option<(Option<u8>, &str)> {
    let (slot, rule) = item.strip_prefix(RULE_PREFIX)?.split_once(':')?;
    let exit = match slot {
        "in" => None,
        n => Some(n.parse().ok()?),
    };
    Some((exit, rule))
}

/// 储能阵列充电来源的前缀：`charge:any` 收全部来源，`charge:free` 只收富余的免费能量，作用在控制器上。
pub const CHARGE_PREFIX: &str = "charge:";

/// 充电来源的设置文本。
pub fn charge_item(any: bool) -> String {
    format!("{CHARGE_PREFIX}{}", if any { "any" } else { "free" })
}

/// [`charge_item`] 的逆：不是这种编码为 `None`。
pub fn parse_charge(item: &str) -> Option<bool> {
    match item.strip_prefix(CHARGE_PREFIX)? {
        "any" => Some(true),
        "free" => Some(false),
        _ => None,
    }
}

/// 厂房控制柜启停的前缀：`rig:on` 或 `rig:off`，作用在控制柜上。
pub const SWITCH_PREFIX: &str = "rig:";

/// 控制柜启停的设置文本。
pub fn switch_item(on: bool) -> String {
    format!("{SWITCH_PREFIX}{}", if on { "on" } else { "off" })
}

/// [`switch_item`] 的逆：不是这种编码为 `None`。
pub fn parse_switch(item: &str) -> Option<bool> {
    match item.strip_prefix(SWITCH_PREFIX)? {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// 港口航线号的前缀：`lane:<号>`，0 是不通航，作用在调度台上。
pub const LANE_PREFIX: &str = "lane:";

/// 航线号的设置文本。
pub fn lane_item(route: u16) -> String {
    format!("{LANE_PREFIX}{route}")
}

/// [`lane_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_lane(item: &str) -> Option<u16> {
    item.strip_prefix(LANE_PREFIX)?.parse().ok()
}

/// 发运场的一项设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaulSetting {
    /// `hjob:<号>`：发哪一种大件。
    Job(u8),
    /// `hparts:<段数>`：拆成几段运。
    Parts(u8),
}

/// 发运场设置文本的读法。
pub fn parse_haul(item: &str) -> Option<HaulSetting> {
    let (head, value) = item.split_once(':')?;
    let n: u8 = value.parse().ok()?;
    match head {
        "hjob" => Some(HaulSetting::Job(n)),
        "hparts" => Some(HaulSetting::Parts(n)),
        _ => None,
    }
}

/// 货运车站的一项设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailSetting {
    /// `rline:<号>`：线路号，0 是停用。
    Line(u16),
    /// `rslot:<秒>`：发车间隔，0 是不按班次。
    Slot(u16),
    /// `rwait:<0|1>`：装满才发车。
    WaitFull(bool),
    /// `rpri:<0|1>`：优先线路。
    Priority(bool),
    /// `rtake:<0..5>`：收哪种车的货，0 全收。
    Takes(u16),
    /// `rneed:<件>`：出货一侧少于这么多才往这里送，0 是有货就送。
    Need(u16),
}

/// 车站设置文本的读法。
pub fn parse_rail(item: &str) -> Option<RailSetting> {
    let (head, value) = item.split_once(':')?;
    let n: u16 = value.parse().ok()?;
    let flag = (n <= 1).then_some(n == 1);
    match head {
        "rline" => Some(RailSetting::Line(n)),
        "rslot" => Some(RailSetting::Slot(n)),
        "rwait" => flag.map(RailSetting::WaitFull),
        "rpri" => flag.map(RailSetting::Priority),
        "rtake" => Some(RailSetting::Takes(n)),
        "rneed" => Some(RailSetting::Need(n)),
        _ => None,
    }
}

/// 立体仓库发货单的前缀：`bay:<物品键>`，空键是停发，作用在仓库操作台上。
pub const BAY_PREFIX: &str = "bay:";

/// 发货单的设置文本；`None` 是停发。
pub fn bay_item(item: Option<&str>) -> String {
    format!("{BAY_PREFIX}{}", item.unwrap_or_default())
}

/// [`bay_item`] 的逆：不是这种编码为 `None`。
pub fn parse_bay(spec: &str) -> Option<Option<&str>> {
    let key = spec.strip_prefix(BAY_PREFIX)?;
    Some(Some(key).filter(|k| !k.is_empty()))
}

/// 汽轮机进汽阀的前缀：`valve:<毫升/秒>`，作用在汽轮机控制器上。
pub const VALVE_PREFIX: &str = "valve:";

/// 进汽阀的设置文本。
pub fn valve_item(ml_s: u64) -> String {
    format!("{VALVE_PREFIX}{ml_s}")
}

/// 机器各面进出的前缀：`faces:<打包值>`，每个面两位，见 `mw_machine::Machine::faces`。
pub const FACES_PREFIX: &str = "faces:";

/// 限量管的前缀：`limit:<上限>`，每种物品最多保有的件数，0 清除。
pub const LIMIT_PREFIX: &str = "limit:";

/// 传输节点的前缀：`node:<提速件数>`。
pub const NODE_PREFIX: &str = "node:";

#[cfg(test)]
mod tests;
