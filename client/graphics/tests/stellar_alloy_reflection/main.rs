//! Regression tests for Issue #3230: reflective alloy block continuity, off-screen lamp visibility,
//! and reflection stability across adjacent blocks and camera rotation.
//! Automatically skips when no offscreen GPU adapter is available.
use glam::{DVec3, Vec3};
use mw_graphics::grid::{cell, Material, CELLS};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::glow::Glow;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
mod region_mean_ops;

const ALLOY: u16 = 1;
const CERAMIC: u16 = 2;
const LAMP: u16 = 3;
const MARBLE: u16 = 4;
const BRICK: u16 = 5;
const SIZE: [u32; 2] = [320, 180];

fn load_rgba(dir: &Path, name: &str) -> Vec<u8> {
    let file = std::fs::File::open(dir.join(format!("{name}.png"))).expect(name);
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png info");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("png frame");
    buf.truncate(info.buffer_size());
    buf
}

fn load_tiles(flat_alloy: bool) -> TileSet {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default/textures/block");
    let mut layers = vec![[180, 180, 180, 255].repeat(256)];
    let mut surfaces = vec![Surface::default()];
    let mut push = |name: &str, emission: f32, custom: Option<Vec<u8>>| {
        layers.push(load_rgba(&dir, name));
        let map = custom.unwrap_or_else(|| load_rgba(&dir, &format!("{name}_m")));
        let glow = Glow {
            emission,
            ..Default::default()
        };
        surfaces.push(Surface::new(Some(map), 1, 1, glow));
    };
    let flat = flat_alloy.then(|| [198, 255, 0, 255].repeat(256));
    push("deco_stellar_alloy_block", 0.0, flat);
    push("deco_star_ceramic_block", 0.0, None);
    push("deco_star_lamp", 14.0, None);
    push("marble", 0.0, None);
    push("brick", 0.0, None);
    TileSet {
        size: 16,
        layers,
        surfaces,
    }
}

fn add_box(out: &mut MeshPart, lo: Vec3, tile: u16, block: u8, flg: u8) {
    let hi = lo + Vec3::ONE;
    let c = [
        [lo.x, lo.y, hi.z],
        [hi.x, lo.y, hi.z],
        [hi.x, hi.y, hi.z],
        [lo.x, hi.y, hi.z],
        [lo.x, lo.y, lo.z],
        [hi.x, lo.y, lo.z],
        [hi.x, hi.y, lo.z],
        [lo.x, hi.y, lo.z],
    ];
    let faces: [([usize; 4], u8); 6] = [
        ([0, 1, 2, 3], 4),
        ([5, 4, 7, 6], 5),
        ([1, 5, 6, 2], 0),
        ([4, 0, 3, 7], 1),
        ([3, 2, 6, 7], 2),
        ([4, 5, 1, 0], 3),
    ];
    let uv = [[0, 1], [1, 1], [1, 0], [0, 0]];
    for (idx, normal) in faces {
        let base = out.vertices.len() as u32;
        for (k, v) in idx.into_iter().enumerate() {
            out.vertices.push(ChunkVertex {
                pos: c[v],
                normal,
                tile,
                sky_light: 255,
                u: uv[k][0],
                v: uv[k][1],
                block_light: block,
                ao: 0,
                flags: flg,
            });
        }
        out.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i: u32| base + i));
    }
}

fn build_scene(behind_lamps: bool) -> (ChunkMesh, [u32; CELLS], Vec<Material>) {
    let mut part = MeshPart::default();
    let mut cells = [cell(0, 15, 0); CELLS];
    let mut put = |x: i32, y: i32, z: i32, mat: u16, bl: u8| {
        cells[(x + z * 16 + y * 256) as usize] = cell(mat, 15, bl);
        let flg = if mat == LAMP { flags::EMISSIVE } else { 0 };
        add_box(
            &mut part,
            Vec3::new(x as f32, y as f32, z as f32),
            mat,
            bl * 17,
            flg,
        );
    };
    for x in 0..16 {
        for z in 0..16 {
            let mat = if (3..13).contains(&x) && (6..13).contains(&z) {
                ALLOY
            } else if z == 5 || z == 13 {
                CERAMIC
            } else {
                MARBLE
            };
            put(x, 0, z, mat, 6);
        }
    }
    for x in 2i32..14 {
        for y in 1i32..7 {
            let is_lamp = (x == 3 || x == 12) && (y == 2 || y == 4) || (x == 7 && y == 5);
            let is_cer = y == 6 || x == 2 || x == 13;
            let mat = if is_lamp {
                LAMP
            } else if is_cer {
                CERAMIC
            } else {
                ALLOY
            };
            put(x, y, 12, mat, if is_lamp { 15 } else { 8 });
        }
    }
    for x in 5i32..11 {
        for y in 1i32..5 {
            let mat = if behind_lamps { LAMP } else { BRICK };
            put(x, y, 1, mat, if behind_lamps { 15 } else { 0 });
        }
    }
    let mat = |albedo, emission, tile| Material {
        albedo,
        emission,
        tiles: [tile; 6],
        ..Default::default()
    };
    let materials = vec![
        Material::default(),
        mat([183, 142, 77], 0, ALLOY),
        mat([126, 133, 177], 0, CERAMIC),
        mat([255, 224, 150], 14, LAMP),
        mat([229, 227, 230], 0, MARBLE),
        mat([155, 82, 68], 0, BRICK),
    ];
    let mesh = ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: part,
        ..Default::default()
    };
    (mesh, cells, materials)
}

fn render_rgb(r: &mut Renderer, eye: Vec3, forward: Vec3) -> Vec<u8> {
    static SHOTS: AtomicU32 = AtomicU32::new(0);
    let id = SHOTS.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mw-alloy-{}-{id}.png", std::process::id()));
    let frame = Frame {
        eye: DVec3::from(eye),
        forward: forward.normalize(),
        up: Vec3::Y,
        seconds: 1.0,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 0.0,
    };
    for i in 0..3 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, (i == 2).then_some(path.as_path()))
            .expect("draw");
    }
    let file = std::fs::File::open(&path).expect("png");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("decode");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("frame");
    let _ = std::fs::remove_file(path);
    buf.truncate(info.buffer_size());
    buf
}
