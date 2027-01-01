//! 复用同一个只读存档，按顺序输出各个编辑区。批量使用 @ 行标记每段边界。

use super::{Bounds, KEY};
use anyhow::{ensure, Context, Result};
use mw_network::save_read::{block_registry, validate_save_metadata};
use mw_save::{read_world_meta, ChunkStore, DirStore};
use mw_world::{BlockPos, ChunkPos, Coord, AIR};
use std::io::{self, Write};
use std::path::Path;

fn selection(line: &str, bounds: Bounds) -> Result<[Coord; 6]> {
    let selection: Vec<Coord> = line
        .split_whitespace()
        .map(|v| v.parse())
        .collect::<Result<_, _>>()?;
    let selection: [Coord; 6] = selection.try_into().ok().context("需要六个边界坐标")?;
    let [x0, y0, z0, x1, y1, z1] = selection;
    ensure!(
        bounds.contains(x0, z0)
            && bounds.contains(x1, z1)
            && x0 <= x1
            && z0 <= z1
            && 0 <= y0
            && y0 <= y1
            && y1 < 384,
        "导出区域越界或两角顺序无效"
    );
    Ok(selection)
}

fn write_box(
    store: &mut DirStore,
    names: &[String],
    [x0, y0, z0, x1, y1, z1]: [Coord; 6],
    out: &mut impl Write,
) -> Result<()> {
    let (cx0, cy0, cy1) = (x0 >> 4, y0 >> 4, y1 >> 4);
    for cz in (z0 >> 4)..=(z1 >> 4) {
        let mut row = Vec::new();
        for cx in cx0..=(x1 >> 4) {
            let mut column = Vec::new();
            for cy in cy0..=cy1 {
                let chunk = store.get(ChunkPos::new(cx, cy, cz))?;
                ensure!(chunk.is_some() || cy > 4, "地面区块缺失");
                if let Some(chunk) = chunk {
                    column.push((cy, chunk));
                }
            }
            row.push(column);
        }
        for z in z0.max(cz * 16)..=z1.min(cz * 16 + 15) {
            for x in x0..=x1 {
                for (cy, chunk) in &row[((x >> 4) - cx0) as usize] {
                    for y in y0.max(cy * 16)..=y1.min(cy * 16 + 15) {
                        let id = chunk.get(BlockPos::new(x, y, z).local());
                        if id != AIR {
                            let name = names.get(id.0 as usize).context("未知方块")?;
                            writeln!(out, "{x} {y} {z} {name}")?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

pub(super) fn run(dir: &Path, boxes: impl IntoIterator<Item = String>, batch: bool) -> Result<()> {
    let _lock = mw_migrate::SaveLock::acquire(dir)?;
    let meta = read_world_meta(dir)?;
    validate_save_metadata(dir, &meta)?;
    let bounds = Bounds::from_meta(&meta)?;
    let boxes = boxes
        .into_iter()
        .map(|line| selection(&line, bounds))
        .collect::<Result<Vec<_>>>()?;
    let registry = block_registry(meta.names.names().iter().map(String::as_str))?;
    let mut store = DirStore::open_readonly(dir, &registry)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "{}", meta.records.get(KEY).context("缺少底图版本")?)?;
    for selection in boxes {
        if batch {
            writeln!(out, "@")?;
        }
        write_box(&mut store, meta.names.names(), selection, &mut out)?;
    }
    ensure!(
        store.problems().is_empty() && !store.fell_back(),
        "存档有异常或发生回退"
    );
    out.flush()?;
    Ok(())
}
