//! 连着改渲染比例时，旧贴图要先还掉再建新的，显存不能成倍往上涨。
//! 需要能离屏渲染、能报告显存的设备，没有时自动跳过。
mod pond;

use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_graphics::{Quality, Renderer, UpscaleMethod};

const SIZE: [u32; 2] = [1920, 1080];

fn at(percent: u32) -> Quality {
    Quality {
        scale: percent as f32 / 100.,
        temporal: true,
        method: UpscaleMethod::Own,
        ..Default::default()
    }
}

/// 最高档，画面里有水和玻璃，时域超分已经在用。
fn ready() -> Option<Renderer> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.gpu_memory()?;
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.keep_offscreen_target();
    pond::upload(&mut r);
    r.set_quality(at(65));
    for _ in 0..3 {
        pond::draw(&mut r);
    }
    assert_eq!(r.upscale_method(), Some(UpscaleMethod::Own));
    r.wait_idle().expect("等显卡");
    Some(r)
}

/// 用掉的和向驱动要来的，MB。
fn memory(r: &Renderer) -> [u64; 2] {
    let m = r.gpu_memory().expect("显存报告");
    [m.used, m.reserved].map(|v| v >> 20)
}

#[test]
fn dragging_the_scale_never_holds_two_sets_of_images() {
    let Some(mut r) = ready() else { return };
    let before = memory(&r);
    let mut peak = before;
    // 和玩家拖滑块一样，每帧换一档，中间不等显卡。
    for percent in (65..=100).step_by(5) {
        r.set_quality(at(percent));
        pond::draw(&mut r);
        let now = memory(&r);
        println!("{percent}%：{now:?}");
        peak = [0, 1].map(|k| peak[k].max(now[k]));
    }
    pond::draw(&mut r);
    r.wait_idle().expect("等显卡");
    let native = memory(&r);
    println!("开始 {before:?}，最多 {peak:?}，停下 {native:?}");
    assert!(
        peak[0] <= native[0] + 40,
        "途中用掉 {} MB，停下后只要 {} MB",
        peak[0],
        native[0]
    );
    assert!(
        peak[1] <= native[0] + 128,
        "向驱动要了 {} MB，实际只用 {} MB",
        peak[1],
        native[0]
    );
    for _ in 0..3 {
        r.set_quality(at(65));
        pond::draw(&mut r);
        r.set_quality(at(100));
        pond::draw(&mut r);
    }
    r.set_quality(at(65));
    pond::draw(&mut r);
    r.wait_idle().expect("等显卡");
    let back = memory(&r);
    println!("调回去 {back:?}");
    assert!(
        back[0] <= before[0] + 8,
        "调回去后多占着：{back:?}，原来 {before:?}"
    );
    assert!(
        back[1] <= before[1] + 128,
        "多要来的没还：{back:?}，原来 {before:?}"
    );
}
