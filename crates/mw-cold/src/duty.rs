//! 降负荷：冷量只够几成，设备就按几成的游戏时间往前走。

/// 把分到的比例换成有效工时，不足一毫秒的零头留到下一次。
///
/// 比例不变时，一段游戏时间无论切成多少步推进，累计有效工时都相同。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Duty {
    rest: u16,
}

impl Duty {
    /// 过了 `dt_ms` 游戏毫秒、分到 `permille` 千分比（超过 1000 按 1000），返回有效毫秒。
    pub fn advance(&mut self, dt_ms: u64, permille: u16) -> u64 {
        let permille = u128::from(permille.min(1000));
        let total = u128::from(dt_ms) * permille + u128::from(self.rest);
        self.rest = (total % 1000) as u16;
        // 比例不超过 1000，商不会超过 `dt_ms`。
        (total / 1000) as u64
    }

    /// 存档用的零头。
    pub const fn rest(self) -> u16 {
        self.rest
    }

    /// 从存档的零头恢复；超过 999 的部分丢掉。
    pub const fn from_rest(rest: u16) -> Self {
        Self { rest: rest % 1000 }
    }
}
