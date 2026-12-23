//! 只量推演：单机 `cargo run --release --example time`。
use mw_blastfx::{Field, Tuning};
use glam::Vec3;
fn main() {
    let tune = Tuning { gas: 120., burst: 0.055, cool: 1.15, fade_warm: 0.34, rise: 13., jet: 46., thin: 0.2, swirl: 5., drag: 0.55, wind: Vec3::new(0.7, 0., 0.25), cap: 420., sun: Vec3::new(0.4, 0.8, 0.3).normalize() };
    for many in [1u32, 1000, 50_000] {
        let mut f = Field::new(Vec3::ZERO, 1., tune);
        f.block(|p| p.y < 14);
        if many == 1 { f = Field::new(Vec3::ZERO, 0.25, tune); f.block(|p| p.y < 4); }
        let mid = Vec3::new(48., 15., 48.) * f.cell;
        let (mut sum, mut top, mut pack, mut parts) = (0f32, 0f32, 0f32, 0);
        for i in 0..150 {
            let t = std::time::Instant::now();
            if many == 1 && i == 2 { f.detonate(mid, 1.); }
            if many > 1 && i < 60 {
                for k in 0..many / 60 / 20 + 1 {
                    let a = k as f32 * 2.4;
                    f.detonate(mid + Vec3::new(a.cos(), 0.2, a.sin()) * (k as f32).sqrt() * 2., 20.);
                }
            }
            parts += f.step(1. / 30.);
            let ms = t.elapsed().as_secs_f32() * 1e3;
            let t = std::time::Instant::now();
            std::hint::black_box(f.show_bytes());
            pack += t.elapsed().as_secs_f32() * 1e3;
            sum += ms; top = top.max(ms);
        }
        println!("{many} 个：推演平均 {:.1} ms，最长 {:.1} ms，小步 {parts}；光和打包 {:.1} ms", sum / 150., top, pack / 150.);
    }
}
