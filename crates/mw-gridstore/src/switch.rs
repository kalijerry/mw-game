//! 带滞回区间的阈值开关及其二进制编解码。
use crate::codec::{Dec, DecodeError, Enc};
/// 双阈值滞回开关；达到 `high` 导通，低于等于 `low` 断开。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switch {
    /// 导通上阈值。
    pub high: i64,
    /// 断开下阈值。
    pub low: i64,
    on: bool,
}
impl Switch {
    /// 新建滞回开关，初始状态为断开。
    pub fn new(high: i64, low: i64) -> Self {
        Self {
            high,
            low,
            on: false,
        }
    }
    /// 返回当前是否导通。
    pub fn on(&self) -> bool {
        self.on
    }
    /// 用新采样值更新状态并返回更新后的导通状态。
    pub fn update(&mut self, value: i64) -> bool {
        if value >= self.high {
            self.on = true
        } else if value <= self.low {
            self.on = false
        }
        self.on
    }
    /// 判断上下阈值是否缺乏滞回（`low >= high`），可能产生抖动。
    pub fn chatter_warning(&self) -> bool {
        self.low >= self.high
    }
    /// 将开关状态编码为字节序列（标签 5）。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(5);
        e.word(self.high as u64);
        e.word(self.low as u64);
        e.byte(self.on as u8);
        e.finish()
    }
    /// 从字节序列解码开关状态；若 `low > high` 则返回 [`DecodeError::Invalid`]。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 5)?;
        let high = d.word()? as i64;
        let low = d.word()? as i64;
        let on = d.flag()?;
        if low > high {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self { high, low, on })
    }
}
