//! 固定渲染场景覆盖灯光查询、体素网格修订和资源缺口。按需保存逐帧证据。
use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

use glam::{DVec3, Vec3};
use mw_graphics::caps::{Item, Level};
use mw_graphics::grid::{cell, Material, ShapeBox, Tracing, CELLS, LEAFY, SHAPED};
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

mod warmup;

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
    let width = std::env::var("MW_RAY_FIXTURE_WIDTH")
        .ok()
        .and_then(|width| width.parse().ok())
        .unwrap_or(480);
    let mut renderer = Renderer::offscreen([width, width * 9 / 16], compat).unwrap();
    renderer.keep_offscreen_target();
    renderer.time_of_day = 0.;
    let mut tiles = TileSet::placeholder(4);
    for (i, texel) in tiles.layers[2].chunks_exact_mut(4).enumerate() {
        if i % 16 < 8 {
            texel[3] = 0;
        }
    }
    renderer
        .enable_voxels(&tiles, &ShaderPack::builtin_top())
        .unwrap();
    let coarse = std::env::var_os("MW_RAY_FIXTURE_LOD").is_some();
    if coarse {
        let request = renderer
            .quality_request()
            .with(Item::VoxelRange, Level::High);
        renderer.set_quality_request(Some(request));
    }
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
    v.set_local_lights(&lamps([
        [-7.375, 6.75, 7.625],
        [-3.625, 6.25, 9.375],
        [-10.25, 7.375, 5.5],
    ]));

    let stone = Material {
        tiles: [1; 6],
        albedo: [180, 180, 180],
        ..Default::default()
    };
    let mut grid = renderer.grid_writer().unwrap();
    if coarse {
        assert_ne!(grid.range().outer, 0, "离屏设备无法启用粗砖");
    }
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

fn lamps(positions: [[f64; 3]; 3]) -> [LocalLight; 3] {
    std::array::from_fn(|i| LocalLight {
        id: i as u64,
        at: DVec3::from_array(positions[i]),
        color: Vec3::new(1., 0.5, 0.25),
        intensity: 24.,
        range: 32.,
        beam: Beam::Point,
    })
}

fn wall(blocker: u32) -> [u32; CELLS] {
    let mut chunk = cells(0);
    for z in 4..13 {
        for y in 1..4 {
            chunk[14 + 16 * z + 256 * y] = blocker;
        }
    }
    chunk
}

fn long_lights(r: &mut Renderer, shift: f64) {
    r.voxels().unwrap().0.set_local_lights(&lamps([
        [6.75 + shift, 2.125, 12.25],
        [7.375 + shift, 2.5, 9.375],
        [5.25 + shift, 2.375, 6.125],
    ]));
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

// 平视宽墙时多盏灯都在墙后，切换镂空和异形格可验证方向缓存的退出。
fn wall_frame() -> Frame<'static> {
    Frame {
        eye: DVec3::new(-9.5, 2.25, 8.25),
        forward: Vec3::new(0.65, -0.42, 1.).normalize(),
        ..frame(-9.5)
    }
}

fn shot(r: &mut Renderer, view: Frame<'static>, path: Option<&Path>) {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&view, &ctx, output, path).unwrap();
}

#[test]
fn local_lamp_visibility_same_scene() {
    let Some(folder) = std::env::var_os("MW_RAY_FIXTURE_OUT") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut r = renderer();
    let detail = std::env::var_os("MW_RAY_FIXTURE_DETAIL").is_some();
    if detail {
        let style = mw_graphics::voxel::LampStyle {
            enabled: Some(true),
            ..Default::default()
        };
        r.voxels().unwrap().0.set_lamp_style(style);
    }

    // 第一个阶段无区块网格内容，后续测试增添遮挡、换形状、重新排队和卸载。
    r.grid_writer().unwrap().expect(CHUNK);
    shot(&mut r, frame(-7.), Some(&folder.join("pending.png")));
    r.grid_writer().unwrap().set(CHUNK, &cells(0));
    shot(&mut r, frame(-7.), Some(&folder.join("open.png")));
    for (name, blocker) in [
        ("opaque", cell(1, 0, 0)),
        ("cutout", cell(3, 0, 0) | LEAFY),
        ("shape", cell(2, 0, 0) | SHAPED),
    ] {
        r.grid_writer().unwrap().set(CHUNK, &cells(blocker));
        shot(
            &mut r,
            frame(-7.),
            Some(&folder.join(format!("{name}.png"))),
        );
    }
    r.grid_writer().unwrap().expect(CHUNK);
    shot(&mut r, frame(-7.), Some(&folder.join("pending-update.png")));
    r.grid_writer().unwrap().remove(CHUNK);
    shot(&mut r, frame(-7.), Some(&folder.join("unloaded.png")));
    r.grid_writer().unwrap().set(CHUNK, &cells(0));
    shot(&mut r, frame(2.), Some(&folder.join("moved.png")));

    let mut samples = String::from(
        "phase,frame,cpu_wall_ms,gpu_total_ms,gpu_light_ms,gpu_ray_build_ms,gpu_ray_cache_ms\n",
    );
    profile(&mut r, "short", &mut samples);
    long_lights(&mut r, 0.);
    shot(&mut r, wall_frame(), Some(&folder.join("long-open.png")));
    profile(&mut r, "long-open", &mut samples);
    r.grid_writer().unwrap().set(CHUNK, &wall(cell(1, 0, 0)));
    warmup::wait_for_hardware(&mut r, &mut samples);
    profile(&mut r, "long-wall", &mut samples);
    shot(&mut r, wall_frame(), Some(&folder.join("long-wall.png")));
    profile(&mut r, "long-moving", &mut samples);
    long_lights(&mut r, 0.);
    r.grid_writer()
        .unwrap()
        .set(CHUNK, &wall(cell(3, 0, 0) | LEAFY));
    shot(&mut r, wall_frame(), Some(&folder.join("long-cutout.png")));
    r.grid_writer()
        .unwrap()
        .set(CHUNK, &wall(cell(2, 0, 0) | SHAPED));
    shot(&mut r, wall_frame(), Some(&folder.join("long-shape.png")));
    if detail {
        let glass = cell(3, 0, 0) | LEAFY | mw_graphics::grid::LAMP_GLASS;
        r.grid_writer().unwrap().set(CHUNK, &wall(glass));
        shot(&mut r, wall_frame(), Some(&folder.join("long-glass.png")));
    }
    std::fs::write(folder.join("frames.csv"), samples).unwrap();
}

fn profile(r: &mut Renderer, name: &str, samples: &mut String) {
    if std::env::var_os("MW_RAY_FIXTURE_IMAGES_ONLY").is_some() {
        return;
    }
    for i in 0..36 {
        if name == "long-moving" {
            long_lights(r, 0.025 * f64::from(i));
        }
        let _ = r.take_gpu_timings();
        let t = Instant::now();
        shot(
            r,
            if name == "short" {
                frame(-7.)
            } else {
                wall_frame()
            },
            None,
        );
        r.wait_idle().unwrap();
        let wall = t.elapsed().as_secs_f64() * 1000.;
        if i == 0 || i >= 12 {
            if let Some((gpu, steps)) = r.take_gpu_timings() {
                let light = steps.iter().find(|s| s.name == "light").unwrap().ms;
                let build = steps
                    .iter()
                    .find(|s| s.name == "lamp ray build")
                    .map_or(0., |s| s.ms);
                let cache = steps
                    .iter()
                    .find(|s| s.name == "lamp ray cache")
                    .map_or(0., |s| s.ms);
                writeln!(
                    samples,
                    "{name},{i},{wall:.6},{gpu:.6},{light:.6},{build:.6},{cache:.6}"
                )
                .unwrap();
            }
        }
    }
}
