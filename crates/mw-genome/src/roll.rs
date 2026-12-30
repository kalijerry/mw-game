//! 可复现伪随机掷骰、掷骰器抽象与稳定用途编码。

/// 掷骰取值上界（输出范围 `0..ROLL_RANGE`）。
pub const ROLL_RANGE: u16 = 10_000;

/// 确定性掷骰的完整输入键。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RollKey {
    /// 世界或会话种子。
    pub seed: u64,
    /// 目标对象标识。
    pub subject: u64,
    /// 事件序号。
    pub event: u64,
    /// 掷骰用途编码（见 [`purpose`]）。
    pub purpose: u32,
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 根据输入键计算 `0..ROLL_RANGE` 内的确定性掷骰结果。
pub fn roll(key: RollKey) -> u16 {
    let object = mix(mix(key.seed) ^ key.subject);
    let value = mix(mix(object ^ key.event) ^ u64::from(key.purpose));
    (value % u64::from(ROLL_RANGE)) as u16
}

/// 掷骰来源抽象，由调用方决定随机源实现。
pub trait Roller {
    /// 按用途编码请求一次 `0..ROLL_RANGE` 范围内的掷骰值。
    fn next(&mut self, purpose: u32) -> u16;
}

/// 固定种子、对象与事件标识的确定性掷骰器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyedRoller {
    /// 世界或会话种子。
    pub seed: u64,
    /// 目标对象标识。
    pub subject: u64,
    /// 事件序号。
    pub event: u64,
}

impl Roller for KeyedRoller {
    fn next(&mut self, purpose: u32) -> u16 {
        roll(RollKey {
            seed: self.seed,
            subject: self.subject,
            event: self.event,
            purpose,
        })
    }
}

/// 严格的测试用序列掷骰器；请求超出预设序列时会触发 panic。
pub struct SeqRoller {
    values: std::vec::IntoIter<u16>,
}

impl SeqRoller {
    /// 使用给定骰值序列构造测试掷骰器。
    pub fn new(seq: &[u16]) -> Self {
        Self {
            values: Vec::from(seq).into_iter(),
        }
    }

    /// 返回序列中尚未消费的骰值数量。
    pub fn left(&self) -> usize {
        self.values.len()
    }
}

impl Roller for SeqRoller {
    fn next(&mut self, _purpose: u32) -> u16 {
        self.values.next().expect("test roll sequence exhausted")
    }
}

/// 稳定的掷骰用途编码构造函数与领域前缀常量。
pub mod purpose {
    /// 遗传抽签用途码（`side`：`0` 为母本、`1` 为父本）。
    pub const fn inherit(locus: u8, side: u8) -> u32 {
        0x0100_0000 | ((locus as u32) << 8) | side as u32
    }
    /// 突变规则行判定用途码。
    pub const fn mutate(row: u16) -> u32 {
        0x0200_0000 | row as u32
    }

    /// 作物领域用途编码前缀。
    pub const CROPS: u32 = 0x1000_0000;
    /// 畜牧领域用途编码前缀。
    pub const HUSB: u32 = 0x2000_0000;
    /// 培养领域用途编码前缀。
    pub const CULTURE: u32 = 0x3000_0000;
}
