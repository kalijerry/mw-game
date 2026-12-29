//! 方块实际外形碰撞测试：整格兼容、薄台面高速防穿模、薄护栏阻挡、栅栏超高与空盒穿透。

use mw_coord::Coord;
use mw_drops::{
    CellBox, DropEnv, Drops, Field, MaterialDef, MaterialId, MaterialPairOverride, FLAG_BOUNCED,
    RADIUS,
};
use mw_physics::FIXED_DT;

/// 位置按双精度比较。
const R: f64 = RADIUS as f64;

fn stack_64(_: u32) -> u32 {
    64
}

fn inelastic_overworld() -> DropEnv {
    let drop_id = MaterialId("base:drop".to_owned());
    let plain_id = MaterialId("base:plain".to_owned());
    let flat = MaterialDef {
        static_friction: 0.90,
        kinetic_friction: 0.75,
        restitution: 0.0,
    };
    DropEnv::overworld(20.0, 30.0)
        .with_drop_material(drop_id.clone(), flat)
        .with_overrides(vec![MaterialPairOverride {
            pair: (drop_id, plain_id),
            effective: flat,
            source_pack: "test".to_owned(),
        }])
}

/// 仅实现 `solid` 的整格场，用于核对默认 `boxes` 行为。
struct SolidOnly;

impl Field for SolidOnly {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0 || (c[0] == 3 && c[1] == 0 && c[2] == 0)
    }

    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 显式返回整格盒子的对照场。
struct ExplicitFullBox;

impl Field for ExplicitFullBox {
    fn solid(&self, c: [Coord; 3]) -> bool {
        SolidOnly.solid(c)
    }

    fn boxes(&self, c: [Coord; 3]) -> Option<Vec<CellBox>> {
        if self.solid(c) {
            Some(vec![CellBox::FULL])
        } else {
            Some(Vec::new())
        }
    }

    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 薄台面、薄护栏、栅栏（1.5 格高）与标记实心但实际镂空的格子。
struct CustomShapes {
    thin_plate: [Coord; 3],
    rail: [Coord; 3],
    fence: [Coord; 3],
    hollow: [Coord; 3],
}

impl Field for CustomShapes {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0 || c == self.thin_plate || c == self.rail || c == self.fence || c == self.hollow
    }

    fn boxes(&self, c: [Coord; 3]) -> Option<Vec<CellBox>> {
        if c == self.thin_plate {
            // 厚 1/32 格的薄台面：y ∈ [8/32, 9/32] = [0.25, 0.28125]。
            return Some(vec![CellBox::new([0.0, 0.25, 0.0], [1.0, 0.28125, 1.0])]);
        }
        if c == self.rail {
            // 厚 2/32 格的薄护栏：x ∈ [15/32, 17/32] = [0.46875, 0.53125]。
            return Some(vec![CellBox::new([0.46875, 0.0, 0.0], [0.53125, 1.0, 1.0])]);
        }
        if c == self.fence {
            // 高 1.5 格的栅栏：y ∈ [0.0, 1.5]。
            return Some(vec![CellBox::new([0.375, 0.0, 0.375], [0.625, 1.5, 0.625])]);
        }
        if c == self.hollow {
            // `solid` 为真但外形完全镂空（模拟整机内部的空格）。
            return Some(Vec::new());
        }
        None
    }

    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

fn shapes() -> CustomShapes {
    CustomShapes {
        thin_plate: [0, 0, 0],
        rail: [4, 0, 0],
        fence: [8, 0, 0],
        hollow: [12, 0, 0],
    }
}

#[test]
fn full_box_override_matches_default_solid_step_for_step() {
    let mut a = Drops::new();
    let mut b = Drops::new();
    let id_a = a
        .spawn([0.5, 3.0, 0.5], [4.0, 1.5, 0.0], 1, 1, 0.0)
        .unwrap();
    let id_b = b
        .spawn([0.5, 3.0, 0.5], [4.0, 1.5, 0.0], 1, 1, 0.0)
        .unwrap();
    let dt = FIXED_DT as f32;
    for step in 0..240 {
        a.tick(dt, &SolidOnly, &stack_64);
        b.tick(dt, &ExplicitFullBox, &stack_64);
        let da = a.get(id_a).unwrap();
        let db = b.get(id_b).unwrap();
        assert_eq!(da.pos, db.pos, "第 {step} 步位置应逐位一致");
        assert_eq!(da.vel, db.vel, "第 {step} 步速度应逐位一致");
    }
}

#[test]
fn high_speed_drop_does_not_tunnel_through_one_thirty_second_plate() {
    let field = shapes();
    let expected_y = 0.28125 + R;

    // 显式非弹性材质：精确停在薄板顶面且速度归零、后续稳定贴面。
    let mut flat = Drops::new();
    let fid = flat
        .spawn([0.5, 1.2, 0.5], [0.0, -30.0, 0.0], 1, 1, 0.0)
        .unwrap();
    let inelastic = inelastic_overworld();
    flat.tick_with_env(0.05, &inelastic, &field, &stack_64);
    let after = flat.get(fid).unwrap();
    assert_eq!(after.pos[1], expected_y, "应精确停在 9/32 格台面上");
    assert_eq!(after.vel[1], 0.0);
    for _ in 0..60 {
        flat.tick_with_env(FIXED_DT as f32, &inelastic, &field, &stack_64);
    }
    let settled = flat.get(fid).unwrap();
    assert_eq!(settled.pos[1], expected_y);
    assert_eq!(settled.vel[1], 0.0);

    // 默认弹性材质：高速撞击同样不穿模，并按配对恢复系数回弹且记录脉冲。
    let mut elastic = Drops::new();
    let eid = elastic
        .spawn([0.5, 1.2, 0.5], [0.0, -30.0, 0.0], 1, 1, 0.0)
        .unwrap();
    elastic.tick(0.05, &field, &stack_64);
    let bounced = elastic.get(eid).unwrap();
    assert_eq!(bounced.pos[1], expected_y, "弹性撞击不得穿透薄板");
    assert!(
        bounced.vel[1] > 0.0,
        "应弹性向上反弹，实际 {}",
        bounced.vel[1]
    );
    let state = elastic.motion_state(eid);
    assert_ne!(state.flags & FLAG_BOUNCED, 0);
    assert!(state.impact_speed >= 29.0);
}

#[test]
fn thin_guardrail_blocks_horizontal_motion_and_supports_vertical_contact() {
    let field = shapes();
    let expected_x = 4.46875 - R - 1e-4;
    // 非弹性材质：水平高速撞向 2/32 格薄护栏后停在护栏前。
    let mut horiz = Drops::new();
    let hid = horiz
        .spawn([4.1, 0.5, 0.5], [12.0, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    horiz.tick_with_env(0.05, &inelastic_overworld(), &field, &stack_64);
    let h = horiz.get(hid).unwrap();
    assert!(
        (h.pos[0] - expected_x).abs() < 1e-5,
        "应被护栏挡在 {expected_x}，实际 {}",
        h.pos[0]
    );
    assert_eq!(h.vel[0], 0.0);

    // 默认弹性材质：同样不穿护栏，并发生水平反弹。
    let mut elastic = Drops::new();
    let eid = elastic
        .spawn([4.1, 0.5, 0.5], [12.0, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    elastic.tick(0.05, &field, &stack_64);
    let eh = elastic.get(eid).unwrap();
    assert!((eh.pos[0] - expected_x).abs() < 1e-5);
    assert!(eh.vel[0] < 0.0, "撞护栏应反向回弹，实际 {}", eh.vel[0]);

    // 落在比掉落物直径（0.25）还窄的护栏顶面中央（x = 4.5，宽 0.0625），接触探测不得漏判。
    let mut vert = Drops::new();
    let vid = vert
        .spawn([4.5, 1.0 + R, 0.5], [0.0; 3], 1, 1, 0.0)
        .unwrap();
    for _ in 0..60 {
        vert.tick(FIXED_DT as f32, &field, &stack_64);
    }
    let v = vert.get(vid).unwrap();
    assert_eq!(v.pos[1], 1.0 + R);
    assert_eq!(v.vel[1], 0.0, "窄顶面接触必须抵消重力加速度");
}

#[test]
fn fence_blocks_above_its_cell_and_supports_at_one_and_a_half_blocks() {
    let field = shapes();
    let expected_x = 8.375 - R - 1e-4;
    // 非弹性材质：高度 1.25 处于栅栏上方空气格 y=1，仍应被 y=0 的 1.5 格高栅栏挡住停稳。
    let mut hit = Drops::new();
    let hid = hit
        .spawn([7.8, 1.25, 0.5], [10.0, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    hit.tick_with_env(0.1, &inelastic_overworld(), &field, &stack_64);
    let h = hit.get(hid).unwrap();
    assert!(
        (h.pos[0] - expected_x).abs() < 1e-5,
        "应被栅栏伸出的上半格挡在 {expected_x}，实际 {}",
        h.pos[0]
    );
    assert_eq!(h.vel[0], 0.0);

    // 默认弹性材质：撞栅栏上半格不穿透且反向回弹。
    let mut elastic = Drops::new();
    let eid = elastic
        .spawn([7.8, 1.25, 0.5], [10.0, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    elastic.tick(0.1, &field, &stack_64);
    let eh = elastic.get(eid).unwrap();
    assert!((eh.pos[0] - expected_x).abs() < 1e-5);
    assert!(eh.vel[0] < 0.0, "撞栅栏应反向回弹，实际 {}", eh.vel[0]);

    // 从高处落在栅栏顶面，应停在 y = 1.5 + R。
    let mut top = Drops::new();
    let tid = top.spawn([8.5, 2.5, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    for _ in 0..120 {
        top.tick(FIXED_DT as f32, &field, &stack_64);
    }
    let t = top.get(tid).unwrap();
    assert_eq!(t.pos[1], 1.5 + R);
    assert_eq!(t.vel[1], 0.0);
}

#[test]
fn hollow_cell_with_empty_boxes_lets_drop_roll_straight_through() {
    let field = shapes();
    let mut d = Drops::new();
    // hollow 格在 (12, 0, 0)，虽然 solid() 返回 true，但 boxes() 返回空列表。
    let id = d.spawn([11.5, R, 0.5], [6.0, 0.0, 0.0], 1, 1, 0.0).unwrap();
    for _ in 0..30 {
        d.tick(FIXED_DT as f32, &field, &stack_64);
    }
    let after = d.get(id).unwrap();
    assert!(
        after.pos[0] > 12.2,
        "掉落物应穿过镂空格，实际 x={}",
        after.pos[0]
    );
    assert_eq!(after.pos[1], R);
}
