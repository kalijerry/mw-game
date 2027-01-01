//! 实际体素线段穿过半砖、围栏、灯框和彩玻璃，复拍同一块白板。
use glam::Vec3;
use mw_graphics::grid::{
    cell, links, LampLook, LampPart, Material, ShapeBox, CELLS, LAMP_GLASS, LAMP_ONLY, LEAFY,
    SHAPED,
};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::voxel::LampStyle;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::lamps::Lamp;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

fn slab(part: &mut MeshPart, y: f32, [x0, z0, x1, z1]: [f32; 4]) {
    let base = part.vertices.len() as u32;
    for (x, z) in [(x0, z0), (x0, z1), (x1, z1), (x1, z0)] {
        part.vertices.push(ChunkVertex {
            pos: [x, y, z],
            normal: 2,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 0,
            sky_light: 0,
            ao: 0,
            flags: 0,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

fn lamp(at: [f32; 3]) -> Lamp {
    Lamp {
        panel: [0; 2],
        at,
        color: [255, 252, 248],
        level: 14,
        side: [0; 3],
    }
}

fn floor() -> ChunkMesh {
    let mut opaque = MeshPart::default();
    slab(&mut opaque, 1., [0., 0., 16., 16.]);
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque,
        lamps: vec![lamp([7.5, 6.5, 7.5])],
        ..Default::default()
    }
}

fn grid(r: &mut Renderer, kind: u32) {
    let mut grid = r.grid_writer().expect("影视档要网格");
    let block = Material {
        tiles: [3; 6],
        albedo: [144; 3],
        ..Default::default()
    };
    let shape = |min, max, arm| ShapeBox {
        min,
        max,
        arm,
        tiles: [1; 6],
    };
    let slab = vec![shape([0; 3], [32, 16, 32], None)];
    let fence = vec![
        shape([13, 0, 13], [19, 32, 19], None),
        shape([19, 11, 14], [32, 15, 18], Some(0)),
    ];
    let lamp = LampLook {
        color: [255; 3],
        parts: [
            Some(LampPart {
                min: [7; 3],
                max: [25; 3],
                glow: true,
            }),
            Some(LampPart {
                min: [0, 2, 12],
                max: [32, 5, 20],
                glow: false,
            }),
        ],
    };
    let frame = vec![
        shape([0, 2, 12], [32, 5, 20], None),
        shape([0, 23, 12], [32, 26, 20], None),
    ];
    grid.set_shaped_materials(
        vec![
            Material::default(),
            block,
            Material {
                shape: Some(0),
                ..block
            },
            Material {
                shape: Some(1),
                ..block
            },
            Material {
                lamp: Some(lamp),
                shape: Some(2),
                emission: 14,
                ..block
            },
        ],
        vec![slab, fence, frame],
    );
    let mut cells = [0; CELLS];
    cells[7 + 7 * 16 + 4 * 256] = kind;
    grid.set([0; 3], &cells);
}

fn draw(r: &mut Renderer, path: Option<&std::path::Path>) {
    let frame = Frame {
        up: Vec3::Y,
        eye: Vec3::new(8., 10., -2.).into(),
        forward: Vec3::new(0., -0.86, 0.94).normalize(),
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, path).expect("绘制");
}
fn shot(r: &mut Renderer, kind: u32) -> Vec<[u8; 3]> {
    grid(r, kind);
    let path = std::env::temp_dir().join(format!("mw-light-shapes-{}.png", std::process::id()));
    draw(r, None);
    draw(r, Some(&path));
    let file = std::fs::File::open(&path).expect("截图");
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("PNG");
    let _ = std::fs::remove_file(path);
    data[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

#[test]
fn cinema_shadows_respect_boxes_and_transmission() {
    let Ok(mut r) = Renderer::offscreen([320, 180], false) else {
        return;
    };
    let mut tiles = TileSet::placeholder(4);
    for pixel in tiles.layers[3].chunks_exact_mut(4) {
        pixel.copy_from_slice(&[184, 48, 46, 88]);
    }
    r.enable_voxels(&tiles, &ShaderPack::builtin_for(Tier::Cinema))
        .unwrap();
    r.time_of_day = 0.;
    let (v, device) = r.voxels().unwrap();
    assert_eq!(v.tier(), Tier::Cinema);
    v.upload(device, &[floor()]);
    let plain = shot(&mut r, 0);
    let darker = |image: &[[u8; 3]]| {
        plain
            .iter()
            .zip(image)
            .filter(|(a, b)| a[0] > b[0].saturating_add(20))
            .count()
    };
    let half = darker(&shot(&mut r, cell(2, 0, 0) | SHAPED));
    let post = darker(&shot(&mut r, cell(3, 0, 0) | SHAPED));
    let linked = darker(&shot(&mut r, cell(3, 0, 0) | SHAPED | links(1)));
    let frame = darker(&shot(&mut r, cell(4, 0, 0) | LAMP_ONLY));
    assert!(half > linked && linked > post && post > 0);
    assert!(frame > 0 && frame < half);
    let glass = cell(1, 0, 0) | LEAFY | LAMP_GLASS;
    let red = shot(&mut r, glass);
    assert!(red != plain, "透光必须保留彩玻璃的颜色");
    let clear = shot(&mut r, 0);
    assert_eq!(darker(&clear), 0, "移除细节后须恢复原先的区块摘要");
    let red = shot(&mut r, glass);
    r.voxels().unwrap().0.set_lamp_style(LampStyle {
        saturation: 0,
        ..Default::default()
    });
    let grey = shot(&mut r, glass);
    assert!(
        red.iter()
            .zip(&grey)
            .filter(|(a, b)| a[0] > b[0] && a[1] < b[1])
            .count()
            > 20
    );
}
