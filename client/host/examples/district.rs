//! 独立制作工具。输入为一行空格分隔的方块名，随后是若干 16×16 柱。
//! 每柱头为有符号区块 x,z 各一字节，载荷按 z,x,y 排列，每格一个调色板索引。
use anyhow::{ensure, Context, Result};
use mw_local_host::{create, NewWorldSpec};
use mw_network::save_read::{block_registry, validate_save_metadata};
use mw_save::{read_world_meta, ChunkStore, DirStore};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, AIR};
use std::collections::BTreeSet;
use std::io::{self, BufRead, Write};
use std::path::Path;

const HEIGHT: usize = 384;
const KEY: &str = "district.version";

mod district_bounds;
mod district_walk;

use district_bounds::Bounds;

fn palette(input: &mut impl BufRead, registry: &dyn BlockRegistry) -> Result<Vec<BlockId>> {
    let mut line = String::new();
    input.read_line(&mut line)?;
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
    data: &[u8],
    ids: &[BlockId],
    update: bool,
    bounds: Bounds,
) -> Result<()> {
    let mut cells = [AIR; 4096];
    let edge = !bounds.contains(cx * 16, cz * 16) || !bounds.contains(cx * 16 + 15, cz * 16 + 15);
    for cy in 0..HEIGHT / 16 {
        let pos = ChunkPos::new(cx, cy as Coord, cz);
        let y_start = cy * 16;
        let levels = y_start..y_start + 16;
        let slot = data[y_start];
        let same = [slot; 16];
        // 高层通常全空，地下常是一整块石头。单值区块可以直接构建。
        if (!edge || (cy > 4 && slot == 0))
            && data
                .chunks_exact(HEIGHT)
                .all(|pillar| pillar[levels.clone()] == same)
        {
            let id = *ids.get(usize::from(slot)).context("调色板索引越界")?;
            if cy <= 4 || id != AIR || (update && store.get(pos)?.is_some()) {
                store.put(pos, &Chunk::filled(id));
            }
            continue;
        }
        let mut occupied = false;
        for (i, column) in data.chunks_exact(HEIGHT).enumerate() {
            let x = i as Coord % 16 + cx * 16;
            let z = i as Coord / 16 + cz * 16;
            let pad = edge && !bounds.contains(x, z);
            for (y, &slot) in column[levels.clone()].iter().enumerate() {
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
                let local = LocalPos::new((i % 16) as u8, y as u8, (i / 16) as u8);
                cells[local.index()] = id;
            }
        }
        if cy <= 4 || occupied || (update && store.get(pos)?.is_some()) {
            store.put(pos, &Chunk::from_cells(&cells));
        }
    }
    Ok(())
}

fn build(dir: &Path, args: &[String], input: &mut impl BufRead) -> Result<()> {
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
    let mut seen = BTreeSet::new();
    let mut data = vec![0; 256 * HEIGHT];
    while !input.fill_buf()?.is_empty() {
        let mut header = [0; 2];
        input.read_exact(&mut header)?;
        let [cx, cz] = header.map(|v| Coord::from(v as i8));
        ensure!(
            bounds.x_chunks().contains(&cx)
                && bounds.z_chunks().contains(&cz)
                && seen.insert((cx, cz)),
            "重复或错位的区块柱"
        );
        input.read_exact(&mut data)?;
        write_column(&mut store, cx, cz, &data, &ids, update, bounds)?;
    }
    ensure!(update || seen.len() == bounds.column_count(), "街区有缺块");
    for dy in [-1, 0, 1] {
        let point = BlockPos::new(x, y + dy, z);
        let block = store
            .get(point.chunk())?
            .context("出生区为空")?
            .get(point.local());
        ensure!((block == AIR) == (dy >= 0), "出生点缺地板或净空");
    }
    store.update_meta(|m| {
        m.spawn = Some(spawn);
        m.records.insert("world.name".into(), title.into());
        m.records.insert(KEY.into(), args[1].clone());
        bounds.write(m);
    })?;
    store.flush()?;
    let saved = read_world_meta(dir)?;
    validate_save_metadata(dir, &saved)?;
    ensure!(
        saved.spawn == Some(spawn)
            && saved.records.get(KEY) == Some(&args[1])
            && Bounds::from_meta(&saved)? == bounds
    );
    let reopened = DirStore::open_readonly(dir, &registry)?;
    ensure!(
        !reopened.fell_back()
            && reopened
                .read_checked(BlockPos::new(x, y - 1, z).chunk())?
                .is_some()
    );
    ensure!(store.problems().is_empty(), "存档区域异常");
    Ok(())
}

fn export(dir: &Path, args: &[String]) -> Result<()> {
    let selection: Vec<Coord> = args.iter().map(|v| v.parse()).collect::<Result<_, _>>()?;
    let [x0, y0, z0, x1, y1, z1]: [Coord; 6] =
        selection.try_into().ok().context("需要六个边界坐标")?;
    let _lock = mw_migrate::SaveLock::acquire(dir)?;
    let meta = read_world_meta(dir)?;
    validate_save_metadata(dir, &meta)?;
    let bounds = Bounds::from_meta(&meta)?;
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
    let registry = block_registry(meta.names.names().iter().map(String::as_str))?;
    let mut store = DirStore::open_readonly(dir, &registry)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "{}", meta.records.get(KEY).context("缺少底图版本")?)?;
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
                            let name = meta.names.names().get(id.0 as usize).context("未知方块")?;
                            writeln!(out, "{x} {y} {z} {name}")?;
                        }
                    }
                }
            }
        }
    }
    ensure!(
        store.problems().is_empty() && !store.fell_back(),
        "存档有异常或发生回退"
    );
    out.flush()?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(args.len() >= 2, "district import|export|walk 目录 参数…");
    let dir = Path::new(&args[1]);
    match args[0].as_str() {
        "import" => build(dir, &args[2..], &mut io::stdin().lock()),
        "export" => export(dir, &args[2..]),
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
        let err = build(&dir, &args, &mut &data[..]).unwrap_err();
        assert!(err.to_string().contains("错位"), "{err:?}");
        assert!(build(&dir, &args, &mut &data[..]).is_err());
        let args = ["-", "test", "-251", "64", "0"].map(String::from);
        let invalid = tmp.path().join("invalid");
        assert!(build(&invalid, &args, &mut &data[..]).is_err());
        assert!(!invalid.exists());
    }
}
