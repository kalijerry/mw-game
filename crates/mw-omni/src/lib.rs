//! 万象仪的能力规则：带在身上能飞、不掉饱食、不摔伤，空中失去后缓降到地面；
//! 插入核心解锁复制样本和随身打开库网（见 [`Record`]）。
//!
//! 只定规则，不认背包、世界和网络。服务端用它裁定，客户端用同一份决定手感。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod cores;

pub use cores::{is_core, Record, Refusal, COPY_COOLDOWN_MS, CORES, MAX_INSERTED};

/// 万象仪的物品键。
pub const ITEM: &str = "omni_instrument";

/// 空中失去万象仪后的最大下落速度，格每秒。
pub const SLOW_FALL: f32 = 3.0;

/// 一名玩家的落地保护：带着万象仪离地后，即使丢下它，这次落地仍受保护。
///
/// 丢下、存进箱子或死亡掉落之后，飞行与不掉饱食立刻失效；只有保护延续到落地。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cushion {
    aloft: bool,
}

impl Cushion {
    /// 走一步。`carried` 是此刻带没带着，`airborne` 是这一步走完是否还悬空。
    ///
    /// 返回这一步是否受保护。受保护时不算落差，没带着的话还要限住下落速度。
    pub fn step(&mut self, carried: bool, airborne: bool) -> bool {
        let soft = carried || self.aloft;
        self.aloft = soft && airborne;
        soft
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losing_it_mid_air_stays_soft_until_landed() {
        let mut c = Cushion::default();
        assert!(c.step(true, true));
        assert!(c.step(false, true));
        // 落地这一步仍受保护，之后恢复正常。
        assert!(c.step(false, false));
        assert!(!c.step(false, true));
    }

    #[test]
    fn losing_it_on_the_ground_gives_no_protection() {
        let mut c = Cushion::default();
        assert!(c.step(true, false));
        assert!(!c.step(false, true));
    }

    #[test]
    fn picking_it_up_while_falling_protects_the_landing() {
        let mut c = Cushion::default();
        assert!(!c.step(false, true));
        assert!(c.step(true, false));
    }
}
