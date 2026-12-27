//! 各场景在大地图上的位置。偏移都是区块边长的整数倍。

use crate::{hosted, list::ZONES, Scene, Trial};

/// 大厅里一行最多几个传送台。
pub(super) const PADS_PER_ROW: i32 = 11;

/// 占地几百格的场景，按这个顺序在大厅南面排成网格。
const LARGE: &[&str] = &[
    "car_campus",
    "ship_campus",
    "port",
    "water",
    "solar",
    "silicon",
    "display",
    "robot_campus",
    "rocket",
    "air_campus",
    "package_campus",
    "alum_campus",
    "glass_campus",
    "copper_campus",
    "sky_towers",
];
/// 大场景网格：几列、列距、行距、第一行的 `z`。
const LARGE_GRID: (i32, i32, i32, i32) = (5, 640, 640, 800);
/// 小场景网格排在大厅北面很远处，行往北走。
const SMALL_GRID: (i32, i32, i32, i32) = (7, 320, -320, -800);
/// 坐标本来就错开、原地不动的场景。
const FIXED: &[&str] = &["nuclear"];

/// 大地图上的一区。
#[derive(Clone, Copy)]
pub(super) struct Station {
    pub(super) trial: &'static Trial,
    /// 第几类。
    pub(super) group: usize,
    /// 场景原点挪到哪（`x`、`z`）。
    pub(super) offset: [i32; 2],
}

fn cell((columns, dx, dz, first): (i32, i32, i32, i32), n: i32) -> [i32; 2] {
    [(n % columns - columns / 2) * dx, first + n / columns * dz]
}

/// 全部分区，按类别和菜单里原来的顺序。
pub(super) fn stations() -> impl Iterator<Item = Station> {
    let zones = ZONES
        .iter()
        .enumerate()
        .flat_map(|(g, group)| group.trials.iter().map(move |t| (g, t)));
    let mut small = 0;
    zones.map(move |(group, trial)| {
        let large = LARGE.iter().position(|&id| id == trial.id);
        let offset = if FIXED.contains(&trial.id) {
            [0, 0]
        } else if let Some(n) = large {
            cell(LARGE_GRID, n as i32)
        } else {
            small += 1;
            let [x, z] = cell(SMALL_GRID, small - 1);
            // 样板厂房的坐标是写死的（几座还互相重叠），挪的是它和那一格之间的差。
            let home = match trial.scene {
                Scene::Hall(id, _) => hosted::hall(id).ok().map(|s| s.origin),
                _ => None,
            };
            home.map_or([x, z], |o| [x - o.x as i32, z - o.z as i32])
        };
        Station {
            trial,
            group,
            offset,
        }
    })
}
