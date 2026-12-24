//! #2672 回归测试：熔星炉维修环受主世界重力作用，环顶起跳立即减速并平滑落回，
//! 环底（内侧倒挂）与环侧在磁力靴约束下仍可稳定站立行走。
use super::super::clicks_ring::{stay, step};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};

/// 脚下的附着空间和所在位置。
pub type On<K> = fn(&Stepper) -> Option<(K, glam::DVec3)>;

/// 台架一帧的秒数。
const DT: f64 = 0.05;

/// 在当前已站稳于熔星炉环顶（外侧 `z ≈ 50`）或内侧倒挂位置（`z ≈ 10.5`）时校验 #2672。
pub fn check_top_jump<K: PartialEq + std::fmt::Debug>(b: &mut Stepper, key: K, on: On<K>) {
    let g = f64::from(b.game.player().cfg.gravity);
    // 稳站于环顶外侧（面向主世界天空），按一次跳后松开所有按键。
    stay(b, 10);
    let (under, start) = on(b).expect("起跳前应站在熔星炉环上");
    assert_eq!(under, key);
    assert!(b.game.player().body.on_ground, "起跳前必须站稳");
    let (_, up) = b.game.space_view().expect("应有空间视图");
    assert!(up.y > 0.8, "起跳点应位于环顶外侧（法线朝上）：{up}");

    let jump_in = FrameInput {
        movement: MoveInput {
            jump: true,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    step(b, jump_in);
    let motion = |b: &Stepper| b.game.on_space_motion().map(|(_, m)| m);
    let mut prev_vy = f64::from(motion(b).expect("刚起跳仍在环上").vel.y);
    let mut max_h = motion(b).expect("刚起跳仍在环上").pos.y - start.y;
    let mut landed = false;
    let mut decel_samples = Vec::new();
    for frame in 1..=60 {
        step(b, FrameInput::default());
        let now = motion(b).expect("环顶起跳不应飘离 16 格脱离大环");
        assert_eq!(on(b).map(|(k, _)| k).as_ref(), Some(&key));
        let h = now.pos.y - start.y;
        max_h = max_h.max(h);
        assert!(h < 4.0, "第 {frame} 帧飘得过高：h={h}, max_h={max_h}");
        let vy = f64::from(now.vel.y);
        if frame <= 3 && !b.game.player().body.on_ground {
            decel_samples.push((prev_vy - vy) / DT);
        }
        prev_vy = vy;
        if frame > 2 && b.game.player().body.on_ground && h.abs() < 0.05 {
            landed = true;
            break;
        }
    }
    assert!(landed, "起跳后应在 3 秒内落回环顶，max_h={max_h}");
    assert!(
        (0.5..3.0).contains(&max_h),
        "环顶起跳最高点应接近主世界跳高（~1.27 格）且远低于 16 格：{max_h}"
    );
    let avg_decel: f64 = decel_samples.iter().sum::<f64>() / decel_samples.len() as f64;
    assert!(
        (avg_decel - g).abs() / g < 0.15,
        "环顶起跳后竖直减速度应接近主世界重力 {g}，实测 {avg_decel:.2} ({decel_samples:?})"
    );
}
