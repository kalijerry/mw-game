//! 主世界里的脚底位置怎么写进帧。
//!
//! 位置按 1/65536 格取整后写成变长整数。一帧里后面的位置都写成和前一个基准的差，
//! 所以离原点再远，走动的步子和附近的人也只占几个字节。
use crate::{
    codec::{put, Input},
    WireError,
    WireError::BadRun,
};

/// 一格分成多少份。
const PARTS: f64 = 65_536.;
/// 坐标绝对值的上限，份。这个范围里的每一份都能用 `f64` 准确表示。
const FARTHEST: i64 = 1 << 53;

/// 一份位置，单位是 1/65536 格。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Place([i64; 3]);

/// 把脚底位置取到帧里能准确写下的值。拿本机位置和服务端回复比较之前先过一遍，
/// 两边才会逐位相等。
pub fn wire_feet(feet: [f64; 3]) -> [f64; 3] {
    feet.map(|v| (v * PARTS).round() / PARTS)
}

impl Place {
    pub(crate) fn of(feet: [f64; 3]) -> Result<Self, WireError> {
        let parts = feet.map(|v| (v * PARTS).round());
        if parts.iter().all(|v| v.abs() <= FARTHEST as f64) {
            Ok(Self(parts.map(|v| v as i64)))
        } else {
            Err(BadRun)
        }
    }

    pub(crate) fn feet(self) -> [f64; 3] {
        self.0.map(|v| v as f64 / PARTS)
    }

    /// 写成和 `base` 的差。
    pub(crate) fn write(self, base: Self, out: &mut Vec<u8>) {
        for (v, b) in self.0.into_iter().zip(base.0) {
            let d = v - b;
            put(out, ((d << 1) ^ (d >> 63)) as u64);
        }
    }

    pub(crate) fn read(base: Self, input: &mut Input<'_>) -> Result<Self, WireError> {
        let mut at = base.0;
        for v in &mut at {
            let n = input.num()?;
            let d = (n >> 1) as i64 ^ -((n & 1) as i64);
            *v = v
                .checked_add(d)
                .filter(|v| v.unsigned_abs() <= FARTHEST as u64)
                .ok_or(BadRun)?;
        }
        Ok(Self(at))
    }
}
