//! 复用同一个只读存档，按顺序输出各个编辑区。批量使用 @ 行标记每段边界。

use super::district_columns::REGION_COLUMNS;
use super::{read_request_line, Bounds, KEY};
use anyhow::{ensure, Context, Result};
use mw_network::save_read::{block_registry, validate_save_metadata};
use mw_save::generation::{DirIo, GenStore};
use mw_save::{read_world_meta, ChunkStore, DirStore};
use mw_world::{BlockPos, ChunkPos, Coord, AIR};
use std::io::{self, BufRead, Write};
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

fn write_row(
    store: &mut DirStore,
    names: &[String],
    [x0, y0, z0, x1, y1, z1]: [Coord; 6],
    cz: Coord,
    columns: impl Iterator<Item = Coord>,
    out: &mut impl Write,
) -> Result<()> {
    let (cy0, cy1) = (y0 >> 4, y1 >> 4);
    let mut row = Vec::new();
    for cx in columns {
        let mut column = Vec::new();
        for cy in cy0..=cy1 {
            let chunk = store.get(ChunkPos::new(cx, cy, cz))?;
            ensure!(chunk.is_some() || cy > 4, "地面区块缺失");
            if let Some(chunk) = chunk.filter(|chunk| !chunk.is_empty()) {
                column.push((cy, chunk));
            }
        }
        if !column.is_empty() {
            row.try_reserve(1)?;
            row.push((cx, column));
        }
    }
    for z in z0.max(cz * 16)..=z1.min(cz * 16 + 15) {
        for (cx, column) in &row {
            for x in x0.max(cx * 16)..=x1.min(cx * 16 + 15) {
                for (cy, chunk) in column {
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

fn write_box(
    store: &mut DirStore,
    names: &[String],
    bounds: [Coord; 6],
    upper_regions: Option<&[[Coord; 3]]>,
    out: &mut impl Write,
) -> Result<()> {
    let [cx0, cy0, cz0, cx1, cy1, cz1] = bounds.map(|v| v >> 4);
    let Some(regions) = upper_regions else {
        for cz in cz0..=cz1 {
            write_row(store, names, bounds, cz, cx0..=cx1, out)?;
        }
        return Ok(());
    };
    // 老区块格式可能没有高层空气区块。只从实际存档区域查找高层格子。
    let region_of = |v: Coord| v.div_euclid(REGION_COLUMNS);
    let mut strips = Vec::new();
    for &[rx, ry, rz] in regions {
        if (region_of(cx0)..=region_of(cx1)).contains(&rx)
            && (region_of(cy0)..=region_of(cy1)).contains(&ry)
            && (region_of(cz0)..=region_of(cz1)).contains(&rz)
        {
            strips.try_reserve(1)?;
            strips.push((rz, rx));
        }
    }
    strips.sort_unstable();
    strips.dedup();
    for strip in strips.chunk_by(|a, b| a.0 == b.0) {
        let z = strip[0].0 * REGION_COLUMNS;
        for cz in cz0.max(z)..=cz1.min(z + REGION_COLUMNS - 1) {
            let columns = strip.iter().flat_map(|&(_, rx)| {
                let x = rx * REGION_COLUMNS;
                cx0.max(x)..=cx1.min(x + REGION_COLUMNS - 1)
            });
            write_row(store, names, bounds, cz, columns, out)?;
        }
    }
    Ok(())
}

fn upper_region_index(
    dir: &Path,
    generational: bool,
    city: Option<Bounds>,
) -> Result<Vec<[Coord; 3]>> {
    let mut regions = Vec::new();
    if generational {
        let save = GenStore::open(DirIo::open_readonly(dir)?)?;
        let manifest = save.manifest().context("存档缺少清单")?;
        regions.try_reserve_exact(manifest.regions.len())?;
        regions.extend(manifest.regions.keys().copied());
        if city.is_none() {
            return Ok(regions);
        }
    }
    let region_range = |chunks: std::ops::RangeInclusive<Coord>| {
        chunks.start().div_euclid(REGION_COLUMNS)..=chunks.end().div_euclid(REGION_COLUMNS)
    };
    let city_ranges = city.map(|b| [region_range(b.x_chunks()), region_range(b.z_chunks())]);
    let mut city_count = 0;
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        if let Some(([x, z], [xs, zs])) = name
            .to_str()
            .and_then(mw_save::city::region_coords)
            .zip(city_ranges.as_ref())
        {
            if xs.contains(&x) && zs.contains(&z) {
                city_count += 1;
                let layers = (mw_save::city::HEIGHT as Coord).div_euclid(16 * REGION_COLUMNS);
                regions.try_reserve(layers as usize)?;
                regions.extend((0..layers).map(|y| [x, y, z]));
            }
            continue;
        }
        if generational {
            continue;
        }
        let Some(body) = name
            .to_str()
            .and_then(|s| s.strip_prefix("r."))
            .and_then(|s| s.strip_suffix(".mwr"))
        else {
            continue;
        };
        let mut fields = body.split('.');
        let mut take = || fields.next()?.parse::<Coord>().ok();
        if let (Some(x), Some(y), Some(z)) = (take(), take(), take()) {
            if fields.next().is_none() {
                regions.try_reserve(1)?;
                regions.push([x, y, z]);
            }
        }
    }
    if let Some([xs, zs]) = city_ranges {
        let count =
            |r: std::ops::RangeInclusive<Coord>| u128::from(r.end().abs_diff(*r.start())) + 1;
        ensure!(city_count == count(xs) * count(zs), "城市配方区域缺失");
    }
    Ok(regions)
}

pub(super) fn run(dir: &Path, boxes: &mut impl BufRead, batch: bool) -> Result<()> {
    let _lock = mw_migrate::SaveLock::acquire(dir)?;
    let meta = read_world_meta(dir)?;
    validate_save_metadata(dir, &meta)?;
    let bounds = Bounds::from_meta(&meta)?;
    let registry = block_registry(meta.names.names().iter().map(String::as_str))?;
    let mut store = DirStore::open_readonly(dir, &registry)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "{}", meta.records.get(KEY).context("缺少底图版本")?)?;
    let mut upper = None;
    let mut line = String::new();
    while read_request_line(boxes, &mut line, 1024)? {
        if batch {
            writeln!(out, "@")?;
        }
        let selection = selection(&line, bounds)?;
        let [cx0, cy0, cz0, cx1, _, cz1] = selection.map(|v| v >> 4);
        let area = u128::from(cx1.abs_diff(cx0) + 1) * u128::from(cz1.abs_diff(cz0) + 1);
        let regions = if cy0 > 4 && area > 1024 {
            if upper.is_none() {
                let city = meta
                    .records
                    .contains_key(mw_save::city::VERSION_KEY)
                    .then_some(bounds);
                upper = Some(upper_region_index(dir, store.is_generational(), city)?);
            }
            upper.as_deref()
        } else {
            None
        };
        write_box(&mut store, meta.names.names(), selection, regions, &mut out)?;
    }
    ensure!(
        store.problems().is_empty() && !store.fell_back(),
        "存档有异常或发生回退"
    );
    out.flush()?;
    Ok(())
}
