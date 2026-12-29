//! 自动内外转角楼梯与连体建筑组件（石墙、栅栏、栏杆、玻璃板、三轴铁链）集成测试。

use std::sync::Arc;

use mw_world::walk::{is_barrier, walk_boxes};
use mw_world::*;

struct Kit {
    reg: Registry,
    stone: BlockId,
    stairs: BlockId,
    fence: BlockId,
    gate: BlockId,
    gate_open: BlockId,
    wall: BlockId,
    bars: BlockId,
    pane: BlockId,
    chain: BlockId,
    lantern: BlockId,
    plant_wall: BlockId,
}

fn kit() -> Kit {
    let mut reg = Registry::new();
    let stone = reg
        .register(BlockDef {
            link_groups: (1 << FENCE_GROUP) | (1 << PANE_GROUP),
            ..BlockDef::solid("base:stone", 1)
        })
        .unwrap();
    let stairs = reg
        .register_stateful(BlockDef::solid("base:plank_stairs", 2), StateKind::Stairs)
        .unwrap();
    let fence = reg
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(fence_shape([3; 6]))),
            ..BlockDef::solid("base:fence_wood", 3)
        })
        .unwrap();
    let gate_shape = reg.intern_shape(vec![Aabb::new([0, 0, 12], [32, 32, 20])]);
    let gate = reg
        .register(BlockDef {
            opaque: false,
            link_groups: (1 << FENCE_GROUP) | (1 << WALL_GROUP),
            shape: gate_shape,
            ..BlockDef::solid("base:fence_gate_wood", 4)
        })
        .unwrap();
    let gate_open_shape = reg.intern_shape(vec![
        Aabb::new([0, 0, 12], [4, 32, 20]),
        Aabb::new([28, 0, 12], [32, 32, 20]),
    ]);
    let gate_open = reg
        .register(BlockDef {
            solid: false,
            opaque: false,
            link_groups: (1 << FENCE_GROUP) | (1 << WALL_GROUP),
            shape: gate_open_shape,
            ..BlockDef::solid("base:fence_gate_wood_open", 4)
        })
        .unwrap();
    let wall = reg
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(wall_shape([5; 6]))),
            ..BlockDef::solid("base:stone_wall", 5)
        })
        .unwrap();
    let bars = reg
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(bars_shape([6; 6]))),
            ..BlockDef::solid("base:iron_bars", 6)
        })
        .unwrap();
    let pane = reg
        .register(BlockDef {
            opaque: false,
            translucent: true,
            shape: Shape::Parts(Arc::new(pane_shape([7; 6]))),
            ..BlockDef::solid("base:glass_pane", 7)
        })
        .unwrap();
    let mut chain_def = BlockDef {
        opaque: false,
        ..BlockDef::solid("base:chain", 8)
    };
    chain_def.shape = reg.intern_shape(chain_boxes(0));
    let chain = reg.register_stateful(chain_def, StateKind::Axis).unwrap();
    for axis in 1..3u8 {
        let sh = reg.intern_shape(chain_boxes(axis));
        reg.set_shape(BlockId(chain.0 + u32::from(axis)), sh)
            .unwrap();
    }
    let lantern_shape = reg.intern_shape(vec![Aabb::new([8, 0, 8], [24, 26, 24])]);
    let lantern = reg
        .register(BlockDef {
            solid: false,
            opaque: false,
            shape: lantern_shape,
            ..BlockDef::solid("base:lantern", 9)
        })
        .unwrap();
    let plant_wall = reg
        .register(BlockDef::solid("base:plant_wall", 10))
        .unwrap();
    Kit {
        reg,
        stone,
        stairs,
        fence,
        gate,
        gate_open,
        wall,
        bars,
        pane,
        chain,
        lantern,
        plant_wall,
    }
}

fn world() -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            w.insert_chunk(ChunkPos::new(x, 0, z), Chunk::default());
        }
    }
    w
}

#[test]
fn stairs_auto_form_inner_and_outer_corners_with_matching_boxes() {
    let k = kit();
    let st = |dir: u32| BlockId(k.stairs.0 + dir);
    let c = BlockPos::new(5, 5, 5);

    // 内左转角：中心朝北，东侧继续朝北，南侧朝西。
    let mut w = world();
    w.set_block(c, st(0));
    w.set_block(c.offset([1, 0, 0]), st(0));
    w.set_block(c.offset([0, 0, 1]), st(3));
    assert_eq!(stair_shape(&w, &k.reg, c), StairShape::InnerLeft);
    let boxes = stair_boxes_at(&w, &k.reg, c);
    assert_eq!(boxes.len(), 3);
    assert_eq!(selection_boxes(&w, &k.reg, c), Some(boxes.clone()));
    assert_eq!(walk_boxes(&w, &k.reg, c), Some(boxes));

    // 外左转角：中心朝北，西侧继续朝北，北侧（高背方向）朝西。
    let mut w = world();
    w.set_block(c, st(0));
    w.set_block(c.offset([-1, 0, 0]), st(0));
    w.set_block(c.offset([0, 0, -1]), st(3));
    assert_eq!(stair_shape(&w, &k.reg, c), StairShape::OuterLeft);
    assert_eq!(stair_boxes_at(&w, &k.reg, c).len(), 2);

    // 口字型四角分别生成右内转角或外转角，网格法线朝外。
    let mut w = world();
    w.set_block(c, st(0));
    w.set_block(c.offset([0, 0, 1]), st(1));
    w.set_block(c.offset([-1, 0, 0]), st(0));
    assert_eq!(stair_shape(&w, &k.reg, c), StairShape::InnerRight);

    let mesh = FaceCullMesher
        .mesh(&w, &k.reg, ChunkPos::new(0, 0, 0))
        .opaque;
    for tri in mesh.indices.chunks(3) {
        let p: Vec<[f32; 3]> = tri.iter().map(|&i| mesh.vertices[i as usize].pos).collect();
        let f = Face::ALL[mesh.vertices[tri[0] as usize].face as usize].normal();
        let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        assert!(n[0] * f[0] as f32 + n[1] * f[1] as f32 + n[2] * f[2] as f32 > 0.0);
    }

    // 相邻直向楼梯会剔除重合底板侧面。
    let mut w1 = world();
    w1.set_block(c, st(0));
    let mut w2 = world();
    w2.set_block(c, st(0));
    w2.set_block(c.offset([1, 0, 0]), st(0));
    let q1 = FaceCullMesher
        .mesh(&w1, &k.reg, ChunkPos::new(0, 0, 0))
        .opaque
        .vertices
        .len()
        / 4;
    let q2 = FaceCullMesher
        .mesh(&w2, &k.reg, ChunkPos::new(0, 0, 0))
        .opaque
        .vertices
        .len()
        / 4;
    assert!(q2 < q1 * 2, "相邻楼梯应剔除接触面: {q2} vs {}", q1 * 2);
}

#[test]
fn stone_wall_toggles_post_for_straight_corner_t_and_top_load() {
    let k = kit();
    let c = BlockPos::new(5, 5, 5);

    // 纯东西平直无受力 -> 无立柱（高度 28）。
    let mut w = world();
    w.set_block(c, k.wall);
    w.set_block(c.offset([-1, 0, 0]), k.wall);
    w.set_block(c.offset([1, 0, 0]), k.wall);
    let m = connection_mask(&w, &k.reg, c);
    assert_eq!(m, 0b00_0011);
    assert!(!wall_has_post(&w, &k.reg, c, m));
    let core_max_y = parts_boxes(&w, &k.reg, c)[0].aabb.max[1];
    assert_eq!(core_max_y, 28);

    // 顶端放灯笼 -> 自动立柱（高度 32）。
    w.set_block(c.offset([0, 1, 0]), k.lantern);
    assert!(wall_has_post(&w, &k.reg, c, m));
    assert_eq!(parts_boxes(&w, &k.reg, c)[0].aabb.max[1], 32);

    // 转角 / T 字 -> 必须有立柱。
    w.set_block(c.offset([0, 1, 0]), AIR);
    w.set_block(c.offset([0, 0, 1]), k.wall);
    let t_mask = connection_mask(&w, &k.reg, c);
    assert_eq!(t_mask, 0b01_0011);
    assert!(wall_has_post(&w, &k.reg, c, t_mask));
}

#[test]
fn fence_bars_pane_and_chain_connect_and_match_barriers() {
    let k = kit();
    let c = BlockPos::new(5, 5, 5);
    let mut w = world();
    w.set_block(c, k.fence);
    w.set_block(c.offset([1, 0, 0]), k.stone);
    w.set_block(c.offset([-1, 0, 0]), k.gate);
    w.set_block(c.offset([0, 0, 1]), k.gate_open);
    assert_eq!(connection_mask(&w, &k.reg, c), 0b01_0011);

    // 栏杆与玻璃板水平 4 向互通，且连向实心整面块。
    let p = BlockPos::new(9, 5, 5);
    w.set_block(p, k.bars);
    w.set_block(p.offset([1, 0, 0]), k.pane);
    w.set_block(p.offset([-1, 0, 0]), k.stone);
    assert_eq!(connection_mask(&w, &k.reg, p), 0b00_0011);
    assert_eq!(connection_mask(&w, &k.reg, p.offset([1, 0, 0])), 0b00_0010);

    // 三轴铁链按轴向返回不同盒子。
    let y_box = k.reg.collision_boxes(k.chain)[0];
    let x_box = k.reg.collision_boxes(BlockId(k.chain.0 + 1))[0];
    let z_box = k.reg.collision_boxes(BlockId(k.chain.0 + 2))[0];
    assert_eq!((y_box.min[1], y_box.max[1]), (0, 32));
    assert_eq!((x_box.min[0], x_box.max[0]), (0, 32));
    assert_eq!((z_box.min[2], z_box.max[2]), (0, 32));

    // 屏障高度只抬高栅栏、关着栅栏门和矮石墙，绝不影响整格厂房墙 `plant_wall`。
    assert!(is_barrier("base:fence_wood"));
    assert!(is_barrier("base:fence_gate_wood"));
    assert!(!is_barrier("base:fence_gate_wood_open"));
    assert!(is_barrier("base:stone_wall"));
    assert!(!is_barrier("base:plant_wall"));
    let _ = k.plant_wall;
    assert!(walk_boxes(&w, &k.reg, c)
        .unwrap()
        .iter()
        .all(|b| b.max[1] == 48));
}

#[test]
fn connectors_ignore_low_bits_and_require_matching_link_groups() {
    let mut k = kit();
    let unit = k
        .reg
        .register(BlockDef {
            link_groups: 0x3ff,
            ..BlockDef::solid("base:test_unit", 11)
        })
        .unwrap();
    let c = BlockPos::new(5, 5, 5);
    for own in [k.fence, k.wall, k.bars, k.pane] {
        let mut w = world();
        w.set_block(c, own);
        w.set_block(c.offset([1, 0, 0]), unit);
        assert_eq!(connection_mask(&w, &k.reg, c), 0);
        w.set_block(c.offset([1, 0, 0]), k.stone);
        assert_eq!(connection_mask(&w, &k.reg, c), 0b00_0001);
    }
}
