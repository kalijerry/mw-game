//! 端到端化工测试中的分馏塔搭建夹具。

use crate::hall_kit::Hall;
use mw_world::{BlockPos, Coord};

/// 按三格塔壁、逐层西侧出口和底座口位搭建，电源由调用方布置。
pub fn build(hall: &mut Hall, tower: BlockPos, layers: Coord) {
    let controller = format!("tower_controller_t{layers}");
    let shell = format!("shell_t{layers}");
    let outlet = format!("port_fluid_out_t{layers}");
    hall.put(tower, &controller);
    hall.put(
        tower.offset([1, 0, 0]),
        &format!("port_fluid_in_t{layers}"),
    );
    hall.put(tower.offset([0, 0, 1]), &format!("port_energy_t{layers}"));
    if layers < 5 {
        hall.put(tower.offset([-1, 0, 0]), &outlet);
    }
    for y in 1..=layers {
        for x in -1..=1 {
            for z in -1..=1 {
                let part = match (x, z) {
                    (0, 0) => continue,
                    (-1, 0) => &outlet,
                    _ => &shell,
                };
                hall.put(tower.offset([x, y, z]), part);
            }
        }
    }
    hall.put(tower.offset([0, layers + 1, 0]), &shell);
}
