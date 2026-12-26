//! 用真实的区块和邻格检查嵌灯，重做网格时灯板也应跟着换。
use mw_scene::voxel::lamps::{lamps_in, Lamp};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn ceiling(edit: impl FnOnce(&mut World, ChunkPos, &Registry)) -> Vec<Lamp> {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    for (name, emission, emission_color) in [
        ("base:lamp", 14, [255; 3]),
        ("base:dim", 9, [255; 3]),
        ("base:green", 14, [40, 255, 60]),
    ] {
        r.register(BlockDef {
            emission,
            emission_color,
            ..BlockDef::solid(name, 2)
        })
        .unwrap();
    }
    let mut w = World::new();
    let pos = ChunkPos::new(-1, 2, 0);
    let stone = r.lookup("base:stone").unwrap();
    w.insert_chunk(pos, Chunk::filled(stone));
    for x in 0..16 {
        for z in 1..15 {
            w.set_block(pos.origin().offset([x, 7, z]), AIR);
        }
        for z in 5..9 {
            w.set_block(
                pos.origin().offset([x, 8, z]),
                r.lookup("base:lamp").unwrap(),
            );
        }
    }
    edit(&mut w, pos, &r);
    lamps_in(&w, pos, &r)
}

#[test]
fn full_width_panel_keeps_its_center_normal_and_size() {
    let lights = ceiling(|_, _, _| {});
    assert_eq!(lights.len(), 1);
    let panel = lights[0];
    assert_eq!(panel.side, [0, -1, 0]);
    assert_eq!(panel.at, [8., 8.5 - 0.65, 7.]);
    assert_eq!(panel.panel, [16, 4]);
}

#[test]
fn holes_walls_and_different_emitters_never_join() {
    let lights = ceiling(|w, pos, r| {
        for z in 5..9 {
            w.set_block(
                pos.origin().offset([6, 8, z]),
                r.lookup("base:stone").unwrap(),
            );
        }
        for (x, name) in [(3, "base:green"), (4, "base:dim")] {
            w.set_block(pos.origin().offset([x, 8, 6]), r.lookup(name).unwrap());
        }
        w.set_block(pos.origin().offset([10, 8, 7]), AIR);
    });
    let mut covered = [[None; 16]; 16];
    for lamp in lights {
        assert_eq!(lamp.side, [0, -1, 0]);
        let [width, height] = lamp.panel.map(usize::from);
        let x = (lamp.at[0] - width as f32 * 0.5) as usize;
        let z = (lamp.at[2] - height as f32 * 0.5) as usize;
        for row in &mut covered[z..z + height] {
            for tile in &mut row[x..x + width] {
                assert!(tile.replace((lamp.color, lamp.level)).is_none());
            }
        }
    }
    for (z, row) in covered.iter().enumerate() {
        for (x, &actual) in row.iter().enumerate() {
            let expected = match (x, z) {
                (6, _) | (10, 7) => None,
                (3, 6) => Some(([40, 255, 60], 14)),
                (4, 6) => Some(([255; 3], 9)),
                (_, 5..=8) => Some(([255; 3], 14)),
                _ => None,
            };
            assert_eq!(actual, expected, "{x}, {z}");
        }
    }
}

#[test]
fn two_sides_and_parallel_planes_are_separate() {
    let lights = ceiling(|w, pos, r| {
        for x in 1..15 {
            for z in 5..9 {
                w.set_block(pos.origin().offset([x, 9, z]), AIR);
                w.set_block(
                    pos.origin().offset([x, 10, z]),
                    r.lookup("base:lamp").unwrap(),
                );
            }
        }
    });
    assert_eq!(lights.len(), 3);
    for (y, dir, width) in [(7.85, -1, 16), (9.15, 1, 14), (9.85, -1, 14)] {
        assert!(lights.iter().any(|l| l.side == [0, dir, 0]
            && (l.at[1] - y).abs() < 0.001
            && l.panel == [width, 4]));
    }
}

#[test]
fn wall_panels_use_the_two_tangent_axes() {
    for (normal, u, v) in [(0, 1, 2), (2, 0, 1)] {
        for direction in [-1i8, 1] {
            let lights = ceiling(|w, pos, r| {
                for col in 1..6 {
                    for row in 2..5 {
                        let mut at = [8; 3];
                        at[u] = col;
                        at[v] = row;
                        w.set_block(pos.origin().offset(at), r.lookup("base:lamp").unwrap());
                        at[normal] += i32::from(direction);
                        w.set_block(pos.origin().offset(at), AIR);
                    }
                }
            });
            let wall = lights
                .iter()
                .find(|lamp| lamp.side[normal] == direction)
                .unwrap();
            assert_eq!(wall.panel, [5, 3]);
            assert_eq!((wall.at[u], wall.at[v]), (3.5, 3.5));
            assert_eq!(wall.at[normal], 8.5 + f32::from(direction) * 0.65);
        }
    }
}

#[test]
fn a_hole_in_a_wall_or_ceiling_keeps_all_four_neighbours_facing_out() {
    // 分别在两面竖墙和水平板上挖孔。灯板只有三格高，孔的两侧也有背板。
    for (normal, u, v, depth) in [(0, 2, 1, 10), (1, 0, 2, 3), (2, 0, 1, 10)] {
        for direction in [-1i8, 1] {
            let point = |col, row, delta| {
                let mut at = [0; 3];
                at[normal] = depth + delta;
                at[u] = col;
                at[v] = row;
                at
            };
            let lights = ceiling(|w, pos, r| {
                let lamp = r.lookup("base:lamp").unwrap();
                let world = |at| pos.origin().offset(at);
                for col in 2..7 {
                    for row in 2..5 {
                        w.set_block(world(point(col, row, i32::from(direction))), AIR);
                        w.set_block(world(point(col, row, 0)), lamp);
                    }
                }
                w.set_block(world(point(4, 3, 0)), AIR);
            });
            let area: usize = lights
                .iter()
                .filter(|l| l.at[1] < 6. && l.side[normal] == direction)
                .map(|l| usize::from(l.panel[0]) * usize::from(l.panel[1]))
                .sum();
            assert_eq!(area, 14, "normal={normal}, direction={direction}");
        }
    }
}
