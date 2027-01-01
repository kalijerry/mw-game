//! 绳索走真实玩家步进，测试移动附着点、地形、权威快照与解绳。

use glam::{DVec3, Vec3};
use mw_coord::Coord;
use mw_physics::{InertialState, FIXED_DT};
use mw_player::testing::GridView;
use mw_player::{
    Body, CellVec, FrameInput, Medium, MoveInput, Player, PlayerConfig, RopeAnchor, VoxelView,
};

const DT: f32 = FIXED_DT as f32;

#[test]
fn winding_stalls_at_the_ceiling_and_payout_cannot_push() {
    let mut view = GridView::flat();
    view.block(0, 10, 0);
    view.block(0, 6, 0);
    let cfg = PlayerConfig::default();
    let mut body = Body::new(DVec3::new(0.5, 2.5, 0.5), &cfg);
    let anchor = RopeAnchor::Cell(CellVec::new(0, 10, 0));
    assert!(!body.attach_rope(&view, anchor, 4.0, 0));
    assert!(body.attach_rope(&view, anchor, 8.0, 0));
    let wind = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    for _ in 0..240 {
        body.step(&view, &cfg, 0.0, &wind, DT);
        assert!(body.aabb(&cfg).max.y <= 6.0);
        assert!((10.5 - body.pos.y - body.rope().unwrap().length).abs() < 1e-9);
    }
    assert!(body.aabb(&cfg).max.y > 5.999);
    assert_eq!(body.vel.y, 0.0);
    let payout = MoveInput {
        sneak: true,
        ..MoveInput::default()
    };
    body.step(&view, &cfg, 0.0, &payout, DT);
    assert!(!body.rope().unwrap().taut);
    assert!((body.vel.y + cfg.gravity * DT).abs() < 1e-5);
}

#[test]
fn wall_does_not_break_a_stationary_rope_or_let_the_player_slide_past_its_limit() {
    let mut view = GridView::flat();
    view.block(2, 9, 0);
    view.block(1, 5, 0);
    let cfg = PlayerConfig::default();
    let mut body = Body::new(DVec3::new(0.6999, 5.5, 0.5), &cfg);
    let anchor = RopeAnchor::Cell(CellVec::new(2, 9, 0));
    let pivot = DVec3::new(2.5, 9.5, 0.5);
    let length = body.pos.distance(pivot);
    body.vel = Vec3::new(4.0, -1.8001, 0.0);
    assert!(body.attach_rope(&view, anchor, length, 0));
    for _ in 0..30 {
        body.step(&view, &cfg, 0.0, &MoveInput::default(), DT);
        assert!(body.aabb(&cfg).max.x <= 1.0);
        assert!(body.pos.distance(pivot) <= length + 1e-5);
        assert_eq!(body.rope().unwrap().length, length);
    }
}

#[test]
fn static_anchor_at_far_coordinates_survives_sync_and_removal() {
    let x: Coord = 91_000_000_000;
    let mut view = GridView::flat();
    view.block(x, 12, -x);
    let cfg = PlayerConfig::default();
    let mut body = Body::new(DVec3::new(x as f64 + 0.5, 7.5, -x as f64 + 0.5), &cfg);
    let cell = CellVec::new(x, 12, -x);
    assert!(body.attach_rope(&view, RopeAnchor::Cell(cell), 5.0, 70));
    let mut remote = Body::new(Vec3::ZERO, &cfg);
    let frame = body.rope_snapshot();
    assert!(remote.restore_rope(&frame));
    assert_eq!(remote.rope(), body.rope());
    let input = MoveInput {
        right: 1.0,
        ..MoveInput::default()
    };
    for _ in 0..30 {
        remote.step(&view, &cfg, 0.0, &input, DT);
        body.step(&view, &cfg, 0.0, &input, DT);
        assert_eq!(remote.rope_snapshot(), body.rope_snapshot());
    }
    assert!(remote.vel.x > 1.0);
    view.solids.remove(&cell);
    remote.step(&view, &cfg, 0.0, &MoveInput::default(), DT);
    assert!(remote.rope().is_none());
    assert!(remote.vel.x > 1.0);
}

struct Deck {
    present: bool,
}

impl VoxelView for Deck {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Air
    }

    fn rope_anchors(&self, key: u32, local: DVec3, tick: u64) -> Option<[InertialState; 2]> {
        if !self.present || key != 42 {
            return None;
        }
        Some([tick, tick + 1].map(|t| InertialState {
            pos: [local.x + 3.0 * t as f64 * FIXED_DT, local.y, local.z],
            vel: [3.0, 0.0, 0.0],
        }))
    }
}

fn riding(deck: &Deck) -> Player {
    let mut p = Player::new(DVec3::new(1.0, 4.0, 0.0), PlayerConfig::default());
    p.body.vel.x = 3.0;
    let anchor = RopeAnchor::Space {
        key: 42,
        local: DVec3::new(1.0, 9.0, 0.0),
    };
    assert!(p.body.attach_rope(deck, anchor, 5.0, 0));
    p
}

#[test]
fn player_update_samples_per_step_and_release_keeps_world_momentum() {
    let deck = Deck { present: true };
    let mut local = riding(&deck);
    let mut remote = riding(&deck);
    for _ in 0..30 {
        let frame = FrameInput::default();
        assert_eq!(local.update(&deck, &frame, 4.0 * DT).steps, 4);
        for _ in 0..4 {
            remote.update(&deck, &frame, DT);
        }
        assert_eq!(local.body.rope_snapshot(), remote.body.rope_snapshot());
    }
    assert!((local.body.pos.x - 4.0).abs() < 1e-10);
    assert_eq!(local.body.vel, Vec3::X * 3.0);

    let mut input = FrameInput::default();
    input.movement.forward = 1.0;
    for _ in 0..60 {
        local.update(&deck, &input, DT);
    }
    let saved = local.body.rope_snapshot();
    assert!(remote.body.restore_rope(&saved));
    for _ in 0..180 {
        local.update(&deck, &FrameInput::default(), DT);
        remote.update(&deck, &FrameInput::default(), DT);
        assert_eq!(local.body.rope_snapshot(), remote.body.rope_snapshot());
    }
    let vel = local.body.vel;
    assert!(vel.z.abs() > 0.1);
    local.body.release_rope();
    assert_eq!(local.body.vel, vel);
    remote.update(&Deck { present: false }, &FrameInput::default(), DT);
    assert!(remote.body.rope().is_none());
    assert!(remote.body.restore_rope(&local.body.rope_snapshot()));
    assert_eq!(remote.body.vel, vel);
    assert!(remote.body.rope().is_none());
}

#[test]
fn snapshot_clears_receiver_jump_delay_before_anchor_removal() {
    let mut view = GridView::flat();
    view.block(0, 7, 0);
    let cfg = PlayerConfig::default();
    let mut local = Body::new(DVec3::new(0.5, 0.0, 0.5), &cfg);
    local.on_ground = true;
    let mut remote = local.clone();
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    assert!(remote.step(&view, &cfg, 0.0, &jump, DT).jumped);
    let cell = CellVec::new(0, 7, 0);
    assert!(local.attach_rope(&view, RopeAnchor::Cell(cell), 8.0, 0));
    assert!(remote.restore_rope(&local.rope_snapshot()));
    view.solids.remove(&cell);
    assert!(local.step(&view, &cfg, 0.0, &jump, DT).jumped);
    assert!(remote.step(&view, &cfg, 0.0, &jump, DT).jumped);
    assert_eq!(local.rope_snapshot(), remote.rope_snapshot());
}

#[test]
fn corrupt_snapshot_is_atomic_and_teleport_detaches() {
    let deck = Deck { present: true };
    let mut p = riding(&deck);
    let saved = p.body.rope_snapshot();
    for i in 0..saved.len() {
        assert!(!p.body.restore_rope(&saved[..i]));
    }
    let mut invalid = saved.clone();
    invalid[1..9].copy_from_slice(&f64::NAN.to_le_bytes());
    assert!(!p.body.restore_rope(&invalid));
    invalid = saved.clone();
    invalid.push(0);
    assert!(!p.body.restore_rope(&invalid));
    let mut damaged = p.body.clone();
    damaged.vel.x = f32::MAX;
    assert!(!p.body.restore_rope(&damaged.rope_snapshot()));
    assert_eq!(saved, p.body.rope_snapshot());
    p.teleport(Vec3::ZERO);
    assert!(p.body.rope().is_none());
}
