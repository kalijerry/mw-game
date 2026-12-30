//! 在正式 v2 本土生成器上测同一输入的首次和重复区块生成。
//! 运行方式见同目录 compare.py。

use mw_mod_worldext::{Generators, EXTENDED};
use mw_world::{BlockRegistry, ChunkPos, Coord};
use std::{
    hint::black_box,
    io::{self, Write},
    time::Instant,
};

const SEED: i64 = 42;

fn area(cx: Coord, cz: Coord, ys: std::ops::Range<Coord>) -> Vec<ChunkPos> {
    ys.flat_map(|y| {
        (cz - 2..cz + 2).flat_map(move |z| (cx - 2..cx + 2).map(move |x| ChunkPos::new(x, y, z)))
    })
    .collect()
}

fn cases() -> [(&'static str, Vec<ChunkPos>); 7] {
    [
        ("land", area(0, 0, 3..9)),
        ("seabed", area(-188, -54, 1..6)),
        ("caves", area(40, 40, 0..5)),
        ("negative-seam", area(-11, -23, 2..9)),
        ("cliff-seam", area(128, 36, 2..10)),
        ("empty-sky", area(-80, 60, 20..28)),
        ("below-bedrock", area(90, 70, -5..0)),
    ]
}

fn main() -> io::Result<()> {
    let dump = std::env::args().nth(1).is_some_and(|s| s == "dump");
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (name, list) in cases() {
        let generators = Generators::new(SEED).expect("登记正式生成器");
        let gen = generators.region(EXTENDED, "home").expect("选择 v2 本土");
        if dump {
            let first: Vec<_> = list.iter().map(|&pos| gen.chunk(pos)).collect();
            // 冷缓存正序与已填充缓存倒序逐块相等，包括调色板和修订号。
            for (&pos, expected) in list.iter().zip(first.iter()).rev() {
                assert_eq!(&gen.chunk(pos), expected, "{pos:?}");
            }
            let cave_blocks = ["base:stalagmite", "base:stalactite"]
                .map(|key| generators.blocks().lookup(key).expect(key));
            let crag = generators.blocks().lookup("base:crag_rock").expect("crag");
            let mut coverage = [0_usize; 3];
            for chunk in first {
                out.write_all(&chunk.revision().to_le_bytes())?;
                for (_, id) in chunk.iter() {
                    coverage[0] += usize::from(id == gen.palette.water);
                    coverage[1] += usize::from(cave_blocks.contains(&id));
                    coverage[2] += usize::from(id == crag);
                    out.write_all(&id.0.to_le_bytes())?;
                }
            }
            assert!(name != "seabed" || coverage[0] > 0, "海床样本缺少水");
            assert!(name != "caves" || coverage[1] > 0, "洞穴样本缺少石柱");
            assert!(name != "cliff-seam" || coverage[2] > 0, "崖壁样本缺少峭岩");
            eprintln!(
                "{name}: water={}, cave_columns={}, crag={}",
                coverage[0], coverage[1], coverage[2]
            );
            continue;
        }
        let measure = || {
            let start = Instant::now();
            for &pos in &list {
                black_box(gen.chunk(pos));
            }
            start.elapsed().as_secs_f64() * 1000.
        };
        let cold = measure();
        let mut warm = [0.0; 5];
        for elapsed in &mut warm {
            *elapsed = measure();
        }
        warm.sort_by(f64::total_cmp);
        writeln!(
            out,
            "{name},{},{cold:.6},{:.6},{:.6},{:.6}",
            list.len(),
            warm[2],
            warm[0],
            warm[4]
        )?;
    }
    Ok(())
}
