//! 匍匐和放平游泳：钻一格高的洞，放不下时保持低姿态。

use mw_player::testing::GridView;
use mw_player::{CellVec, MoveInput, Player, PlayerConfig, Posture};

const DT: f32 = 1.0 / 60.0;

/// 朝 -Z 走。
const AHEAD: MoveInput = MoveInput {
    forward: 1.0,
    right: 0.0,
    jump: false,
    sprint: false,
    sneak: false,
};

fn run(p: &mut Player, v: &GridView, input: MoveInput, seconds: f32) {
    for _ in 0..(seconds / DT) as u32 {
        p.body.step(v, &p.cfg, 0.0, &input, DT);
    }
}

/// 平地，z <= -2 处离地一格高有顶，只剩一格空。
fn tunnel() -> GridView {
    let mut v = GridView::flat();
    for x in -2..=2 {
        for z in -8..=-2 {
            v.block(x, 1, z);
        }
    }
    v
}

#[test]
fn crawling_fits_a_one_block_gap_that_stops_a_walker() {
    let v = tunnel();
    let mut p = Player::new([0.5, 0.0, 0.5], PlayerConfig::default());
    run(&mut p, &v, AHEAD, 3.0);
    assert!(p.body.pos.z > -1.0, "站着进不去：{}", p.body.pos.z);
    p.body.crawl = true;
    run(&mut p, &v, AHEAD, 3.0);
    assert_eq!(p.body.posture(), Posture::Prone);
    assert!(p.body.pos.z < -2.5, "匍匐应当钻进去：{}", p.body.pos.z);
}

#[test]
fn stays_prone_under_a_low_roof_and_stands_once_clear() {
    let v = tunnel();
    let mut p = Player::new([0.5, 0.0, 0.5], PlayerConfig::default());
    p.body.crawl = true;
    run(&mut p, &v, AHEAD, 3.0);
    p.body.crawl = false;
    run(&mut p, &v, MoveInput::default(), 0.2);
    assert_eq!(p.body.posture(), Posture::Prone, "头顶放不下不能起身");
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    run(&mut p, &v, jump, 0.2);
    assert_eq!((p.body.posture(), p.body.pos.y), (Posture::Prone, 0.0));
    let back = MoveInput {
        forward: -1.0,
        ..MoveInput::default()
    };
    run(&mut p, &v, back, 6.0);
    assert_eq!(p.body.posture(), Posture::Standing);
}

#[test]
fn jumping_on_open_ground_stands_up_first() {
    let v = GridView::flat();
    let mut p = Player::new([0.5, 0.0, 0.5], PlayerConfig::default());
    p.body.crawl = true;
    run(&mut p, &v, MoveInput::default(), 0.1);
    assert_eq!(p.body.posture(), Posture::Prone);
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    run(&mut p, &v, jump, 0.1);
    assert!(!p.body.crawl);
    assert_eq!(p.body.posture(), Posture::Standing);
}

#[test]
fn posture_table_matches_the_default_feel() {
    let c = PlayerConfig::default();
    for p in [Posture::Prone, Posture::Crouching, Posture::Standing] {
        assert_eq!((c.height_of(p), c.eye_of(p)), (p.height(), p.eye_height()));
    }
}

#[test]
fn sprint_swimming_lies_flat_and_rises_when_it_stops() {
    let mut v = GridView::flat();
    v.water_box(CellVec::new(-3, 0, -20), CellVec::new(3, 5, 3));
    let mut p = Player::new([0.5, 1.0, 0.5], PlayerConfig::default());
    let swim = MoveInput {
        sprint: true,
        ..AHEAD
    };
    run(&mut p, &v, swim, 0.5);
    assert_eq!(p.body.posture(), Posture::Prone);
    run(&mut p, &v, MoveInput::default(), 0.2);
    assert_eq!(p.body.posture(), Posture::Standing);
}

#[test]
fn sprint_swimming_crosses_a_flooded_one_block_tunnel() {
    let mut v = tunnel();
    v.water_box(CellVec::new(-3, 0, -40), CellVec::new(3, 3, 3));
    let mut p = Player::new([0.5, 0.0, 0.5], PlayerConfig::default());
    let swim = MoveInput {
        sprint: true,
        ..AHEAD
    };
    // 按位置检查洞内姿态，避免把具体泳速固定成验收条件。
    let mut inside = false;
    for _ in 0..(6.0 / DT) as u32 {
        p.body.step(&v, &p.cfg, 0.0, &swim, DT);
        if (-7.0..-2.0).contains(&p.body.pos.z) {
            inside = true;
            assert_eq!(p.body.posture(), Posture::Prone);
            assert!(
                p.body.pos.y >= 0.0 && p.body.pos.y + f64::from(Posture::Prone.height()) <= 1.0
            );
        }
        if p.body.pos.z < -9.0 {
            break;
        }
    }
    assert!(inside && p.body.pos.z < -9.0, "{:?}", p.body.pos);
    run(&mut p, &v, MoveInput::default(), 0.2);
    assert_eq!(p.body.posture(), Posture::Standing);
}
