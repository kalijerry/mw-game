//! 一池盖着玻璃的水。
use glam::Vec3;
use mw_graphics::Renderer;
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
pub fn upload(r: &mut Renderer) {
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

pub fn draw(r: &mut Renderer) {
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
    r.draw(&frame, &ctx, output, None).expect("绘制");
}
