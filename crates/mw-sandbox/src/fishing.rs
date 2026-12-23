//! 钓鱼规则：抛竿后等多久咬钩、能提竿多久、抛竿状态编解码。单机和服务端共用这一份。
//!
//! 只用游戏时间；每一竿的随机数由调用方给。

use mw_world::{put_pos, take_pos, BlockPos};

/// 鱼竿的物品标识，写在 items.json。
pub const ROD_ITEM: &str = "fishing_rod";
/// 渔获的物品标识。
pub const CATCH_ITEM: &str = "raw_fish";
/// 抛竿状态的存档域键（单机用此名，服务端加 `authority-` 前缀）。
pub const SAVE_DOMAIN: &str = "fishing";

const SAVE_MAGIC: &[u8; 4] = b"MWFS";
const SAVE_VERSION: u8 = 1;

/// 咬钩前至少与最多再等的毫秒数。
const WAIT_MIN_MS: u64 = 5_000;
const WAIT_SPREAD_MS: u64 = 10_000;
/// 咬钩后可提竿的时间。
const BITE_MS: u64 = 2_000;

/// 水里的一根线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// 鱼咬钩的游戏时刻（毫秒）。
    pub bite_at_ms: u64,
}

impl Line {
    /// 在 `now_ms` 下钩，`roll` 决定这次等多久。
    pub fn new(roll: u64, now_ms: u64) -> Self {
        Line {
            bite_at_ms: now_ms + WAIT_MIN_MS + roll % WAIT_SPREAD_MS,
        }
    }

    /// 现在提竿能不能钓上来。
    pub fn biting(&self, now_ms: u64) -> bool {
        (self.bite_at_ms..self.bite_at_ms + BITE_MS).contains(&now_ms)
    }

    /// 这一口已经错过。
    pub fn missed(&self, now_ms: u64) -> bool {
        now_ms >= self.bite_at_ms + BITE_MS
    }
}

/// 编码单机抛竿状态；水面坐标经 `mw_world::put_pos` 兼容 32/64 位 `Coord`。
pub fn encode_cast(water: BlockPos, line: Line, told: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + 24 + 8 + 1);
    out.extend_from_slice(SAVE_MAGIC);
    out.push(SAVE_VERSION);
    put_pos(&mut out, water);
    out.extend_from_slice(&line.bite_at_ms.to_le_bytes());
    out.push(u8::from(told));
    out
}

/// 解码单机抛竿状态。魔数、版本、标志或长度任一不符都拒绝。
pub fn decode_cast(bytes: &[u8]) -> Result<(BlockPos, Line, bool), String> {
    let rest = bytes
        .strip_prefix(SAVE_MAGIC)
        .ok_or_else(|| "魔数不对".to_owned())?;
    let (&ver, mut rest) = rest.split_first().ok_or_else(|| "内容被截断".to_owned())?;
    if ver != SAVE_VERSION {
        return Err(format!("不支持的钓鱼存档版本 {ver}"));
    }
    let water = take_pos(&mut rest)?;
    let (bite, rest) = rest
        .split_first_chunk::<8>()
        .ok_or_else(|| "内容被截断".to_owned())?;
    let (&told, rest) = rest.split_first().ok_or_else(|| "内容被截断".to_owned())?;
    if told > 1 {
        return Err("提醒标志无效".to_owned());
    }
    if !rest.is_empty() {
        return Err("尾部有多余字节".to_owned());
    }
    Ok((
        water,
        Line {
            bite_at_ms: u64::from_le_bytes(*bite),
        },
        told == 1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bite_comes_after_a_wait_and_only_lasts_a_moment() {
        let c = Line::new(1234, 1_000);
        assert_eq!(c, Line::new(1234, 1_000));
        assert!((6_000..16_000).contains(&c.bite_at_ms));
        assert!(!c.biting(c.bite_at_ms - 1));
        assert!(c.biting(c.bite_at_ms));
        assert!(!c.biting(c.bite_at_ms + BITE_MS));
        assert!(c.missed(c.bite_at_ms + BITE_MS));
    }

    #[test]
    fn cast_record_round_trips_and_rejects_bad_bytes() {
        let water = BlockPos::new(12, 63, -45);
        let line = Line::new(777, 2_000);
        let bytes = encode_cast(water, line, true);
        assert_eq!(decode_cast(&bytes).unwrap(), (water, line, true));
        assert!(decode_cast(&bytes[..bytes.len() - 1]).is_err());
        let mut bad_told = bytes.clone();
        *bad_told.last_mut().unwrap() = 2;
        assert!(decode_cast(&bad_told).is_err());
        let mut extra = bytes;
        extra.push(0);
        assert!(decode_cast(&extra).is_err());
    }
}
