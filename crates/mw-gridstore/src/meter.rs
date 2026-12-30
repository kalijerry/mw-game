//! 功率计量表：汇总滚动窗口统计并保存最近一次有效功率读数。
use crate::{DecodeError, Stat, Units};
/// 功率计量表状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meter {
    /// 滚动功率窗口统计。
    pub stat: Stat,
    /// 最近一次非零时长采样记录的功率（单位/秒）。
    pub last_power: Units,
}
impl Meter {
    /// 新建空的功率计量表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 记录持续 `dt_ms` 毫秒的功率采样；`dt_ms` 为 0 时忽略。
    pub fn record(&mut self, dt_ms: u64, power: Units) {
        if dt_ms != 0 {
            self.stat.record(dt_ms, power);
            self.last_power = power;
        }
    }
    /// 将计量表编码为字节序列（标签 7）。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, 7];
        b.extend(self.last_power.to_le_bytes());
        b.extend(self.stat.encode());
        b
    }
    /// 从字节序列解码计量表状态。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let (header, rest) = b.split_first_chunk::<10>().ok_or(DecodeError::Truncated)?;
        if header[0] != 1 {
            return Err(DecodeError::Version);
        }
        if header[1] != 7 {
            return Err(DecodeError::Invalid);
        }
        let last_power =
            u64::from_le_bytes(header[2..].try_into().map_err(|_| DecodeError::Invalid)?);
        let stat = Stat::decode(rest)?;
        Ok(Self { stat, last_power })
    }
}
