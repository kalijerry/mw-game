//! 校验城市配方边界与区域覆盖，并限定哪些文件能作为不可变配方复用。

use super::{bad, region_coords, VERSION_KEY};
use crate::{read_world_meta, SaveError, WorldMeta};
use mw_coord::{Coord, HORIZONTAL_LIMIT};
use std::cell::OnceCell;
use std::ops::RangeInclusive;
use std::path::Path;

type Regions = [RangeInclusive<Coord>; 2];
const SIDE: Coord = super::REGION_SIZE * 16;

pub(super) fn bounds(meta: &WorldMeta) -> Result<Option<[Coord; 4]>, SaveError> {
    match meta.records.get(VERSION_KEY).map(String::as_str) {
        None => return Ok(None),
        Some("1") => {}
        _ => return Err(bad("不支持的版本")),
    }
    let mut values = meta
        .records
        .get("world.bounds")
        .ok_or_else(|| bad("缺少边界"))?
        .split(',');
    let mut bounds = [0; 4];
    for v in &mut bounds {
        *v = values
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| bad("边界无效"))?;
    }
    let [x0, z0, x1, z1] = bounds;
    if values.next().is_some()
        || !(-HORIZONTAL_LIMIT <= x0
            && x0 < x1
            && x1 <= HORIZONTAL_LIMIT
            && -HORIZONTAL_LIMIT <= z0
            && z0 < z1
            && z1 <= HORIZONTAL_LIMIT)
    {
        return Err(bad("边界无效"));
    }
    Ok(Some(bounds))
}

fn regions([x0, z0, x1, z1]: [Coord; 4]) -> Regions {
    [
        x0.div_euclid(SIDE)..=(x1 - 1).div_euclid(SIDE),
        z0.div_euclid(SIDE)..=(z1 - 1).div_euclid(SIDE),
    ]
}

fn contains(ranges: &Regions, [x, z]: [Coord; 2]) -> bool {
    ranges[0].contains(&x) && ranges[1].contains(&z)
}

pub(super) fn validate_files(dir: &Path, rect: [Coord; 4]) -> Result<(), SaveError> {
    let ranges = regions(rect);
    let expected: u128 = ranges
        .iter()
        .map(|r| u128::from(r.end().abs_diff(*r.start())) + 1)
        .product();
    let mut seen = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if name
            .to_str()
            .and_then(region_coords)
            .is_some_and(|pos| contains(&ranges, pos))
        {
            if !entry.file_type()?.is_file() || !super::region::valid_len(entry.metadata()?.len()) {
                return Err(bad(format!("区域文件无效 {}", name.to_string_lossy())));
            }
            seen += 1;
        }
    }
    if seen != expected {
        return Err(bad(format!("区域文件缺失（{seen}/{expected}）")));
    }
    Ok(())
}

/// 只有源存档已声明城市版式且文件位于边界内，城市文件名才表示不可变配方。
pub(crate) struct CityFiles<'a> {
    dir: &'a Path,
    spans: OnceCell<Option<Regions>>,
}

impl<'a> CityFiles<'a> {
    pub(crate) fn new(dir: &'a Path) -> Self {
        Self {
            dir,
            spans: OnceCell::new(),
        }
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        region_coords(name).is_some_and(|pos| {
            self.spans
                .get_or_init(|| {
                    let meta = read_world_meta(self.dir).ok()?;
                    bounds(&meta).ok().flatten().map(regions)
                })
                .as_ref()
                .is_some_and(|ranges| contains(ranges, pos))
        })
    }
}
