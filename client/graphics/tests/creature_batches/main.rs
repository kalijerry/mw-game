//! 合批画的生物和逐顶点拼成动态网格的生物，画面、影子、水里和镜子里的倒影、
//! 像素运动、监控画面都要一样。没有能离屏渲染的设备时自动跳过。
mod scene;

use glam::{DVec3, Vec3};
use mw_graphics::peek::Peek;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_mesh::actor_meshes;
use mw_scene::voxel::creature::herd::Herd;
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
        let (v, device) = r.voxels().expect("区块");
        let revision = u64::from(step) + 1;
        if let Some(herd) = &mut self.herd {
            assert!(v.draws_creatures(), "内置的着色器都会合批画");
            let (mirror, mut frame) = (v.mirror_reach(eye.to_array()), Default::default());
            let rest = herd.pose(&draws, mirror, revision, &mut frame);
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
        temporal: tier.layered(),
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
    // 时域那几条管线在后台编译，两边都用上以后再比。
    for _ in 0..600 {
        both(&mut sides);
        if sides.iter().all(|s| s.r.upscaling() == tier.layered()) {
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
