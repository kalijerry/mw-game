//! 按索引收集整格矩形的两半，再展开到单位面。三角形不要求相邻，也不要求固定对角线。

use super::{At, Report};
use mw_scene::voxel::vertex::flags;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};
use mw_world::CHUNK_SIZE;
use std::collections::{BTreeMap, BTreeSet};

const DIRECTIONS: [&str; 6] = ["+X", "-X", "+Y", "-Y", "+Z", "-Z"];

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Surface {
    normal: u8,
    reversed: bool,
    tile: u16,
    flags: u8,
}

impl Surface {
    fn axis(self) -> usize {
        usize::from(self.normal / 2)
    }

    fn describe(self, count: usize) -> String {
        let dir = DIRECTIONS[self.normal as usize];
        let winding = if self.reversed { "反绕序" } else { "" };
        format!(
            "{dir}{winding} 材质 {} 标志 {} ×{count}",
            self.tile, self.flags
        )
    }
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Rectangle {
    lo: At,
    hi: At,
    surface: Surface,
}

// 每个直角三角形恰好缺一个角。只有缺角相对的两片才能拼成一个矩形。
fn triangle(v: [ChunkVertex; 3]) -> Result<(Rectangle, usize), &'static str> {
    let first = v[0];
    if first.normal >= 6 || first.flags & (flags::FINE_UV | flags::LIQUID) != 0 {
        return Err("斜面、模型或液面");
    }
    for corner in v {
        if (corner.normal, corner.tile, corner.flags) != (first.normal, first.tile, first.flags) {
            return Err("顶点朝向或材质不统一");
        }
        if corner
            .pos
            .iter()
            .any(|&p| !(0.0..=CHUNK_SIZE as f32).contains(&p) || p.fract() != 0.)
        {
            return Err("非整格或越界顶点");
        }
    }
    let p = v.map(|c| c.pos.map(|v| v as mw_coord::Coord));
    let lo = std::array::from_fn(|k| p[0][k].min(p[1][k]).min(p[2][k]));
    let hi = std::array::from_fn(|k| p[0][k].max(p[1][k]).max(p[2][k]));
    let n = usize::from(first.normal / 2);
    let (u, w) = ((n + 1) % 3, (n + 2) % 3);
    if lo[n] != hi[n] {
        return Err("不在法线对应的平面上");
    }
    let mut corners = 0u8;
    for at in p {
        if (at[u] != lo[u] && at[u] != hi[u]) || (at[w] != lo[w] && at[w] != hi[w]) {
            return Err("非矩形三角形");
        }
        let index = u8::from(at[u] == hi[u]) + 2 * u8::from(at[w] == hi[w]);
        corners |= 1 << index;
    }
    if corners.count_ones() != 3 {
        return Err("退化三角形");
    }
    let cross =
        (p[1][u] - p[0][u]) * (p[2][w] - p[0][w]) - (p[1][w] - p[0][w]) * (p[2][u] - p[0][u]);
    let surface = Surface {
        normal: first.normal,
        reversed: (cross > 0) != first.normal.is_multiple_of(2),
        tile: first.tile,
        flags: first.flags,
    };
    let missing = (15 ^ corners).trailing_zeros() as usize;
    Ok((Rectangle { lo, hi, surface }, missing))
}

// 以单位面的最小角和轴为键。正反面在同一平面上，便于直接标出朝向错误。
type Counts = BTreeMap<Surface, usize>;
type Coverage = BTreeMap<(At, usize), Counts>;

fn expand(part: &MeshPart, side: &str, layer: &str, report: &mut Report) -> Coverage {
    let mut halves: BTreeMap<Rectangle, [usize; 4]> = BTreeMap::new();
    let mut coverage = Coverage::new();
    let mut skip = |why: &str| {
        let key = format!("{side} {layer} {why}");
        *report.unsupported.entry(key).or_default() += 1;
    };
    let mut triangles = part.indices.chunks_exact(3);
    for ids in &mut triangles {
        let [a, b, c] = [ids[0], ids[1], ids[2]].map(|i| part.vertices.get(i as usize));
        let (Some(&a), Some(&b), Some(&c)) = (a, b, c) else {
            skip("顶点索引越界");
            continue;
        };
        match triangle([a, b, c]) {
            Ok((rect, missing)) => halves.entry(rect).or_default()[missing] += 1,
            Err(why) => skip(why),
        }
    }
    if !triangles.remainder().is_empty() {
        skip("索引不足三个");
    }
    for (rect, count) in halves {
        let pairs = count[0].min(count[3]) + count[1].min(count[2]);
        if pairs * 2 != count.iter().sum::<usize>() {
            skip("三角形未配对");
        }
        if pairs == 0 {
            continue;
        }
        let axis = rect.surface.axis();
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for a in rect.lo[u]..rect.hi[u] {
            for b in rect.lo[v]..rect.hi[v] {
                let mut at = rect.lo;
                at[u] = a;
                at[v] = b;
                let counts = coverage.entry((at, axis)).or_default();
                *counts.entry(rect.surface).or_default() += pairs;
            }
        }
    }
    coverage
}

fn describe(counts: &Counts) -> String {
    if counts.is_empty() {
        return "无".into();
    }
    counts
        .iter()
        .map(|(s, &n)| s.describe(n))
        .collect::<Vec<_>>()
        .join("，")
}

fn symbol(want: &Counts, got: &Counts) -> char {
    let dirs = |m: &Counts| {
        m.keys()
            .map(|s| (s.normal, s.reversed))
            .collect::<BTreeSet<_>>()
    };
    if got.is_empty() {
        '-'
    } else if want.is_empty() {
        '+'
    } else if dirs(want) != dirs(got) {
        'D'
    } else if want.keys().ne(got.keys()) {
        'M'
    } else if want.values().sum::<usize>() > got.values().sum::<usize>() {
        '-'
    } else {
        '+'
    }
}

pub(super) fn compare(report: &mut Report, expected: &ChunkMesh, actual: &ChunkMesh) {
    for (layer, before, after) in [
        ("不透明层", &expected.opaque, &actual.opaque),
        ("透明层", &expected.translucent, &actual.translucent),
    ] {
        let a = expand(before, "预期", layer, report);
        let b = expand(after, "实际", layer, report);
        let empty = Counts::new();
        for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
            let want = a.get(key).unwrap_or(&empty);
            let got = b.get(key).unwrap_or(&empty);
            if want == got {
                continue;
            }
            let surface = want
                .keys()
                .chain(got.keys())
                .find(|&s| want.get(s) != got.get(s))
                .unwrap();
            let (mut pos, axis) = *key;
            if surface.normal.is_multiple_of(2) {
                pos[axis] -= 1;
            }
            report.add(
                pos,
                symbol(want, got),
                format!("{layer} 预期 {}，实际 {}", describe(want), describe(got)),
            );
        }
    }
}
