//! 缆绳和爬升器：不是方块，按时刻另摆造型。缆从上往下放，车沿缆上下。

use crate::game::VoxelGame;
use glam::{DVec3, Quat};
use mw_factory_host::{TetherMark, DOCK_SECTIONS, SEGMENT_TALL};
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};

/// 一段缆的造型，和段同高。
const CABLE: &str = "tether_cable";
/// 穿了导电芯的缆。
const CORE_CABLE: &str = "tether_cable_core";
/// 爬升器车架，和挂在下面的货舱。
const CLIMBER: &str = "tether_climber_car";
const POD: &str = "tether_climber_pod";
const STATION: &str = "tether_waystation";
/// 缆顶转运仓的一节舱段，接满后套上的环廊，和吊在车下的整环梁。
const SECTION: &str = "tether_dock_section";
const HUB: &str = "tether_dock_hub";
const GIRDER: &str = "tether_girder_load";
/// 舱段离缆心多远，格。
const BERTH: f64 = 5.;
/// 会车站上下这么多格以内，下行车让到旁边的侧线上。
const SIDING_REACH: f64 = 16.;
/// 侧线离缆多远，格。
const SIDING: f64 = 3.;

/// 一根缆要摆的全部造型。`find` 按名字给造型编号和它的格数。
fn stands(
    mark: &TetherMark,
    now_ms: u64,
    find: impl Fn(&str) -> Option<(u32, [u32; 3])>,
) -> Vec<Stand> {
    let seconds = (now_ms % super::WRAP_MS) as f32 / 1000.;
    let [x, y, z] = mark.base;
    let id = super::key(mw_world::BlockPos::new(x, y, z)) ^ 5;
    let base = DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5);
    let mut out = Vec::new();
    let mut stand = |n: u64, name: &str, height: f64, [aside, along]: [f64; 2]| {
        let Some((rig, size)) = find(name) else {
            return;
        };
        let middle = DVec3::new(f64::from(size[0]) / 2., 0., f64::from(size[2]) / 2.);
        out.push(Stand {
            id: id.wrapping_add(n),
            rig,
            placed: Placed {
                at: (base + DVec3::new(aside, height, along) - middle).to_array(),
                // 南北两侧的舱段横过来。
                turns: u8::from(along != 0.),
                tilt: Quat::IDENTITY,
                look: Look::Run,
                seconds,
                clock: seconds,
                light: [0, 255],
            },
        });
    };
    let [low, _] = mark.cable();
    for n in 0..mark.lowered {
        let height = low + f64::from(SEGMENT_TALL) * f64::from(n);
        let name = if mark.core { CORE_CABLE } else { CABLE };
        stand(8 + u64::from(n), name, height, [0., 0.]);
    }
    for (n, height) in mark.station_heights().enumerate() {
        // 缆还没放到这个高度时会车站挂不上。
        if height >= low {
            stand(1_000 + n as u64, STATION, height, [0., 0.]);
        }
    }
    let top = mark.cable()[1];
    let berths = [[BERTH, 0.], [0., BERTH], [-BERTH, 0.], [0., -BERTH]];
    for (n, at) in berths.into_iter().take(mark.dock.into()).enumerate() {
        stand(4_000 + n as u64, SECTION, top, at);
    }
    if mark.dock >= DOCK_SECTIONS {
        stand(4_100, HUB, top + 3., [0., 0.]);
    }
    // 在地面的几台叠在一处，只画一台。
    let mut parked = false;
    for (n, car) in mark
        .cars
        .iter()
        .take(usize::from(mark.climbers))
        .enumerate()
    {
        let gone = car.unwrap_or(0);
        let height = mark.height(gone);
        if car.is_none() && std::mem::replace(&mut parked, true) {
            continue;
        }
        let aside = if gone > mark.total_ms {
            siding(mark, height)
        } else {
            0.
        };
        stand(2_000 + n as u64, CLIMBER, height, [aside, 0.]);
        if mark.loaded(n, gone) {
            let has = |bits: u8| bits >> n & 1 == 1;
            let load = if has(mark.girders) && gone >= mark.total_ms {
                GIRDER
            } else if has(mark.sections) && gone < mark.total_ms {
                SECTION
            } else {
                POD
            };
            stand(3_000 + n as u64, load, height, [aside, 0.]);
        }
    }
    out
}

/// 下行车在高度 `height` 处离缆多远。
fn siding(mark: &TetherMark, height: f64) -> f64 {
    let near = mark
        .station_heights()
        .map(|at| (at - height).abs())
        .fold(SIDING_REACH, f64::min);
    SIDING * (1. - near / SIDING_REACH)
}

impl VoxelGame {
    /// 附近的缆绳和爬升器，画面用。
    pub(super) fn tether_stands(&self, now_ms: u64) -> Vec<Stand> {
        let marks = self.tethers();
        let book = &self.models.rigs;
        let find = |name: &str| book.find(name).map(|(at, rig)| (at, rig.size));
        marks.iter().flat_map(|m| stands(m, now_ms, find)).collect()
    }
}
