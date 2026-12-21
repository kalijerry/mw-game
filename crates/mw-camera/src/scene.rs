//! 一次采样到的画面内容。坐标是世界坐标；视野外和看不到的项由本包丢掉。

/// 一台机器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    /// 所在格。
    pub pos: [i32; 3],
    /// 状态码，由调用方定义（运转、缺料、缺电等）。
    pub status: u8,
    /// 当前批次进度，千分比。
    pub progress: u16,
    /// 缺料时还差的数量。
    pub shortfall: u32,
}

/// 一批在途货物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cargo {
    /// 所在格。
    pub pos: [i32; 3],
    /// 物品编号。
    pub item: u16,
    /// 数量。
    pub count: u32,
}

/// 实体种类。玩家只有匿名轮廓，类型上就带不出名字、装备和背包。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorKind {
    /// 玩家。
    Player,
    /// 生物，带种类编号。
    Creature(u16),
}

/// 一个实体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor {
    /// 脚下位置，单位是 1/32 格。
    pub pos: [i32; 3],
    /// 种类。
    pub kind: ActorKind,
}

/// 方块之外的标记清单。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scene {
    /// 机器。
    pub machines: Vec<Machine>,
    /// 在途货物。
    pub cargo: Vec<Cargo>,
    /// 实体。
    pub actors: Vec<Actor>,
}
