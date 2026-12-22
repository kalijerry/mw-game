//! 流体网格：表面高度随液位变化，四个顶角的高度取共用该角的同类流体格的平均，
//! 相邻格之间表面连续、不留缝，所以流体内部相邻面不需要输出。

use crate::block::{BlockId, AIR};
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::face::Sampler;
use crate::fluid::level_height;
use crate::fluid_def::FluidInfo;
use crate::mesh::{ChunkMesh, MeshData, Vertex, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};

/// `home` 这个区块看到的 `pos`，还没载入时为 `None`。邻区块按 [`crate::CoarseView`] 读作空气时，
/// 这里仍读真实方块。
fn seen(s: &Sampler, pos: BlockPos, home: ChunkPos) -> Option<BlockId> {
    match s.block(pos) {
        AIR if pos.chunk() != home => s.world.real_block(pos),
        id => Some(id),
    }
}

fn same(s: &Sampler, pos: BlockPos, home: ChunkPos, kind: u8) -> Option<FluidInfo> {
    let id = seen(s, pos, home)?;
    s.registry.fluid(id).filter(|f| f.kind == kind)
}

/// 顶面在 (cx, cz) 角（0 或 1）的高度。
fn corner_height(s: &Sampler, pos: BlockPos, info: FluidInfo, cx: i32, cz: i32) -> f32 {
    let home = pos.chunk();
    let (sx, sz) = (2 * cx - 1, 2 * cz - 1);
    let (mut sum, mut n) = (0.0, 0);
    for d in [[0, 0], [sx, 0], [0, sz], [sx, sz]] {
        let p = pos.offset([d[0], 0, d[1]]);
        if let Some(f) = same(s, p, home, info.kind) {
            if same(s, p.offset([0, 1, 0]), home, info.kind).is_some() {
                return 1.0;
            }
            sum += level_height(f.level);
            n += 1;
        }
    }
    sum / n.max(1) as f32
}

/// 顶面在 (cx, cz) 角往哪边流：x、z 两个方向每格低下去多少。共用这个角的格子算出来都一样，
/// 流向因此连续。没有同类流体的格子不算，静水为零。
fn corner_flow(s: &Sampler, pos: BlockPos, info: FluidInfo, cx: i32, cz: i32) -> [f32; 2] {
    let home = pos.chunk();
    let height = |dx: i32, dz: i32| {
        let p = pos.offset([cx - 1 + dx, 0, cz - 1 + dz]);
        let level = same(s, p, home, info.kind)?.level;
        // 上面有水落下来的是水柱，整格高。上面是静水的不算，否则玻璃压着的水池也会流。
        let full =
            same(s, p.offset([0, 1, 0]), home, info.kind).is_some_and(|above| !above.is_source());
        Some(if full { 1. } else { level_height(level) })
    };
    let side = |a: Option<f32>, b: Option<f32>| match (a, b) {
        (Some(a), Some(b)) => Some((a + b) / 2.),
        (a, b) => a.or(b),
    };
    let [[a, b], [c, d]] = [0, 1].map(|dz| [0, 1].map(|dx| height(dx, dz)));
    let fall = |from: Option<f32>, to: Option<f32>| from.zip(to).map_or(0., |(f, t)| f - t);
    [fall(side(a, c), side(b, d)), fall(side(a, b), side(c, d))]
}

pub(crate) fn mesh_cell(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    info: FluidInfo,
    out: &mut ChunkMesh,
) {
    let Some(kind) = s.registry.fluid_kind(info.kind) else {
        return;
    };
    let heights =
        [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[cx, cz]| corner_height(s, pos, info, cx, cz));
    let h = |cx: i32, cz: i32| heights[(cx + 2 * cz) as usize];
    let mesh: &mut MeshData = if kind.translucent {
        &mut out.translucent
    } else {
        &mut out.opaque
    };
    let mut flags = 0;
    if kind.emission > 0 {
        flags |= FLAG_EMISSIVE;
    }
    let tint = s.tint.at(pos);
    for (fi, &face) in Face::ALL.iter().enumerate() {
        let front = pos.neighbor(face);
        let n = match seen(s, front, pos.chunk()) {
            Some(n) => n,
            None if matches!(face, Face::PosY | Face::NegY) => AIR,
            // 加载范围的边上不画侧面：那边多半还是水，画了就是立在海面上的一道黑线。
            None => continue,
        };
        if s.registry.is_opaque(n) || same(s, front, pos.chunk(), info.kind).is_some() {
            continue;
        }
        let l = s.light(front);
        let (sky, block) = ((l.sky as u32 * 17) as u8, (l.block as u32 * 17) as u8);
        let (nrm, u, v) = face.axes();
        let base = mesh.vertices.len() as u32;
        for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let mut c = [0i32; 3];
            for a in 0..3 {
                c[a] = (if nrm[a] > 0 { 1 } else { 0 }) * nrm[a].abs() + u[a] * du + v[a] * dv;
            }
            let top = if face == Face::NegY {
                0.0
            } else if c[1] == 1 {
                h(c[0], c[2])
            } else {
                0.0
            };
            let fl = if face == Face::PosY {
                flags | FLAG_LIQUID_SURFACE
            } else {
                flags
            };
            mesh.vertices.push(Vertex {
                pos: [
                    (local[0] + c[0]) as f32,
                    local[1] as f32 + top,
                    (local[2] + c[2]) as f32,
                ],
                uv: match face {
                    Face::PosY => corner_flow(s, pos, info, c[0], c[2]),
                    Face::NegY => [du as f32, dv as f32],
                    _ => [du as f32, top],
                },
                face: fi as u8,
                texture: kind.texture,
                ao: 0,
                sky_light: sky,
                block_light: block,
                tint,
                flags: fl,
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}
