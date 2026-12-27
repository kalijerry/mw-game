//! 工业终局流程：星际微粒收集、致密核压缩、星核燃料合成、跃迁门搭建装料、十二扇区上环与五档充能点火。
//! 规则常量与 `crates/mw-endgame/src/warp_gate.rs` 及 `crates/mw-content/src/endgame_warp_recipes.rs` 一致。

use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

/// 星际微粒收集器方块键。
pub const PARTICLE_COLLECTOR: &str = "particle_collector";
/// 星际微粒物品键。
pub const STELLAR_PARTICLE: &str = "stellar_particle";
/// 致密压缩机方块键。
pub const DENSE_COMPRESSOR: &str = "dense_compressor";
/// 致密铁核物品键。
pub const DENSE_CORE_IRON: &str = "dense_core_iron";
/// 星核燃料合成器方块键。
pub const STAR_FUEL_SYNTHESIZER: &str = "star_fuel_synthesizer";
/// 星核燃料物品键。
pub const STAR_CORE_FUEL: &str = "star_core_fuel";
/// 跃迁门核心方块键。
pub const WARP_GATE_CORE: &str = "warp_gate_core";

/// 跃迁门点火所需星核燃料份数。
pub const WARP_FUEL_REQUIRED: u32 = 10;
/// 跃迁门点火所需最低电网档位。
pub const WARP_POWER_TIER: u8 = 5;
/// 五档电网下从放入扇区件到点亮的大致时长（毫秒）：环约 300 秒、试点火 15 秒、五级充能 60 秒。
pub const WARP_CHARGE_MS: u64 = 375_000;
/// 环上要的扇区件（顺序固定），每种 [`SECTORS_EACH`] 件。
pub const WARP_SECTORS: [&str; 3] = [
    "warp_sector_bearing_a",
    "warp_sector_power_a",
    "warp_sector_control_a",
];
/// 每种扇区件要几件。
pub const SECTORS_EACH: u32 = 4;
/// 吊机和冷源车相对门核心的位置，四个方位各一台。
const TOOLS: [(&str, [[i32; 3]; 4]); 2] = [
    ("gate_crane", [[0, 0, -2], [2, 0, 0], [0, 0, 2], [-2, 0, 0]]),
    (
        "gate_chiller",
        [[2, 0, -2], [2, 0, 2], [-2, 0, 2], [-2, 0, -2]],
    ),
];
/// 权威服务端发出的终局通关通知前缀。
pub const FACTORY_VICTORY_PREFIX: &str = "factory_victory:";

/// 终局点火流程的阶段状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndgamePhase {
    /// 摆放 `particle_collector` 并收集 `stellar_particle`。
    CollectParticles,
    /// 使用 `dense_compressor` 压制 `dense_core_iron`。
    CompressCore,
    /// 使用 `star_fuel_synthesizer` 合成 10 份 `star_core_fuel`。
    SynthesizeFuel,
    /// 制备十二个扇区件。
    CraftSectors,
    /// 摆放 `warp_gate_core`。
    PlaceWarpGate,
    /// 接入五档电网（`cable_t5` + `transformer_t5`）。
    WireTierFivePower,
    /// 装入扇区件与 10 份星核燃料。
    LoadGate,
    /// 在五档电网下上环、试点火并充能。
    ChargeGate,
    /// 已触发 `factory_victory`。
    Victory,
}

/// 终局生产与点火计划，跟踪各阶段就绪情况、分段掩码、燃料与充能毫秒数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndgamePlan {
    /// 当前阶段。
    pub phase: EndgamePhase,
    /// 跃迁门核心摆放坐标（64 位）。
    pub gate_pos: BlockPos,
    /// 已采集星际微粒数。
    pub particles: u32,
    /// 已压制致密铁核数。
    pub dense_cores: u32,
    /// 已合成/备好的星核燃料数。
    pub fuel_ready: u32,
    /// 已装入跃迁门核心的扇区件数，与 [`WARP_SECTORS`] 同序。
    pub sectors_loaded: [u32; 3],
    /// 已装入跃迁门核心的燃料数。
    pub fuel_loaded: u32,
    /// 当前接入电网档位。
    pub grid_tier: u8,
    /// 已累计充能毫秒数（上限 [`WARP_CHARGE_MS`]）。
    pub charge_ms: u64,
    /// 触发通关时的时间戳（毫秒）。
    pub victory_at_ms: Option<u64>,
}

impl EndgamePlan {
    /// 创建以 `gate_pos` 为核心的终局计划。
    pub const fn new(gate_pos: BlockPos) -> Self {
        Self {
            phase: EndgamePhase::CollectParticles,
            gate_pos,
            particles: 0,
            dense_cores: 0,
            fuel_ready: 0,
            sectors_loaded: [0; 3],
            fuel_loaded: 0,
            grid_tier: 0,
            charge_ms: 0,
            victory_at_ms: None,
        }
    }

    /// 记录获得的星际微粒数；至少 1 份后进入致密核压缩阶段。
    pub fn record_particles(&mut self, count: u32) {
        self.particles = self.particles.saturating_add(count);
        if self.phase == EndgamePhase::CollectParticles && self.particles >= 1 {
            self.phase = EndgamePhase::CompressCore;
        }
    }

    /// 记录压制完成的致密铁核数；至少 1 份后进入星核燃料合成阶段。
    pub fn record_dense_core(&mut self, count: u32) {
        self.dense_cores = self.dense_cores.saturating_add(count);
        if self.phase == EndgamePhase::CompressCore && self.dense_cores >= 1 {
            self.phase = EndgamePhase::SynthesizeFuel;
        }
    }

    /// 记录合成完成的星核燃料数；达到 [`WARP_FUEL_REQUIRED`] 后进入扇区制备阶段。
    pub fn record_fuel(&mut self, count: u32) {
        self.fuel_ready = self.fuel_ready.saturating_add(count);
        if self.phase == EndgamePhase::SynthesizeFuel && self.fuel_ready >= WARP_FUEL_REQUIRED {
            self.phase = EndgamePhase::CraftSectors;
        }
    }

    /// 标记扇区件均已备齐。
    pub fn mark_sectors_ready(&mut self) {
        if self.phase == EndgamePhase::CraftSectors {
            self.phase = EndgamePhase::PlaceWarpGate;
        }
    }

    /// 标记跃迁门核心已摆放在 `gate_pos`。
    pub fn mark_gate_placed(&mut self, pos: BlockPos) {
        self.gate_pos = pos;
        if self.phase == EndgamePhase::PlaceWarpGate {
            self.phase = EndgamePhase::WireTierFivePower;
        }
    }

    /// 更新跃迁门接入的电网档位；达到五档后进入装料阶段。
    pub fn set_grid_tier(&mut self, tier: u8) {
        self.grid_tier = tier;
        if self.phase == EndgamePhase::WireTierFivePower && tier >= WARP_POWER_TIER {
            self.phase = EndgamePhase::LoadGate;
        }
    }

    /// 装入一件扇区件，十二件与 10 份燃料齐备时转入充能阶段。
    pub fn load_sector(&mut self, item: &str) -> bool {
        let key = crate::rigs::strip_ns(item);
        let Some(idx) = WARP_SECTORS.iter().position(|&s| s == key) else {
            return false;
        };
        self.sectors_loaded[idx] = (self.sectors_loaded[idx] + 1).min(SECTORS_EACH);
        self.maybe_start_charging();
        true
    }

    /// 装入星核燃料，全部四段与 10 份燃料齐备时转入充能阶段。
    pub fn load_fuel(&mut self, count: u32) {
        self.fuel_loaded = self.fuel_loaded.saturating_add(count);
        self.maybe_start_charging();
    }

    fn maybe_start_charging(&mut self) {
        if self.phase == EndgamePhase::LoadGate
            && self.sectors_loaded == [SECTORS_EACH; 3]
            && self.fuel_loaded >= WARP_FUEL_REQUIRED
        {
            self.phase = EndgamePhase::ChargeGate;
        }
    }

    /// 推进充能时间（毫秒）。仅在五档及以上电网且处于充能阶段时累加，满 [`WARP_CHARGE_MS`] 触发通关。
    pub fn advance_charge(&mut self, dt_ms: u64, now_ms: u64) -> bool {
        if self.phase != EndgamePhase::ChargeGate || self.grid_tier < WARP_POWER_TIER {
            return false;
        }
        self.charge_ms = self.charge_ms.saturating_add(dt_ms).min(WARP_CHARGE_MS);
        if self.charge_ms >= WARP_CHARGE_MS {
            self.phase = EndgamePhase::Victory;
            self.victory_at_ms = Some(now_ms);
            return true;
        }
        false
    }

    /// 规划终局关键设备及其建议摆放位置（相对于 `origin`，均为 64 位 [`Coord`]）。
    pub fn site_layout(origin: BlockPos) -> Vec<(&'static str, BlockPos)> {
        vec![
            (PARTICLE_COLLECTOR, origin.offset([-4, 0, 0])),
            (DENSE_COMPRESSOR, origin.offset([0, 0, 4])),
            (STAR_FUEL_SYNTHESIZER, origin.offset([4, 0, 0])),
            (WARP_GATE_CORE, origin),
        ]
    }

    /// 返回五档电网接入跃迁门所需的标准元件序列。
    pub fn power_line() -> Vec<&'static str> {
        crate::power::wire_line_for("warp_gate_core_t5")
    }

    /// 返回终局核心尚未装入的物品与数量清单。
    pub fn missing_gate_loads(&self) -> Vec<(&'static str, u32)> {
        let mut out = Vec::new();
        for (&sector, &n) in WARP_SECTORS.iter().zip(&self.sectors_loaded) {
            if n < SECTORS_EACH {
                out.push((sector, SECTORS_EACH - n));
            }
        }
        if self.fuel_loaded < WARP_FUEL_REQUIRED {
            out.push((STAR_CORE_FUEL, WARP_FUEL_REQUIRED - self.fuel_loaded));
        }
        out
    }

    /// 是否已完成跃迁门激活通关。
    pub const fn is_victory(&self) -> bool {
        matches!(self.phase, EndgamePhase::Victory)
    }
}

/// 解析权威服务端发来的 `factory_victory:<at_ms>:<medals_csv>` 系统通知。
pub fn parse_factory_victory_notice(text: &str) -> Option<(u64, Vec<String>)> {
    let rest = text.trim().strip_prefix(FACTORY_VICTORY_PREFIX)?;
    let (at_raw, medals_raw) = rest.split_once(':')?;
    let at_ms = at_raw.parse::<u64>().ok()?;
    let medals = medals_raw
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some((at_ms, medals))
}

fn victory_since(told: &[String], first: usize) -> Option<u64> {
    told.iter().skip(first).find_map(|text| {
        let (at, medals) = parse_factory_victory_notice(text)?;
        medals
            .iter()
            .any(|m| m == "base:medal_warp_gate")
            .then_some(at)
    })
}

impl Bot {
    /// 执行终局跃迁门搭建、五档供电、装料与充能点火流程（供命令行入口调用）。
    pub fn run_factory_ignition(&mut self) -> Result<EndgamePlan, Stuck> {
        self.ignite_warp_gate(0)
    }

    /// 摆放 `warp_gate_core`，补齐五档供电，装入扇区件与 10 份星核燃料，并等验收、试点火和充能走完。
    pub(crate) fn ignite_warp_gate(&mut self, depth: u32) -> Result<EndgamePlan, Stuck> {
        let gate_pos = match self.placed(WARP_GATE_CORE) {
            Some(pos) => pos,
            None => {
                self.obtain(WARP_GATE_CORE, 1, depth + 1)?;
                self.keep(WARP_GATE_CORE, 1);
                let placed = self.set_near(WARP_GATE_CORE);
                self.release(WARP_GATE_CORE, 1);
                placed?
            }
        };
        let mut plan = EndgamePlan::new(gate_pos);
        plan.phase = EndgamePhase::WireTierFivePower;
        if self.grid(gate_pos).0.is_empty() {
            self.wire_up("warp_gate_core_t5", gate_pos, depth)?;
        }
        plan.set_grid_tier(WARP_POWER_TIER);

        for (tool, offsets) in TOOLS {
            for offset in offsets {
                self.obtain(tool, 1, depth + 1)?;
                self.place_at(tool, gate_pos.offset(offset))?;
            }
        }
        for sector in WARP_SECTORS {
            self.obtain(sector, SECTORS_EACH, depth + 1)?;
            self.feed(gate_pos, sector, SECTORS_EACH)?;
            for _ in 0..SECTORS_EACH {
                plan.load_sector(sector);
            }
        }
        self.obtain(STAR_CORE_FUEL, WARP_FUEL_REQUIRED, depth + 1)?;
        let first = self.link.net.told.len();
        plan.load_fuel(self.feed(gate_pos, STAR_CORE_FUEL, WARP_FUEL_REQUIRED)?);
        // 全程六分钟多，比等一次回话久得多，分几轮等。
        for _ in 0..30 {
            if self.frames_until(|l| victory_since(&l.net.told, first).is_some()) {
                break;
            }
        }
        let at = victory_since(&self.link.net.told, first).ok_or("未收到跃迁门通关通知")?;
        plan.victory_at_ms = Some(at);
        plan.charge_ms = WARP_CHARGE_MS;
        plan.phase = EndgamePhase::Victory;
        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
