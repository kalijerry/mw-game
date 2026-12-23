//! 站点与电网之间的接口：站点只报“要多少电”，宿主按电网分配结果用 `power 0|1` 喂回。
//!
//! 站点不碰电网。视图实现 [`Powered`]，宿主贴着站点找线缆节点申请功率；分足发 `power 1`，
//! 不足或没贴线缆发 `power 0`。开新一批工作前站点应先把自己记成没电，等宿主喂过才前进。

/// 需要从电网取电的站点视图。
pub trait Powered {
    /// 现在每秒要的能量；不需要电时为 0。
    fn demand_per_s(&self) -> u64;
    /// 上次喂入的供电状态。
    fn powered(&self) -> bool;
}

/// 给电网供能的站点视图。站点不碰电网：宿主按 [`Generates::offer_mu`] 给它开一个燃料型电源，
/// 电网用掉多少，就用站点命令 `burned 毫单位` 告诉它。储备与燃料只记在站点里。
pub trait Generates {
    /// 现在还能交给电网的能量（毫单位），含储备与没烧的燃料。
    fn offer_mu(&self) -> u64;
    /// 这台现在的最大功率（单位/秒）；0 表示没有电源端子。
    fn max_output(&self) -> u64;
    /// 间距分组：同组的两台相距 [`CROWD_RADIUS`] 格内时各减半；`None` 不受限。
    fn crowd(&self) -> Option<&'static str>;
}

/// 同组发电站点互相影响的距离（三轴中最大的格差）。
pub const CROWD_RADIUS: i32 = 3;

/// 光束六个朝向的单位偏移，下标即朝向编号：东、西、上、下、南、北。
pub const BEAM_AXES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一座光束中继现在的传输参数与接通的下一段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeamHop {
    /// 损耗分母：经过本段损失 1/分母。
    pub loss_den: u64,
    /// 本段损耗余数，小于分母。
    pub carry: u64,
    /// 看得到的下一座中继：（朝向编号，格数）。
    pub outputs: Vec<(u8, u32)>,
    /// 这座是探测器时，它现在的读数；宿主按流量算出不同的值就用命令 `level 值` 喂回。
    pub meter: Option<u8>,
}

/// 光束中继类站点视图。站点不知道别的站点，只报自己看到的下一段；宿主连成链、
/// 把链末端接进电网，并用命令 `carry 余数` 记回本段余数。
pub trait Conducts {
    /// 本段现状。
    fn hop(&self) -> BeamHop;
}

/// 与信号电路来往的站点视图。站点不碰电路：宿主把它所在的格子登记成电路端口。
pub trait Signals {
    /// 往外送的强度（0 到 15）；不送信号为 `None`。
    fn emits(&self) -> Option<u8>;
    /// 要不要听电路。听的站点收到命令 `signal 面 强度`。
    fn listens(&self) -> bool;
}
