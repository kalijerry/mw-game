//! 固定机位拍夜间顶灯和背墙。设 MW_PANEL_SHOTS 保留截图并量打光步骤的中位耗时。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::lamps::Lamp;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::{env, fs, path::PathBuf};

const WIDTH: usize = 240;

fn quad(part: &mut MeshPart, normal: u8, flags: u8, points: [[f32; 3]; 4]) {
    let base = part.vertices.len() as u32;
    part.vertices.extend(points.map(|pos| ChunkVertex {
        pos,
        normal,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 0,
        ao: 0,
        flags,
    }));
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

fn room(revision: u64, lamps: &[Lamp]) -> ChunkMesh {
    let mut opaque = MeshPart::default();
    quad(
        &mut opaque,
        5,
        0,
        [
            [0., 0., 12.],
            [0., 10., 12.],
            [16., 10., 12.],
            [16., 0., 12.],
        ],
    );
    quad(
        &mut opaque,
        3,
        0,
        [
            [0., 10., 0.],
            [16., 10., 0.],
            [16., 10., 12.],
            [0., 10., 12.],
        ],
    );
    for lamp in lamps {
        let [x, _, z] = lamp.at;
        let [w, h] = lamp.panel.map(|n| f32::from(n) * 0.5);
        let y = 9.99;
        quad(
            &mut opaque,
            3,
            flags::EMISSIVE,
            [
                [x - w, y, z - h],
                [x + w, y, z - h],
                [x + w, y, z + h],
                [x - w, y, z + h],
            ],
        );
    }
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque,
        lamps: lamps.to_vec(),
        ..Default::default()
    }
}

fn shot(r: &mut Renderer, name: &str, mesh: ChunkMesh) -> Vec<u16> {
    let frame = Frame {
        eye: Vec3::new(8., 7., 2.).into(),
        forward: Vec3::Z,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 54.,
        far: 0.,
    };
    let (v, device) = r.voxels().unwrap();
    v.upload(device, &[mesh]);
    let ctx = egui::Context::default();
    let dir = env::var_os("MW_PANEL_SHOTS").map(PathBuf::from);
    let path = if let Some(folder) = &dir {
        fs::create_dir_all(folder).unwrap();
        let mut times = Vec::new();
        for i in 0..12 {
            let ui = ctx.run_ui(Default::default(), |_| {});
            r.draw(&frame, &ctx, ui, None).unwrap();
            r.wait_idle().unwrap();
            if i >= 3 {
                if let Some(pass) = r.gpu_passes().iter().find(|p| p.name == "light") {
                    times.push(pass.ms);
                }
            }
        }
        times.sort_by(f32::total_cmp);
        eprintln!(
            "{name} light p50 ms = {:?} (n={})",
            times.get(times.len() / 2),
            times.len()
        );
        folder.join(format!("{name}.png"))
    } else {
        env::temp_dir().join(format!("mw-panel-{}-{name}.png", std::process::id()))
    };
    let ui = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, ui, Some(&path)).unwrap();
    let bytes = fs::read(&path).unwrap();
    if dir.is_none() {
        fs::remove_file(path).unwrap();
    }
    let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    pixels[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| p[..3].iter().map(|&v| u16::from(v)).sum())
        .collect()
}

#[test]
fn light_spreads_along_the_wall_and_follows_the_edited_panel() {
    let Ok(mut r) = Renderer::offscreen([WIDTH as u32, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .unwrap();
    assert_eq!(r.voxels().unwrap().0.tier(), Tier::Top);
    r.time_of_day = 0.;
    r.keep_offscreen_target();
    let lamp = |x, panel| Lamp {
        at: [x, 9.85, 10.5],
        level: 14,
        side: [0, -1, 0],
        color: [255; 3],
        panel,
    };
    let one = shot(&mut r, "single", room(1, &[lamp(8., [1, 1])]));
    let row = shot(&mut r, "row", room(2, &[lamp(8., [10, 1])]));
    let wide = shot(&mut r, "panel", room(3, &[lamp(8., [10, 3])]));
    let cut = shot(
        &mut r,
        "cut",
        room(4, &[lamp(5., [4, 1]), lamp(10.5, [5, 1])]),
    );
    let wall = |image: &[u16]| image[46 * WIDTH..47 * WIDTH].to_vec();
    let [one, row, wide, cut] = [&one, &row, &wide, &cut].map(|image| wall(image));
    if env::var_os("MW_PANEL_SHOTS").is_some() {
        for (name, line) in [
            ("single", &one),
            ("row", &row),
            ("panel", &wide),
            ("cut", &cut),
        ] {
            eprintln!(
                "{name} wall RGB sums (60,120,180) = {:?}",
                [line[60], line[120], line[180]]
            );
        }
    }
    for x in [60, 180] {
        assert!(row[x] > one[x] + 35, "整排灯没有照亮靠近两端的墙面");
        assert!(wide[x] > one[x] + 35, "灯板没有照亮靠近两端的墙面");
    }
    assert!(row != wide, "没有使用灯板的第二个尺寸");
    assert!(cut != row, "拆灯后画面没有更新");
    assert!(
        wide[20..220].windows(2).all(|p| p[0].abs_diff(p[1]) < 24),
        "贴墙处亮度不连续"
    );
}
