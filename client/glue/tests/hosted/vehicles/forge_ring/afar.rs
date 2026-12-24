//! 从加载范围外看熔星炉。
use super::super::clicks_ring::step;
use super::{tp, wait, AT};
use glam::Vec3;
use mw_net_glue::Stepper;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

/// 走出加载范围，环、斜环和静止的炉体都还画着，换成粗网格；雾满以后一起不画；走回来让给真方块。
pub fn whole(b: &mut Stepper) {
    const SIGHT: f32 = 1900.0;
    let home = b.game.player().body.pos.as_vec3();
    let away = |x: f32| Vec3::new(AT.x as f32 + x, AT.y as f32 + 1.0, AT.z as f32);
    tp(b, away(700.0));
    wait(b, "控制器卸载", |b| b.game.block(AT).is_none());
    let mut parts = std::collections::BTreeMap::new();
    let mut draw = |g: &mut VoxelGame, eye: Vec3| {
        let draws = g.space_draws(eye, SIGHT);
        for id in draws.gone {
            parts.remove(&id.0);
        }
        for f in draws.frames {
            let (hidden, meshes) = parts.entry(f.id.0).or_insert((false, Default::default()));
            *hidden = f.hidden;
            let meshes: &mut std::collections::BTreeMap<_, usize> = meshes;
            meshes.retain(|k, _| !f.removed.contains(k));
            let faces = |m: &mw_scene::voxel::ChunkMesh| m.opaque.indices.len() / 6;
            meshes.extend(
                f.meshes
                    .iter()
                    .map(|m| (m.key.map(|v| i32::try_from(v).unwrap()), faces(m))),
            );
        }
        let of = |p: &(bool, std::collections::BTreeMap<_, usize>)| (p.0, p.1.values().sum());
        parts.values().map(of).collect::<Vec<(bool, usize)>>()
    };
    let mut seen = Vec::new();
    until(b, "远处的一整座", |b| {
        seen = draw(&mut b.game, away(700.0));
        // 外环、两道斜环、静止的部分。
        seen.len() == 4 && seen.iter().all(|&(hidden, faces)| !hidden && faces > 50)
    });
    assert!(b.game.giant_reach(away(700.0)) > 700.0);
    let foggy = draw(&mut b.game, away(2200.0));
    assert!(foggy.iter().all(|&(hidden, _)| hidden), "{foggy:?}");
    tp(b, home);
    until(b, "走近后静止的部分让给真方块", |b| {
        let eye = b.game.player().body.pos.as_vec3();
        b.game.block(AT).is_some() && draw(&mut b.game, eye).iter().filter(|p| !p.0).count() == 3
    });
}

/// 远景网格在后台慢慢做出来，按真实时间等，每拍隔开走。
fn until(b: &mut Stepper, what: &str, mut done: impl FnMut(&mut Stepper) -> bool) {
    let end = Instant::now() + Duration::from_secs(300);
    while !done(b) {
        assert!(Instant::now() < end, "等不到：{what}");
        step(b, FrameInput::default());
    }
}
