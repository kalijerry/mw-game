//! 取巢勺：从野生蜂巢里舀出蜂而不毁巢，同一处十五分钟后才能再取。

use super::rules::FarmHost;
use mw_crops::bio_cls_tool_later::ScoopSpot;
use mw_world::BlockPos;

/// 取巢勺物品键名。
pub const HIVE_SCOOP: &str = "tool_hive_scoop";
/// 一次舀到的雄蜂数（蜂王固定一只）。
pub const SCOOP_DRONES: u8 = 3;
/// 野生蜂巢方块名的前缀。
pub(super) const WILD_HIVE_PREFIX: &str = "base:wild_hive_";

impl FarmHost {
    /// 取一次 `pos` 处的蜂巢，返回雄蜂数；还在恢复时返回剩余毫秒。
    pub fn scoop_hive(&mut self, pos: BlockPos, now: u64) -> Result<u8, u64> {
        let mut spot = ScoopSpot {
            last_ms: self.scooped.get(&pos).copied(),
        };
        let (_, drones) = spot.scoop(now, SCOOP_DRONES)?;
        self.scooped.insert(pos, now);
        Ok(drones)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hive_rests_fifteen_minutes_even_across_a_reload() {
        let mut host = FarmHost::new();
        let pos = BlockPos::new(3, 4, 5);
        assert_eq!(host.scoop_hive(pos, 1_000), Ok(SCOOP_DRONES));
        let mut again = FarmHost::new();
        again.load(Some(&host.save())).unwrap();
        assert_eq!(again.scoop_hive(pos, 61_000), Err(840_000));
        assert_eq!(again.scoop_hive(pos, 901_000), Ok(SCOOP_DRONES));
    }
}
