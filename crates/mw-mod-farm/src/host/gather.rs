//! 野生植物的采集与移栽：浆果丛、纤维草右键就能采，树脂原木要拿刮刀；
//! 拿移栽铲右键能把浆果丛和纤维草挖走，得到一袋种子。单机与服务端同一套判定。

use super::data::{BERRY_BUSH, BERRY_BUSH_PICKED};
use super::rules::FarmHost;
use super::wild_plant::WildPlantKind;
use mw_crops::plant::{pos_subject, roll_chance};
use mw_world::BlockPos;

/// 结着草籽的野生纤维草方块名称（世界生成，见 `mw-worldgen`）。
pub const FIBER_GRASS: &str = "base:wild_fiber_grass";
/// 割过、还在长回的纤维草。
pub const FIBER_GRASS_CUT: &str = "base:wild_fiber_grass_cut";
/// 能刮出树脂的原木。
pub const RESIN_LOG: &str = "base:log_resin";
/// 移栽铲物品键名。
pub const TRANSPLANT_SPADE: &str = "tool_transplant_spade";
/// 刮刀物品键名。
pub const SCRAPER: &str = "tool_scraper";
/// 割纤维草时顺带得种子的千分比。
const FIBER_SEED_PERMILLE: u16 = 250;
const PURPOSE_FIBER_SEED: u32 = 0x6669_6265;
const PURPOSE_RESIN: u32 = 0x7265_7369;

/// 右键能采的野生植物；树脂原木要手持刮刀。
pub fn gather_kind(block: &str, held: Option<&str>) -> Option<WildPlantKind> {
    match block {
        BERRY_BUSH => Some(WildPlantKind::Berry),
        FIBER_GRASS => Some(WildPlantKind::Fiber),
        RESIN_LOG if held == Some(SCRAPER) => Some(WildPlantKind::Resin),
        _ => None,
    }
}

/// 移栽铲能挖走的野生植物，采过没采过都行。
pub fn dig_kind(block: &str) -> Option<WildPlantKind> {
    match block {
        BERRY_BUSH | BERRY_BUSH_PICKED => Some(WildPlantKind::Berry),
        FIBER_GRASS | FIBER_GRASS_CUT => Some(WildPlantKind::Fiber),
        _ => None,
    }
}

/// 移栽铲挖走后得到的种子。
pub fn dug_seed(kind: WildPlantKind) -> &'static str {
    if kind == WildPlantKind::Fiber {
        "seed_fiber"
    } else {
        "seed_berry"
    }
}

/// 打掉还结着东西的野生植物掉什么。
pub fn broken_yield(block: &str) -> Option<(&'static str, u32)> {
    match block {
        BERRY_BUSH => Some(("berry", 3)),
        FIBER_GRASS => Some(("fiber", 2)),
        _ => None,
    }
}

/// 采一次得到什么：第一项是主产物，第二项是偶尔多出的种子。
pub fn gather_drops(
    kind: WildPlantKind,
    pos: BlockPos,
    now: u64,
    seed: i64,
) -> Vec<(&'static str, u32)> {
    let subject = pos_subject(pos.x, pos.y, pos.z);
    let roll = |purpose, permille| roll_chance(seed as u64, subject, now, purpose, permille);
    match kind {
        WildPlantKind::Berry => vec![("berry", 3)],
        WildPlantKind::Resin => vec![("resin", 1 + u32::from(roll(PURPOSE_RESIN, 500)))],
        _ => {
            let mut out = vec![("fiber", 2)];
            if roll(PURPOSE_FIBER_SEED, FIBER_SEED_PERMILLE) {
                out.push(("seed_fiber", 1));
            }
            out
        }
    }
}

/// 采完以后这格换成什么方块；树脂原木样子不变。
pub fn gathered_block(kind: WildPlantKind) -> Option<&'static str> {
    (kind != WildPlantKind::Resin).then(|| kind.block_name())
}

impl FarmHost {
    /// 采一次：没到再生时间返回 `None`，否则记下时刻并给出产物。
    pub fn gather(
        &mut self,
        pos: BlockPos,
        kind: WildPlantKind,
        now: u64,
        seed: i64,
    ) -> Option<Vec<(&'static str, u32)>> {
        if kind == WildPlantKind::Resin && self.wild_plant(pos).is_some_and(|s| s.due_ms > now) {
            return None;
        }
        self.plant_wild(pos, kind, now, seed);
        Some(gather_drops(kind, pos, now, seed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resin_needs_the_scraper_and_waits_twenty_minutes() {
        assert_eq!(gather_kind(RESIN_LOG, None), None);
        let kind = gather_kind(RESIN_LOG, Some(SCRAPER)).unwrap();
        let mut host = FarmHost::new();
        let pos = BlockPos::new(1, 2, 3);
        assert!(host.gather(pos, kind, 0, 7).is_some());
        assert!(host.gather(pos, kind, 60_000, 7).is_none());
        assert!(host.gather(pos, kind, 2_000_000, 7).is_some());
    }
}
