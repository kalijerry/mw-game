//! 大型设备运转时远远就看得到的景象：只有数据，由宿主算出、随区块下发，客户端照着画。

use crate::BlockPos;

/// 景象的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpectacleKind {
    /// 点着的恒星熔炉，`at` 是炉心。
    StarForge,
    /// 堆芯水池透上来的蓝光，`at` 是水面那一格，没有水时是格架上面一格。
    PoolGlow,
    /// 冷却塔冒的白汽，`at` 是汽口中间那一格。
    Plume,
    /// 整机汽轮机组的叶轮，`at` 是控制器；朝北摆时机身在它南边，再顺时针转 `turn` 个直角。
    Rotor {
        /// 顺时针转几个直角，0..=3。
        turn: u8,
    },
    /// 大堆芯池沿上的换料桥，`at` 是控制器，朝向同上；有燃料棒进出时强弱为满，否则为 0。
    RefuelBridge {
        /// 顺时针转几个直角，0..=3。
        turn: u8,
    },
    /// 一块正在放探头画面的监控屏，`at` 是屏那一格；`radius` 是探头视距，
    /// 强弱为满时探头有电，为 0 时没有信号。
    Monitor {
        /// 屏的前面朝向：0 北、1 东、2 南、3 西。
        face: u8,
        /// 在整幅画面里的列、行、总列数、总行数（从左上数）。
        cell: [u8; 4],
        /// 探头位置。
        camera: BlockPos,
        /// 探头朝向 0..=5：北、东、南、西、上、下。
        look: u8,
    },
    /// 一道传能光束，从 `at` 沿 `axis`（0..=5：东、西、上、下、南、北）射出 `radius` 格；
    /// 强弱为满时有能量经过，否则只是对上了。
    Beam {
        /// 朝向编号。
        axis: u8,
    },
    /// 成形的三轴天仪，`at` 是控制器；正在炼时强弱为满，否则为 0，三道环照样转。
    Gyro {
        /// 顺时针转几个直角，0..=3。
        turn: u8,
    },
    /// 正在播放或带曲目预览的唱片机，`at` 是唱片机方块位置；`radius` 是可听距离（格）。
    Jukebox {
        /// 当前曲目编号（0 为无，1..=15 对应比较器信号强度）。
        track: u8,
        /// 下一首预告曲目编号（0 为无，1..=15）。
        next: u8,
        /// 是否正在播放。
        playing: bool,
        /// 当前曲目开始播放的游戏时刻（毫秒）。
        start_ms: u64,
    },
}

/// 一处景象。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spectacle {
    /// 种类。
    pub kind: SpectacleKind,
    /// 位置，含义见 [`SpectacleKind`]。
    pub at: BlockPos,
    /// 半径（格）；恒星熔炉和叶轮、换料桥大小固定，填 0。
    pub radius: u8,
    /// 强弱，千分之几。0 表示东西在、但没有在运转。
    pub permille: u16,
}

impl Spectacle {
    /// 从 `at` 沿 `axis` 射出 `length` 格的光束。
    pub fn beam(at: BlockPos, axis: u8, length: u32, lit: bool) -> Self {
        Self {
            kind: SpectacleKind::Beam { axis },
            at,
            radius: u8::try_from(length).unwrap_or(u8::MAX),
            permille: if lit { 1000 } else { 250 },
        }
    }

    /// 炉心在 `at`、正点着的恒星熔炉。
    pub fn star_forge(at: BlockPos) -> Self {
        Self {
            kind: SpectacleKind::StarForge,
            at,
            radius: 0,
            permille: 1000,
        }
    }
}
