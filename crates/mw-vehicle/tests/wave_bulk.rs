//! 深水整组排水与波面查询工作量上限。以实际调用次数验收，不按机器耗时判定。
use mw_motion::Pose;
use mw_physics::{medium::Waves, UniformMedium};
use mw_vehicle::{Cell, Cell3, Grid, Ground, Tune, World};

#[derive(Default)]
struct DeepWater(std::cell::Cell<usize>);

impl Ground for DeepWater {
    fn solid(&self, _: Cell3) -> bool {
        false
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn empty(&self, _: Cell3, _: Cell3) -> bool {
        true
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        self.0.set(self.0.get() + 1);
        Some(0.0)
    }
}

#[test]
fn submerged_blocks_skip_interior_water_queries_even_with_waves() {
    let mut g = Grid::new();
    let mut cells = Vec::new();
    for x in 0..64 {
        for y in 0..16 {
            for z in 0..16 {
                cells.push(([x, y, z], Some(Cell::block(1.0, 100.0))));
            }
        }
    }
    g.edit_many(&cells);
    let mut w = World::new(1.0 / 120.0, Tune::default());
    w.set_medium_field(Waves::new(0.8, 20.0).over(UniformMedium::overworld()));
    let id = w
        .add(
            g,
            &Pose {
                at: [-32.0, -32.0, -8.0],
                ..Pose::REST
            },
        )
        .unwrap();
    let water = DeepWater::default();
    w.step(&water);
    let h = w.hydro_status(id).unwrap();
    assert_eq!(h.displacement, 16384.0);
    assert_eq!(h.buoyancy_center, [0.0, -24.0, 0.0]);
    let calls = water.0.get();
    eprintln!("深水 16384 格、单步水面查询 {calls} 次");
    assert!(calls > 0 && calls < cells.len() / 8);
}
