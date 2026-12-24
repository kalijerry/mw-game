//! 从 `parts_tests` 拆出：`rotated_y_also_turns_arms`、`half_unit_panels_are_representable_and_mesh_at_exact_positions`、`a_dim_glow_does_not_make_the_model_self_lit` 等。

use super::*;

#[test]
fn rotated_y_also_turns_arms() {
    let arm = pb([10, 6, 6], [16, 10, 10], [1; 6]);
    let boxes = Face::ALL.map(|f| rotate_arm(&[arm], f).into_iter().collect::<Vec<_>>());
    let c = PartsShape::new(
        vec![pb([6, 6, 6], [10, 10, 10], [1; 6])],
        Some(Arms { group: 0, boxes }),
    )
    .unwrap();
    let turned = c.rotated_y(1);
    // 朝 +X 的臂转一圈 90° 后成为朝 +Z 的臂。
    let a = turned.arms().unwrap();
    assert_eq!(
        a.boxes[4][0].aabb,
        Aabb::new(h([6, 6, 10]), h([10, 10, 16]))
    );
    assert_eq!(
        a.boxes[0][0].aabb,
        Aabb::new(h([10, 6, 6]), h([16, 10, 10])),
        "原来朝 -Z 的臂转到 +X"
    );
}

#[test]
fn half_unit_panels_are_representable_and_mesh_at_exact_positions() {
    // 1/16 格的半个单位，即 1/32 格，是最小分辨率；0.5/16 厚的面板放在格子左侧。
    let panel = PartBox {
        aabb: Aabb::new([0, 0, 0], [1, 32, 32]),
        textures: [7; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    };
    let mut r = Registry::new();
    let id = r
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(PartsShape::new(vec![panel], None).unwrap())),
            ..BlockDef::solid("base:panel", 7)
        })
        .unwrap();
    let c = BlockPos::new(3, 3, 3);
    let m = FaceCullMesher.mesh(&world(&[(c, id)]), &r, ChunkPos::new(0, 0, 0));
    assert!(m
        .opaque
        .vertices
        .iter()
        .any(|v| v.pos[0] == 3.0 + 1.0 / 32.0));
    assert_eq!(UNITS, 32);
    assert_eq!(panel.aabb.to_f32().1, [1.0 / 32.0, 1.0, 1.0]);
}

/// 微光不让整个模型自发光：夜里它和周围一样暗；明亮的光源才算自发光。
#[test]
fn a_dim_glow_does_not_make_the_model_self_lit() {
    let mut r = Registry::new();
    let mut parts = |name: &str, emission: u8| {
        r.register(BlockDef {
            opaque: false,
            emission,
            shape: Shape::Parts(Arc::new(
                PartsShape::new(vec![pb([1, 0, 1], [15, 14, 15], [20; 6])], None).unwrap(),
            )),
            ..BlockDef::solid(name, 3)
        })
        .unwrap()
    };
    let (dim, lamp) = (parts("base:dim", 4), parts("base:lamp", 14));
    let c = BlockPos::new(5, 5, 5);
    let lit = |id| {
        let m = FaceCullMesher.mesh(&world(&[(c, id)]), &r, ChunkPos::new(0, 0, 0));
        assert!(!m.opaque.vertices.is_empty());
        m.opaque
            .vertices
            .iter()
            .all(|v| v.flags & FLAG_EMISSIVE != 0)
    };
    assert!(!lit(dim), "发光值 4 的模型按世界光照着色");
    assert!(lit(lamp), "发光值 14 的光源自发光");
}

#[test]
fn a_connector_is_outlined_as_a_core_box_plus_one_box_per_arm() {
    let (r, stone, link, post) = registry();
    let at = BlockPos::new(1, 1, 1);
    let w = world(&[
        (at, link),
        (BlockPos::new(2, 1, 1), link),
        (BlockPos::new(1, 2, 1), post),
    ]);
    let groups = outline_groups(&w, &r, at).unwrap();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0], vec![Aabb::new([12; 3], [20; 3])]);
    assert!(groups.iter().all(|g| g.len() == 1));
    // 没有连接臂的形状整个一组；整格不分组。
    assert_eq!(
        outline_groups(&w, &r, BlockPos::new(1, 2, 1))
            .unwrap()
            .len(),
        1
    );
    let w = world(&[(at, stone)]);
    assert_eq!(outline_groups(&w, &r, at), None);
}
