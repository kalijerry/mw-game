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

fn region_mean(px: &[u8], x0: u32, x1: u32, y0: u32, y1: u32) -> f64 {
    let mut sum = 0.0;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * SIZE[0] + x) * 4) as usize;
            sum += 0.2126 * f64::from(px[i])
                + 0.7152 * f64::from(px[i + 1])
                + 0.0722 * f64::from(px[i + 2]);
            count += 1;
        }
    }
    sum / count.max(1) as f64
}

fn setup(behind_lamps: bool, flat_alloy: bool) -> Option<Renderer> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.enable_voxels(&load_tiles(flat_alloy), &ShaderPack::builtin_top())
        .expect("enable");
    r.time_of_day = 0.45;
    let (mesh, cells, mats) = build_scene(behind_lamps);
    let (v, dev) = r.voxels().expect("voxels");
    v.upload(dev, &[mesh]);
    let mut grid = r.grid_writer().expect("grid");
    grid.set_materials(mats);
    grid.set([0; 3], &cells);
    Some(r)
}

#[test]
fn offscreen_lamps_reflect_brightly_on_stellar_alloy_wall() {
    let (Some(mut dark), Some(mut lit)) = (setup(false, false), setup(true, false)) else {
        return;
    };
    let (eye, fwd) = (Vec3::new(7.5, 3.2, 4.0), Vec3::new(0.0, -0.05, 1.0));
    let dark_mean = region_mean(&render_rgb(&mut dark, eye, fwd), 125, 195, 70, 108);
    let lit_mean = region_mean(&render_rgb(&mut lit, eye, fwd), 125, 195, 70, 108);
    assert!(
        lit_mean > dark_mean + 20.0,
        "offscreen lamps crushed in alloy reflection: dark={dark_mean:.2} lit={lit_mean:.2}"
    );
}

#[test]
fn alloy_floor_reflection_matches_flat_surface_without_striping_or_blotches() {
    let (Some(mut r), Some(mut ref_r)) = (setup(false, false), setup(false, true)) else {
        return;
    };
    let (eye, fwd) = (Vec3::new(7.5, 3.2, 4.0), Vec3::new(0.0, -0.05, 1.0));
    let (px, ref_px) = (
        render_rgb(&mut r, eye, fwd),
        render_rgb(&mut ref_r, eye, fwd),
    );
    // Row-by-row floor reflection must track a uniform alloy reference without barcode tearing.
    let max_row_diff = (132..164)
        .map(|y| {
            (region_mean(&px, 130, 190, y, y + 1) - region_mean(&ref_px, 130, 190, y, y + 1)).abs()
        })
        .fold(0.0f64, f64::max);
    assert!(
        max_row_diff < 12.0,
        "alloy floor diverges from uniform reference (max row diff {max_row_diff:.2})"
    );
    let _ = render_rgb(&mut r, eye, Vec3::new(0.45, -0.05, 0.89));
    let back_px = render_rgb(&mut r, eye, fwd);
    let (before, after) = (
        region_mean(&px, 110, 210, 60, 108),
        region_mean(&back_px, 110, 210, 60, 108),
    );
    assert!(
        (before - after).abs() < 8.0 && after > 30.0,
        "alloy wall unstable after turn: before={before:.2} after={after:.2}"
    );
}

/// 太阳照着的合金地面映在合金墙上：按它映着天空算，不像刷了漆那样自己受光、亮成一块。
#[test]
fn sunlit_alloy_is_not_a_bright_patch_in_its_neighbour() {
    let Some(mut r) = setup(false, false) else {
        return;
    };
    let mut seen = |metal| {
        let mut materials = build_scene(false).2;
        materials[usize::from(ALLOY)].metal = metal;
        r.grid_writer().expect("grid").set_materials(materials);
        let (eye, fwd) = (Vec3::new(7.5, 5.5, 8.0), Vec3::new(0.0, -0.4, 1.0));
        region_mean(&render_rgb(&mut r, eye, fwd), 110, 210, 100, 140)
    };
    let (painted, metal) = (seen(0), seen(15));
    assert!(metal < painted - 20.0, "刷漆 {painted:.2}，金属 {metal:.2}");
}
