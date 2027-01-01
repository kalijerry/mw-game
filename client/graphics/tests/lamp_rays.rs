//! 固定渲染场景覆盖灯光查询、体素网格修订和资源缺口。按需保存逐帧证据。
use std::path::Path;
use std::time::Instant;

use glam::{DVec3, Vec3};
use mw_graphics::grid::{cell, Material, ShapeBox, Tracing, CELLS, LEAFY, SHAPED};
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

const CHUNK: [i64; 3] = [-1, 0, 0];

fn floor() -> ChunkMesh {
    let vertices = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)].map(|(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        u: x as u8,
        v: z as u8,
        tile: 1,
        block_light: 80,
        sky_light: 0,
        ao: 0,
        flags: 0,
    });
    ChunkMesh {
        key: CHUNK,
        revision: 1,
        opaque: MeshPart {
            vertices: vertices.into(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

fn cells(blocker: u32) -> [u32; CELLS] {
    let mut cells = [0; CELLS];
    cells[..256].fill(cell(1, 0, 5));
    for x in 4..11 {
        for z in 5..11 {
            cells[x + z * 16 + 256 * 4] = blocker;
        }
    }
    cells
}

fn renderer() -> Renderer {
    let compat = std::env::var_os("MW_RAY_FIXTURE_COMPAT").is_some();
    let mut renderer = Renderer::offscreen([480, 270], compat).unwrap();
    renderer.keep_offscreen_target();
    renderer.time_of_day = 0.;
    let lights = [
        (-7.375, 6.75, 7.625),
        (-3.625, 6.25, 9.375),
        (-10.25, 7.375, 5.5),
    ];
    let lamps: Vec<_> = lights
        .into_iter()
        .enumerate()
        .map(|(i, (x, y, z))| LocalLight {
            id: i as u64,
            at: DVec3::new(x, y, z),
            color: Vec3::new(1., 0.5, 0.25),
            intensity: 24.,
            range: 24.,
            beam: Beam::Point,
        })
        .collect();
    let mut tiles = TileSet::placeholder(4);
    for (i, texel) in tiles.layers[2].chunks_exact_mut(4).enumerate() {
        if i % 16 < 8 {
            texel[3] = 0;
        }
    }
    renderer
        .enable_voxels(&tiles, &ShaderPack::builtin_top())
        .unwrap();
    renderer.set_tracing(Tracing {
        rays: 0,
        steps: 96,
        lamps: 4,
        ..Default::default()
    });
    let (v, device) = renderer.voxels().unwrap();
    let floor = floor();
    let east = ChunkMesh {
        key: [0; 3],
        ..floor.clone()
    };
    v.upload(device, &[floor, east]);
    v.set_local_lights(&lamps);

    let stone = Material {
        tiles: [1; 6],
        albedo: [180, 180, 180],
        ..Default::default()
    };
    let mut grid = renderer.grid_writer().unwrap();
    grid.set_shaped_materials(
        vec![
            Material::default(),
            stone,
            Material {
                shape: Some(0),
                ..stone
            },
            Material {
                tiles: [2; 6],
                ..stone
            },
        ],
        vec![vec![ShapeBox {
            min: [12, 0, 12],
            max: [20, 6, 20],
            tiles: [1; 6],
            arm: None,
        }]],
    );
    grid.set([0; 3], &cells(0));
    renderer
}

fn frame(x: f64) -> Frame<'static> {
    Frame {
        up: Vec3::Y,
        eye: DVec3::new(x, 11.25, -2.75),
        forward: Vec3::new(-0.12, -0.78, 1.).normalize(),
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 72.,
        far: 0.,
    }
}

fn shot(r: &mut Renderer, eye: f64, path: Option<&Path>) {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame(eye), &ctx, output, path).unwrap();
}

#[test]
fn local_lamp_visibility_same_scene() {
    let Some(folder) = std::env::var_os("MW_RAY_FIXTURE_OUT") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut r = renderer();

    // 第一个阶段无区块网格内容，后续测试增添遮挡、换形状、重新排队和卸载。
    r.grid_writer().unwrap().expect(CHUNK);
    shot(&mut r, -7., Some(&folder.join("pending.png")));
    r.grid_writer().unwrap().set(CHUNK, &cells(0));
    shot(&mut r, -7., Some(&folder.join("open.png")));
    for (name, blocker) in [
        ("opaque", cell(1, 0, 0)),
        ("cutout", cell(3, 0, 0) | LEAFY),
        ("shape", cell(2, 0, 0) | SHAPED),
    ] {
        r.grid_writer().unwrap().set(CHUNK, &cells(blocker));
        shot(&mut r, -7., Some(&folder.join(format!("{name}.png"))));
    }
    r.grid_writer().unwrap().expect(CHUNK);
    shot(&mut r, -7., Some(&folder.join("pending-update.png")));
    r.grid_writer().unwrap().remove(CHUNK);
    shot(&mut r, -7., Some(&folder.join("unloaded.png")));
    r.grid_writer().unwrap().set(CHUNK, &cells(0));
    shot(&mut r, 2., Some(&folder.join("moved.png")));

    let mut samples = String::from("frame,cpu_wall_ms,gpu_total_ms,gpu_light_ms\n");
    for i in 0..48 {
        let _ = r.take_gpu_timings();
        let t = Instant::now();
        shot(&mut r, -7., None);
        let (_, device) = r.voxels().unwrap();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let wall = t.elapsed().as_secs_f64() * 1000.;
        if i >= 16 {
            if let Some((gpu, steps)) = r.take_gpu_timings() {
                let light = steps.iter().find(|s| s.name == "light").unwrap().ms;
                samples += &format!("{i},{wall:.6},{gpu:.6},{light:.6}\n");
            }
        }
    }
    std::fs::write(folder.join("frames.csv"), samples).unwrap();
}
