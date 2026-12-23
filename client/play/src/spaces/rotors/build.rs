//! 建一种巨构会转的部分：方块当场放好，各档网格在后台算。
use super::{Cells, Levels, Look, Part};
use mw_landmark::detail::STEPS;
use mw_mod_structure::Turning;
use mw_scene::voxel::ChunkMesh;
use mw_space_store::Spaces;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    coord, BlockPos, Chunk, ChunkMesher, ChunkPos, FloodLight, GreedyMesher, LightEngine,
    LodMesher, Registry, World, AIR,
};
use std::collections::BTreeSet;
use std::sync::mpsc::sync_channel;
use std::sync::Arc;

/// 单独放在一片空地里算光照、建网格。
fn mesh(cells: &Cells, registry: &Registry, slots: &SlotMap) -> Levels {
    let own: BTreeSet<ChunkPos> = cells
        .iter()
        .map(|&([x, y, z], _)| BlockPos::new(coord(x), coord(y), coord(z)).chunk())
        .collect();
    let mut world = World::new();
    let around = |c: &ChunkPos| {
        let c = *c;
        (0..27).map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1))
    };
    for c in own.iter().flat_map(around).collect::<BTreeSet<_>>() {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    for &([x, y, z], id) in cells {
        world.set_block_with(BlockPos::new(coord(x), coord(y), coord(z)), id, registry);
    }
    FloodLight.update(&mut world, registry);
    let part = |c: &ChunkPos, step: i32| {
        let mesh = if step == 1 {
            let mut mesh = GreedyMesher.mesh(&world, registry, *c);
            GreedyMesher.decorate(*c, &mut mesh);
            mesh
        } else {
            LodMesher::new(step).mesh(&world, registry, *c)
        };
        ChunkMesh {
            key: [i64::from(c.x), i64::from(c.y), i64::from(c.z)],
            // 换档时同一段要当成新内容重传。
            revision: step as u64,
            // 移动的灯还不投影子。
            lamps: Vec::new(),
            opaque: mesh_part(&mesh.opaque, &**slots, None),
            translucent: mesh_part(&mesh.translucent, &**slots, None),
        }
    };
    STEPS.map(|step| own.iter().map(|c| part(c, step)).collect())
}

/// 一种巨构的全部部分，次序同 [`Turning::rotors`]。
pub(super) fn build(
    turning: &Turning,
    store: &mut Spaces,
    registry: &Arc<Registry>,
    slots: Option<&SlotMap>,
) -> Vec<Part> {
    let part = |rotor| {
        let cells = turning.cells(rotor, &**registry).unwrap_or_else(|| {
            eprintln!(
                "方块表缺 {} 会转部分 {} 的方块",
                turning.blueprint, rotor.id
            );
            Vec::new()
        });
        let key = store.create(None);
        if let Some(space) = store.get_mut(key) {
            for &([x, y, z], id) in &cells {
                space.set(BlockPos::new(coord(x), coord(y), coord(z)), id);
            }
        }
        Part {
            cells: key,
            look: begin(cells, registry.clone(), slots.cloned()),
        }
    };
    turning.rotors.iter().map(part).collect()
}

fn begin(cells: Cells, registry: Arc<Registry>, slots: Option<SlotMap>) -> Look {
    let Some(slots) = slots else {
        return Look::Failed;
    };
    let (send, done) = sync_channel(1);
    // 发不出去说明这局已经关了，没人要结果。
    let job = move || drop(send.send(mesh(&cells, &registry, &slots)));
    let thread = std::thread::Builder::new().name("rotor-mesh".into());
    match thread.spawn(job) {
        Ok(_) => Look::Building(done),
        Err(e) => {
            eprintln!("建转动部分网格的线程起不来：{e}");
            Look::Failed
        }
    }
}
