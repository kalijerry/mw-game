//! 燃料电池的运转：两个流体入口分别进氢和氧，能量口发电，流体出口排水。
//!
//! 气体比例和电解水一致：4 毫升氢加 1 毫升氧还原成 5 毫升水。化学能按电解的耗电折算（1000 毫升水
//! 耗 80 单位电，得 800 毫升氢，即每毫升氢 0.1 单位），乘电解质单元的效率才是电，所以电解再发回来
//! 一定有损耗：一代单元 50%，二代 65%。燃料只在电网缓冲有空位时消耗，气罐里的氢就是长时间储能。
//! 暂定数值（待平衡）：每个单元最多 90 单位/秒。

use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_gridstore::power_energy_storage_later::FuelCell;
use mw_structure::power_plants::PlantPart;

/// 一份反应气：氢、氧与生成的水（毫升）。
const LOT_H2: u32 = 4;
const LOT_O2: u32 = 1;
const LOT_WATER: u32 = 5;
/// 一份反应气的化学能（毫单位）。
const LOT_CHEMICAL_MU: u64 = 400;
/// 每个电解质单元的出力上限（单位/秒，暂定）。
const STACK_UNITS: u64 = 90;
/// 二代单元要求能量口至少是这一档。
const HIGH_STACK_TIER: u8 = 4;

/// 燃料电池的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FuelCellPlant {
    beat: Beat,
}

/// 现在装着的电堆：出力上限（单位/秒）与效率（千分比）。二代单元在能量口档位不够时不算。
fn stacks(ports: &Ports) -> (u64, u64) {
    let tier = ports
        .list()
        .filter_map(|(r, _)| match r {
            Role::Power(t) => Some(t),
            _ => None,
        })
        .min()
        .unwrap_or(0);
    // 蓝图保证外壳不低于三档；二代单元要四档，看能量口的档位。
    let shell = if tier >= HIGH_STACK_TIER { 4 } else { 3 };
    let ports_n = ports.list().filter(is_power).count() as u32;
    let mut cell = FuelCell::new(shell, ports_n);
    let mut n = 0u64;
    for part in [PlantPart::CellStack, PlantPart::CellStackHigh] {
        for _ in 0..ports.count(Role::Part(part)) {
            n += u64::from(cell.install_stack(part.block()).is_ok());
        }
    }
    let cap = cell.max_output_units().min(n * STACK_UNITS);
    (cap, cell.efficiency_permille())
}

fn is_power((role, _): &(Role, mw_world::BlockPos)) -> bool {
    matches!(role, Role::Power(_))
}

impl FuelCellPlant {
    /// 新电池。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let wait = u64::from_le_bytes(bytes.try_into().ok()?);
        Some(Self {
            beat: Beat::from_wait(wait)?,
        })
    }
}

impl Device for FuelCellPlant {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let ids = (
            r.ids.fluid("hydrogen"),
            r.ids.fluid("oxygen"),
            r.ids.fluid("water"),
        );
        let (Some(h2), Some(o2), Some(water)) = ids else {
            return Supply::Fuel(0);
        };
        let beats = self.beat.pass(r.dt_ms);
        let (cap, eff) = stacks(r.ports);
        let lot_mu = LOT_CHEMICAL_MU * eff / 1000;
        if lot_mu == 0 {
            return Supply::Fuel(0);
        }
        // 单位/秒乘毫秒就是毫单位。
        let per_beat = cap.min(r.cap) * BEAT_MS / lot_mu;
        let mut made = 0;
        for _ in 0..beats {
            let lots = per_beat
                .min((r.room_mu - made) / lot_mu)
                .min(u64::from(r.ports.fluid_in(Role::FluidIn, h2) / LOT_H2))
                .min(u64::from(r.ports.fluid_in(Role::FluidIn, o2) / LOT_O2))
                .min(u64::from(
                    r.ports.fluid_space(Role::FluidOut, water) / LOT_WATER,
                ));
            let Ok(n @ 1..) = u32::try_from(lots) else {
                break;
            };
            r.ports.drain_fluid(Role::FluidIn, h2, n * LOT_H2);
            r.ports.drain_fluid(Role::FluidIn, o2, n * LOT_O2);
            r.ports.fill_fluid(Role::FluidOut, water, n * LOT_WATER);
            made += u64::from(n) * lot_mu;
        }
        Supply::Fuel(made)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        let held = |key| {
            ids.fluid(key)
                .map_or(0, |f| ports.fluid_in(Role::FluidIn, f))
        };
        if held("hydrogen") < LOT_H2 || held("oxygen") < LOT_O2 {
            return Some(Stall::NoFuel);
        }
        let room = ids
            .fluid("water")
            .map_or(0, |f| ports.fluid_space(Role::FluidOut, f));
        (room < LOT_WATER).then_some(Stall::OutputBlocked)
    }

    fn save(&self) -> Vec<u8> {
        self.beat.wait_ms().to_le_bytes().to_vec()
    }
}
