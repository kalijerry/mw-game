//! 缆绳和爬升器：不是方块，按时刻另摆造型。缆从上往下放，车沿缆上下。

use crate::game::VoxelGame;
use glam::{DVec3, Quat};
use mw_factory_host::{TetherMark, SEGMENT_TALL};
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};

/// 一段缆的造型，和段同高。
const CABLE: &str = "tether_cable";
/// 爬升器车架，和挂在下面的货舱。
const CLIMBER: &str = "tether_climber_car";
const POD: &str = "tether_climber_pod";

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
    let mut stand = |n: u64, name: &str, height: f64| {
        let Some((rig, size)) = find(name) else {
            return;
        };
        let middle = DVec3::new(f64::from(size[0]) / 2., 0., f64::from(size[2]) / 2.);
        out.push(Stand {
            id: id.wrapping_add(n),
            rig,
            placed: Placed {
                at: (base + DVec3::Y * height - middle).to_array(),
                turns: 0,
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
        stand(8 + u64::from(n), CABLE, height);
    }
    if mark.climber {
        stand(0, CLIMBER, mark.height());
        if mark.loaded() {
            stand(1, POD, mark.height());
        }
    }
    out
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
