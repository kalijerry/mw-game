//! 合批画的生物和逐顶点拼成动态网格的生物，画面、影子、水里和镜子里的倒影、
//! 像素运动、监控画面都要一样。没有能离屏渲染的设备时自动跳过。
mod scene;

use glam::{DVec3, Vec3};
use mw_graphics::grid::Tracing;
use mw_graphics::peek::Peek;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_mesh::actor_meshes;
use mw_scene::voxel::creature::herd::{CreatureFrame, Herd};
use mw_scene::voxel::monitor::Monitor;
use scene::{crowd, land, tiles};
use std::path::Path;

const SIZE: [u32; 2] = [320, 200];
/// 轮廓上允许有几个像素对不上：顶点差百万分之几格，正好压在像素中心的边会落到另一侧。
const MOST_OFF: usize = 40;
/// 渲染原点不在零的地方。
const AFAR: i64 = 99_999_989_760;

/// 一边合批画，一边逐顶点拼。两边各一个渲染器，帧数始终相同，抖动和水波才对得上。
struct Side {
    r: Renderer,
    herd: Option<Herd>,
}

impl Side {
    /// 画第 `step` 帧，存到 `path`。
    fn draw(&mut self, x: i64, step: u32, path: &Path) {
        let r = &mut self.r;
        let draws = crowd(x, step);
        let eye = DVec3::new(x as f64 + 8., 4.5, -7.);
        r.follow(eye);
        let mirror = r.creature_mirror_reach(eye.to_array());
        let (v, device) = r.voxels().expect("区块");
        let revision = u64::from(step) + 1;
        if let Some(herd) = &mut self.herd {
            assert!(v.draws_creatures(), "内置的着色器都会合批画");
            let mut frame = CreatureFrame::default();
            let rest = herd.pose(&draws, mirror, &[eye.to_array()], revision, &mut frame);
            assert!(rest.is_empty(), "这几种都能合批");
            v.set_creatures(device, herd, &frame);
        } else {
            v.set_dynamic(device, &actor_meshes(&draws, revision));
        }
        let view = Frame {
            eye,
            forward: Vec3::new(0., -0.32, 1.).normalize(),
            up: Vec3::Y,
            seconds: 1. + step as f32 * 0.02,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 65.,
            far: 0.,
        };
        r.grid_writer();
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&view, &ctx, output, Some(path)).expect("绘制");
    }
}

fn read(path: &Path) -> Vec<u8> {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut pixels = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut pixels).expect("截图");
    pixels
}

fn renderer(x: i64, tier: Tier) -> Option<Renderer> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.enable_voxels(&tiles(), &ShaderPack::builtin_for(tier))
        .expect("着色器包");
    r.time_of_day = 0.4;
    r.set_quality(Quality {
        temporal: tier.lit(),
        ..Default::default()
    });
    r.follow(DVec3::new(x as f64, 0., 0.));
    let (v, device) = r.voxels().expect("区块");
    assert_eq!(v.tier(), tier);
    v.upload(device, &land(x));
    Some(r)
}

/// 两张图里相差超过 `slack` 级的像素数。
fn differing(a: &[u8], b: &[u8], slack: u8) -> usize {
    assert_eq!(a.len(), b.len());
    let pixels = a.chunks_exact(4).zip(b.chunks_exact(4));
    let far = |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > slack);
    pixels.filter(far).count()
}

fn check(x: i64, tier: Tier, looks: &[Option<Peek>]) {
    let Some(mut r) = renderer(x, tier) else {
        return;
    };
    assert!(tier != Tier::Top || r.creature_mirror_reach([x as f64, 0., 0.]).is_some());
    let screen = Monitor {
        cell: [x + 4, 4, -2],
        face: 0,
        tile: [0, 0, 1, 1],
        camera: [x + 8, 3, -3],
        look: 2,
        range: 40,
        live: true,
    };
    r.set_monitors(vec![screen]);
    r.set_monitors(vec![screen]);
    let mut other = renderer(x, tier).expect("第二个渲染器");
    other.set_monitors(vec![screen]);
    let mut sides = [
        Side { r, herd: None },
        Side {
            r: other,
            herd: Some(Herd::default()),
        },
    ];
    let names = ["old", "new"].map(|side| {
        let name = format!("mw-herd-{}-{tier:?}-{side}.png", std::process::id());
        std::env::temp_dir().join(name)
    });
    let mut step = 0;
    let mut both = |sides: &mut [Side; 2]| {
        for (side, path) in sides.iter_mut().zip(&names) {
            side.draw(x, step, path);
        }
        step += 1;
    };
    // 两边都已用上时域管线或都已退回普通放大，就可以比较。
    for _ in 0..600 {
        both(&mut sides);
        let failed = sides.iter().all(|s| s.r.render_size().1.is_some());
        if failed || sides.iter().all(|s| s.r.upscaling() == tier.lit()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    for &look in looks {
        sides.iter_mut().for_each(|s| s.r.set_peek(look));
        // 每帧都在走，换看法后多画几帧，运动和历史都用上。
        (0..6).for_each(|_| both(&mut sides));
        let [old, new] = names.each_ref().map(|p| read(p));
        let (any, many) = (differing(&old, &new, 0), differing(&old, &new, 12));
        println!("{tier:?} {look:?}：不同 {any}，差得多 {many}");
        assert!(many <= MOST_OFF, "{tier:?} {look:?} 有 {many} 个像素对不上");
    }
    for path in &names {
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn the_top_tier_looks_the_same() {
    let looks = [
        None,
        Some(Peek::Motion),
        Some(Peek::ShadowNear),
        Some(Peek::Normal),
        Some(Peek::Overdraw),
    ];
    check(0, Tier::Top, &looks);
}

#[test]
fn the_low_tier_looks_the_same_far_from_the_world_origin() {
    check(AFAR, Tier::Low, &[None, Some(Peek::Motion)]);
}

#[test]
fn the_baseline_tier_looks_the_same() {
    check(0, Tier::Baseline, &[None, Some(Peek::Overdraw)]);
}

#[test]
fn planar_reflections_without_tracing_look_the_same() {
    check(0, Tier::Medium, &[None]);
}

#[test]
fn only_traced_reflections_need_nearby_creature_meshes() {
    let Some(mut r) = renderer(0, Tier::High) else {
        return;
    };
    r.set_tracing(Some(Tracing::OFF));
    let (eye, draws) = ([8., 4.5, -7.], crowd(0, 0));
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    let mirror = r.creature_mirror_reach(eye);
    assert!(mirror.is_none());
    assert!(herd.pose(&draws, mirror, &[eye], 1, &mut frame).is_empty());
    assert!(frame.near.is_empty());
    assert_eq!(frame.instances.len(), draws.len());
    let plain = frame.clone();
    let mut near = None;
    let on = Some(Tracing::default());
    for tracing in [on, Some(Tracing::OFF), on, Some(Tracing::OFF)] {
        r.set_tracing(tracing);
        let mirror = r.creature_mirror_reach(eye);
        assert_eq!(mirror.is_some(), tracing == on);
        assert!(herd.pose(&draws, mirror, &[eye], 1, &mut frame).is_empty());
        assert_eq!(frame.instances, plain.instances);
        assert_eq!(frame.runs, plain.runs);
        if tracing == on {
            assert!(frame.near.iter().any(|m| !m.is_empty()));
            let first = near.get_or_insert_with(|| frame.near.clone());
            assert!(*first == frame.near, "重新开启时近处网格应恢复");
        } else {
            assert!(frame.near.is_empty());
        }
    }
}

#[test]
fn far_creatures_render_with_simple_lod_across_boundary() {
    let Some(mut r) = renderer(0, Tier::Low) else {
        return;
    };
    let eye = DVec3::new(8., 4.5, -7.);
    r.follow(eye);
    let mut herd = Herd::default();
    let mut full_herd = Herd::default();
    let mut frame = CreatureFrame::default();
    let mut full_frame = CreatureFrame::default();
    let path = std::env::temp_dir().join(format!("mw-herd-lod-{}.png", std::process::id()));
    let view = |step: u32| Frame {
        eye,
        forward: Vec3::new(0., -0.2, 1.).normalize(),
        up: Vec3::Y,
        seconds: 1. + step as f32 * 0.02,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.,
        far: 0.,
    };
    let shape_counts = |h: &Herd, runs: &[mw_scene::voxel::creature::herd::CreatureRun]| {
        runs.iter().fold((0usize, 0usize), |(v, i), run| {
            let s = &h.shapes()[run.shape as usize];
            (v + s.mesh.vertices.len(), i + s.mesh.indices.len())
        })
    };
    let mut rev_near = 0;
    for (step, (shift, z_move, peek)) in [
        (0.0_f64, 20.0_f64, None),
        (60.0, 56.0, None),
        (60.0, 20.0, None),
        (60.0, 56.0, Some(Peek::Motion)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut draws = crowd(0, step as u32);
        for d in &mut draws {
            d.actor.pos[2] += shift;
        }
        draws[0].actor.pos[2] = z_move;
        let mirror = r.creature_mirror_reach(eye.to_array());
        let (v, device) = r.voxels().expect("区块");
        let revision = step as u64 + 1;
        let rest = herd.pose(&draws, mirror, &[eye.to_array()], revision, &mut frame);
        assert!(rest.is_empty());
        if step == 0 {
            assert!(frame.runs.iter().all(|run| !herd.is_simple(run.shape)));
            rev_near = herd.revision();
            full_herd.pose(&draws, None, &[], 1, &mut full_frame);
        } else if step == 1 {
            assert!(
                herd.revision() > rev_near,
                "首次出现远距生物应懒加载简化造型"
            );
            assert!(frame.runs.iter().all(|run| herd.is_simple(run.shape)));
            let (sv, si) = shape_counts(&herd, &frame.runs);
            let (fv, fi) = shape_counts(&full_herd, &full_frame.runs);
            assert!(
                sv * 2 < fv && si * 2 < fi,
                "LOD ({sv},{si}) vs full ({fv},{fi})"
            );
        } else if step == 2 {
            let has_full = frame.runs.iter().any(|run| !herd.is_simple(run.shape));
            let has_simple = frame.runs.iter().any(|run| herd.is_simple(run.shape));
            assert!(has_full && has_simple, "近处与远处造型应共存");
        } else {
            assert!(frame.runs.iter().all(|run| herd.is_simple(run.shape)));
        }
        v.set_creatures(device, &herd, &frame);
        r.set_peek(peek);
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&view(step as u32), &ctx, output, Some(&path))
            .expect("LOD 绘制");
        assert!(path.exists());
    }
    let _ = std::fs::remove_file(&path);
}
