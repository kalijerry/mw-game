//! 铁路列车的样子：机车和各节货车按车种摆几块方块，装了货的能看出来。

use mw_play::{Loco, TrainMark, Wagon};
use mw_scene::scene::Cube;

/// 车轮和底架、车窗、烟囱、车灯、货的颜色。
const UNDER: u32 = 0x2b2f36;
const GLASS: u32 = 0x8fd4ff;
const FUNNEL: u32 = 0x1d1f23;
const LAMP: u32 = 0xfff1b0;
const BOARD: u32 = 0x6b4a32;
const ORE: u32 = 0x57504a;
const BEAM: u32 = 0xb9bec6;

/// 一节车的坐标架：沿车长 `long`、离轨面高 `up`、横向 `side`。
struct Frame {
    at: [f64; 3],
    way: [f32; 2],
}

impl Frame {
    fn part(&self, pos: [f32; 3], size: [f32; 3], color: u32, glow: f32) -> Cube {
        let [along, up, side] = pos;
        let [dx, dz] = self.way;
        let off = [dx * along - dz * side, up, dz * along + dx * side];
        let (x, z) = (dx.abs(), dz.abs());
        Cube {
            center: [0, 1, 2].map(|i| self.at[i] + f64::from(off[i])),
            size: [
                size[0] * x + size[2] * z,
                size[1],
                size[0] * z + size[2] * x,
            ],
            color,
            glow,
        }
    }

    fn body(&self, long: f32, low: f32, tall: f32, wide: f32, color: u32) -> Cube {
        self.part([0., low + tall / 2., 0.], [long, tall, wide], color, 0.)
    }
}

/// 每节车先画车轮底架，再按车种画车身。
pub fn train_cubes(trains: &[TrainMark]) -> Vec<Cube> {
    let mut out = Vec::new();
    for train in trains {
        for car in 0..=train.cars.len() {
            let (at, way) = train.pose(car);
            let len = (way[0] * way[0] + way[1] * way[1]).sqrt().max(1e-6);
            let frame = Frame {
                at,
                way: [(way[0] / len) as f32, (way[1] / len) as f32],
            };
            out.push(frame.body(0.86, 0.14, 0.2, 0.9, UNDER));
            match car.checked_sub(1) {
                None => loco(&frame, train.loco, &mut out),
                Some(i) => {
                    let (wagon, loaded) = train.cars[i];
                    cargo(&frame, wagon, loaded, &mut out);
                }
            }
        }
    }
    out
}

fn loco(f: &Frame, kind: Loco, out: &mut Vec<Cube>) {
    match kind {
        // 长锅炉、后驾驶室、高烟囱。
        Loco::Steam => out.extend([
            f.part([0.14, 0.72, 0.], [0.66, 0.7, 0.7], 0x2f3338, 0.),
            f.part([-0.33, 0.93, 0.], [0.3, 1.14, 1.0], 0x7a2f28, 0.),
            f.part([0.34, 1.29, 0.], [0.18, 0.46, 0.18], FUNNEL, 0.),
            f.part([-0.33, 1.15, 0.], [0.32, 0.3, 0.86], GLASS, 0.),
        ]),
        // 一头高一头低的车身。
        Loco::Diesel => out.extend([
            f.body(0.96, 0.34, 0.5, 0.96, 0x2e6b4f),
            f.part([-0.18, 1.14, 0.], [0.5, 0.6, 0.96], 0x2e6b4f, 0.),
            f.part([0.02, 1.2, 0.], [0.12, 0.28, 0.9], GLASS, 0.),
            f.part([-0.2, 1.5, 0.], [0.24, 0.12, 0.24], FUNNEL, 0.),
        ]),
        // 方正的车身和车顶受电弓。
        Loco::Electric => out.extend([
            f.body(0.96, 0.34, 0.96, 0.98, 0x2458a8),
            f.part([0.42, 1.06, 0.], [0.16, 0.3, 1.0], GLASS, 0.),
            f.part([0., 1.45, 0.], [0.08, 0.3, 0.08], BEAM, 0.),
            f.part([0., 1.62, 0.], [0.12, 0.05, 0.9], BEAM, 0.),
        ]),
    }
    out.push(f.part([0.5, 0.55, 0.], [0.04, 0.16, 0.3], LAMP, 1.));
}

fn cargo(f: &Frame, wagon: Wagon, loaded: bool, out: &mut Vec<Cube>) {
    match wagon {
        // 三面见帮的敞车，装了货露出料堆。
        Wagon::Bulk => {
            for side in [-0.45, 0.45] {
                out.push(f.part([0., 0.58, side], [0.9, 0.48, 0.08], BOARD, 0.));
            }
            for end in [-0.43, 0.43] {
                out.push(f.part([end, 0.58, 0.], [0.08, 0.48, 0.82], BOARD, 0.));
            }
            if loaded {
                out.push(f.body(0.78, 0.34, 0.6, 0.78, ORE));
            }
        }
        // 罐体加顶上的注入口；装了液体注入口发亮。
        Wagon::Tank => out.extend([
            f.body(0.9, 0.36, 0.66, 0.66, 0x8d949c),
            f.body(0.86, 0.46, 0.46, 0.82, 0x8d949c),
            f.part(
                [0., 1.07, 0.],
                [0.22, 0.1, 0.22],
                if loaded { LAMP } else { UNDER },
                if loaded { 0.6 } else { 0. },
            ),
        ]),
        // 白色保温车厢。
        Wagon::Cold => out.extend([
            f.body(0.92, 0.34, 0.9, 0.92, 0xe9eef2),
            f.part([0., 0.82, 0.], [0.3, 0.12, 0.94], GLASS, 0.),
        ]),
        // 平车上的箱子，空车只剩四个角件。
        Wagon::Container => {
            if loaded {
                out.push(f.body(0.88, 0.34, 0.86, 0.88, 0xb8552f));
            } else {
                for end in [-0.4, 0.4] {
                    out.push(f.part([end, 0.39, 0.], [0.08, 0.1, 0.9], BEAM, 0.));
                }
            }
        }
        // 长大货物平车：立柱和捆着的钢梁。
        Wagon::Long => {
            for end in [-0.3, 0.3] {
                out.push(f.part([end, 0.55, 0.], [0.07, 0.42, 0.92], UNDER, 0.));
            }
            if loaded {
                for (up, side) in [(0.44, -0.22), (0.44, 0.22), (0.62, 0.)] {
                    out.push(f.part([0., up, side], [0.98, 0.16, 0.2], BEAM, 0.));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_wagon_looks_different_and_parts_turn_with_the_track() {
        let train = |loaded, trail: [[i64; 3]; 3]| TrainMark {
            loco: Loco::Steam,
            cars: vec![(Wagon::Bulk, loaded)],
            trail: trail.to_vec(),
            head: 2000,
            stop: 2000,
            speed: 0,
        };
        let east = [[0, 5, 0], [1, 5, 0], [2, 5, 0]];
        let south = [[0, 5, 0], [0, 5, 1], [0, 5, 2]];
        let empty = train_cubes(&[train(false, east)]);
        assert_eq!(train_cubes(&[train(true, east)]).len(), empty.len() + 1);
        let turned = train_cubes(&[train(false, south)]);
        assert_eq!(turned[0].size, [0.9, 0.2, 0.86]);
        assert_eq!(empty[0].size, [0.86, 0.2, 0.9]);
    }
}
