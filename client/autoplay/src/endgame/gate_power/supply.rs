//! 跃迁门专用双机的功率上限、装料和带载回读。

use crate::bot::{Bot, Stuck};
use crate::endgame::notice::gate_row;
use crate::endgame::{SECTORS_EACH, WARP_POWER_TIER, WARP_SECTORS};
use crate::rigs::strip_ns;
use mw_play::GeneratorWindow;
use mw_world::BlockPos;

pub(super) const GENERATOR: &str = "generator_rare_earth_t3";

const GENERATOR_RATE: u64 = 360;
const SOURCE_PORT: u64 = 270; // 三档，宽度 1
const T3_CABLE: u64 = 900;
const T4_TRANSFORMER: u64 = 810;
const T4_CABLE: u64 = 3000;
const T5_TRANSFORMER: u64 = 2430;
const T5_CABLE: u64 = 9000;
const GATE_PORT: u64 = 2430; // 五档，按宽度 1 核算

// 变压器双向无损。两路电源合流后，共用线段按最窄一处计。
const SOURCE_RATE: u64 = if GENERATOR_RATE < SOURCE_PORT {
    GENERATOR_RATE
} else {
    SOURCE_PORT
};
fn bank_rate() -> u64 {
    [
        2 * SOURCE_RATE,
        T3_CABLE,
        T4_TRANSFORMER,
        T4_CABLE,
        T5_TRANSFORMER,
        T5_CABLE,
        GATE_PORT,
    ]
    .into_iter()
    .min()
    .expect("跃迁门供电链有额定容量")
}

const BEARING: &str = WARP_SECTORS[0];
const HOIST_POWER: u64 = 500;
const POWER_CHECK: u64 = 1500;
const FINAL_STAGE: u64 = 2000;
// 吊装 30 秒、单独试 20 秒，再留 10 秒供开窗、走位和切换工序。
const RESERVE_MS: u64 = 60_000;
const BEARING_WAIT_SECS: u32 = 75;

pub(in crate::endgame) enum GateSupply {
    Existing(u8),
    Dedicated([BlockPos; 2]),
}

impl GateSupply {
    pub(in crate::endgame) fn tier(&self) -> u8 {
        match self {
            Self::Existing(tier) => *tier,
            Self::Dedicated(_) => WARP_POWER_TIER,
        }
    }

    pub(in crate::endgame) fn probe_dedicated(
        &self,
        bot: &mut Bot,
        gate: BlockPos,
        depth: u32,
    ) -> Result<(), Stuck> {
        let &Self::Dedicated(sources) = self else {
            return Ok(());
        };
        let rate = bank_rate();
        if rate < HOIST_POWER {
            return Err(format!(
                "专用线路最多每秒 {rate} 单位，扇区吊装需要 {HOIST_POWER}，还差 {}",
                HOIST_POWER - rate
            ));
        }
        bot.diary.note(format!(
            "跃迁门双机上限为每秒 {rate} 单位，供能段带载试验需要 {POWER_CHECK}，还差 {}",
            POWER_CHECK.saturating_sub(rate)
        ));

        for expected in 1..=SECTORS_EACH {
            let (mounted, passed) = bot.gate_sector_progress(gate)?[0];
            if passed >= expected {
                continue;
            }
            if mounted < expected {
                bot.obtain(BEARING, 1, depth + 1)?;
            }
            for at in sources {
                bot.reserve_bearing_fuel(at, depth)?;
            }
            if mounted < expected {
                bot.load_ignition_item(gate, BEARING, 1, depth)?;
            }
            bot.await_bearing(gate, expected)?;
        }
        Err(format!(
            "承力段已校准；专用线路上限每秒 {rate} 单位，供能段带载试验需要 {POWER_CHECK}（差 {}），无快充的最后一级充能需要 {FINAL_STAGE}（差 {}）",
            POWER_CHECK.saturating_sub(rate),
            FINAL_STAGE.saturating_sub(rate)
        ))
    }
}

fn sector_progress(ring: &str) -> Option<[(u32, u32); 3]> {
    let mut counts = [(0, 0); 3];
    let mut quarters = 0;
    for side in ring.split_whitespace() {
        let mut cells = side.chars();
        for (mounted, passed) in &mut counts {
            let cell = cells.next()?;
            match cell {
                '·' => {}
                'A' | 'B' | 'M' => {
                    *mounted += 1;
                    *passed += 1;
                }
                'a' | 'b' | 'm' => *mounted += 1,
                _ => return None,
            }
        }
        if cells.next().is_some() {
            return None;
        }
        quarters += 1;
    }
    (quarters == 4).then_some(counts)
}

impl Bot {
    pub(in crate::endgame) fn gate_sector_progress(
        &mut self,
        gate: BlockPos,
    ) -> Result<[(u32, u32); 3], Stuck> {
        self.face(gate)?;
        let page = self.gate_page(gate)?;
        gate_row(&page, "warp_ring")
            .and_then(sector_progress)
            .ok_or_else(|| "无法从跃迁门环图读取扇区进度".into())
    }

    fn await_bearing(&mut self, gate: BlockPos, expected: u32) -> Result<(), Stuck> {
        for _ in 0..BEARING_WAIT_SECS {
            if self.gate_sector_progress(gate)?[0].1 >= expected {
                return Ok(());
            }
            self.wait(1.0);
        }
        let page = self.gate_page(gate)?;
        let state = gate_row(&page, "endgame_state").unwrap_or("未知");
        let demand = gate_row(&page, "warp_demand").unwrap_or("未知");
        Err(format!(
            "第 {expected} 个承力段未校准（状态 {state}，门页需电每秒 {demand}，专用线路上限每秒 {} 单位）",
            bank_rate()
        ))
    }

    fn gate_generator(&mut self, at: BlockPos) -> Result<GeneratorWindow, Stuck> {
        self.face(at)?;
        if strip_ns(self.name(at)) != GENERATOR {
            return Err(format!("跃迁门发电机 {at:?} 已不在原位"));
        }
        self.window(at)
            .and_then(|window| window.generator)
            .filter(|tank| !tank.free && tank.output.1 == GENERATOR_RATE)
            .ok_or_else(|| format!("无法确认跃迁门发电机 {at:?} 的每秒出力及燃料"))
    }

    fn reserve_bearing_fuel(&mut self, at: BlockPos, depth: u32) -> Result<(), Stuck> {
        let target = SOURCE_RATE * RESERVE_MS;
        let tank = self.gate_generator(at)?;
        if tank.fuel.0 >= target {
            return Ok(());
        }
        // 玩家窗口中的热值和罐量均为毫单位。
        let (item, per_item, count) = tank
            .fuel_items
            .iter()
            .filter_map(|(item, energy)| {
                let short = target.saturating_sub(tank.fuel.0);
                if *energy == 0 || *energy > tank.fuel.1.saturating_sub(tank.fuel.0) {
                    return None;
                }
                let count = u32::try_from(short.div_ceil(*energy)).ok()?;
                (u64::from(count) * energy <= tank.fuel.1 - tank.fuel.0).then_some((
                    item.as_str(),
                    *energy,
                    count,
                ))
            })
            .min_by(|(a, _, an), (b, _, bn)| {
                let cost = |item: &str, count: u32| {
                    let short = count.saturating_sub(self.free(item));
                    if short == 0 {
                        0.0
                    } else {
                        self.book.cost(item) * f64::from(short)
                    }
                };
                cost(a, *an).total_cmp(&cost(b, *bn))
            })
            .ok_or_else(|| {
                format!(
                    "发电机 {at:?} 还差 {} 毫单位燃料，无法凑出一段吊装与试验",
                    target - tank.fuel.0
                )
            })?;
        self.obtain(item, count, depth + 1)?;
        let current = self.gate_generator(at)?.fuel.0;
        let missing = target.saturating_sub(current).div_ceil(per_item);
        if missing != 0 {
            // 备料时已有工位可能耗油。剩余能量在投料后以服务端窗口为准。
            self.feed(at, item, u64::from(count).min(missing) as u32)?;
        }
        let available = self.gate_generator(at)?.fuel.0;
        if available < target {
            return Err(format!(
                "跃迁门发电机 {at:?} 现有 {available} 毫单位燃料，距一次吊装与试验的备料目标 {target} 还差 {}",
                target - available
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sector_progress_reads_the_real_page_group_format() {
        assert_eq!(sector_progress("··· ··· ··· ···"), Some([(0, 0); 3]));
        assert_eq!(
            sector_progress("A·· Aa· a·m B··"),
            Some([(4, 3), (1, 0), (1, 0)])
        );
        assert_eq!(sector_progress("A·· Aa· a··"), None);
    }

    #[test]
    fn dual_sources_cover_a_hoist_but_not_the_power_sector_test() {
        assert_eq!(bank_rate(), 540);
        assert!(bank_rate() >= HOIST_POWER);
        assert!(bank_rate() < POWER_CHECK);
    }
}
