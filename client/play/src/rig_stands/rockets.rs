//! 发射场上的火箭、转运车和火光：不是方块，按时刻另摆造型。位置和高度由 `RocketMark` 算好。

use crate::game::VoxelGame;
use glam::{DVec3, Quat, Vec3};
use mw_factory_host::{RocketAct, RocketMark, ROCKET_BASE};
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};

/// 各型号的造型，先后同型号序号。
const ROCKETS: [&str; 3] = ["rocket_sounding", "rocket_carrier", "rocket_reusable"];
/// 勘测火箭的序号；排在它后面的都是采矿火箭。
const SURVEY: u8 = 3;

/// 勘测火箭和探空火箭一个样，采矿火箭用运载火箭的造型。
fn look(kind: u8) -> &'static str {
    match kind {
        SURVEY => ROCKETS[0],
        k if k > SURVEY => ROCKETS[1],
        k => ROCKETS[usize::from(k)],
    }
}
/// 落回来的助推级：腿伸开、熏黑了。
const BOOSTER: &str = "rocket_booster_down";
const CRAWLER: &str = "rocket_crawler";
/// 尾焰，顶端接在火箭底下。
const FLAME: &str = "rocket_flame";
/// 尾焰看得清的长度，烟柱接在它下面。
const FLAME_TALL: f32 = 9.;
/// 贴地滚开的蒸汽，和加注时挂在箭身上的冷雾。
const CLOUD: &str = "rocket_cloud";
const VAPOUR: &str = "rocket_vapour";
/// 火箭身后的一截烟柱，多高，和最多叠几截。
const TRAIL: &str = "rocket_trail";
const TRAIL_TALL: f32 = 7.;
const TRAILS: u16 = 24;
/// 离台多高以内还会吹起地上的蒸汽，格。
const DUST: f64 = 60.;

/// 一枚火箭或一辆转运车要摆的全部造型。`find` 按名字给造型编号和它的格数。
fn stands(
    mark: &RocketMark,
    now_ms: u64,
    find: impl Fn(&str) -> Option<(u32, [u32; 3])>,
) -> Vec<Stand> {
    let seconds = (now_ms % super::WRAP_MS) as f32 / 1000.;
    let [x, y, z] = mark.pad;
    let id = super::key(mw_world::BlockPos::new(x, y, z)) ^ 3;
    let place = DVec3::from(mark.place());
    let mut out = Vec::new();
    // `at` 是造型底面中心；`n` 让同一座台上的几样东西各有编号。
    let mut stand = |n: u64, name: &str, at: DVec3, tilt: Quat| {
        let Some((rig, size)) = find(name) else {
            return;
        };
        let middle = Vec3::new(size[0] as f32 / 2., 0., size[2] as f32 / 2.);
        out.push(Stand {
            id: id.wrapping_add(n),
            rig,
            placed: Placed {
                at: (at - (tilt * middle).as_dvec3()).to_array(),
                turns: 0,
                tilt,
                look: Look::Run,
                seconds,
                clock: seconds,
                light: [0, 255],
            },
        });
        if name == FLAME {
            if let Some(last) = out.last_mut() {
                last.placed.at[1] -= f64::from(size[1]);
            }
        }
    };
    let level = Quat::IDENTITY;
    let rocket = Some(look(mark.kind));
    let ground = DVec3::new(place.x, y as f64, place.z);
    let height = place.y - y as f64 - ROCKET_BASE;
    match mark.act {
        RocketAct::Haul | RocketAct::Home => {
            let [x, z] = mark.heading();
            let tilt = Quat::from_rotation_y((-z).atan2(x) as f32);
            stand(1, CRAWLER, place, tilt);
            if let (RocketAct::Haul, Some(name)) = (mark.act, rocket) {
                stand(0, name, place + DVec3::Y * ROCKET_BASE, level);
            }
        }
        RocketAct::Stand | RocketAct::Count => {
            if let Some(name) = rocket {
                stand(0, name, place, level);
                stand(2, VAPOUR, place, level);
            }
        }
        RocketAct::Climb => {
            if let Some(name) = rocket {
                stand(0, name, place, level);
                stand(3, FLAME, place, level);
            }
            if height < DUST {
                stand(4, CLOUD, ground, level);
            }
            // 烟柱从尾焰下头一截截往下叠，叠到台面为止。
            for n in 1..=TRAILS {
                let at = place - DVec3::Y * f64::from(FLAME_TALL + TRAIL_TALL * f32::from(n));
                if at.y < ground.y {
                    break;
                }
                stand(8 + u64::from(n), TRAIL, at, level);
            }
        }
        RocketAct::Land => {
            stand(5, BOOSTER, place, level);
            // 落地前十来秒才点火。
            if (0.05..DUST * 2.).contains(&height) {
                stand(6, FLAME, place, level);
            }
            if (0.05..DUST / 2.).contains(&height) {
                stand(7, CLOUD, ground, level);
            }
        }
    }
    out
}

impl VoxelGame {
    /// 附近发射场上的东西，画面用。
    pub(super) fn rocket_stands(&self, now_ms: u64) -> Vec<Stand> {
        let marks = self.rockets();
        let book = &self.models.rigs;
        let find = |name: &str| book.find(name).map(|(at, rig)| (at, rig.size));
        marks.iter().flat_map(|m| stands(m, now_ms, find)).collect()
    }
}
