//! 仅供离线对照。默认在严格断言失败时报告第一处差异所在的高度。
//! 设 MW_MESH_DIFF_Y 为世界高度可主动打印一层，配合 RUST_TEST_NOCAPTURE=1 查看。
//! 只还原轴对齐的整格面，光照、遮蔽、纹理坐标和顶点顺序仍由严格断言核对。

mod faces;
mod tests;

use mw_coord::Coord;
use mw_scene::voxel::ChunkMesh;
use mw_world::{Chunk, LocalPos, AIR, CHUNK_SIZE, CHUNK_VOLUME};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

type At = [Coord; 3];
const SIDE: usize = CHUNK_SIZE as usize;

struct Change {
    pos: At,
    mark: char,
    detail: String,
}

struct Report {
    origin: At,
    changes: Vec<Change>,
    unsupported: BTreeMap<String, usize>,
}

impl Report {
    fn add(&mut self, local: At, mark: char, detail: String) {
        let pos = std::array::from_fn(|i| self.origin[i] + local[i]);
        self.changes.push(Change { pos, mark, detail });
    }

    fn blocks(&mut self, expected: &Chunk, actual: &Chunk) {
        for i in 0..CHUNK_VOLUME {
            let p = LocalPos::from_index(i);
            let (a, b) = (expected.get(p), actual.get(p));
            if a == b {
                continue;
            }
            let mark = match (a, b) {
                (_, AIR) => 'b',
                (AIR, _) => 'B',
                _ => 'T',
            };
            self.add(
                [p.x, p.y, p.z].map(Coord::from),
                mark,
                format!("方块预期 {}，实际 {}", a.0, b.0),
            );
        }
    }

    fn render(&self, level: Option<Coord>) -> String {
        let mut out = format!("区块原点 {:?}\n", self.origin);
        for (why, count) in &self.unsupported {
            writeln!(out, "未支持 {why} ×{count}").unwrap();
        }
        let Some(first) = self.changes.first() else {
            out.push_str(
                "支持范围内方块及单位面覆盖无差异。光照、遮蔽、纹理坐标和顺序另按原网格核对。",
            );
            return out;
        };
        let levels: BTreeSet<_> = self.changes.iter().map(|c| c.pos[1]).collect();
        let y = level.unwrap_or(first.pos[1]);
        let [x0, _, z0] = self.origin;
        writeln!(out, "首处差异 {:?} {}", first.pos, first.detail).unwrap();
        writeln!(out, "差异高度 {levels:?}，切片 Y={y}，向右 +X，向下 +Z").unwrap();
        out.push_str(
            ". 一致  - 缺面  + 多面  D 朝向或绕序  M 材质或标志  b 缺块  B 多块  T 类型  * 多项\n",
        );
        let mut grid = [['.'; SIDE]; SIDE];
        let slice = self.changes.iter().filter(|c| c.pos[1] == y);
        for c in slice.clone() {
            let (x, z) = ((c.pos[0] - x0) as usize, (c.pos[2] - z0) as usize);
            if x < SIDE && z < SIDE {
                let mark = &mut grid[z][x];
                *mark = if *mark == '.' { c.mark } else { '*' };
            }
        }
        for row in grid {
            out.extend(row);
            out.push('\n');
        }
        for c in slice {
            writeln!(out, "{} {:?} {}", c.mark, c.pos, c.detail).unwrap();
        }
        out
    }
}

fn compare(expected: &ChunkMesh, actual: &ChunkMesh, blocks: Option<(&Chunk, &Chunk)>) -> Report {
    assert_eq!(expected.key, actual.key, "只能对照同一区块");
    let mut report = Report {
        origin: expected.key.map(|v| v * Coord::from(CHUNK_SIZE)),
        changes: Vec::new(),
        unsupported: BTreeMap::new(),
    };
    if let Some((a, b)) = blocks {
        report.blocks(a, b);
    }
    faces::compare(&mut report, expected, actual);
    report
}

/// 仅在测试要求打印或严格比较失败时展开面。两个版本的方块由调用方共享持有。
pub(super) fn check(expected: &ChunkMesh, actual: &ChunkMesh, blocks: (&Chunk, &Chunk)) {
    let level = std::env::var("MW_MESH_DIFF_Y")
        .ok()
        .map(|s| s.parse().expect("MW_MESH_DIFF_Y 应为整数世界高度"));
    let changed = expected.opaque != actual.opaque || expected.translucent != actual.translucent;
    if changed || level.is_some() || actual.opaque.is_empty() || !std::ptr::eq(blocks.0, blocks.1) {
        let report = compare(expected, actual, Some(blocks));
        let text = report.render(level);
        eprintln!("{text}");
        assert!(
            report.changes.is_empty() && report.unsupported.is_empty(),
            "{text}"
        );
    }
    assert!(!actual.opaque.is_empty());
    assert_eq!(actual.opaque, expected.opaque);
    assert_eq!(actual.translucent, expected.translucent);
}
