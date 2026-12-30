//! 齿轮传动的造型轴向、当前转角与停转相位。

use super::Spot;
use glam::{Quat, Vec3};
use mw_scene::voxel::rig::Look;

#[cfg(feature = "factory")]
use mw_world::BlockPos;

pub(super) fn mount(name: &str, variant: u8) -> Option<Quat> {
    if !matches!(
        name,
        "base:gear_shaft" | "base:gear_small" | "base:gear_large"
    ) {
        return None;
    }
    // 模型的零相位沿本地 +X。将 (X, Y, Z) 循环排列，
    // 使齿中心、平面正基底和正转轴与解算采用的右手系一致，格心仍在对角线上。
    let angle = std::f32::consts::TAU / 3.;
    let diagonal = Vec3::ONE.normalize();
    Some(match variant {
        0 => Quat::from_axis_angle(diagonal, -angle),
        1 => Quat::from_axis_angle(diagonal, angle),
        _ => Quat::IDENTITY,
    })
}

impl Spot {
    pub(super) fn pose(&mut self, sample: impl FnOnce() -> Option<(Look, f64)>) -> (Look, f32) {
        if self.kind.gear.is_none() {
            return (self.clock.look, self.clock.seconds());
        }
        let Some((look, phase)) = sample() else {
            return (Look::Idle, self.gear_phase.unwrap_or(0.));
        };
        if look == Look::Run || self.gear_phase.is_none() {
            self.gear_phase = Some(phase.rem_euclid(1.) as f32);
        }
        // 造型每秒一圈，秒数即圈数。未接动力及失去数据时也保留最后一帧。
        (look, self.gear_phase.unwrap_or(0.))
    }
}

#[cfg(feature = "factory")]
pub(super) fn frame(
    factory: Option<&mw_factory_host::FactoryState>,
    held_ms: Option<u64>,
) -> impl FnMut(BlockPos) -> Option<(Look, f64)> + '_ {
    let mut trains = std::collections::HashMap::new();
    move |pos| {
        let factory = factory?;
        let state = &factory.industry;
        let drive = &state.shop.factory;
        let turning = drive.cables.gear_turning(pos)?;
        let look = *trains.entry(turning.train).or_insert_with(|| {
            let Some((train, fault)) = drive.cables.gear_train_at(pos) else {
                return Look::Idle;
            };
            if fault.is_some() {
                return Look::Fault;
            }
            let grid = drive.plant.grid();
            // 带负载的多源串已在电网中按剩余容量同步出力。
            // 空载串没有这种接线，仍按动力源自身是否转动判断。
            let coupled = train.sources.len() > 1 && !train.loads.is_empty();
            let powered = train.sources.iter().any(|&[x, y, z]| {
                let source = BlockPos::new(x, y, z);
                if coupled {
                    drive
                        .power
                        .source_at(source)
                        .is_some_and(|id| grid.free_output(id) > 0)
                } else {
                    drive.power.is_turning(grid, source)
                }
            });
            if powered {
                Look::Run
            } else {
                Look::Idle
            }
        });
        let seconds = held_ms.unwrap_or_else(|| state.now_ms()) as f64 / 1000.;
        let phase = if look == Look::Run {
            turning.angle_turns(seconds)
        } else {
            turning.phase
        };
        Some((look, phase))
    }
}
