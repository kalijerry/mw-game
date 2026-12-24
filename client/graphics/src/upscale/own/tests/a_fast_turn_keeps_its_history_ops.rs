//! 从 `tests` 拆出：`a_fast_turn_keeps_its_history`、`a_bright_lamp_neither_grows_nor_darkens_its_surroundings`、`every_modern_backend_is_supported` 等。

use super::*;

/// 快速转头时整幅画面的运动不完全一样，半精度的运动贴图带着台阶；这不算表面错开。
#[test]
fn a_fast_turn_keeps_its_history() {
    let Some(b) = Bench::new([1024; 2], [1024; 2]) else {
        return;
    };
    let mut own = own(&b, SIZE);
    own.resize(&b.screen.queue, [1024; 2], [1024; 2]);
    b.drift(|x| 0.05 + 0.01 * (x as f32 / 1024.).powi(2));
    // 每行一明一暗，逐帧对调：历史还在就会互相抵消，丢了就跟着闪。
    let mut last = [0.; 2];
    for frame in 0..24 {
        b.paint(|_, y| if (y + frame) % 2 == 0 { 0.7 } else { 0.3 });
        b.step(&mut own, [0.; 2], frame == 0);
        if frame >= 22 {
            let red = b.read();
            last[frame as usize - 22] = (100..900).map(|x| red[512 * 1024 + x]).sum::<f32>() / 800.;
        }
    }
    let flicker = (last[0] - last[1]).abs();
    assert!(flicker < 0.06, "闪动 {flicker}");
}

/// 线性亮度下移动时，灯不会越积越亮，灯旁的暗处也不会被减成黑边。
#[test]
fn a_bright_lamp_neither_grows_nor_darkens_its_surroundings() {
    let Some(b) = Bench::new(SIZE, SIZE).map(Bench::linear) else {
        return;
    };
    let s = &b.screen;
    let mut own = Own::new(&s.device, &s.queue, true).expect("自研超分");
    own.resize(&s.queue, SIZE, SIZE);
    b.shift(0.5);
    for frame in 0..30 {
        // 灯随画面每帧左移半个像素，每帧给出它压住各列的真实比例。
        let left = 80. - frame as f32 * 0.5;
        b.paint(|x, _| {
            let cover = (x as f32 + 1. - left).clamp(0., 1.) - (x as f32 - left - 6.).clamp(0., 1.);
            0.2 + 29.8 * cover
        });
        b.step(&mut own, [0.; 2], frame == 0);
    }
    let red = b.read();
    let row = &red[64 * 128..][..128];
    let most = row.iter().fold(0_f32, |a, v| a.max(*v));
    let least = row[8..120].iter().fold(9_f32, |a, v| a.min(*v));
    assert!((20. ..40.).contains(&most), "最亮 {most}");
    assert!(least > 0.12, "最暗 {least}");
}

#[test]
fn every_modern_backend_is_supported() {
    for backend in [Backend::Vulkan, Backend::Dx12, Backend::Metal] {
        assert_eq!(Own::missing(backend), None);
    }
    assert!(Own::missing(Backend::Gl).is_some());
}

/// 交给插帧的上一帧深度须是前一次录制写下的那张；丢掉历史的那一帧什么也不给。
#[test]
fn guides_pair_this_frame_with_the_one_before() {
    let Some(b) = Bench::new(SIZE, SIZE) else {
        return;
    };
    let mut own = own(&b, SIZE);
    assert!(own.guides().is_none());
    b.step(&mut own, [0.; 2], false);
    assert!(own.guides().is_none(), "第一帧没有上一帧");
    for _ in 0..3 {
        let written = own.images.past[own.turn].depth.clone();
        b.step(&mut own, [0.; 2], false);
        let g = own.guides().expect("连续的帧");
        assert!(*g.past != written, "本帧刚写的那张不能当上一帧");
        b.step(&mut own, [0.; 2], false);
        let g = own.guides().expect("连续的帧");
        assert_eq!(g.render, SIZE);
        assert!(*g.past == written, "该给前一次录制写下的那张");
    }
    b.step(&mut own, [0.; 2], true);
    assert!(own.guides().is_none(), "传送");
}
