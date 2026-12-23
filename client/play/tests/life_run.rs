//! 睡觉经 `run_life` 的验收（含提示文字）。期望值由测试自己按规则推导，不取自被测实现的输出。
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod life_kit;
use life_kit::{aim_at, bag, click, sandbox, settle};
use mw_play::{Mode, Survival, TimeOfDay};
use mw_world::{BlockPos, BlockRegistry, Coord};

#[test]
fn sleeping_binds_the_bed_and_skips_the_night_only_when_it_is_night() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = bag();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let feet = g.player().body.pos;
    let bed = BlockPos::new(
        feet.x.floor() as Coord + 2,
        feet.y.floor() as Coord,
        feet.z.floor() as Coord,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    let bed_id = g.registry().lookup("base:bed").unwrap();
    g.set_block(bed.offset([0, -1, 0]), stone).unwrap();
    g.set_block(bed, bed_id).unwrap();
    g.set_time_of_day(TimeOfDay::Noon);
    aim_at(&mut g, bed);
    let noon = g.environment_view().phase_ms;
    let day = g.frame_with(&click(), 0.016, &mut s);
    assert_eq!(g.respawn_bed(), Some(bed), "白天也绑定重生点");
    assert_eq!(
        g.respawn_override(),
        Some(glam::DVec3::new(
            bed.x as f64 + 0.5,
            bed.y as f64 + 1.0,
            bed.z as f64 + 0.5
        )),
        "重生在床顶中心"
    );
    assert!(day.notices.iter().any(|n| n.contains("绑定床铺重生点")));
    assert!(
        g.environment_view().phase_ms.abs_diff(noon) < 100,
        "白天不跳夜"
    );

    g.set_time_of_day(TimeOfDay::Midnight);
    let sim = g.base_snapshot().now_ms;
    let night = g.frame_with(&click(), 0.016, &mut s);
    assert!(night.notices.iter().any(|n| n.contains("已入睡至黎明")));
    let view = g.environment_view();
    assert!(view.phase_ms < view.day_length_ms / 2, "跳到日出附近");
    assert_eq!(g.base_snapshot().now_ms, sim + 16, "睡觉不改权威时钟");
    for _ in 0..3 {
        g.frame_with(&Default::default(), 0.016, &mut s);
    }
    let later = g.environment_view();
    assert!(
        later.phase_ms < later.day_length_ms / 2,
        "跳夜写进权威环境，之后的帧推进不会退回午夜"
    );
}
