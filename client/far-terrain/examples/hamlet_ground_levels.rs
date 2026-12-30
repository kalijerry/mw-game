//! 输出合成村落草地细网格和地标粗网格在同一位置的顶面高度。
//! 从仓库根运行 `cargo run --locked --manifest-path client/Cargo.toml -p mw-far-terrain --example hamlet_ground_levels`。
//! 按当前投票规则推导，整平格 Y 除以 4 余 0、1、2、3 时，
//! 步长 2 相对细网格的差应为 +1、0、+1、0，步长 4 应为 -1、+2、+1、0。
//! 找不到覆盖采样点的顶面时，相应列显示 `missing`。

use mw_far_terrain::hamlet_cells;
use mw_hamlet::{block_at, Cell, Site, BLOCKS, RADIUS};
use mw_landmark::{detail::STEPS, Cells};
use mw_world::{
    coord, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkMesher, ChunkPos, Coord, Face,
    FloodLight, GreedyMesher, LightEngine, LodMesher, Registry, World, AIR, CHUNK_SIZE,
};
use mw_worldgen::Palette;
use std::collections::BTreeSet;

// 取完全位于草地内的 4×4 粗格，避开井、房屋和整平边缘。
const SAMPLE_CELL: [Coord; 2] = [152, 160];
const SAMPLE_OFFSET: [f32; 2] = [0.25, 0.5];

fn main() {
    let mut registry = Registry::new();
    Palette::register(&mut registry).expect("注册地形方块");
    for name in BLOCKS.into_iter().skip(1) {
        if registry.lookup(name).is_none() {
            registry
                .register(BlockDef::solid(name, 1))
                .expect("注册其余村落方块");
        }
    }

    println!("x,z,site_y,y_mod_4,step,mesh_top_y,delta_from_fine");
    for phase in 0..coord(STEPS[2]) {
        let site = Site {
            cell: [0, 0],
            x: 160,
            y: 64 + phase,
            z: 160,
        };
        let [x0, z0] = SAMPLE_CELL;
        let step = coord(STEPS[2]);
        assert!((x0..x0 + step).all(|x| (z0..z0 + step).all(|z| {
            block_at(&site, x, site.y, z) == Some(Cell::Grass)
                && (1..=8).all(|dy| block_at(&site, x, site.y + dy, z) == Some(Cell::Air))
        })));
        let sample = BlockPos::new(x0 + 1, site.y, z0 + 1);
        let near = near_cells(&site, &registry);
        let far = hamlet_cells(&site, &registry);
        let fine = top_y(&near, &registry, &GreedyMesher, sample);
        print_level(sample, STEPS[0], fine, fine);
        for step in STEPS.into_iter().skip(1) {
            let coarse = top_y(&far, &registry, &LodMesher::new(step), sample);
            print_level(sample, step, coarse, fine);
        }
    }
}

fn near_cells(site: &Site, registry: &Registry) -> Cells {
    let ids = BLOCKS.map(|name| registry.lookup(name).expect("村落方块已注册"));
    let mut cells = Vec::new();
    let height = coord(CHUNK_SIZE);
    for y in site.y - height..=site.y + height {
        for z in site.z - RADIUS..=site.z + RADIUS {
            for x in site.x - RADIUS..=site.x + RADIUS {
                if let Some(cell) = block_at(site, x, y, z).filter(|&cell| cell != Cell::Air) {
                    cells.push((BlockPos::new(x, y, z), ids[cell as usize]));
                }
            }
        }
    }
    cells
}

fn top_y(
    cells: &Cells,
    registry: &Registry,
    mesher: &dyn ChunkMesher,
    sample: BlockPos,
) -> Option<f32> {
    // 和远景地标一样，给实体区块留一圈已加载的空气。
    let own: BTreeSet<_> = cells.iter().map(|(at, _)| at.chunk()).collect();
    let around = own.iter().flat_map(|c| {
        (0..27).map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1))
    });
    let mut world = World::new();
    for chunk in around.collect::<BTreeSet<_>>() {
        world.insert_chunk(chunk, Chunk::filled(AIR));
    }
    for &(at, id) in cells {
        world.set_block_with(at, id, registry);
    }
    FloodLight.update(&mut world, registry);

    let column = sample.chunk();
    let local = sample.local();
    let xz = [
        f32::from(local.x) + SAMPLE_OFFSET[0],
        f32::from(local.z) + SAMPLE_OFFSET[1],
    ];
    let face = Face::ALL.iter().position(|&f| f == Face::PosY).unwrap() as u8;
    let mut top = None;
    // 地面刚好跨区块高度边界时，粗顶面可能来自下一层或上一层。
    for chunk in own
        .into_iter()
        .filter(|c| c.x == column.x && c.z == column.z)
    {
        let mesh = mesher.mesh(&world, registry, chunk).opaque;
        for tri in mesh.indices.chunks_exact(3) {
            let vertices = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
            let [a, b, c] = vertices.map(|v| v.pos);
            if vertices.iter().all(|v| v.face == face)
                && a[1] == b[1]
                && a[1] == c[1]
                && covers(xz, [a, b, c])
            {
                let y = chunk.origin().y as f32 + a[1];
                top = Some(top.map_or(y, |previous: f32| previous.max(y)));
            }
        }
    }
    top
}

fn covers(point: [f32; 2], triangle: [[f32; 3]; 3]) -> bool {
    let [a, b, c] = triangle.map(|[x, _, z]| [x, z]);
    let cross = |[ax, az]: [f32; 2], [bx, bz]: [f32; 2], [px, pz]: [f32; 2]| {
        (bx - ax) * (pz - az) - (bz - az) * (px - ax)
    };
    let area = cross(a, b, c);
    area != 0.
        && [cross(a, b, point), cross(b, c, point), cross(c, a, point)]
            .into_iter()
            .all(|side| side * area >= 0.)
}

fn print_level(sample: BlockPos, step: i32, top: Option<f32>, fine: Option<f32>) {
    let phase = sample.y.rem_euclid(coord(STEPS[2]));
    let x = sample.x as f64 + f64::from(SAMPLE_OFFSET[0]);
    let z = sample.z as f64 + f64::from(SAMPLE_OFFSET[1]);
    let height = top.map_or_else(|| "missing".to_owned(), |y| format!("{y}"));
    let delta = top.zip(fine).map_or_else(
        || "missing".to_owned(),
        |(y, near)| format!("{:+}", y - near),
    );
    println!("{x},{z},{},{phase},{step},{height},{delta}", sample.y);
}
