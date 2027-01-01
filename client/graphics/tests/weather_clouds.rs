//! 在同一场景比较影视天气云与穿过玻璃的日光。没有离屏设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    surface::Surface,
    textures::TileSet,
    WeatherClouds,
};
use mw_graphics::Renderer;
use mw_scene::{
    scene::Frame,
    voxel::{glow::Inside, vertex::ChunkVertex, ChunkMesh, MeshPart},
};

fn sheet(y: f32, tile: u16, x: [f32; 2]) -> MeshPart {
    let vertices = [(x[0], 0.), (x[0], 16.), (x[1], 16.), (x[1], 0.)]
        .map(|(x, z)| ChunkVertex {
            pos: [x, y, z],
            normal: 2,
            u: (x * 16.) as u8,
            v: (z * 16.) as u8,
            tile,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        })
        .to_vec();
    MeshPart {
        vertices,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn scene(r: &mut Renderer) {
    let mut set = TileSet::placeholder(4);
    set.layers[2].chunks_exact_mut(4).for_each(|p| p[3] = 0);
    set.surfaces = vec![Surface::default(); set.layers.len()];
    set.surfaces[2].inside = Some(Inside {
        tint: [255, 32, 32],
        cloudy: 0,
    });
    r.enable_voxels(&set, &ShaderPack::builtin_for(Tier::Cinema))
        .expect("影视档");
    let (v, d) = r.voxels().unwrap();
    assert_eq!(v.tier(), Tier::Cinema, "{:?}", v.fallback());
    let m = ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: sheet(1., 1, [0., 16.]),
        translucent: sheet(14., 2, [5., 11.]),
        ..Default::default()
    };
    v.upload(d, &[m]);
}

fn shot(r: &mut Renderer, prefs: WeatherClouds, height: f32, aim: Vec3) -> Vec<u8> {
    r.voxels().unwrap().0.set_weather_clouds(prefs);
    let frame = Frame {
        eye: Vec3::new(8., height, -2.).into(),
        forward: aim.normalize(),
        up: Vec3::Y,
        seconds: 78.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-weather-clouds-{}.png", std::process::id()));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()))
            .read_info()
            .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut pixels).unwrap();
    drop(reader);
    let _ = std::fs::remove_file(path);
    pixels
}

#[test]
fn weather_cloud_controls_change_the_image() {
    let Ok(mut r) = Renderer::offscreen([321, 181], false) else {
        return;
    };
    scene(&mut r);
    r.time_of_day = 0.38;
    let p = WeatherClouds::default();
    let sky = Vec3::new(0., 0.44, 0.9);
    let light = shot(&mut r, p, 72., sky);
    let once = shot(&mut r, WeatherClouds { orders: 1, ..p }, 72., sky);
    let brightness = |a: &[u8]| a.iter().map(|x| u64::from(*x)).sum::<u64>();
    assert!(
        brightness(&light) > brightness(&once),
        "多重散射应让云边透亮"
    );
    let layer = shot(
        &mut r,
        WeatherClouds {
            shape: [0.74, 0.95, 0.70, 0.55],
            ..p
        },
        72.,
        sky,
    );
    assert_ne!(brightness(&light), brightness(&layer));
    // 切换保护选项会清空历史，相同机位下得到全幅新样本。
    // 开启保护后转头和穿云应等于全幅结果，不能留下一半旧轮廓。
    let unguarded = WeatherClouds { guard: false, ..p };
    let turn = Vec3::new(0.05, 0.44, 0.9);
    let _ = shot(&mut r, p, 72., sky);
    let moved = shot(&mut r, p, 72., turn);
    assert!(
        moved == shot(&mut r, unguarded, 72., turn),
        "转头后残留旧云"
    );
    let _ = shot(&mut r, p, 450., sky);
    let flown = shot(&mut r, p, 454., sky);
    assert!(
        flown == shot(&mut r, unguarded, 454., sky),
        "穿云后残留旧云"
    );
    r.time_of_day = 0.5;
    // 顶上的红玻璃不在视野内，切换光柱不改变地面收光。
    let down = Vec3::new(0., -0.38, 1.);
    let plain = shot(
        &mut r,
        WeatherClouds {
            stained: false,
            ..p
        },
        5.,
        down,
    );
    let red = shot(&mut r, p, 5., down);
    let chroma = |a: &[u8]| {
        a.chunks_exact(4)
            .map(|p| i64::from(p[0]) - i64::from(p[2]))
            .sum::<i64>()
    };
    assert!(chroma(&red) > chroma(&plain), "玻璃后方的空气应偏红");
}
