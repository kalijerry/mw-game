//! 倾斜盒子从世界网格转到渲染顶点时，六个面的取样位置应和直立时一致。

use mw_scene::voxel::models::Models;
use mw_scene::voxel::parts_spec::Templates;
use mw_scene::voxel::slots::TextureSlots;
use mw_scene::voxel::vertex::flags;
use mw_scene::voxel::world_mesh::chunk_mesh_with;
use mw_scene::voxel::MeshPart;
use mw_stream::mesh_part;
use mw_world::{
    Aabb, BlockDef, BlockPos, Chunk, ChunkMesher, GreedyMesher, PartBox, PartsShape, Registry,
    Shape, Tilt, World,
};
use std::sync::Arc;

// 单独画一个盒子，让直立时被相邻部件盖住的面也能逐角比较。
fn render(part: PartBox, emission: u8) -> MeshPart {
    let mut registry = Registry::new();
    let shape = PartsShape::new(vec![part], None).unwrap();
    let id = registry
        .register(BlockDef {
            opaque: false,
            solid: false,
            emission,
            shape: Shape::Parts(Arc::new(shape)),
            ..BlockDef::solid("test:post", 1)
        })
        .unwrap();
    let mut world = World::new();
    let pos = BlockPos::new(4, 4, 4);
    world.insert_chunk(pos.chunk(), Chunk::default());
    world.set_block(pos, id);
    let mesh = GreedyMesher.mesh(&world, &registry, pos.chunk());
    let slots = TextureSlots::from_blocks_and(&[], part.textures).unwrap();
    let slot = |id| slots.slot(id);
    let streamed = mesh_part(&mesh.opaque, &slot, None);
    let direct = chunk_mesh_with(&mesh, pos.chunk(), 1, &slot);
    assert_eq!(streamed, direct.opaque);
    assert_eq!(streamed.vertices.len(), 6 * 4);
    streamed
}

fn compare(part: PartBox, emission: u8) {
    let upright = render(
        PartBox {
            tilt: Tilt::NONE,
            ..part
        },
        emission,
    );
    let tilted = render(part, emission);
    assert_eq!(upright.indices, tilted.indices);
    assert_ne!(upright.vertices, tilted.vertices);
    for (i, (a, b)) in upright.vertices.iter().zip(&tilted.vertices).enumerate() {
        let corner = a.pos.map(|x| (x - 4.) * 32.);
        let moved = part.tilt.apply(corner).map(|x| x / 32. + 4.);
        assert_eq!(b.pos, moved);
        assert_eq!(b.normal as usize, i / 4);
        assert_ne!(b.flags & flags::FINE_UV, 0);
        assert_eq!((b.u, b.v), (a.u, a.v), "面 {} 的第 {} 个角", i / 4, i % 4);
        assert_eq!((b.tile, b.flags), (a.tile, a.flags));
    }
}

#[test]
fn wall_torches_and_lever_keep_their_faces_when_tilted() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let models = Models::from_pack(
        &templates,
        &mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap(),
        &|_| 0,
    )
    .unwrap();
    for (name, direction, emission) in [
        ("base:torch_north", 2, 14),
        ("base:torch_east", 3, 14),
        ("base:torch_south", 0, 14),
        ("base:torch_west", 1, 14),
        ("base:lever_on", 2, 0),
    ] {
        let (_, shape) = models.shapes.iter().find(|(n, _)| n == name).unwrap();
        let mut checked = 0;
        for &part in shape.boxes() {
            if part.flame || part.tilt.is_none() {
                continue;
            }
            assert_eq!(part.tilt.dir, direction, "{name}");
            compare(part, emission);
            checked += 1;
        }
        assert!(checked > 0, "{name} 应有倾斜的杆身");
    }
}

#[test]
fn a_shift_alone_preserves_an_off_center_texture_crop() {
    let part = PartBox {
        aabb: Aabb::new([1, 4, 6], [17, 26, 21]),
        textures: [1, 2, 3, 4, 5, 6],
        tilt: Tilt {
            shift: [-1, 2, 3],
            ..Tilt::NONE
        },
        glow: false,
        flame: false,
    };
    compare(part, 0);
}
