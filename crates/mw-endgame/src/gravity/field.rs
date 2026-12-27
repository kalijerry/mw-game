//! 约束场：锚桩怎么成对、旁边的压机减多少，和三级简并料各要多强。

/// 锚桩离压机的格数。
pub const ANCHOR_REACH: i32 = 2;
/// 四对锚桩，每对关于压机对称。
pub const ANCHOR_PAIRS: [[[i32; 3]; 2]; 4] = [
    [[ANCHOR_REACH, 0, 0], [-ANCHOR_REACH, 0, 0]],
    [[0, 0, ANCHOR_REACH], [0, 0, -ANCHOR_REACH]],
    [
        [ANCHOR_REACH, 0, ANCHOR_REACH],
        [-ANCHOR_REACH, 0, -ANCHOR_REACH],
    ],
    [
        [ANCHOR_REACH, 0, -ANCHOR_REACH],
        [-ANCHOR_REACH, 0, ANCHOR_REACH],
    ],
];
/// 两台压机在三个方向上都近于这么多格时互相拉扯。
pub const INTERFERENCE_REACH: u64 = 8;

/// 简并料等级。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grade {
    /// 一级：简并料。
    #[default]
    One,
    /// 二级：致密简并料。
    Two,
    /// 三级：临界简并料。
    Three,
}

impl Grade {
    /// 从低到高。
    pub const ALL: [Grade; 3] = [Grade::One, Grade::Two, Grade::Three];

    /// 等级号，1 到 3。
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    /// 按等级号取，超出范围时没有。
    pub fn from_number(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n.checked_sub(1)?)).copied()
    }

    /// 要多大的约束强度。
    pub fn strength(self) -> u8 {
        [1, 3, 4][self as usize]
    }

    /// 每段多久。
    pub fn stage_ms(self) -> u64 {
        [3_000, 6_000, 12_000][self as usize]
    }

    /// 最后一段的功率，每秒单位。
    pub fn peak_power(self) -> u64 {
        [600, 1_200, 2_000][self as usize]
    }
}

/// 四对锚桩给出的约束强度。每格写锚桩的力（没有是 0），一对里取弱的那根，再减去旁边的压机数。
pub fn strength(pairs: [[u8; 2]; 4], neighbours: u32) -> u8 {
    let total: u8 = pairs.iter().map(|[a, b]| a.min(b)).sum();
    total.saturating_sub(u8::try_from(neighbours).unwrap_or(u8::MAX))
}

/// 两台压机近不近：三个方向都在 [`INTERFERENCE_REACH`] 以内。
pub fn interferes(a: [i64; 3], b: [i64; 3]) -> bool {
    a != b && (0..3).all(|i| a[i].abs_diff(b[i]) <= INTERFERENCE_REACH)
}
