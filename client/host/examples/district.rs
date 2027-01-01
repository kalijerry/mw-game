//! 独立建档和读回工具。输入为一行空格分隔的方块名，随后是若干 16×16 柱。
use anyhow::{ensure, Context, Result};
use mw_local_host::{create, NewWorldSpec};
use mw_network::save_read::{block_registry, validate_save_metadata};
use mw_save::{read_world_meta, ChunkStore, DirStore};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, AIR, CHUNK_VOLUME};
use std::io::{self, BufRead, Read};
use std::path::Path;

const KEY: &str = "district.version";
const BATCH_BYTES: usize = 64 * 1024 * 1024;

mod district_bounds;
mod district_columns;
mod district_export;
mod district_walk;

use district_bounds::Bounds;
use district_columns::{Columns, SeenColumns, REGION_COLUMNS};

fn read_request_line(input: &mut impl BufRead, line: &mut String, limit: u64) -> Result<bool> {
    line.clear();
    let count = input.take(limit + 1).read_line(line)? as u64;
    ensure!(count <= limit, "输入行过长");
    Ok(count > 0)
}

fn palette(input: &mut impl BufRead, registry: &dyn BlockRegistry) -> Result<Vec<BlockId>> {
    let mut line = String::new();
    read_request_line(input, &mut line, 64 * 1024)?;
    let ids: Vec<_> = line
        .split_whitespace()
        .map(|name| {
            registry
                .lookup(name)
                .with_context(|| format!("未知方块 {name}"))
        })
        .collect::<Result<_>>()?;
    ensure!(ids.first() == Some(&AIR) && ids.len() <= 256, "调色板无效");
    Ok(ids)
}

fn write_column(
    store: &mut DirStore,
    cx: Coord,
    cz: Coord,
    data: &Columns,
    ids: &[BlockId],
    update: bool,
    bounds: Bounds,
) -> Result<usize> {
    let mut cells = [AIR; CHUNK_VOLUME];
    let mut bytes = 0;
    let edge = !bounds.contains(cx * 16, cz * 16) || !bounds.contains(cx * 16 + 15, cz * 16 + 15);
    for cy in 0..data.sections(update) {
        let pos = ChunkPos::new(cx, cy as Coord, cz);
        let y_start = cy * 16;
        let levels = y_start..y_start + 16;
        // 高层通常全空，地下常是一整块石头。单值区块可以直接构建。
        if let Some(slot) = data
            .uniform(y_start)
            .filter(|&slot| !edge || (cy > 4 && slot == 0))
        {
            let id = *ids.get(usize::from(slot)).context("调色板索引越界")?;
            let needed = cy <= 4 || id != AIR;
            let changed = if update {
                store
                    .get(pos)?
                    .map_or(needed, |old| old.uniform() != Some(id))
            } else {
                needed
            };
            if changed {
                store.put(pos, &Chunk::filled(id));
                bytes += 64;
            }
            continue;
        }
        let mut occupied = false;
        for (i, column) in data.pillars().enumerate() {
            let x = i as Coord % 16 + cx * 16;
            let z = i as Coord / 16 + cz * 16;
            let pad = edge && !bounds.contains(x, z);
            let layer_cells = cells.iter_mut().skip(i).step_by(256);
            for (y, (&slot, cell)) in column[levels.clone()].iter().zip(layer_cells).enumerate() {
                let mut id = *ids.get(usize::from(slot)).context("调色板索引越界")?;
                // 边缘不足一个区块的部分接回平坦预设。
                if pad {
                    id = match cy * 16 + y {
                        0 => ids[1],
                        1..=60 => ids[2],
                        61..=63 => ids[3],
                        64 => ids[4],
                        _ => AIR,
                    };
                }
                occupied |= id != AIR;
                *cell = id;
            }
        }
        if cy <= 4 || occupied || (update && store.get(pos)?.is_some()) {
            store.put(pos, &Chunk::from_cells(&cells));
            if !update {
                // 每段游程六字节，其余估算为区块索引和写入缓冲。
                bytes += 64 + 6 * cells.windows(2).filter(|pair| pair[0] != pair[1]).count();
            }
        }
    }
    Ok(bytes)
}

fn build(dir: &Path, args: &[String], input: &mut impl BufRead, packed: bool) -> Result<()> {
    let (args, bounds) = Bounds::import_args(args)?;
    ensure!(!dir.try_exists()?, "只允许写入新目录");
    let title = args.get(5).map_or("涩谷街区", String::as_str);
    ensure!(!title.trim().is_empty() && title.len() <= 96 && !title.chars().any(char::is_control));
    let update = args[0] != "-";
    let spawn: [Coord; 3] = [args[2].parse()?, args[3].parse()?, args[4].parse()?];
    let [x, y, z] = spawn;
    ensure!(bounds.contains(x, z) && (1..383).contains(&y), "出生点越界");
    if update {
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .context("非法目录名")?;
        mw_save::manage::copy_world(dir.parent().context("缺少上层目录")?, &args[0], name, None)?;
    } else {
        let mut spec = NewWorldSpec::new(131132025);
        spec.creative = true;
        spec.preset = "flat".into();
        create(dir, &spec).map_err(anyhow::Error::msg)?;
    }
    let _lock = mw_migrate::SaveLock::acquire(dir)?;
    let meta = read_world_meta(dir)?;
    validate_save_metadata(dir, &meta)?;
    if update {
        ensure!(meta.records.contains_key(KEY), "来源不是街区底图");
        ensure!(
            Bounds::from_meta(&meta)? == bounds,
            "增量建档的场地边界与来源不符"
        );
    }
    let registry = block_registry(meta.names.names().iter().map(String::as_str))?;
    let ids = palette(input, &registry)?;
    ensure!(
        ids.len() >= 5
            && ["base:bedrock", "base:stone", "base:dirt", "base:grass"]
                .iter()
                .zip(&ids[1..])
                .all(|(k, &v)| registry.lookup(k) == Some(v)),
        "边界材质不匹配"
    );
    let mut store = DirStore::open(dir, &registry)?;
    ensure!(
        store.domain_file_name("actors").is_none()
            && store.domain_file_name("players").is_none()
            && !store.fell_back(),
        "不接受已游玩或回退的存档"
    );
    let cx_range = bounds.x_chunks();
    let cz_range = bounds.z_chunks();
    let mut seen = SeenColumns::default();
    let mut imported = 0;
    let mut data = Columns::new(bounds.column_width(), packed);
    let mut last_region = None;
    let mut batch_bytes = 0;
    while let Some([cx, cz]) = data.position(input)? {
        ensure!(
            cx_range.contains(&cx) && cz_range.contains(&cz) && seen.insert(cx, cz)?,
            "重复或错位的区块柱"
        );
        imported += 1;
        let region = (cx.div_euclid(REGION_COLUMNS), cz.div_euclid(REGION_COLUMNS));
        // 全量建档可以分批提交。精修副本只在整批校验成功之后提交改动。
        if !update && batch_bytes >= BATCH_BYTES && last_region != Some(region) {
            store.flush()?;
            batch_bytes = 0;
        }
        last_region = Some(region);
        data.read(input, ids.len())?;
        batch_bytes += write_column(&mut store, cx, cz, &data, &ids, update, bounds)?;
    }
    ensure!(update || imported == bounds.column_count(), "街区有缺块");
    for dy in [-1, 0, 1] {
        let point = BlockPos::new(x, y + dy, z);
        let block = store
            .get(point.chunk())?
            .context("出生区为空")?
            .get(point.local());
        ensure!((block == AIR) == (dy >= 0), "出生点缺地板或净空");
    }
    store.begin_batch();
    store.update_meta(|m| {
        m.spawn = Some(spawn);
        m.records.insert("world.name".into(), title.into());
        m.records.insert(KEY.into(), args[1].clone());
        bounds.write(m);
    })?;
    store.flush()?;
    ensure!(store.problems().is_empty(), "存档区域异常");
    drop(store);
    let reopened = DirStore::open_readonly(dir, &registry)?;
    let saved = reopened.meta();
    validate_save_metadata(dir, saved)?;
    ensure!(
        saved.spawn == Some(spawn)
            && saved.records.get(KEY) == Some(&args[1])
            && Bounds::from_meta(saved)? == bounds
    );
    ensure!(
        !reopened.fell_back()
            && reopened
                .read_checked(BlockPos::new(x, y - 1, z).chunk())?
                .is_some()
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(
        args.len() >= 2,
        "district import|import-packed|export|export-batch|walk 目录 参数…"
    );
    let dir = Path::new(&args[1]);
    match args[0].as_str() {
        "import" | "import-packed" => build(
            dir,
            &args[2..],
            &mut io::BufReader::with_capacity(256 * 1024, io::stdin().lock()),
            args[0] == "import-packed",
        ),
        "export" if args.len() == 8 => {
            district_export::run(dir, &mut args[2..].join(" ").as_bytes(), false)
        }
        "export-batch" if args.len() == 2 => {
            district_export::run(dir, &mut io::stdin().lock(), true)
        }
        "walk" if args.len() == 2 => district_walk::run(dir, &mut io::stdin().lock()),
        _ => anyhow::bail!("未知的制作操作"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_bad_geometry_and_existing_destinations() {
        let tmp = tempfile::tempdir().unwrap();
        let args = ["-", "test", "0", "64", "0"].map(String::from);
        let mut data = b"base:air base:bedrock base:stone base:dirt base:grass\n".to_vec();
        data.extend([16, 0]);
        let dir = tmp.path().join("new");
        let err = build(&dir, &args, &mut &data[..], false).unwrap_err();
        assert!(err.to_string().contains("错位"), "{err:?}");
        assert!(build(&dir, &args, &mut &data[..], false).is_err());
        let args = ["-", "test", "-251", "64", "0"].map(String::from);
        let invalid = tmp.path().join("invalid");
        assert!(build(&invalid, &args, &mut &data[..], false).is_err());
        assert!(!invalid.exists());
    }
}
