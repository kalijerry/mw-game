//! 生成的画面要比重复上一帧更接近真正的下一刻。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::framegen::Extrapolator;
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::{Cube, Frame};
use std::path::{Path, PathBuf};

const SIZE: [u32; 2] = [480, 270];
/// 时域超分在后台编译，等它就绪；再多画几帧让历史稳定。
const SETTLE: u32 = 24;

fn renderer(generate: bool) -> Option<Renderer> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.set_quality(Quality {
        temporal: true,
        ..Quality::default()
    });
    if generate {
        r.set_frame_generator(|device| Box::new(Extrapolator::new(device)))
            .expect("装上插帧");
    }
    Some(r)
}

/// 第 `t` 帧：相机边走边转，一个方块横穿画面。
fn draw(r: &mut Renderer, t: f32, turn: f32, out: &Path) {
    let cube = |center, size, color| Cube {
        center,
        size,
        color,
        glow: 0.1,
    };
    let mut ground = vec![cube([0., -1., 20.], [80., 1., 80.], 0x6fae52)];
    for k in 0..24 {
        let (x, z) = ((k % 6) as f32 * 5. - 12., (k / 6) as f32 * 6. + 8.);
        let tall = 1. + (k * 7 % 5) as f32;
        let color = [0xa0703c, 0x5078b4, 0xc8c8be][k % 3];
        ground.push(cube(
            [x.into(), (tall / 2.).into(), z.into()],
            [1.5, tall, 1.5],
            color,
        ));
    }
    let moving = [cube([(-4. + 0.1 * t).into(), 3., 5.], [1.; 3], 0xe9954e)];
    let yaw = turn * t;
    let frame = Frame {
        eye: Vec3::new(0.06 * t, 4., -4.).into(),
        forward: Vec3::new(yaw.sin(), -0.15, yaw.cos()).normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &ground,
        revision: 1,
        moving: &moving,
        fov: 0.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(out)).expect("离屏绘制");
}

fn load(path: &Path) -> Vec<u8> {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).unwrap();
    data
}

/// 均方误差，和差得明显（任一通道超过 32 级）的像素占比。
fn error(a: &[u8], b: &[u8]) -> (f64, f64) {
    let square: f64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2))
        .sum();
    let bad = a
        .chunks(4)
        .zip(b.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 32))
        .count();
    let pixels = a.len() as f64 / 4.;
    (square / a.len() as f64, bad as f64 / pixels)
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 兼容模式走不支持通用时域超分的后端。手动比例保留，不能悄悄切换算法或插帧。
#[cfg(windows)]
#[test]
fn unsupported_general_keeps_manual_scale_without_motion_or_generated_frames() {
    let Ok(mut r) = Renderer::offscreen(SIZE, true) else {
        return;
    };
    let dir = Dir(std::env::temp_dir().join(format!("mw-scale-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    r.set_quality(Quality {
        scale: 0.5,
        temporal: true,
        method: mw_graphics::UpscaleMethod::General,
        ..Quality::default()
    });
    r.set_frame_generator(|device| Box::new(Extrapolator::new(device)))
        .expect("装上插帧");
    for step in 0..3 {
        draw(&mut r, step as f32, 0.02, &dir.0.join("real.png"));
        let (size, why) = r.render_size();
        assert_eq!(size, SIZE.map(|n| n / 2));
        assert!(why.is_some());
        assert_eq!(r.upscale_method(), None);
        assert!(!r.save_generated(&dir.0.join("made.png")).unwrap());
    }
    r.set_quality(Quality::default());
    draw(&mut r, 3., 0.02, &dir.0.join("real.png"));
    assert_eq!(r.render_size(), (SIZE, None));
}

#[test]
fn the_extra_frame_lands_near_the_true_half_step() {
    let Some(mut r) = renderer(true) else { return };
    let dir = Dir(std::env::temp_dir().join(format!("mw-framegen-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = |name: &str| dir.0.join(name);
    for (name, turn) in [("走动", 0.), ("转头", 0.02)] {
        // 真值由另一台渲染器画，走到半帧处收尾，两边的历史互不影响。
        let mut truth = renderer(false).unwrap();
        for k in 0..=SETTLE {
            draw(&mut r, k as f32, turn, &path("real.png"));
            draw(&mut truth, k as f32 + 0.5, turn, &path("true.png"));
        }
        if !r.upscaling() {
            // 设备用不了时域超分，插帧本来就不会工作。
            assert!(!r.save_generated(&path("made.png")).unwrap());
            return;
        }
        assert!(r.save_generated(&path("made.png")).unwrap());
        let (want, real) = (load(&path("true.png")), load(&path("real.png")));
        let made = load(&path("made.png"));
        let (repeated, generated) = (error(&want, &real), error(&want, &made));
        println!("{name}：重复 {repeated:?}，生成 {generated:?}");
        assert!(generated.0 * 2. < repeated.0, "{name} 的误差");
        assert!(generated.1 * 2. < repeated.1, "{name} 的错误像素");
    }
}

#[test]
fn nothing_is_made_without_motion_vectors_or_right_after_a_jump() {
    let Some(mut r) = renderer(true) else { return };
    let dir = Dir(std::env::temp_dir().join(format!("mw-framegen-cut-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = |name: &str| dir.0.join(name);
    r.set_quality(Quality::default());
    draw(&mut r, 0., 0., &path("real.png"));
    draw(&mut r, 1., 0., &path("real.png"));
    assert!(!r.save_generated(&path("made.png")).unwrap());
    r.set_quality(Quality {
        temporal: true,
        ..Quality::default()
    });
    for k in 0..SETTLE {
        draw(&mut r, k as f32, 0., &path("real.png"));
    }
    // 走出 60 格外算传送。
    draw(&mut r, 5000., 0., &path("real.png"));
    assert!(!r.save_generated(&path("made.png")).unwrap());
    r.remove_frame_generator();
    draw(&mut r, 5001., 0., &path("real.png"));
    assert!(!r.generating());
}

#[test]
fn each_quarter_frame_tracks_its_own_camera_and_resets_on_a_cut() {
    let Some(mut r) = renderer(false) else { return };
    r.set_frame_generator(|device| Box::new(Extrapolator::with_factor(device, 4)))
        .expect("装上多帧外推");
    let dir = Dir(std::env::temp_dir().join(format!("mw-framegen-four-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = |name: &str| dir.0.join(name);
    let turn = 0.02;
    for k in 0..=SETTLE {
        draw(&mut r, k as f32, turn, &path("real.png"));
    }
    if !r.upscaling() {
        assert!(!r.save_generated(&path("made.png")).unwrap());
        return;
    }
    let real = load(&path("real.png"));
    let mut previous = real.clone();
    for phase in 0..3 {
        assert!(r.save_generated_phase(&path("made.png"), phase).unwrap());
        let made = load(&path("made.png"));
        assert!(made != previous, "不同相位输出了同一张图");
        let ahead = (phase + 1) as f32 / 4.;
        let mut truth = renderer(false).unwrap();
        for k in 0..=SETTLE {
            draw(&mut truth, k as f32 + ahead, turn, &path("true.png"));
        }
        let want = load(&path("true.png"));
        let (repeated, generated) = (error(&want, &real), error(&want, &made));
        println!("转头 {ahead}：重复 {repeated:?}，生成 {generated:?}");
        assert!(generated.0 < repeated.0);
        assert!(generated.1 < repeated.1);
        previous = made;
    }
    assert!(!r.save_generated_phase(&path("made.png"), 3).unwrap());
    draw(&mut r, 5000., turn, &path("real.png"));
    for phase in 0..3 {
        assert!(!r.save_generated_phase(&path("made.png"), phase).unwrap());
    }
}
