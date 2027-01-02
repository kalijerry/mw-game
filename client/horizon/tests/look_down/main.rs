//! 从高处往下看：脚下的真方块超出竖直加载范围时，远景要画出正下方那一格，
//! 不能拿加载圈边上的颜色顶替。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_horizon::{Cell, Feed, Field, Horizon, ID};
use mw_scene::scene::Frame;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

const SIZE: [u32; 2] = [200, 200];
mod altitude;
mod surface;
const GROUND: f32 = 64.;
/// 一座小山：离正下方多远、顶多高。
const HILL: (f32, f32) = (60., 120.);

fn land(top: f32, color: [u8; 3]) -> Cell {
    Cell {
        top,
        color,
        water: None,
        tree: None,
    }
}

/// 正下方一百格以内是红的，再远是绿的；东边有一座蓝色小山。
fn field() -> Field {
    Field::build(Field::origin_around([0, 0]), |x, z| {
        let (x, z) = (x as f32, z as f32);
        if (x - HILL.0).hypot(z) < 14. {
            land(HILL.1, [0, 0, 200])
        } else if x.hypot(z) < 100. {
            land(GROUND, [200, 0, 0])
        } else {
            land(GROUND, [0, 200, 0])
        }
    })
}

/// 真方块铺的一小块地面的中间，躲开其他要看的地方。远景一格取最高处，常比真地面高一点。
const PATCH: Vec3 = Vec3::new(-24., GROUND - 1., 8.);

fn patch() -> ChunkMesh {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertices = corners.map(|(x, z)| ChunkVertex {
        pos: [x, 15., z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    });
    ChunkMesh {
        key: [-2, 3, 0],
        revision: 1,
        opaque: MeshPart {
            vertices: vertices.into(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

/// 从 `height` 高处看向 `target`，画面正中一小块的颜色。
fn middle(r: &mut Renderer, height: f32, target: Vec3) -> Vec<[u8; 3]> {
    let eye = Vec3::new(0.5, height, 0.5);
    let frame = Frame {
        eye: eye.into(),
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
    // 两项测试同时跑，各写各的截图。
    let own = (std::process::id(), std::thread::current().id());
    let path = std::env::temp_dir().join(format!("mw-look-down-{own:?}.png"));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut picture = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut picture).expect("截图");
    let _ = std::fs::remove_file(path);
    let [w, h] = SIZE.map(|v| v as usize);
    let window =
        (h / 2 - 5..h / 2 + 5).flat_map(|y| (w / 2 - 5..w / 2 + 5).map(move |x| y * w + x));
    window
        .map(|i| [picture[i * 4], picture[i * 4 + 1], picture[i * 4 + 2]])
        .collect()
}

/// 同上，只要正中那个像素。
fn center(r: &mut Renderer, height: f32, target: Vec3) -> [u8; 3] {
    middle(r, height, target)[55]
}

/// 红绿蓝里最亮的是哪一个。
fn hue(c: [u8; 3]) -> usize {
    (0..3).max_by_key(|&i| c[i]).unwrap_or(0)
}

/// 远处的暗绿地面隔着雾要泛白。分层画法没建体素网格时远景没有天光贴图可读，雾容易变成黑的。
#[test]
fn far_land_fades_into_bright_haze() {
    for pack in [
        ShaderPack::builtin_low(),
        ShaderPack::builtin_medium(),
        ShaderPack::builtin_high(),
    ] {
        let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), &pack)
            .expect("着色器包");
        r.time_of_day = 0.5;
        let (v, device) = r.voxels().expect("区块");
        assert_eq!(v.tier(), pack.tier, "着色器退回了别的档");
        v.fog = [3000., 4000.];
        v.upload(device, &[patch()]);
        let feed = Feed::default();
        let own = feed.clone();
        r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
            .expect("装上");
        let dark = Field::build(Field::origin_around([0, 0]), |_, _| {
            land(GROUND, [10, 30, 0])
        });
        feed.borrow_mut().field = Some(dark);
        feed.borrow_mut().fog = [3000., 4000.];
        feed.borrow_mut().near = 176.;
        feed.borrow_mut().floor = Some(GROUND - 80.);
        let blue = |r: &mut Renderer, x: f32| center(r, 150., Vec3::new(x, GROUND, 1.))[2];
        // 轻量画法的薄霭淡得多，要看得更远才明显。
        let away = if pack.tier.layered() { -1200. } else { -2800. };
        let (close, far) = (blue(&mut r, -200.), blue(&mut r, away));
        assert!(far > close + 25, "{:?} 远处 {far}，近处 {close}", pack.tier);
    }
}

#[test]
fn the_ground_below_is_the_ground_below() {
    for pack in &[
        ShaderPack::builtin_low(),
        ShaderPack::builtin_high(),
        ShaderPack::builtin_top(),
    ] {
        let tier = pack.tier;
        let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), pack)
            .expect("着色器包");
        r.time_of_day = 0.5;
        let (v, device) = r.voxels().expect("区块");
        assert_eq!(v.tier(), pack.tier, "着色器退回了别的档");
        v.fog = [3000., 4000.];
        v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
            .into_iter()
            .fold(Effects::ALL, Effects::without);
        // 没有真方块时不走分层画法。
        v.upload(device, &[patch()]);
        let bare = middle(&mut r, GROUND + 20., PATCH);
        let feed = Feed::default();
        let own = feed.clone();
        r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
            .expect("装上");
        feed.borrow_mut().field = Some(field());
        feed.borrow_mut().fog = [3000., 4000.];
        feed.borrow_mut().near = 176.;
        for height in [150., 300., 600.] {
            // 加载范围往下六个区块，留一个区块重叠。
            // 和真方块比深度，不补没载入的近处。
            let floor = Some(height - 80.);
            feed.borrow_mut().floor = floor;
            let mut look = |x: f32, y: f32| hue(center(&mut r, height, Vec3::new(x, y, 1.)));
            let case = format!("{tier:?}，高 {height}，{floor:?}");
            assert_eq!(look(0.5, GROUND), 0, "正下方：{case}");
            assert_eq!(look(-90., GROUND), 0, "圈内：{case}");
            assert_eq!(look(-130., GROUND), 1, "圈外：{case}");
            // 比加载范围高的山头归真方块画，这里没有真方块，不查。
            if height - 80. > HILL.1 {
                assert_eq!(look(HILL.0, HILL.1), 2, "小山：{case}");
            }
        }
        // 站在地面上，脚下有真方块，远景不能盖在上面。
        feed.borrow_mut().floor = Some(GROUND - 80.);
        let near = middle(&mut r, GROUND + 20., PATCH);
        assert!(near == bare, "站在地面上：{tier:?}");
        // 同一帧只提交西侧一块真地面。关闭旧半径，脚下和旁边的缺块分别由各自来源接手。
        feed.borrow_mut().near = 0.;
        assert_eq!(
            middle(&mut r, GROUND + 20., PATCH),
            bare,
            "按提交批次遮挡：{tier:?}"
        );
        assert_eq!(
            hue(center(&mut r, GROUND + 20., Vec3::new(8., GROUND, 8.))),
            0,
            "未提交邻格：{tier:?}"
        );
    }
}

/// 平地以外才有红山。分别把它移到三层中心附近，应当还能挡住水平视线。
#[test]
fn mountains_beyond_the_first_field_reach_the_screen() {
    for pack in [ShaderPack::builtin_low(), ShaderPack::builtin_top()] {
        let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), &pack).unwrap();
        r.time_of_day = 0.5;
        let (v, device) = r.voxels().unwrap();
        assert_eq!(v.tier(), pack.tier);
        v.fog = [3300., 4000.];
        v.upload(device, &[patch()]);
        let feed = Feed::default();
        let own = feed.clone();
        r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
            .unwrap();
        feed.borrow_mut().field = Some(Field::build(Field::origin_around([0, 0]), |_, _| {
            land(GROUND, [15, 170, 15])
        }));
        feed.borrow_mut().near = 176.;
        feed.borrow_mut().fog = [3300., 4000.];
        // 同一视线先量没有山的天空，再加入一座山。远处的雾会改变色调，
        // 比较同一像素的变化，避免把有雾的山误判为没画。
        let target = Vec3::new(3000., 240., 0.5);
        feed.borrow_mut().rings = mw_horizon::RingSampler::default().sample(
            [0, 0],
            || false,
            |_, _| (-300., Some([255, 0, 0])),
        );
        let sky = center(&mut r, 240., target);
        for ridge in [3072, 8192, 32768, 64512] {
            feed.borrow_mut().rings = mw_horizon::RingSampler::default().sample(
                [0, 0],
                || false,
                |x, _| {
                    if (x - ridge).abs() <= (ridge / 8).min(1024) {
                        (850., Some([255, 0, 0]))
                    } else {
                        (-300., Some([255, 0, 0]))
                    }
                },
            );
            let pixel = center(&mut r, 240., target);
            let difference = (0..3).map(|i| pixel[i].abs_diff(sky[i])).max().unwrap();
            assert!(
                difference > 8,
                "{:?} 山距 {ridge}，山色 {pixel:?}，天空 {sky:?}",
                pack.tier
            );
        }
    }
}
