//! 从高处往下看：脚下的真方块超出竖直加载范围时，远景要画出正下方那一格，
//! 不能拿加载圈边上的颜色顶替。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_horizon::{Feed, Field, Horizon, ID};
use mw_scene::scene::Frame;

const SIZE: [u32; 2] = [200, 200];
const GROUND: f32 = 64.;
/// 一座小山：离正下方多远、顶多高。
const HILL: (f32, f32) = (60., 120.);

/// 正下方一百格以内是红的，再远是绿的；东边有一座蓝色小山。
fn field() -> Field {
    Field::build(Field::origin_around([0, 0]), |x, z| {
        let (x, z) = (x as f32, z as f32);
        if (x - HILL.0).hypot(z) < 14. {
            (HILL.1, [0, 0, 200, 255])
        } else if x.hypot(z) < 100. {
            (GROUND, [200, 0, 0, 255])
        } else {
            (GROUND, [0, 200, 0, 255])
        }
    })
}

/// 从 `height` 高处看向 `target`，画面正中的颜色。
fn center(r: &mut Renderer, height: f32, target: Vec3) -> [u8; 3] {
    let eye = Vec3::new(0.5, height, 0.5);
    let frame = Frame {
        eye,
        forward: (target - eye).normalize(),
        up: Vec3::Z,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-look-down-{}.png", std::process::id()));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut picture = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut picture).expect("截图");
    let _ = std::fs::remove_file(path);
    let at = ((SIZE[1] / 2 * SIZE[0] + SIZE[0] / 2) * 4) as usize;
    [picture[at], picture[at + 1], picture[at + 2]]
}

/// 红绿蓝里最亮的是哪一个。
fn hue(c: [u8; 3]) -> usize {
    (0..3).max_by_key(|&i| c[i]).unwrap_or(0)
}

#[test]
fn the_ground_below_is_the_ground_below() {
    for (tier, pack) in [ShaderPack::builtin_high(), ShaderPack::builtin_top()]
        .iter()
        .enumerate()
    {
        let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), pack)
            .expect("着色器包");
        r.time_of_day = 0.5;
        let (v, _) = r.voxels().expect("区块");
        v.fog = [3000., 4000.];
        v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
            .into_iter()
            .fold(Effects::ALL, Effects::without);
        let feed = Feed::default();
        let own = feed.clone();
        r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
            .expect("装上");
        feed.borrow_mut().field = Some(field());
        feed.borrow_mut().fog = [3000., 4000.];
        feed.borrow_mut().near = 176.;
        for height in [150., 300., 600.] {
            // 加载范围往下六个区块，留一个区块重叠。
            for floor in [None, Some(height - 80.)] {
                feed.borrow_mut().floor = floor;
                let mut look = |x: f32, y: f32| hue(center(&mut r, height, Vec3::new(x, y, 1.)));
                let case = format!("档位 {tier}，高 {height}，{floor:?}");
                assert_eq!(look(0.5, GROUND), 0, "正下方：{case}");
                assert_eq!(look(-90., GROUND), 0, "圈内：{case}");
                assert_eq!(look(-130., GROUND), 1, "圈外：{case}");
                // 比加载范围高的山头归真方块画，这里没有真方块，不查。
                if floor.is_none_or(|f| f > HILL.1) {
                    assert_eq!(look(HILL.0, HILL.1), 2, "小山：{case}");
                }
            }
        }
    }
}
