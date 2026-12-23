use glam::Vec3;
use mw_blastfx::{field::*, Field, Tuning};
fn main() {
    let tune = Tuning { gas: 120., burst: 0.055, cool: 1.15, fade_warm: 0.34, rise: 13., jet: 46., thin: 0.3, swirl: 5., drag: 0.55, wind: Vec3::new(0.7, 0., 0.25), cap: 420., sun: Vec3::Y };
    let mut f = Field::new(Vec3::ZERO, 0.25, tune);
    f.block(|p| p.y < 5);
    f.detonate(Vec3::new(12., 5.5, 12.), 1.);
    f.kick_dust(Vec3::new(12., 6.2, 12.), 6.9, 1.1, 22.);
    for i in 0..24 {
        f.step(1. / 30.);
        if i % 4 == 0 {
            let rows: Vec<String> = (0..NY).step_by(4).map(|y| {
                let m = (0..NZ).flat_map(|z| (0..NX).map(move |x| (x, z))).map(|(x, z)| { let m = f.mat[at(x, y, z)]; m[1] + m[2] }).fold(0f32, f32::max);
                let v = (0..NZ).flat_map(|z| (0..NX).map(move |x| (x, z))).map(|(x, z)| f.vel[at(x, y, z)][1].abs()).fold(0f32, f32::max);
                format!("{m:.1}/{v:.0}")
            }).collect();
            println!("{i}: {}", rows.join(" "));
        }
    }
}
