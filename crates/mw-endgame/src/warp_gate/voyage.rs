//! 点亮之后的远航合同：门烧一份星核燃料、带走一批厂货，带回星际微粒和铂矿。
//! 合同逐级加码，回货也跟着涨。数值暂定。

/// 合同分几级；做完最高一级之后一直按最高一级接。
pub const VOYAGE_LEVELS: u8 = 5;
/// 一趟远航多久，毫秒。
pub const VOYAGE_MS: u64 = 60_000;
/// 远航时门要的功率，每秒单位。
pub const VOYAGE_POWER: u64 = 1_500;

/// 第 `level` 级合同要带走的货：`(物品键, 件数)`。
pub fn contract(level: u8) -> &'static [(&'static str, u32)] {
    match level {
        0 => &[("plate_steel", 64), ("profile_aluminum", 32)],
        1 => &[("plate_steel", 64), ("ic_g4", 16)],
        2 => &[("ic_g4", 32), ("battery_pack_t2", 8)],
        3 => &[("battery_pack_t2", 16), ("server_node", 4)],
        _ => &[("server_node", 4), ("stellar_bearing", 2)],
    }
}

/// 第 `level` 级合同带回的 `(星际微粒, 铂矿)`。
pub fn returns(level: u8) -> (u32, u32) {
    let step = u32::from(level.min(VOYAGE_LEVELS - 1)) + 1;
    (2 + step, 16 * step)
}

/// 一座门的远航进度，字段就是存档内容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Voyage {
    /// 当前合同级别，`0..VOYAGE_LEVELS`。
    pub level: u8,
    /// 有没有一趟在路上。
    pub running: bool,
    /// 这一趟已走的毫秒数。
    pub at_ms: u64,
    /// 累计回港趟数。
    pub done: u32,
    /// 回港了还没搬出去的星际微粒。
    pub particles: u32,
    /// 回港了还没搬出去的铂矿。
    pub ore: u32,
}

impl Voyage {
    /// 走 `ms` 毫秒（调用方保证不超过剩余时间）。断电只停在原地。
    pub(super) fn pass(&mut self, ms: u64) {
        if !self.running {
            return;
        }
        self.at_ms += ms;
        if self.at_ms >= VOYAGE_MS {
            let (particles, ore) = returns(self.level);
            self.particles = self.particles.saturating_add(particles);
            self.ore = self.ore.saturating_add(ore);
            self.done = self.done.saturating_add(1);
            self.level = (self.level + 1).min(VOYAGE_LEVELS - 1);
            self.running = false;
            self.at_ms = 0;
        }
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if self.level < VOYAGE_LEVELS && self.at_ms < VOYAGE_MS {
            Ok(())
        } else {
            Err("跃迁门远航进度越界".into())
        }
    }
}
