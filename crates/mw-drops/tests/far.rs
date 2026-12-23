//! 离原点很远的地方，下落、滑行、合并和拾取都和原点附近一样（Issue #2833）。

use mw_coord::Coord;
use mw_drops::{CellBox, Drops, Field, RADIUS};

/// `y = 0` 以下是地面，`x = wall` 起是一堵墙，都按格子算。
struct Land {
    wall: Coord,
}

impl Field for Land {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0 || c[0] >= self.wall
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 原点和两头的远处，都是整格。32 位时格子坐标到不了一千亿。
fn places() -> [i64; 3] {
    let far = if size_of::<Coord>() > 4 {
        99_900_000_000
    } else {
        2_000_000_000
    };
    [0, far, -far]
}

/// 在 `at` 处朝墙丢一件、旁边再放一件，跑四秒，返回剩下的堆（相对 `at` 的位置、速度、件数）。
fn throw_at_wall(at: i64) -> Vec<([f64; 3], [f32; 3], u32)> {
    let base = at as f64;
    let land = Land {
        wall: Coord::try_from(at + 4).unwrap(),
    };
    let mut d = Drops::new();
    d.spawn([base + 1.5, 1.5, 0.5 - base], [6.0, 1.0, 0.0], 1, 3, 0.0);
    d.spawn([base + 3.25, 0.5, 0.5 - base], [0.0; 3], 1, 2, 0.0);
    d.spawn([base + 1.5, 9.5, 5.5 - base], [0.0, -20.0, 0.25], 2, 1, 0.0);
    for _ in 0..480 {
        d.tick(1.0 / 120.0, &land, &|_| 64);
    }
    d.iter()
        .map(|p| ([p.pos[0] - base, p.pos[1], p.pos[2] + base], p.vel, p.count))
        .collect()
}

#[test]
fn a_far_throw_stops_at_the_wall_lands_and_merges_like_at_the_origin() {
    let home = throw_at_wall(0);
    // 丢出去的三件和墙边的两件合成一堆，另一件落在自己的位置上。
    assert_eq!(home.iter().map(|p| p.2).collect::<Vec<_>>(), [5, 1]);
    for at in places() {
        let there = throw_at_wall(at);
        assert_eq!(there.len(), home.len(), "{at}");
        for ((p, v, n), (hp, hv, hn)) in there.iter().zip(&home) {
            assert_eq!((v, n), (hv, hn), "{at}");
            for k in 0..3 {
                // 一千亿格处双精度的最小间隔约百分之一毫米，几百步累计仍在半毫米以内。
                assert!((p[k] - hp[k]).abs() < 5e-4, "{at}: {p:?} 对 {hp:?}");
            }
            assert!(p[0] + f64::from(RADIUS) <= 4.0 && p[1] >= f64::from(RADIUS) - 1e-3);
        }
    }
}

#[test]
fn a_far_drop_is_pulled_in_and_picked_up_only_from_nearby() {
    for at in places() {
        let base = at as f64;
        let mut d = Drops::new();
        d.spawn([base + 0.5, 0.5, base + 0.5], [0.0; 3], 7, 4, 0.0);
        let mut all = |_: u32, _: u32| 0;
        let far = [base + 2.75, 0.5, base + 0.5];
        assert!(d.collect(far, 0.05, &mut all).is_empty());
        assert_eq!(d.iter().next().unwrap().pos[0], base + 0.5, "够不着不吸");
        let near = [base + 1.75, 0.5, base + 0.5];
        let mut got = Vec::new();
        for _ in 0..10 {
            got.extend(d.collect(near, 0.05, &mut all));
        }
        assert_eq!(got, [(7, 4)], "{at}");
    }
}

#[test]
fn far_positions_survive_a_save_exactly() {
    for at in places() {
        let mut d = Drops::new();
        let pos = [at as f64 + 0.375, 64.125, 0.625 - at as f64];
        let id = d.spawn(pos, [0.25, 0.0, -1.5], 3, 9, 0.5).unwrap();
        let mut back = Drops::new();
        back.restore(&d.to_bytes()).unwrap();
        assert_eq!(back.get(id), d.get(id));
        assert_eq!(back.get(id).unwrap().pos, pos);
    }
}

/// 每一格都铺着 9/32 格高的薄台面，`rail` 那一列中间还立着 1/16 格厚的护栏。
struct Plates {
    rail: Coord,
}

impl Field for Plates {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] == 0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
    fn boxes(&self, c: [Coord; 3]) -> Option<Vec<CellBox>> {
        let mut out = Vec::new();
        if c[1] == 0 {
            out.push(CellBox::new([0.0, 0.25, 0.0], [1.0, 0.28125, 1.0]));
            if c[0] == self.rail {
                out.push(CellBox::new([0.46875, 0.0, 0.0], [0.53125, 1.0, 1.0]));
            }
        }
        Some(out)
    }
}

#[test]
fn thin_plates_and_rails_hold_drops_far_away_too() {
    for at in places() {
        let base = at as f64;
        let field = Plates {
            rail: Coord::try_from(at + 4).unwrap(),
        };
        let mut d = Drops::new();
        d.spawn([base + 2.5, 0.75, 0.5 - base], [12.0, -9.0, 0.0], 1, 1, 0.0);
        let mut nearest = f64::MAX;
        for _ in 0..240 {
            d.tick(1.0 / 120.0, &field, &|_| 64);
            let x = d.iter().next().unwrap().pos[0] - base;
            nearest = nearest.min(4.46875 - f64::from(RADIUS) - x);
        }
        let p = d.iter().next().unwrap();
        assert_eq!(p.pos[1], 0.28125 + f64::from(RADIUS), "{at}");
        // 一千亿格处双精度的间隔约 1.5e-5 格。
        assert!((0.0..1e-3).contains(&nearest), "{at}：离护栏 {nearest}");
    }
}
