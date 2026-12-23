//! 镜头在不在水里：水草站在水里的格子也算水，头顶的水面不能因此算低。
use super::misc_blast_kit::{cells, put};
use super::misc_flat::flat;
use glam::DVec3;

#[test]
fn plants_standing_in_water_are_under_water_too() {
    let mut w = flat(7);
    let b = &mut w.bench;
    // 悬空的石头池子，里面三格见方、三格深。底层内部在相对 y=7。
    for [x, y, z] in cells(-2..=2, -1..=2, -2..=2) {
        let wall = x.abs() == 2 || z.abs() == 2 || y == -1;
        let name = if wall { "base:stone" } else { "base:water" };
        put(b, [x, 7 + y, z], name);
    }
    let base = b.at(0, 7, 0);
    let eye = |y: f64| DVec3::new(base.x as f64 + 0.5, base.y as f64 + y, base.z as f64 + 0.5);
    let open = b.game.submerged_at(eye(0.5)).expect("在水里");
    assert!(
        open.surface > eye(2.5).y as f32 && open.surface < eye(3.).y as f32,
        "{open:?}"
    );
    assert!(b.game.submerged_at(eye(2.99)).is_none(), "露出水面");
    let cell = |b: &mw_net_glue::Stepper, y: i32| {
        let p = b.at(0, 7 + y, 0);
        [p.x, p.y, p.z]
    };
    assert_eq!(b.game.liquid_top(cell(b, 2)), Some(open.surface));
    assert_eq!(b.game.liquid_top(cell(b, 3)), None);
    // 从池底一直长到水面的水草。
    for y in 0..3 {
        put(b, [0, 7 + y, 0], "base:sea_grass");
    }
    for y in [0.5, 1.5, 2.5] {
        let there = b.game.submerged_at(eye(y)).expect("在水草里也是在水里");
        assert_eq!(there.surface, open.surface);
    }
    assert_eq!(b.game.liquid_top(cell(b, 2)), Some(open.surface));
    // 岩浆不透光，不归水下画面管。
    for y in 0..3 {
        put(b, [0, 7 + y, 0], "base:air");
        put(b, [0, 7 + y, 0], "base:lava");
    }
    assert!(b.game.submerged_at(eye(0.5)).is_none());
    assert!(b.game.head_in_lava(eye(0.5)), "头在熔岩里");
    assert!(!b.game.head_in_lava(eye(3.5)), "露出熔岩");
}
