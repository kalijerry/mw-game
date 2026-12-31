//! 试占的显存要盖得住各档实际用掉的。需要能离屏渲染的设备，没有时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    textures::TileSet,
};
use mw_graphics::{tier_bytes, Quality, Renderer, UpscaleMethod};
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 朝上的一块板。
fn slab(y: f32, tile: u16, kind: u8) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertex = |(x, z)| ChunkVertex {
        pos: [x, y, z],
        normal: 2,
        u: 0,
        v: 0,
        tile,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: kind,
    };
    MeshPart {
        vertices: corners.map(vertex).to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// 一池水，上面盖一片玻璃：有地面才建几何贴图，有水面才建水的贴图，有玻璃才建它自己的和染色图。
fn pond(r: &mut Renderer) {
    let mut sheets = slab(3., 1, flags::LIQUID);
    let glass = slab(5., 2, 0);
    sheets.vertices.extend(glass.vertices);
    sheets.indices.extend(glass.indices.iter().map(|i| i + 4));
    let mesh = ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: slab(1., 1, 0),
        translucent: sheets,
        ..Default::default()
    };
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[mesh]);
}

fn draw(r: &mut Renderer) {
    let frame = Frame {
        eye: Vec3::new(8., 8., -6.).into(),
        forward: Vec3::new(0., -0.4, 0.9).normalize(),
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    let path = std::env::temp_dir().join(format!("mw-room-{}.png", std::process::id()));
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let _ = std::fs::remove_file(path);
}

#[test]
fn the_trial_covers_what_each_tier_really_takes() {
    for (pack, size) in [
        (ShaderPack::builtin_top(), [640, 360]),
        (ShaderPack::builtin_top(), [1920, 1080]),
        (ShaderPack::builtin_low(), [640, 360]),
        (ShaderPack::builtin_low(), [1920, 1080]),
        (ShaderPack::builtin_medium(), [640, 360]),
        (ShaderPack::builtin_medium(), [1920, 1080]),
    ] {
        let tier = pack.tier;
        let Ok(mut r) = Renderer::offscreen(size, false) else {
            return;
        };
        let used = |r: &Renderer| r.gpu_memory().map(|m| m.used);
        let Some(before) = used(&r) else { return };
        r.room_for_tier(tier).expect("测试机的内存足够");
        assert_eq!(used(&r), Some(before), "试占的要全部还掉");
        r.enable_voxels(&TileSet::placeholder(4), &pack)
            .expect("着色器包");
        r.set_depth_blur(mw_graphics::DepthBlur::Photo);
        if tier == Tier::Top {
            assert!(r.grid_writer().is_some(), "倒影要网格");
        }
        pond(&mut r);
        r.set_quality(Quality {
            temporal: true,
            method: UpscaleMethod::Own,
            ..Default::default()
        });
        // 抗锯齿的管线在后台编译，等它真的用上。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while r.upscale_method() != Some(UpscaleMethod::Own) {
            assert!(
                std::time::Instant::now() < deadline,
                "{:?}",
                r.render_size()
            );
            draw(&mut r);
        }
        draw(&mut r);
        let taken = used(&r).expect("显存报告") - before;
        // 已经占着时再查同样大的窗口，什么也不该再要。
        let held = r.window_pixels();
        assert_eq!(held, u64::from(size[0]) * u64::from(size[1]));
        r.room_to_grow(held).expect("窗口没变大");
        r.room_to_grow(held / 2).expect("测试机的内存足够");
        assert_eq!(used(&r), Some(taken + before), "试占的要全部还掉");
        println!(
            "{tier:?} {size:?}：用掉 {taken}，试占 {}",
            tier_bytes(tier, size)
        );
        assert!(taken < tier_bytes(tier, size), "{size:?} 用掉 {taken}");
        // 留太多余量会把够用的显卡也拦下来。
        assert!(tier_bytes(tier, size) < taken * 2, "{size:?} 用掉 {taken}");
    }
}
